//! Lirik AI (beta): mendengarkan lagu yang tidak punya lirik, lalu menuliskannya beserta waktunya.
//!
//! Suaranya hanya ada di memori selama diolah. Tidak ada yang direkam ke berkas atau dikirim.
//! Yang disimpan hanya hasilnya, supaya lagu yang sama tidak perlu didengar lagi.
mod math;
pub mod whisper;

use crate::lyrics::{word_timing::split_words, Line, Track, Word};
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};
use whisper::{Heard, Piece, RATE, WINDOW};

/// Model Whisper base yang diringkas, dari halaman resmi whisper.cpp di Hugging Face (MIT).
pub const MODEL_HOST: &str = "huggingface.co";
pub const MODEL_PATH: &str = "/ggerganov/whisper.cpp/resolve/98aa99a0a9db05ae2342309f5096248665f7cba3/ggml-base-q5_1.bin";
pub const MODEL_PRINT: &str = "422f1ae452ade6f30a004d7e5c6a43195e4433bc370bf23fac9cc591f01a8898";
pub const MODEL_FILE: &str = "ggml-base-q5_1.bin";

/// Naikkan jika cara mendengarnya berubah banyak, supaya hasil lama dibuat ulang.
const VERSION: u32 = 1;
/// Selisih sebesar ini berarti lagunya digeser, bukan kabar posisi yang kurang tepat.
const SEEK: f64 = 0.8;
/// Potongan yang lebih pendek dari ini tidak cukup untuk mengenali kata.
const SHORTEST: usize = 3 * RATE;

/// Kalimat yang sering dikarang model dari musik tanpa suara orang.
const INVENTED: &[&str] = &["for watching", "subscribe", "subtitles by", "subtitle by", "amara.org", "telah menonton", "sudah menonton", "ご視聴", "チャンネル登録", "字幕", "시청해", "구독", "ขอบคุณที่รับชม"];

/// Mengubah suara komputer menjadi 16 kHz.
pub struct Resampler {
    step: f64,
    at: f64,
    last: f32,
    /// Dua saringan nada tinggi berurutan, supaya nada di atas 7 kHz tidak berubah menjadi derau.
    shape: [f32; 5],
    memory: [[f32; 2]; 2],
}

impl Resampler {
    pub fn new(rate: f64) -> Resampler {
        let turn = std::f64::consts::TAU * (7000.0 / rate).min(0.45);
        let (sin, cos) = turn.sin_cos();
        let width = sin / 1.4;
        let whole = 1.0 + width;
        let shape = [(1.0 - cos) / 2.0 / whole, (1.0 - cos) / whole, (1.0 - cos) / 2.0 / whole, -2.0 * cos / whole, (1.0 - width) / whole].map(|v| v as f32);
        Resampler { step: rate / RATE as f64, at: 0.0, last: 0.0, shape, memory: [[0.0; 2]; 2] }
    }

    pub fn push(&mut self, sample: f32, out: &mut Vec<f32>) {
        let mut value = sample;
        for memory in &mut self.memory {
            let [a, b, c, d, e] = self.shape;
            let result = a * value + memory[0];
            *memory = [b * value - d * result + memory[1], c * value - e * result];
            value = result;
        }
        while self.at < 1.0 {
            out.push(self.last + (value - self.last) * self.at as f32);
            self.at += self.step;
        }
        self.at -= 1.0;
        self.last = value;
    }
}

/// Hasil yang disimpan untuk satu lagu.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Notes {
    version: u32,
    pub lines: Vec<Line>,
    /// Bagian lagu yang sudah didengar, dalam detik.
    done: Vec<(f64, f64)>,
    language: Option<usize>,
}

/// Nama berkas hasil untuk satu lagu.
pub fn file_name(track: &Track) -> String {
    let mut hasher = std::hash::DefaultHasher::new();
    (&track.title, &track.artist, track.duration.round() as i64).hash(&mut hasher);
    format!("{:016x}.json", hasher.finish())
}

/// Suara yang belum diolah, berurutan sejak posisi lagu `start`.
struct Take {
    id: u64,
    start: f64,
    sound: Vec<f32>,
    /// Tidak akan bertambah lagi.
    closed: bool,
}

/// Satu potongan suara untuk diolah di thread lain.
pub struct Job {
    take: u64,
    pub sound: Vec<f32>,
    pub language: Option<usize>,
    pub last: bool,
}

/// Mengumpulkan suara satu lagu dan menyusun hasilnya.
#[derive(Default)]
pub struct Hearing {
    pub notes: Notes,
    pub duration: f64,
    takes: Vec<Take>,
    count: u64,
    busy: bool,
    /// Waktu baris baru yang paling awal. Baris baru baru dipakai saat lagunya kembali ke sebelum titik ini.
    fresh: Option<f64>,
}

impl Hearing {
    pub fn new(duration: f64, notes: Option<Notes>) -> Hearing {
        let notes = notes.filter(|notes| notes.version == VERSION).unwrap_or(Notes { version: VERSION, ..Default::default() });
        Hearing { notes, duration, ..Default::default() }
    }

    fn is_known(&self, position: f64) -> bool {
        self.notes.done.iter().any(|(from, to)| (*from - 0.01..to - 0.5).contains(&position))
    }

    /// Bagian lagu yang sudah didengar, 0 sampai 1.
    pub fn share(&self) -> f32 {
        if self.duration <= 0.0 {
            return 0.0;
        }
        (self.notes.done.iter().map(|(from, to)| to - from).sum::<f64>() / (self.duration - 2.0).max(1.0)).clamp(0.0, 1.0) as f32
    }

    pub fn is_done(&self) -> bool {
        self.share() > 0.97
    }

    /// Menambah suara yang baru saja terdengar. `position` = posisi lagu di akhir suara ini.
    pub fn push(&mut self, sound: &[f32], position: f64) {
        let from = position - sound.len() as f64 / RATE as f64;
        if let Some(take) = self.takes.last_mut().filter(|take| !take.closed) {
            let gap = from - (take.start + take.sound.len() as f64 / RATE as f64);
            if gap.abs() < SEEK {
                // Perangkat suara tidak mengirim apa pun saat hening, jadi celahnya diisi hening juga
                if gap > 0.25 {
                    take.sound.resize(take.sound.len() + (gap * RATE as f64) as usize, 0.0);
                }
                let known = self.is_known(position) && !self.is_known(from - 1.0);
                self.takes.last_mut().unwrap().sound.extend_from_slice(sound);
                if known {
                    self.close();
                }
                return;
            }
            self.close();
        }
        if from < -0.5 || self.is_known(position) {
            return;
        }
        self.count += 1;
        self.takes.push(Take { id: self.count, start: from.max(0.0), sound: sound.to_vec(), closed: false });
    }

    /// Lagunya dijeda, digeser, atau selesai: sisa suaranya boleh langsung diolah.
    pub fn close(&mut self) {
        if let Some(take) = self.takes.last_mut() {
            take.closed = true;
        }
        let busy = self.busy.then(|| self.takes.first().map(|take| take.id)).flatten();
        self.takes.retain(|take| !take.closed || take.sound.len() >= SHORTEST || busy == Some(take.id));
    }

    /// Potongan berikutnya yang siap diolah. Hanya satu dalam satu waktu.
    pub fn next(&mut self) -> Option<Job> {
        if self.busy {
            return None;
        }
        // Yang sudah ditutup selalu lebih dulu, karena urutannya dari yang paling lama
        let take = self.takes.first().filter(|take| take.closed || take.sound.len() >= WINDOW)?;
        self.busy = true;
        let size = take.sound.len().min(WINDOW);
        Some(Job { take: take.id, sound: take.sound[..size].to_vec(), language: self.notes.language, last: take.closed && size == take.sound.len() })
    }

    /// Memasukkan hasil sebuah potongan.
    pub fn answer(&mut self, job: &Job, heard: Heard) {
        self.busy = false;
        let Some(index) = self.takes.iter().position(|take| take.id == job.take) else { return };
        let take = &mut self.takes[index];
        let start = take.start;
        let used = if job.last { job.sound.len() } else { ((heard.used * RATE as f64) as usize).clamp(RATE, job.sound.len()) };
        take.sound.drain(..used);
        take.start += used as f64 / RATE as f64;
        let end = take.start;
        if take.closed && take.sound.len() < SHORTEST {
            self.takes.remove(index);
        }
        let lines = to_lines(&heard.pieces, start);
        if !lines.is_empty() {
            self.notes.language = self.notes.language.or(Some(heard.language));
            self.fresh = Some(self.fresh.unwrap_or(f64::MAX).min(lines[0].time));
            // Bagian yang didengar dua kali memakai hasil yang terbaru
            self.notes.lines.retain(|line| line.time < start - 0.3 || line.time > end);
            self.notes.lines.extend(lines);
            self.notes.lines.sort_by(|a, b| a.time.total_cmp(&b.time));
        }
        self.notes.done.push((start, end));
        self.notes.done.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut merged: Vec<(f64, f64)> = Vec::new();
        for (from, to) in self.notes.done.drain(..) {
            match merged.last_mut() {
                Some(last) if from <= last.1 + 0.6 => last.1 = last.1.max(to),
                _ => merged.push((from, to)),
            }
        }
        self.notes.done = merged;
    }

    /// Apakah baris baru sudah boleh dipakai. Baris yang baru ditulis selalu tertinggal dari lagunya,
    /// jadi menampilkannya saat itu juga justru membuatnya tidak sinkron.
    pub fn take_fresh(&mut self, position: f64) -> bool {
        let ready = self.fresh.is_some_and(|time| position < time - 0.3);
        if ready {
            self.fresh = None;
        }
        ready
    }
}

/// Menyusun hasil model menjadi baris lirik. `start` = posisi lagu di awal suaranya.
fn to_lines(pieces: &[Piece], start: f64) -> Vec<Line> {
    let mut lines = Vec::new();
    for piece in pieces {
        let lower = piece.text.to_lowercase();
        if INVENTED.iter().any(|text| lower.contains(text)) {
            continue;
        }
        let skip = piece.text.chars().take_while(|c| c.is_whitespace()).count();
        let text = piece.text.trim();
        let mut at = skip;
        let mut words: Vec<Word> = split_words(text).into_iter().map(|word| {
            // Spasi di antara kata ikut dihitung, supaya hurufnya tetap sejajar dengan waktunya
            while piece.text.chars().nth(at).is_some_and(char::is_whitespace) {
                at += 1;
            }
            let time = piece.times.get(at).copied().unwrap_or(piece.start);
            at += word.trim_end().chars().count();
            Word { text: word, time: start + time }
        }).collect();
        for i in 1..words.len() {
            words[i].time = words[i].time.max(words[i - 1].time);
        }
        // Kata pertama sering menempel di awal potongan, padahal nyanyiannya belum mulai
        if let [first, second, ..] = &mut words[..] {
            first.time = first.time.max(second.time - 0.8);
        }
        let mut line: Vec<Word> = Vec::new();
        for i in 0..words.len() {
            line.push(words[i].clone());
            let stop = words[i].text.trim_end().ends_with([',', '.', '?', '!', '、', '。', '？', '！']);
            let gap = words.get(i + 1).map_or(f64::MAX, |next| next.time - words[i].time);
            let left = words.len() - i - 1;
            if left == 0 || (gap > 1.6 && line.len() > 1) || (stop && line.len() >= 3 && left >= 2) || (line.len() >= 8 && left >= 3) {
                let mut words = std::mem::take(&mut line);
                let last = words.last_mut().unwrap();
                last.text = last.text.trim_end().trim_end_matches([',', '.', '、', '。']).to_string();
                let text: String = words.iter().map(|word| word.text.as_str()).collect();
                if text.chars().any(char::is_alphanumeric) {
                    lines.push(Line { time: words[0].time, text, words });
                }
            }
        }
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(text: &str, start: f64) -> Piece {
        Piece { text: text.into(), start, end: start + 4.0, times: (0..text.chars().count()).map(|i| start + i as f64 * 0.1).collect() }
    }

    #[test]
    fn words_keep_their_times() {
        let lines = to_lines(&[piece(" Kota menyala, malam pun tiba.", 2.0), piece(" Thanks for watching!", 9.0), piece(" 夜が明ける", 12.0)], 100.0);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "Kota menyala, malam pun tiba");
        assert!((lines[0].words[1].time - 102.6).abs() < 1e-9, "{:?}", lines[0].words);
        assert!((lines[1].time - 112.1).abs() < 1e-9);
        assert_eq!(lines[1].words.iter().map(|w| w.text.as_str()).collect::<String>(), "夜が明ける");
    }

    #[test]
    fn a_seek_starts_a_new_take_and_known_parts_are_skipped() {
        let mut hearing = Hearing::new(100.0, None);
        let part = vec![0.1f32; RATE / 4];
        let mut position = 0.0;
        for _ in 0..124 {
            position += 0.25;
            hearing.push(&part, position);
        }
        let job = hearing.next().expect("sudah 30 detik");
        assert!(hearing.next().is_none(), "hanya satu dalam satu waktu");
        assert_eq!(job.sound.len(), WINDOW);
        hearing.answer(&job, Heard { pieces: vec![piece(" satu dua tiga", 5.0)], used: 24.0, language: 50275 });
        assert!((hearing.share() - 24.0 / 98.0).abs() < 0.01);
        assert!(!hearing.take_fresh(31.0), "barisnya sudah lewat");
        assert!(hearing.take_fresh(1.0), "lagunya diulang");
        assert!(!hearing.take_fresh(1.0));
        // Digeser ke detik 60: sisa sebelumnya ditutup, lalu mulai dari sana
        for i in 1..=20 {
            hearing.push(&part, 60.0 + i as f64 * 0.25);
        }
        let job = hearing.next().expect("sisa yang ditutup");
        assert!(job.last && (job.sound.len() as f64 / RATE as f64 - 7.0).abs() < 0.3);
        hearing.answer(&job, Heard { pieces: vec![], used: 7.0, language: 50275 });
        hearing.close();
        let job = hearing.next().expect("bagian baru");
        hearing.answer(&job, Heard { pieces: vec![], used: 5.0, language: 50275 });
        assert!(hearing.next().is_none());
        // Bagian yang sudah dikenal tidak didengar lagi
        for i in 1..=60 {
            hearing.push(&part, i as f64 * 0.25);
        }
        hearing.close();
        assert!(hearing.next().is_none());
    }

    #[test]
    fn resampling_keeps_the_tone() {
        for rate in [44100.0, 48000.0, 96000.0] {
            let (mut resampler, mut out) = (Resampler::new(rate), Vec::new());
            for i in 0..rate as usize {
                let t = i as f64 / rate;
                resampler.push(((t * 440.0 * std::f64::consts::TAU).sin() * 0.5 + (t * 12000.0 * std::f64::consts::TAU).sin() * 0.5) as f32, &mut out);
            }
            assert!(out.len().abs_diff(RATE) <= 2, "{}", out.len());
            let crossings = out.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
            assert!((436..=444).contains(&crossings), "{rate}: {crossings}");
        }
    }
}

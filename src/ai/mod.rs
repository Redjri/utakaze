//! Lirik AI (beta): mendengarkan lagu yang tidak punya lirik, lalu menuliskannya beserta waktunya.
//!
//! Suaranya hanya ada di memori selama diolah. Tidak ada yang direkam ke berkas atau dikirim.
//! Yang disimpan hanya hasilnya, supaya lagu yang sama tidak perlu didengar lagi.
mod math;
pub mod whisper;

use crate::lyrics::{word_timing::split_words, Line, Track, Word};
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};
use whisper::{Heard, Piece, LANGUAGES, RATE, WINDOW};

/// Model Whisper small yang diringkas, dari halaman resmi whisper.cpp di Hugging Face (MIT).
pub const MODEL_HOST: &str = "huggingface.co";
pub const MODEL_PATH: &str = "/ggerganov/whisper.cpp/resolve/98aa99a0a9db05ae2342309f5096248665f7cba3/ggml-small-q5_1.bin";
pub const MODEL_PRINT: &str = "ae85e4a935d7a567bd102fe55afc16bb595bdb618e11b2fc7591bc08120411bb";
pub const MODEL_FILE: &str = "ggml-small-q5_1.bin";
pub const MODEL_SIZE: usize = 190_085_487;
/// Model di versi beta pertama, yang terlalu sering salah dengar.
pub const OLD_MODEL: &str = "ggml-base-q5_1.bin";

/// Naikkan jika cara mendengarnya berubah banyak, supaya hasil lama dibuat ulang.
const VERSION: u32 = 2;
/// Selisih sebesar ini berarti lagunya digeser, bukan kabar posisi yang kurang tepat.
const SEEK: f64 = 0.8;
/// Model menandai kata sedikit terlambat. Diukur pada lagu yang waktu katanya diketahui.
const LATE: f64 = 0.18;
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

/// Bahasa yang sering ada di lagu, menurut urutan di model. Nyanyian lebih sulit ditebak daripada
/// ucapan, jadi bahasa yang jarang butuh bukti yang jauh lebih kuat.
const COMMON: &[usize] = &[ENGLISH, CHINESE, 2, 3, KOREAN, 6, JAPANESE, 8, 15, INDONESIAN];
pub const ENGLISH: usize = 0;
pub const CHINESE: usize = 1;
pub const KOREAN: usize = 5;
pub const JAPANESE: usize = 7;
pub const SPANISH: usize = 3;
pub const FRENCH: usize = 6;
pub const INDONESIAN: usize = 16;
/// Melayu, Jawa, dan Sunda terdengar hampir sama bagi model ini.
const NEAR_INDONESIAN: [usize; 3] = [23, 97, 98];

/// Bahasa yang paling mungkin dari semua yang sudah terdengar.
fn pick(votes: &[f32]) -> usize {
    let score = |i: usize| votes[i] * if i == ENGLISH { 1.0 } else if COMMON.contains(&i) { 0.6 } else { 0.12 };
    (0..votes.len()).max_by(|a, b| score(*a).total_cmp(&score(*b))).unwrap_or(ENGLISH)
}

/// Petunjuk bahasa dari huruf di judul dan nama artisnya.
pub fn hint(title: &str) -> Option<usize> {
    let has = |from: char, to: char| title.chars().any(|c| (from..=to).contains(&c));
    if has('ぁ', 'ヿ') { Some(JAPANESE) } else if has('가', '힣') { Some(KOREAN) } else if has('一', '鿿') { Some(CHINESE) } else { None }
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
    pub last: bool,
    votes: Vec<f32>,
    fixed: Option<usize>,
}

impl Job {
    /// Bahasa untuk potongan ini, dari isinya sendiri dan semua potongan sebelumnya.
    pub fn choose(&self, chances: &[f32]) -> usize {
        LANGUAGES.start + self.fixed.unwrap_or_else(|| pick(&add_votes(&self.votes, chances, 1.0)))
    }
}

fn add_votes(votes: &[f32], chances: &[f32], weight: f32) -> Vec<f32> {
    let mut votes: Vec<f32> = votes.iter().zip(chances.iter().chain(std::iter::repeat(&0.0))).map(|(a, b)| a + b * weight).collect();
    for near in NEAR_INDONESIAN {
        votes[INDONESIAN] += std::mem::take(&mut votes[near]);
    }
    votes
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
    /// Suara yang sudah diolah, kalau-kalau bahasanya ternyata salah: (awal, suara).
    past: Vec<(f64, Vec<f32>)>,
    votes: Vec<f32>,
    fixed: Option<usize>,
    redone: u32,
}

impl Hearing {
    /// `fixed` = bahasa pilihan pengguna, dan `hint` = tebakan dari judulnya.
    pub fn new(duration: f64, notes: Option<Notes>, fixed: Option<usize>, hint: Option<usize>) -> Hearing {
        let right = |notes: &Notes| notes.version == VERSION && fixed.is_none_or(|fixed| notes.language.is_none_or(|language| language == fixed));
        let notes = notes.filter(right).unwrap_or(Notes { version: VERSION, ..Default::default() });
        let mut votes = vec![0.0; LANGUAGES.len()];
        hint.into_iter().for_each(|language| votes[language] += 1.0);
        notes.language.into_iter().for_each(|language| votes[language] += 1.5);
        Hearing { notes, duration, votes, fixed, ..Default::default() }
    }

    /// Lagunya sudah berganti, jadi suara lama tidak disimpan lagi.
    pub fn forget(&mut self) {
        if !self.busy && self.takes.is_empty() {
            self.past = Vec::new();
        }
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
        Some(Job { take: take.id, sound: take.sound[..size].to_vec(), votes: self.votes.clone(), fixed: self.fixed, last: take.closed && size == take.sound.len() })
    }

    /// Memasukkan hasil sebuah potongan.
    pub fn answer(&mut self, job: &Job, heard: Heard) {
        self.busy = false;
        let Some(index) = self.takes.iter().position(|take| take.id == job.take) else { return };
        let take = &mut self.takes[index];
        let start = take.start;
        let used = if job.last { job.sound.len() } else { ((heard.used * RATE as f64) as usize).clamp(RATE, job.sound.len()) };
        self.past.push((start, take.sound.drain(..used).collect()));
        take.start += used as f64 / RATE as f64;
        let end = take.start;
        if take.closed && take.sound.len() < SHORTEST {
            self.takes.remove(index);
        }
        let lines = to_lines(&heard.pieces, start);
        // Potongan tanpa nyanyian, misalnya intro, hampir tidak ikut menentukan bahasanya
        self.votes = add_votes(&self.votes, &heard.chances, if lines.is_empty() { 0.1 } else { 1.0 });
        let language = self.fixed.unwrap_or_else(|| pick(&self.votes));
        if self.notes.language.is_some_and(|old| old != language) && self.redone < 2 {
            // Ternyata bahasanya lain: semua yang sudah terdengar diolah ulang
            self.redone += 1;
            (self.notes.lines, self.notes.done, self.notes.language, self.fresh) = (Vec::new(), Vec::new(), Some(language), None);
            for (start, sound) in std::mem::take(&mut self.past).into_iter().rev() {
                self.count += 1;
                self.takes.insert(0, Take { id: self.count, start, sound, closed: true });
            }
            return;
        }
        if !lines.is_empty() {
            self.notes.language = Some(language);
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
        if self.is_done() && self.takes.is_empty() {
            self.past = Vec::new();
        }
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
            Word { text: word, time: (start + time - LATE).max(0.0) }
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

    fn chances(language: usize) -> Vec<f32> {
        (0..LANGUAGES.len()).map(|i| if i == language { 0.9 } else { 0.001 }).collect()
    }

    #[test]
    fn a_wrong_language_is_heard_again() {
        let mut hearing = Hearing::new(200.0, None, None, None);
        let part = vec![0.1f32; RATE / 4];
        (1..=370).for_each(|i| hearing.push(&part, i as f64 * 0.25));
        let mut heard = Vec::new();
        for (language, text) in [(23, " awak"), (ENGLISH, " one"), (ENGLISH, " two"), (ENGLISH, " one"), (ENGLISH, " two")] {
            let Some(job) = hearing.next() else { break };
            let voice = chances(language);
            let choice = job.choose(&voice) - LANGUAGES.start;
            heard.push((job.take, choice));
            hearing.answer(&job, Heard { pieces: vec![piece(text, 5.0)], used: 30.0, language: choice, chances: voice });
        }
        assert_eq!(heard[0].1, INDONESIAN, "Melayu dianggap Indonesia");
        assert_eq!(hearing.notes.language, Some(ENGLISH));
        assert!(!hearing.notes.lines.iter().any(|line| line.text.contains("awak")));
        assert_eq!(hint("青い夜 - さくら"), Some(JAPANESE));
        assert!(Hearing::new(200.0, Some(hearing.notes.clone()), Some(JAPANESE), None).notes.lines.is_empty());
    }

    #[test]
    fn words_keep_their_times() {
        let lines = to_lines(&[piece(" Kota menyala, malam pun tiba.", 2.0), piece(" Thanks for watching!", 9.0), piece(" 夜が明ける", 12.0)], 100.0);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "Kota menyala, malam pun tiba");
        assert!((lines[0].words[1].time - 102.6 + LATE).abs() < 1e-9, "{:?}", lines[0].words);
        assert!((lines[1].time - 112.1 + LATE).abs() < 1e-9);
        assert_eq!(lines[1].words.iter().map(|w| w.text.as_str()).collect::<String>(), "夜が明ける");
    }

    #[test]
    fn a_seek_starts_a_new_take_and_known_parts_are_skipped() {
        let mut hearing = Hearing::new(100.0, None, None, None);
        let part = vec![0.1f32; RATE / 4];
        let mut position = 0.0;
        for _ in 0..124 {
            position += 0.25;
            hearing.push(&part, position);
        }
        let job = hearing.next().expect("sudah 30 detik");
        assert!(hearing.next().is_none(), "hanya satu dalam satu waktu");
        assert_eq!(job.sound.len(), WINDOW);
        hearing.answer(&job, Heard { pieces: vec![piece(" satu dua tiga", 5.0)], used: 24.0, language: 50275, chances: chances(INDONESIAN) });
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
        hearing.answer(&job, Heard { pieces: vec![], used: 7.0, language: 50275, chances: chances(INDONESIAN) });
        hearing.close();
        let job = hearing.next().expect("bagian baru");
        hearing.answer(&job, Heard { pieces: vec![], used: 5.0, language: 50275, chances: chances(INDONESIAN) });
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

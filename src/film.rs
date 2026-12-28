//! Hitungan untuk merekam video: mengubah warna gambar, dan menjaga suaranya tetap pas dengan gambarnya.
use std::collections::VecDeque;

/// Jumlah sampel suara per detik di dalam video.
pub const RATE: usize = 48_000;
/// Suara ditulis sedikit terlambat, supaya yang datangnya telat tetap kebagian tempat.
const PATIENCE: usize = RATE / 8;
/// Selisih sebesar ini masih dianggap wajar dan tidak perlu diperbaiki.
const DRIFT: usize = RATE / 16;

/// Menyusun gambar dalam bentuk yang diminta penyandi video (NV12, warna BT.709).
/// Lebar dan tinggi harus genap. `out` = lebar x tinggi x 3 / 2.
pub fn nv12(pixels: &[u32], width: usize, height: usize, out: &mut [u8]) {
    let part = |p: u32| ((p >> 16 & 255) as i32, (p >> 8 & 255) as i32, (p & 255) as i32);
    let (light, color) = out.split_at_mut(width * height);
    for (out, pixel) in light.iter_mut().zip(pixels) {
        let (r, g, b) = part(*pixel);
        *out = (((47 * r + 157 * g + 16 * b + 128) >> 8) + 16) as u8;
    }
    for (y, row) in color.chunks_exact_mut(width).enumerate().take(height / 2) {
        let (upper, lower) = (&pixels[y * 2 * width..][..width], &pixels[(y * 2 + 1) * width..][..width]);
        for ((out, a), b) in row.chunks_exact_mut(2).zip(upper.chunks_exact(2)).zip(lower.chunks_exact(2)) {
            let sum = [a[0], a[1], b[0], b[1]].into_iter().map(part).fold((0, 0, 0), |s, p| (s.0 + p.0, s.1 + p.1, s.2 + p.2));
            let (r, g, b) = ((sum.0 + 2) >> 2, (sum.1 + 2) >> 2, (sum.2 + 2) >> 2);
            out[0] = (((-26 * r - 86 * g + 112 * b + 128) >> 8) + 128) as u8;
            out[1] = (((112 * r - 102 * g - 10 * b + 128) >> 8) + 128) as u8;
        }
    }
}

/// Suara dari satu sumber: kiri dan kanan.
#[derive(Default)]
struct Track {
    waiting: VecDeque<[f32; 2]>,
    /// Sampel terakhir dan sisa langkah, untuk mengubah kecepatan sampelnya menjadi 48 kHz.
    last: [f32; 2],
    step: f64,
}

/// Mencampur semua sumber suara menurut jam videonya. Windows tidak mengirim apa pun saat
/// tidak ada suara, jadi bagian yang kosong diisi hening supaya sisanya tidak bergeser.
pub struct Mixer {
    tracks: Vec<Track>,
    written: usize,
}

impl Mixer {
    pub fn new(tracks: usize) -> Mixer {
        Mixer { tracks: (0..tracks).map(|_| Track::default()).collect(), written: 0 }
    }

    /// `time` = kapan potongan ini selesai didengar, dalam detik sejak video dimulai.
    pub fn hear(&mut self, track: usize, samples: impl ExactSizeIterator<Item = [f32; 2]>, rate: f64, time: f64) {
        let track = &mut self.tracks[track];
        let length = samples.len() as f64 / rate;
        let place = ((time - length).max(0.0) * RATE as f64) as usize;
        let end = self.written + track.waiting.len();
        if place > end + DRIFT {
            track.waiting.extend(std::iter::repeat_n([0.0; 2], place - end));
        } else if place + RATE / 3 < end {
            // Terlalu banyak menumpuk: buang yang paling lama
            let extra = (end - place).min(track.waiting.len());
            track.waiting.drain(..extra);
        }
        let step = rate / RATE as f64;
        for sample in samples {
            while track.step < 1.0 {
                let part = track.step as f32;
                track.waiting.push_back([0, 1].map(|i| track.last[i] + (sample[i] - track.last[i]) * part));
                track.step += step;
            }
            track.step -= 1.0;
            track.last = sample;
        }
    }

    /// Mengambil suara yang sudah lengkap sampai `time`. Hasilnya letak awalnya dan sampelnya (kiri, kanan).
    /// `rest` = videonya selesai, jadi tidak perlu menunggu lagi.
    pub fn take(&mut self, time: f64, rest: bool) -> (usize, Vec<i16>) {
        let until = ((time.max(0.0) * RATE as f64) as usize).saturating_sub(if rest { 0 } else { PATIENCE });
        let start = self.written;
        let mut out = Vec::with_capacity(until.saturating_sub(start) * 2);
        for _ in start..until {
            let mut sum = [0.0f32; 2];
            for track in &mut self.tracks {
                let sample = track.waiting.pop_front().unwrap_or_default();
                sum = [sum[0] + sample[0], sum[1] + sample[1]];
            }
            out.extend(sum.map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16));
        }
        self.written = until.max(start);
        (start, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_for_the_encoder() {
        for (color, expected) in [(0xffffffff, [235, 128, 128]), (0xff000000, [16, 128, 128]), (0xffff0000, [63, 102, 240]), (0xff0000ff, [32, 240, 118])] {
            let mut out = vec![0; 64 * 32 * 3 / 2];
            nv12(&vec![color; 64 * 32], 64, 32, &mut out);
            for (value, expected) in [out[5], out[64 * 32], out[64 * 32 + 1]].iter().zip(expected) {
                assert!((*value as i32 - expected).abs() <= 1, "{color:x}: {value} {expected}");
            }
        }
    }

    #[test]
    fn sound_stays_in_time() {
        // Hening 2 detik, lalu suara datang dari perangkat 44,1 kHz selama 3 detik
        let mut mixer = Mixer::new(2);
        let mut all = Vec::new();
        for i in 0..500 {
            let time = i as f64 / 100.0;
            if time >= 2.0 {
                mixer.hear(0, vec![[0.5, -0.5]; 441].into_iter(), 44100.0, time);
            }
            let (start, samples) = mixer.take(time, false);
            assert_eq!(start * 2, all.len());
            all.extend(samples);
        }
        all.extend(mixer.take(5.0, true).1);
        assert_eq!(all.len(), 5 * RATE * 2);
        let first = all.chunks(2).position(|s| s[0] > 8000).unwrap() as f64 / RATE as f64;
        assert!((first - 1.99).abs() < 0.02, "mulai di {first}");
        let missing = all.chunks(2).skip((2.1 * RATE as f64) as usize).take(2 * RATE).filter(|s| s[0] < 8000).count();
        assert_eq!(missing, 0);
        assert!(all.iter().skip(3 * RATE * 2).step_by(2).all(|s| *s >= 0));
    }
}

//! Lagu contoh buatan sendiri, untuk mencoba tampilan tanpa Spotify. Tidak bersuara.
use crate::lyrics::{word_timing::add_word_times, Line, RawLine};
use std::time::Instant;

pub const TITLE: &str = "Lagu contoh";
pub const DURATION: f64 = 56.0;

const LINES: &[(f64, &str)] = &[
    (8.0, "Senja melipat langit perlahan"),
    (12.5, "Bulan naik di antara ilalang"),
    (17.0, "Kota menyalakan jendelanya satu per satu"),
    (22.0, "Dan aku masih menghafal suaramu"),
    (27.0, "Tinggallah sebentar"),
    (30.5, "Sampai cahaya ini penuh"),
    (35.0, "Biar malam yang membaca semua kata yang tak sempat kita kirimkan"),
    (41.0, "Angin membawa ungu ke tepi laut"),
    (46.0, "Tinggallah sebentar"),
    (50.0, "Bulan sudah penuh"),
];

pub fn lines() -> Vec<Line> {
    let raw = LINES.iter().map(|&(time, text)| RawLine { time, text: text.into(), ..Default::default() });
    add_word_times(raw.collect(), DURATION)
}

pub struct DemoPlayer {
    pub playing: bool,
    saved: f64,
    started: Instant,
}

impl Default for DemoPlayer {
    fn default() -> Self {
        DemoPlayer { playing: true, saved: 0.0, started: Instant::now() }
    }
}

impl DemoPlayer {
    pub fn position(&self) -> f64 {
        let elapsed = if self.playing { self.started.elapsed().as_secs_f64() } else { 0.0 };
        (self.saved + elapsed) % DURATION
    }

    pub fn seek(&mut self, position: f64) {
        self.saved = position.clamp(0.0, DURATION - 0.01);
        self.started = Instant::now();
    }

    pub fn toggle(&mut self) {
        self.seek(self.position());
        self.playing = !self.playing;
    }
}

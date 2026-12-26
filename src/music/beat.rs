//! Menebak kapan beat (hentakan bass) terjadi dari suara yang sedang diputar.

/// Jarak minimal antar beat dalam detik (sekitar 230 BPM).
const MIN_GAP: f64 = 0.26;
/// Hentakan dihitung dari kenaikan bass selama 70 ms terakhir.
const RISE_WINDOW: f64 = 0.07;
const SILENCE: f64 = 0.0004;

#[derive(Default)]
pub struct BeatTracker {
    peak: f64,
    average: f64,
    recent: Vec<(f64, f64)>,
    last_time: Option<f64>,
    last_beat: Option<f64>,
}

impl BeatTracker {
    /// Menerima kerasnya bass, mengembalikan kekuatan beat (0-1) jika ada.
    pub fn process(&mut self, level: f64, time: f64) -> Option<f32> {
        let delta = self.last_time.map_or(0.01, |last| (time - last).max(0.001));
        self.last_time = Some(time);
        // Bandingkan dengan puncak sekitar dua detik terakhir, jadi volume tidak berpengaruh
        self.peak = level.max(self.peak * (-delta / 2.0).exp());
        if self.peak < SILENCE {
            return None;
        }
        let value = level / self.peak;
        self.recent.retain(|sample| time - sample.0 <= RISE_WINDOW);
        let lowest = self.recent.iter().map(|sample| sample.1).fold(value, f64::min);
        self.recent.push((time, value));
        let rise = value - lowest;
        let threshold = (self.average * 1.7).max(0.16);
        self.average += (rise - self.average) * (1.0 - (-delta / 1.2).exp());
        if rise < threshold || self.last_beat.is_some_and(|last| time - last < MIN_GAP) {
            return None;
        }
        self.last_beat = Some(time);
        Some((0.4 + rise * 0.75).min(1.0) as f32)
    }
}

/// Menyaring suara sampai tersisa bass sekitar 40-150 Hz, lalu mengukur kerasnya.
pub struct BassMeter {
    low: [f64; 2],
    high: [f64; 2],
    low_step: f64,
    high_step: f64,
    sum: f64,
    count: usize,
    block: usize,
}

impl BassMeter {
    pub fn new(rate: f64) -> Self {
        let step = |frequency: f64| 1.0 - (-std::f64::consts::TAU * frequency / rate).exp();
        BassMeter { low: [0.0; 2], high: [0.0; 2], low_step: step(150.0), high_step: step(40.0), sum: 0.0, count: 0, block: (rate * 0.012) as usize }
    }

    /// Mengembalikan kerasnya bass setiap 12 ms.
    pub fn push(&mut self, sample: f64) -> Option<f64> {
        let mut value = sample;
        for state in &mut self.low {
            *state += (value - *state) * self.low_step;
            value = *state;
        }
        for state in &mut self.high {
            *state += (value - *state) * self.high_step;
            value -= *state;
        }
        self.sum += value * value;
        self.count += 1;
        if self.count < self.block {
            return None;
        }
        let level = (self.sum / self.count as f64).sqrt();
        (self.sum, self.count) = (0.0, 0);
        Some(level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn beats(volume: f64) -> Vec<f64> {
        let rate = 48000.0;
        let (mut meter, mut tracker, mut found) = (BassMeter::new(rate), BeatTracker::default(), Vec::new());
        for i in 0..(rate * 8.0) as usize {
            let t = i as f64 / rate;
            let since = t % 0.5; // 120 BPM
            let phase = 48.0 * since + (140.0 - 48.0) * 0.03 * (1.0 - (-since / 0.03).exp());
            let kick = (TAU * phase).sin() * (-since / 0.08).exp() * 0.8;
            let pad = [110.0, 220.0, 277.0, 330.0].iter().map(|f| ((t * f) % 1.0 - 0.5) * 0.08).sum::<f64>();
            if let Some(level) = meter.push((kick + pad) * volume) {
                if tracker.process(level, t).is_some() {
                    found.push(t);
                }
            }
        }
        found
    }

    #[test]
    fn finds_every_kick_at_any_volume() {
        for volume in [1.0, 0.05] {
            let found = beats(volume);
            assert!((14..=17).contains(&found.len()), "{} beat pada volume {volume}: {found:.2?}", found.len());
            for beat in &found[1..] {
                let off = (beat % 0.5).min(0.5 - beat % 0.5);
                assert!(off < 0.05, "meleset {off:.3} detik");
            }
        }
        assert!(beats(0.0).is_empty());
    }
}

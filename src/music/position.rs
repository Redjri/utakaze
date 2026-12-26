//! Memperkirakan posisi lagu dari kabar Windows yang datang sesekali.
use super::Session;

const SAMPLES: usize = 5;
/// Selisih lebih dari 1 detik dianggap seek, bukan kabar yang terlambat.
const JUMP: f64 = 1000.0;

/// Browser hanya mengabari saat ada perubahan, jadi kabar yang lebih tua dari ini (dalam
/// milidetik) sudah tidak berlaku.
const WEB_WINDOW: i64 = 8000;
/// Koreksi kecil tidak langsung melompat, tetapi bergeser halus selama kira-kira ini.
const GLIDE: f64 = 350.0;

/// Kabar yang terlambat selalu membuat lagu tampak lebih mundur, tidak pernah lebih maju.
/// Jadi dari beberapa kabar terakhir, yang paling maju adalah yang paling tepat.
#[derive(Default)]
pub struct PositionEstimator {
    session: Option<Session>,
    samples: Vec<(i64, f64)>,
    /// Selisih terhadap perkiraan sebelumnya, dan kapan mulai dikoreksi.
    glide: Option<(f64, f64)>,
}

impl PositionEstimator {
    /// `now` adalah jam sekarang dalam milidetik Unix.
    pub fn update(&mut self, session: Option<&Session>, now: i64) {
        let same = matches!((&self.session, session), (Some(a), Some(b)) if a.app == b.app && a.title == b.title && a.artist == b.artist);
        let before = (same && !self.samples.is_empty()).then(|| self.position(now as f64));
        self.add(session, now, same);
        // Loncatan besar berarti lagunya memang digeser, jadi langsung diikuti
        let after = self.raw(now as f64);
        self.glide = before.map(|before| before - after).filter(|gap| (0.02..1.5).contains(&gap.abs()) && !self.samples.is_empty()).map(|gap| (gap, now as f64));
    }

    fn add(&mut self, session: Option<&Session>, now: i64, same: bool) {
        let rate = self.session.as_ref().map(speed);
        self.session = session.cloned();
        let Some(s) = session else { return self.samples.clear() };
        if !same || !moving(s) || rate != Some(speed(s)) {
            self.samples.clear();
        }
        if !moving(s) || self.samples.last().is_some_and(|sample| sample.0 == s.updated_at) {
            return;
        }
        let age = now - s.updated_at;
        let believable = age >= 0 && (s.duration <= 0.0 || age as f64 <= (s.duration + 5.0) * 1000.0);
        let start = if believable { s.updated_at } else { now } as f64 - s.position * 1000.0 / speed(s);
        if s.is_web() {
            self.samples.retain(|sample| s.updated_at - sample.0 <= WEB_WINDOW);
        }
        if !self.samples.is_empty() && (start - self.start()).abs() > JUMP {
            self.samples.clear();
        }
        self.samples.push((s.updated_at, start));
        if self.samples.len() > SAMPLES {
            self.samples.remove(0);
        }
    }

    /// Jam ketika lagu seolah-olah mulai dari detik ke-0.
    fn start(&self) -> f64 {
        self.samples.iter().map(|sample| sample.1).fold(f64::INFINITY, f64::min)
    }

    fn raw(&self, now: f64) -> f64 {
        let Some(session) = &self.session else { return 0.0 };
        if self.samples.is_empty() {
            return session.position;
        }
        (now - self.start()) / 1000.0 * speed(session)
    }

    pub fn position(&self, now: f64) -> f64 {
        let correction = self.glide.map_or(0.0, |(gap, since)| gap * (-(now - since).max(0.0) / GLIDE).exp());
        let position = (self.raw(now) + correction).max(0.0);
        match &self.session {
            Some(session) if session.duration > 0.0 => position.min(session.duration),
            _ => position,
        }
    }

    /// Benar jika lagunya sungguh berjalan, bukan sedang memuat.
    pub fn is_moving(&self) -> bool {
        self.session.as_ref().is_some_and(moving)
    }
}

/// Kecepatan putar hanya dipercaya dari browser. Pemutar lain sering mengisinya asal.
fn speed(session: &Session) -> f64 {
    if session.is_web() && session.rate > 0.0 { session.rate } else { 1.0 }
}

fn moving(session: &Session) -> bool {
    session.playing && !(session.is_web() && session.rate <= 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_late_reports_but_follows_seeks() {
        let mut e = PositionEstimator::default();
        let base = 1_000_000_000_000;
        let send = |e: &mut PositionEstimator, position, at, playing| {
            let s = Session { app: "s".into(), title: "t".into(), playing, position, duration: 200.0, updated_at: base + at, ..Default::default() };
            e.update(Some(&s), base + at + 50);
        };
        let at = |e: &PositionEstimator, ms: i64| e.position((base + ms) as f64);
        send(&mut e, 10.0, 0, true);
        assert_eq!(at(&e, 1000), 11.0);
        send(&mut e, 13.7, 4000, true); // terlambat 0,3 detik
        assert_eq!(at(&e, 5000), 15.0);
        send(&mut e, 60.0, 9000, true); // seek
        assert_eq!(at(&e, 10000), 61.0);
        send(&mut e, 61.0, 10000, false); // jeda
        assert_eq!(at(&e, 99000), 61.0);
    }

    #[test]
    fn browser_buffering_holds_the_position_and_small_fixes_glide() {
        let mut e = PositionEstimator::default();
        let base = 1_000_000_000_000;
        let send = |e: &mut PositionEstimator, position, at, rate| {
            let s = Session { app: "Chrome".into(), title: "t".into(), playing: true, position, duration: 200.0, rate, updated_at: base + at, ..Default::default() };
            e.update(Some(&s), base + at);
        };
        let at = |e: &PositionEstimator, ms: i64| e.position((base + ms) as f64);
        send(&mut e, 0.0, 0, 1.0);
        send(&mut e, 2.0, 2000, 0.0); // memuat
        assert_eq!(at(&e, 5000), 2.0);
        send(&mut e, 2.0, 5000, 1.0); // jalan lagi
        assert!((at(&e, 6000) - 3.0).abs() < 0.001);
        // Kabar baru 0,4 detik lebih mundur, jauh sesudahnya: tetap diikuti, tetapi halus
        send(&mut e, 22.6, 26000, 1.0);
        assert!((at(&e, 26000) - 23.0).abs() < 0.001);
        assert!((at(&e, 29000) - 25.6).abs() < 0.001);
        // Kecepatan 1,5x
        send(&mut e, 30.0, 40000, 1.5);
        assert!((at(&e, 42000) - 33.0).abs() < 0.001);
    }
}

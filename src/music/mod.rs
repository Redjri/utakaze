//! Musik: posisi lagu, lagu contoh, pembaca Media Session, dan pendeteksi beat.
pub mod beat;
pub mod demo;
pub mod position;
#[cfg(windows)]
pub mod loopback;
#[cfg(windows)]
pub mod session;

use crate::settings::Source;

/// Nama pemutar lagu milik Utakaze sendiri.
pub const OWN: &str = "Utakaze";

/// Satu pemutar musik yang sedang terbuka di Windows.
#[derive(Clone, Debug, PartialEq)]
pub struct Session {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub position: f64,
    pub duration: f64,
    /// Kecepatan putar. Browser mengabarkan 0 saat lagunya berhenti untuk memuat.
    pub rate: f64,
    /// Kapan posisinya terakhir dikabarkan, dalam milidetik Unix.
    pub updated_at: i64,
}

impl Default for Session {
    fn default() -> Self {
        Session { app: String::new(), title: String::new(), artist: String::new(), album: String::new(), playing: false, position: 0.0, duration: 0.0, rate: 1.0, updated_at: 0 }
    }
}

impl Session {
    /// Lagu dari browser atau aplikasi berbasis browser.
    pub fn is_web(&self) -> bool {
        self.is_browser() || self.is_youtube_app()
    }

    /// Lagu dari koleksi pengguna, diputar oleh Utakaze.
    pub fn is_own(&self) -> bool {
        self.app == OWN
    }

    pub fn is_spotify(&self) -> bool {
        self.app.to_lowercase().contains("spotify")
    }

    /// Aplikasi khusus YouTube Music, bukan tab di browser.
    pub fn is_youtube_app(&self) -> bool {
        self.app.to_lowercase().contains("youtube")
    }

    /// Windows hanya memberi tahu nama browsernya, bukan alamat situsnya.
    pub fn is_browser(&self) -> bool {
        const BROWSERS: &[&str] = &["chrome", "edge", "firefox", "308046b0af4a39cb", "brave", "opera", "vivaldi", "chromium", "thebrowsercompany", "zen"];
        let app = self.app.to_lowercase();
        BROWSERS.iter().any(|name| app.contains(name))
    }
}

/// Urutan: yang sedang berputar lebih dulu, lalu pemutar yang paling cocok dengan sumbernya.
pub fn choose(sessions: &[Session], source: Source) -> Option<&Session> {
    let fits = |s: &Session| s.is_own() || match source {
        Source::Spotify => s.is_spotify(),
        Source::YouTube => s.is_youtube_app() || s.is_browser(),
        _ => true,
    };
    let score = |s: &Session| s.playing as u8 * 4 + s.is_own() as u8 * 2 + if source == Source::YouTube { s.is_youtube_app() } else { s.is_spotify() } as u8;
    sessions
        .iter()
        .filter(|s| !s.title.is_empty() && fits(s))
        .reduce(|best, s| if score(s) > score(best) { s } else { best })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_chosen_source() {
        let player = |app: &str, playing| Session { app: app.into(), title: "t".into(), playing, ..Default::default() };
        let all = [player("Spotify.exe", true), player("Chrome", true), player("VLC", true)];
        assert_eq!(choose(&all, Source::YouTube).unwrap().app, "Chrome");
        assert_eq!(choose(&all, Source::Spotify).unwrap().app, "Spotify.exe");
        assert_eq!(choose(&all, Source::Auto).unwrap().app, "Spotify.exe");
        assert!(choose(&all[2..], Source::YouTube).is_none());
        // Lagu sendiri selalu didahulukan, kecuali sedang dijeda sementara yang lain berputar
        let own = |playing| [player("Spotify.exe", true), player(OWN, playing)];
        assert!(choose(&own(true), Source::Spotify).unwrap().is_own());
        assert!(choose(&own(false), Source::Auto).unwrap().is_spotify());
        assert!(choose(&[player(OWN, false)], Source::YouTube).unwrap().is_own());
        let paused = [player("Spotify.exe", false), player("MSEdge", true)];
        assert_eq!(choose(&paused, Source::Auto).unwrap().app, "MSEdge");
    }
}

//! Tema, preset warna, dan preset animasi. Untuk menambah preset, tambahkan satu baris.
use crate::settings::{Animation, Color, Decor, Extra, Glasses, Hat, Settings, Theme};

pub struct ThemePreset {
    pub theme: Theme,
    pub about: &'static str,
    pub text: Color,
    pub highlight: Color,
}

pub const THEMES: &[ThemePreset] = &[
    ThemePreset { theme: Theme::Santai, about: "Laut senja", text: Color::hex(0xf1ece4), highlight: Color::hex(0xe9a877) },
    ThemePreset { theme: Theme::Bebek, about: "Kolam sore", text: Color::hex(0xeeeee2), highlight: Color::hex(0xdfba5c) },
    ThemePreset { theme: Theme::Kucing, about: "Jendela hujan", text: Color::hex(0xefe6df), highlight: Color::hex(0xd9a27a) },
    ThemePreset { theme: Theme::Bulan, about: "Malam bulan", text: Color::hex(0xecebf2), highlight: Color::hex(0xb7a2e0) },
];

pub struct ColorPreset {
    pub name: &'static str,
    pub text: Color,
    pub highlight: Color,
}

const fn color(name: &'static str, text: u32, highlight: u32) -> ColorPreset {
    ColorPreset { name, text: Color::hex(text), highlight: Color::hex(highlight) }
}

pub const COLORS: &[ColorPreset] = &[
    color("Pantai", 0xf1ece4, 0xe9a877),
    color("Bebek", 0xeeeee2, 0xdfba5c),
    color("Kucing", 0xefe6df, 0xd9a27a),
    color("Bulan", 0xecebf2, 0xb7a2e0),
    color("Senja", 0xeee0da, 0xd88a92),
    color("Sakura", 0xf0e5e9, 0xdc9ab4),
    color("Lavender", 0xe4e2ef, 0x9d9bd6),
    color("Laut", 0xdfe7ed, 0x7ba9cf),
    color("Es", 0xe8eeee, 0x9ccbd2),
    color("Aurora", 0xe2ebe5, 0x86c2a4),
    color("Purnama", 0xe8e2d2, 0xd6c08a),
    color("Bara", 0xeaddd3, 0xd97f61),
    color("Monokrom", 0xa9a9ae, 0xf0f0f0),
    color("Matcha", 0xe6ebd8, 0xa9c178),
    color("Kopi", 0xeadfd2, 0xb98d66),
    color("Persik", 0xf3e3d8, 0xf0a98f),
    color("Anggur", 0xe6dbe8, 0xa874b8),
    color("Mint", 0xe0f0ea, 0x7fd6c0),
    color("Karang", 0xf2e0dc, 0xe8796f),
    color("Madu", 0xf1e8d0, 0xe0a83c),
    color("Zaitun", 0xe7e6d3, 0xa3a35a),
    color("Hutan", 0xdde8de, 0x5fa777),
    color("Fajar", 0xf6dfd3, 0xc78fd0),
    color("Galaksi", 0xd9dcf5, 0x7d7cf0),
    color("Permen", 0xfbe4ef, 0x7fc8f0),
    color("Mawar", 0xf1dfe2, 0xcf5d78),
    color("Retro", 0xf3e2b8, 0xe2674a),
    color("Kota", 0xdff6ff, 0xff5fa8),
    color("Air", 0xe3f3f7, 0x58b8d8),
    color("Api biru", 0xf7e2cf, 0x4f8ff0),
    color("Prisma", 0xeaf2fb, 0x9db4ff),
];

/// Warna preset versi lama yang lebih menyala, dengan urutan yang sama seperti COLORS.
const OLD_COLORS: &[(u32, u32)] = &[
    (0xffffff, 0xff9d5c), (0xffffff, 0xffd21f), (0xfff1e6, 0xffab6b), (0xffffff, 0xb06bff),
    (0xffe9dc, 0xff7a9c), (0xfff0f6, 0xff5fb0), (0xece4ff, 0x8f8bff), (0xe3f1ff, 0x3fa9ff),
    (0xffffff, 0x6fe3ff), (0xe6fff6, 0x2fe0a8), (0xf4efe2, 0xffc94d), (0xffe8d6, 0xff5a36),
    (0xb9b9c4, 0xffffff),
];

/// Pengaturan yang masih memakai preset lama dipindahkan ke versi barunya yang lebih kalem.
/// Warna pilihan sendiri tidak disentuh.
pub fn soften(s: &mut Settings) {
    let found = OLD_COLORS.iter().position(|(text, highlight)| s.text_color == Color::hex(*text) && s.highlight_color == Color::hex(*highlight));
    if let Some(preset) = found.map(|i| &COLORS[i]) {
        (s.text_color, s.highlight_color) = (preset.text, preset.highlight);
    }
}

/// Warna dasar jendela kontrol dan panel mode Compact.
pub fn panel(theme: Theme) -> Color {
    Color::hex(match theme {
        Theme::Santai => 0x182126,
        Theme::Bebek => 0x1a211e,
        Theme::Kucing => 0x201a1d,
        Theme::Bulan => 0x191624,
    })
}

/// Aksesori yang serasi, dipasang sekaligus.
pub const OUTFITS: &[(&str, Hat, Glasses, Extra)] = &[
    ("Bebek", Hat::Duck, Glasses::Duck, Extra::Duck),
    ("Anak bebek", Hat::Duckling, Glasses::Off, Extra::Blush),
    ("Love", Hat::Love, Glasses::Hearts, Extra::Love),
    ("Hati melayang", Hat::Halo, Glasses::Off, Extra::Love),
    ("Kucing", Hat::Cat, Glasses::Off, Extra::Whiskers),
];

pub struct AnimationPreset {
    pub name: &'static str,
    pub about: &'static str,
    pub animation: Animation,
    pub duration: f32,
    pub words: f32,
    pub spread: f32,
    pub hold: f32,
    pub beat: bool,
    pub zoom: f32,
    pub shake: f32,
    pub punch: f32,
    pub depth: f32,
    /// Elemen yang ikut dipasang. None berarti elemen pilihan Anda tidak diubah.
    pub decor: Option<Decor>,
}

#[rustfmt::skip]
pub const ANIMATIONS: &[AnimationPreset] = &[
    AnimationPreset { name: "Melayang", about: "Seimbang", animation: Animation::Slide, duration: 900.0, words: 3.0, spread: 65.0, hold: 3.0, beat: true, zoom: 50.0, shake: 35.0, punch: 60.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Tenang", about: "Lembut, tanpa beat", animation: Animation::Fade, duration: 1400.0, words: 4.0, spread: 50.0, hold: 4.0, beat: false, zoom: 0.0, shake: 0.0, punch: 0.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Mimpi", about: "Kabut panjang", animation: Animation::Mist, duration: 1400.0, words: 3.0, spread: 75.0, hold: 4.5, beat: true, zoom: 25.0, shake: 0.0, punch: 30.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Ombak", about: "Huruf mengalun", animation: Animation::Wave, duration: 1000.0, words: 3.0, spread: 65.0, hold: 3.5, beat: true, zoom: 30.0, shake: 0.0, punch: 40.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Mesin ketik", about: "Huruf demi huruf", animation: Animation::Typewriter, duration: 800.0, words: 4.0, spread: 50.0, hold: 3.0, beat: true, zoom: 20.0, shake: 0.0, punch: 50.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Lirik edit", about: "Hentakan di akhir baris", animation: Animation::Slam, duration: 600.0, words: 2.0, spread: 60.0, hold: 1.5, beat: true, zoom: 70.0, shake: 45.0, punch: 100.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Splash", about: "Teks kental menetes", animation: Animation::Splash, duration: 900.0, words: 2.0, spread: 65.0, hold: 3.0, beat: true, zoom: 35.0, shake: 10.0, punch: 40.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Lampu neon", about: "Berkedip lalu menyala", animation: Animation::Neon, duration: 900.0, words: 3.0, spread: 60.0, hold: 3.0, beat: true, zoom: 30.0, shake: 0.0, punch: 50.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Puzzle", about: "Huruf terbang lalu menyatu", animation: Animation::Assemble, duration: 900.0, words: 3.0, spread: 70.0, hold: 2.5, beat: true, zoom: 50.0, shake: 15.0, punch: 70.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Music edit", about: "Acak, beat kuat", animation: Animation::Random, duration: 650.0, words: 2.0, spread: 80.0, hold: 2.0, beat: true, zoom: 80.0, shake: 60.0, punch: 90.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Prisma", about: "Cahaya terurai, mekar di beat", animation: Animation::Refract, duration: 1100.0, words: 3.0, spread: 60.0, hold: 3.0, beat: true, zoom: 65.0, shake: 0.0, punch: 75.0, depth: 0.0, decor: Some(Decor::Prism) },
    AnimationPreset { name: "Hembusan", about: "Terbawa angin", animation: Animation::Breeze, duration: 1100.0, words: 3.0, spread: 70.0, hold: 3.5, beat: true, zoom: 25.0, shake: 0.0, punch: 25.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Judul film", about: "Huruf merapat perlahan", animation: Animation::Tracking, duration: 1200.0, words: 4.0, spread: 50.0, hold: 3.0, beat: true, zoom: 30.0, shake: 0.0, punch: 30.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Ruang 3D", about: "Melesat dari kejauhan", animation: Animation::Tunnel, duration: 1000.0, words: 3.0, spread: 75.0, hold: 3.0, beat: true, zoom: 60.0, shake: 10.0, punch: 60.0, depth: 70.0, decor: None },
    AnimationPreset { name: "Panggung 3D", about: "Berputar seperti korsel", animation: Animation::Carousel, duration: 1100.0, words: 3.0, spread: 60.0, hold: 3.5, beat: true, zoom: 40.0, shake: 0.0, punch: 50.0, depth: 45.0, decor: None },
    AnimationPreset { name: "Karet", about: "Kenyal dan lucu", animation: Animation::Rubber, duration: 900.0, words: 2.0, spread: 70.0, hold: 2.5, beat: true, zoom: 50.0, shake: 20.0, punch: 70.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Di atas awan", about: "Kata mengapung di awan", animation: Animation::Cloud, duration: 1200.0, words: 2.0, spread: 70.0, hold: 3.5, beat: true, zoom: 25.0, shake: 0.0, punch: 25.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Kartun", about: "Huruf melompat lucu", animation: Animation::Hop, duration: 900.0, words: 2.0, spread: 70.0, hold: 3.0, beat: true, zoom: 50.0, shake: 15.0, punch: 70.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Buku komik", about: "Meledak di setiap kata", animation: Animation::Comic, duration: 700.0, words: 1.0, spread: 75.0, hold: 2.0, beat: true, zoom: 65.0, shake: 40.0, punch: 90.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Hype", about: "Memantul keras", animation: Animation::Bounce, duration: 500.0, words: 2.0, spread: 90.0, hold: 1.5, beat: true, zoom: 100.0, shake: 85.0, punch: 100.0, depth: 0.0, decor: None },
    AnimationPreset { name: "Error 404", about: "Gerak patah-patah", animation: Animation::Glitch, duration: 600.0, words: 2.0, spread: 75.0, hold: 2.0, beat: true, zoom: 60.0, shake: 70.0, punch: 80.0, depth: 0.0, decor: None },
];

impl AnimationPreset {
    pub fn apply(&self, s: &mut Settings) {
        s.animation = self.animation;
        s.duration = self.duration;
        s.words_per_group = self.words;
        s.spread = self.spread;
        s.hold = self.hold;
        s.beat = self.beat;
        s.zoom = self.zoom;
        s.shake = self.shake;
        s.punch = self.punch;
        s.depth = self.depth;
        s.decor = self.decor.unwrap_or(s.decor);
    }

    pub fn is_active(&self, settings: &Settings) -> bool {
        let mut applied = settings.clone();
        self.apply(&mut applied);
        applied == *settings
    }
}

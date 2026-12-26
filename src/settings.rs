//! Semua pengaturan, batas nilainya, dan cara menyimpannya.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, path::{Path, PathBuf}};

macro_rules! options {
    ($name:ident { $($variant:ident = $key:literal, $label:literal;)+ }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name { $(#[serde(rename = $key)] $variant),+ }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];
            pub fn label(self) -> &'static str { match self { $($name::$variant => $label),+ } }
        }
    };
}

// "kangetsu" adalah nama lama tema Bulan. Tetap dipakai di file supaya pengaturan lama terbaca.
options!(Theme { Santai = "santai", "Santai"; Bebek = "bebek", "Bebek"; Kucing = "kucing", "Kucing"; Bulan = "kangetsu", "Bulan"; });
options!(Mode { Scatter = "scatter", "Menyebar"; Floating = "floating", "Floating"; Cinematic = "cinematic", "Cinematic"; Compact = "compact", "Compact"; Single = "single", "Per kata"; });
options!(Language { Indonesia = "id", "Indonesia"; English = "en", "English"; });
options!(Source { Auto = "auto", "Otomatis"; Spotify = "spotify", "Spotify"; YouTube = "youtube", "YouTube Music"; Demo = "demo", "Lagu contoh"; });
options!(Font { Maru = "Zen Maru Gothic", "Zen Maru"; Kaku = "Zen Kaku Gothic New", "Zen Kaku"; Mincho = "Shippori Mincho", "Shippori"; Segoe = "Segoe UI", "Segoe UI"; Georgia = "Georgia", "Georgia"; Fredoka = "Fredoka", "Fredoka"; Playfair = "Playfair Display", "Playfair"; Anton = "Anton", "Anton"; Bebas = "Bebas Neue", "Bebas Neue"; Bangers = "Bangers", "Bangers"; Dela = "Dela Gothic One", "Dela Gothic"; Caveat = "Caveat", "Caveat"; Pacifico = "Pacifico", "Pacifico"; Marker = "Permanent Marker", "Marker"; Pixel = "Press Start 2P", "Pixel"; Own = "own", "Font sendiri"; });
options!(Performance { Light = "light", "Hemat"; Balanced = "balanced", "Seimbang"; Smooth = "smooth", "Halus"; });
options!(Decor { Theme = "theme", "Ikut tema"; Petals = "petals", "Kelopak"; Fireflies = "fireflies", "Kunang-kunang"; Splash = "splash", "Tetesan air"; Bubbles = "bubbles", "Gelembung"; Rain = "rain", "Hujan"; Snow = "snow", "Salju"; Stars = "stars", "Bintang"; Notes = "notes", "Not musik"; Hearts = "hearts", "Hati"; Ducks = "ducks", "Bebek"; Butterflies = "butterflies", "Kupu-kupu"; Lanterns = "lanterns", "Lampion"; Meteors = "meteors", "Bintang jatuh"; Prism = "prism", "Prisma"; Ripples = "ripples", "Riak beat"; Off = "off", "Mati"; });
options!(Weight { Normal = "400", "Normal"; Medium = "600", "Sedang"; Bold = "800", "Tebal"; });
options!(Place { Start = "start", "Atas"; Center = "center", "Tengah"; End = "end", "Bawah"; });
options!(Align { Left = "left", "Kiri"; Center = "center", "Tengah"; Right = "right", "Kanan"; });
options!(Animation { Slide = "slide", "Geser masuk"; Fade = "fade", "Pudar"; Mist = "mist", "Kabut"; Bounce = "bounce", "Pantul"; Flip = "flip", "Balik 3D"; Glitch = "glitch", "Glitch"; Typewriter = "typewriter", "Ketik"; Wave = "wave", "Gelombang"; Slam = "slam", "Hentak"; Spin = "spin", "Berputar"; Stretch = "stretch", "Tarik"; Splash = "splash", "Splash"; Neon = "neon", "Neon"; Assemble = "assemble", "Rakit"; Pop = "pop", "Letup"; Domino = "domino", "Domino"; Fall = "fall", "Jatuh"; Swing = "swing", "Ayun"; Tracking = "tracking", "Merapat"; Vortex = "vortex", "Pusaran"; Roll = "roll", "Gulung"; Breeze = "breeze", "Angin"; Refract = "refract", "Bias cahaya"; Tunnel = "tunnel", "Terowongan 3D"; Card = "card", "Kartu 3D"; Cube = "cube", "Kubus 3D"; Carousel = "carousel", "Korsel 3D"; Helix = "helix", "Heliks 3D"; Alternate = "alternate", "Selang-seling"; Rubber = "rubber", "Kenyal"; Focus = "focus", "Fokus"; Random = "random", "Acak"; });

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Color(pub u8, pub u8, pub u8);

impl Color {
    pub const fn hex(value: u32) -> Self {
        Color((value >> 16) as u8, (value >> 8) as u8, value as u8)
    }
}

impl TryFrom<String> for Color {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        let digits = text.strip_prefix('#').filter(|d| d.len() == 6).ok_or("warna tidak sah")?;
        u32::from_str_radix(digits, 16).map(Color::hex).map_err(|e| e.to_string())
    }
}

impl From<Color> for String {
    fn from(c: Color) -> String {
        format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub language: Language,
    /// Tutorial awal sudah selesai atau dilewati.
    pub guided: bool,
    pub theme: Theme,
    pub mode: Mode,
    pub source: Source,
    pub timing: f32,
    pub intro: bool,
    pub font: Font,
    /// Nama file di folder font, dipakai jika `font` adalah font sendiri.
    pub own_font: String,
    pub weight: Weight,
    pub font_size: f32,
    pub text_color: Color,
    pub highlight_color: Color,
    pub opacity: f32,
    pub words_per_group: f32,
    pub spread: f32,
    pub hold: f32,
    pub position: Place,
    pub align: Align,
    pub width: f32,
    pub show_previous: bool,
    pub show_next: bool,
    pub always_on_top: bool,
    pub animation: Animation,
    pub duration: f32,
    pub beat: bool,
    pub zoom: f32,
    pub shake: f32,
    /// Hentakan di kata terakhir setiap baris (0 = mati).
    pub punch: f32,
    /// Seberapa jauh teks berputar pelan di ruang 3D (0 = datar).
    pub depth: f32,
    pub performance: Performance,
    pub decor: Decor,
    pub decor_amount: f32,
    pub decor_size: f32,
    pub offset_x: f32,
    pub offset_y: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: Language::Indonesia,
            guided: true,
            theme: Theme::Santai,
            mode: Mode::Scatter,
            source: Source::Auto,
            timing: 0.0,
            intro: true,
            font: Font::Maru,
            own_font: String::new(),
            weight: Weight::Medium,
            font_size: 22.0,
            text_color: Color::hex(0xf1ece4),
            highlight_color: Color::hex(0xe9a877),
            opacity: 100.0,
            words_per_group: 3.0,
            spread: 65.0,
            hold: 3.0,
            position: Place::Center,
            align: Align::Center,
            width: 60.0,
            show_previous: true,
            show_next: true,
            always_on_top: true,
            animation: Animation::Slide,
            duration: 900.0,
            beat: true,
            zoom: 50.0,
            shake: 35.0,
            punch: 60.0,
            depth: 0.0,
            performance: Performance::Balanced,
            decor: Decor::Theme,
            decor_amount: 12.0,
            decor_size: 100.0,
            offset_x: 0.0,
            offset_y: 0.0,
        }
    }
}

impl Settings {
    /// Menjaga setiap angka tetap di dalam batasnya.
    pub fn clamp(&mut self) {
        for (value, min, max) in [
            (&mut self.timing, -5.0, 5.0),
            (&mut self.font_size, 15.0, 96.0),
            (&mut self.opacity, 20.0, 100.0),
            (&mut self.words_per_group, 1.0, 5.0),
            (&mut self.spread, 30.0, 100.0),
            (&mut self.hold, 0.0, 8.0),
            (&mut self.width, 20.0, 100.0),
            (&mut self.duration, 200.0, 2000.0),
            (&mut self.zoom, 0.0, 100.0),
            (&mut self.shake, 0.0, 100.0),
            (&mut self.punch, 0.0, 100.0),
            (&mut self.depth, 0.0, 100.0),
            (&mut self.decor_amount, 3.0, 30.0),
            (&mut self.decor_size, 50.0, 250.0),
            (&mut self.offset_x, -10000.0, 10000.0),
            (&mut self.offset_y, -10000.0, 10000.0),
        ] {
            *value = if value.is_finite() { value.clamp(min, max) } else { min };
        }
    }

    /// Kembali ke awal, kecuali bahasa dan tutorial yang sudah selesai.
    pub fn reset(&mut self) {
        *self = Settings { language: self.language, guided: self.guided, ..Settings::default() };
    }

    /// Mengambil setiap nilai yang masih sah. Nilai yang rusak memakai nilai awal.
    pub fn from_json(saved: &Value) -> Settings {
        let mut best = serde_json::to_value(Settings::default()).unwrap();
        if let Some(fields) = saved.as_object() {
            for (name, value) in fields {
                if best.get(name).is_none() {
                    continue;
                }
                let mut attempt = best.clone();
                attempt[name] = value.clone();
                if serde_json::from_value::<Settings>(attempt.clone()).is_ok() {
                    best = attempt;
                }
            }
        }
        let mut settings: Settings = serde_json::from_value(best).unwrap();
        settings.clamp();
        settings
    }
}

pub struct SettingsStore {
    file: PathBuf,
}

impl SettingsStore {
    pub fn new(folder: &Path) -> Self {
        SettingsStore { file: folder.join("settings.json") }
    }

    /// Benar jika Utakaze baru pertama kali dijalankan di komputer ini.
    pub fn is_new(&self) -> bool {
        !self.file.exists()
    }

    /// Kalau belum ada, coba ambil pengaturan dari Kangetsu versi Electron.
    pub fn load(&self, electron_file: Option<&Path>) -> Settings {
        let mut settings = self.read(electron_file);
        crate::presets::soften(&mut settings);
        settings
    }

    fn read(&self, electron_file: Option<&Path>) -> Settings {
        let read = |path: &Path| -> Option<Value> { serde_json::from_slice(&fs::read(path).ok()?).ok() };
        if let Some(value) = read(&self.file) {
            return Settings::from_json(&value);
        }
        electron_file
            .and_then(read)
            .and_then(|value| value.get("settings").map(Settings::from_json))
            .unwrap_or_default()
    }

    pub fn save(&self, settings: &Settings) -> std::io::Result<()> {
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        // Tulis ke file sementara dulu, supaya file lama tidak rusak jika terputus
        let temporary = self.file.with_extension("tmp");
        fs::write(&temporary, serde_json::to_vec_pretty(settings)?)?;
        fs::rename(&temporary, &self.file)
    }
}

/// Menyalin pengaturan, font, dan lirik dari folder nama lama (Kangetsu) saat Utakaze
/// pertama kali dijalankan. Folder lamanya tidak dihapus.
pub fn copy_old_data(old: &Path, new: &Path) {
    if new.exists() || !old.is_dir() {
        return;
    }
    fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
        fs::create_dir_all(to)?;
        for item in fs::read_dir(from)?.flatten() {
            let target = to.join(item.file_name());
            // Satu file yang gagal tidak menghentikan sisanya
            let _ = if item.path().is_dir() { copy(&item.path(), &target) } else { fs::copy(item.path(), &target).map(|_| ()) };
        }
        Ok(())
    }
    let _ = copy(old, new);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_data_moves_to_the_new_name_once() {
        let root = std::env::temp_dir().join("utakaze-test-move");
        let _ = fs::remove_dir_all(&root);
        let (old, new) = (root.join("old"), root.join("new"));
        fs::create_dir_all(old.join("fonts")).unwrap();
        fs::write(old.join("fonts/a.ttf"), "a").unwrap();
        fs::write(old.join("settings.json"), r#"{"theme":"kangetsu","fontSize":40}"#).unwrap();
        copy_old_data(&old, &new);
        let settings = SettingsStore::new(&new).load(None);
        assert!(settings.theme == Theme::Bulan && settings.font_size == 40.0 && settings.guided);
        assert!(new.join("fonts/a.ttf").exists() && old.join("settings.json").exists());
        // Yang kedua kali tidak menimpa pilihan baru
        fs::write(new.join("settings.json"), r#"{"fontSize":50}"#).unwrap();
        copy_old_data(&old, &new);
        assert_eq!(SettingsStore::new(&new).load(None).font_size, 50.0);
    }

    #[test]
    fn old_preset_colors_become_softer_but_own_colors_stay() {
        let mut settings = Settings { text_color: Color::hex(0xffffff), highlight_color: Color::hex(0xffd21f), ..Default::default() };
        crate::presets::soften(&mut settings);
        assert_eq!(settings.highlight_color, Color::hex(0xdfba5c));
        let own = Settings { highlight_color: Color::hex(0x123456), ..Default::default() };
        let mut same = own.clone();
        crate::presets::soften(&mut same);
        assert_eq!(own, same);
    }

    #[test]
    fn broken_values_fall_back_one_by_one() {
        let saved = serde_json::json!({ "theme": "naga", "fontSize": 40, "weight": "800", "textColor": "merah", "zoom": 900 });
        let settings = Settings::from_json(&saved);
        assert_eq!(settings.theme, Theme::Santai);
        assert_eq!(settings.font_size, 40.0);
        assert_eq!(settings.weight, Weight::Bold);
        assert_eq!(settings.text_color, Settings::default().text_color);
        assert_eq!(settings.zoom, 100.0);
    }
}

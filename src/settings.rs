//! Semua pengaturan, batas nilainya, dan cara menyimpannya.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fs, path::{Path, PathBuf}};

macro_rules! options {
    ($name:ident { $($variant:ident = $key:literal, $label:literal;)+ }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name { $(#[serde(rename = $key)] $variant),+ }
        impl $name {
            pub const FIRST: $name = $name::ALL[0];
            pub const ALL: &'static [$name] = &[$($name::$variant),+];
            pub fn label(self) -> &'static str { match self { $($name::$variant => $label),+ } }
        }
        /// Pilihan pertama di daftarnya.
        impl Default for $name { fn default() -> Self { $name::FIRST } }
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
options!(Person { Around = "around", "Di sekitar"; Behind = "behind", "Di belakang"; Front = "front", "Di depan"; });
options!(Effect { Off = "off", "Mati"; Ring = "ring", "Cincin"; Halo = "halo", "Halo"; Spiral = "spiral", "Spiral"; Burst = "burst", "Pancaran"; Wall = "wall", "Dinding"; Globe = "globe", "Bola"; Atom = "atom", "Atom"; Tornado = "tornado", "Tornado"; Warp = "warp", "Hiperruang"; Chat = "chat", "Bubble chat"; Rain = "rain", "Hujan kata"; Wings = "wings", "Sayap"; Thought = "thought", "Awan pikiran"; Drama = "drama", "Drama"; Tape = "tape", "Pita peringatan"; Balloons = "balloons", "Ikatan balon"; Constellation = "constellation", "Rasi bintang"; Game = "game", "Mode game"; Neon = "neon", "Papan neon"; Echo = "echo", "Gema"; });
options!(Move { Off = "off", "Mati"; Punch = "punch", "Zoom beat"; Shake = "shake", "Guncang"; Swing = "swing", "Goyang"; Push = "push", "Dorong pelan"; Spin = "spin", "Putar kilat"; Whip = "whip", "Sapuan kilat"; Glitch = "glitch", "Glitch warna"; Trail = "trail", "Jejak zoom"; });
options!(Filter { Off = "off", "Asli"; Vivid = "vivid", "Cerah"; Warm = "warm", "Hangat"; Cool = "cool", "Sejuk"; Sunset = "sunset", "Senja"; Pastel = "pastel", "Pastel"; Faded = "faded", "Pudar"; Film = "film", "Film"; Retro = "retro", "Retro"; Coffee = "coffee", "Kopi"; Mono = "mono", "Hitam putih"; Noir = "noir", "Noir"; Neon = "neon", "Malam neon"; Drama = "drama", "Dramatis"; });
options!(Backdrop { Plain = "plain", "Asli"; Blur = "blur", "Kabur"; Gray = "gray", "Hitam putih"; Theme = "theme", "Warna tema"; });
options!(Cutout { Auto = "auto", "Otomatis"; Green = "green", "Layar hijau"; });
options!(Hat { Off = "off", "Tanpa"; Cap = "cap", "Topi"; Beanie = "beanie", "Kupluk"; Straw = "straw", "Topi jerami"; Party = "party", "Topi pesta"; Crown = "crown", "Mahkota"; Flowers = "flowers", "Mahkota bunga"; Cat = "cat", "Telinga kucing"; Bunny = "bunny", "Telinga kelinci"; Headphones = "headphones", "Headphone"; Duck = "duck", "Topi bebek"; Duckling = "duckling", "Anak bebek"; Love = "love", "Bando hati"; Halo = "halo", "Hati melayang"; });
options!(Glasses { Off = "off", "Tanpa"; Round = "round", "Bulat"; Dark = "dark", "Hitam"; Hearts = "hearts", "Hati"; Stars = "stars", "Bintang"; Pixel = "pixel", "Piksel"; Duck = "duck", "Kacamata bebek"; });
options!(Extra { Off = "off", "Tanpa"; Blush = "blush", "Pipi merona"; Sparkle = "sparkle", "Bintang kecil"; Bandage = "bandage", "Plester"; Whiskers = "whiskers", "Kumis kucing"; Mustache = "mustache", "Kumis"; Duck = "duck", "Paruh bebek"; Love = "love", "Pipi hati"; });
options!(Frame { Off = "off", "Tanpa"; Polaroid = "polaroid", "Polaroid"; Film = "film", "Rol film"; Round = "round", "Sudut bulat"; Tape = "tape", "Selotip"; Notebook = "notebook", "Buku catatan"; Stamp = "stamp", "Perangko"; Check = "check", "Kotak-kotak"; Ribbon = "ribbon", "Pita"; Sakura = "sakura", "Sakura"; Night = "night", "Langit malam"; Neon = "neon", "Neon"; Window = "window", "Jendela retro"; });
options!(Tone { Cream = "cream", "Krem"; White = "white", "Putih"; Black = "black", "Hitam"; Pink = "pink", "Merah muda"; Blue = "blue", "Biru"; Mint = "mint", "Mint"; Lilac = "lilac", "Ungu muda"; });
options!(Scraps { Off = "off", "Tanpa"; Scrapbook = "scrapbook", "Scrapbook"; Garden = "garden", "Taman"; Dream = "dream", "Mimpi"; Sweet = "sweet", "Manis"; Music = "music", "Musik"; Doodle = "doodle", "Coretan"; });
options!(Collage { Off = "off", "Satu foto"; Stack = "stack", "2 atas bawah"; Side = "side", "2 berdampingan"; Trio = "trio", "3 dengan utama"; Rows = "rows", "3 baris"; Four = "four", "4 kotak"; Strip = "strip", "4 strip"; Mosaic = "mosaic", "5 mosaik"; Six = "six", "6 kotak"; Nine = "nine", "9 kotak"; });
options!(Quality { Light = "light", "Hemat"; Hd = "hd", "HD"; Full = "full", "Full HD"; });
options!(Shape { Wide = "wide", "Mendatar"; Tall = "tall", "Tegak 9:16"; Square = "square", "Kotak"; });
options!(Repeat { Off = "off", "Tidak"; All = "all", "Semua"; One = "one", "Satu lagu"; });
options!(Timer { Off = "off", "Langsung"; Three = "3", "3 detik"; Ten = "10", "10 detik"; });
options!(Sound { Song = "song", "Lagu"; Voice = "voice", "Lagu dan mikrofon"; Off = "off", "Tanpa suara"; });
options!(Align { Left = "left", "Kiri"; Center = "center", "Tengah"; Right = "right", "Kanan"; });
options!(Animation { Slide = "slide", "Geser masuk"; Fade = "fade", "Pudar"; Mist = "mist", "Kabut"; Bounce = "bounce", "Pantul"; Flip = "flip", "Balik 3D"; Glitch = "glitch", "Glitch"; Typewriter = "typewriter", "Ketik"; Wave = "wave", "Gelombang"; Slam = "slam", "Hentak"; Spin = "spin", "Berputar"; Stretch = "stretch", "Tarik"; Splash = "splash", "Splash"; Neon = "neon", "Neon"; Assemble = "assemble", "Rakit"; Pop = "pop", "Letup"; Domino = "domino", "Domino"; Fall = "fall", "Jatuh"; Swing = "swing", "Ayun"; Tracking = "tracking", "Merapat"; Vortex = "vortex", "Pusaran"; Roll = "roll", "Gulung"; Breeze = "breeze", "Angin"; Refract = "refract", "Bias cahaya"; Tunnel = "tunnel", "Terowongan 3D"; Card = "card", "Kartu 3D"; Cube = "cube", "Kubus 3D"; Carousel = "carousel", "Korsel 3D"; Helix = "helix", "Heliks 3D"; Alternate = "alternate", "Selang-seling"; Rubber = "rubber", "Kenyal"; Focus = "focus", "Fokus"; Cloud = "cloud", "Awan"; Comic = "comic", "Komik"; Dash = "dash", "Ngebut"; Hop = "hop", "Lompat"; Balloon = "balloon", "Balon"; Doodle = "doodle", "Coretan"; Pancake = "pancake", "Gepeng"; Random = "random", "Acak"; });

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
    /// Memasang versi baru dengan sendirinya.
    pub updates: bool,
    pub theme: Theme,
    pub mode: Mode,
    pub source: Source,
    pub timing: f32,
    /// Geseran tambahan untuk lagu yang sedang diputar. Disimpan per lagu, bukan di berkas ini.
    #[serde(skip)]
    pub song_shift: f32,
    /// Cara baca lirik Jepang dalam huruf Latin.
    pub romaji: bool,
    /// Pemutar lagu sendiri.
    pub volume: f32,
    pub shuffle: bool,
    pub repeat: Repeat,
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
    /// Khusus Utakaze Camera: alamat kamera pilihan (kosong = otomatis).
    pub camera: String,
    pub mirror: bool,
    /// Letak lirik terhadap orang di kamera.
    pub person: Person,
    /// Efek yang mengelilingi orang. Menggantikan mode lirik selama dipilih.
    pub effect: Effect,
    /// Gerakan kameranya, mengikuti beat dan pergantian baris.
    pub camera_move: Move,
    pub move_power: f32,
    /// Kata di efek kamera baru muncul saat dinyanyikan.
    pub word_by_word: bool,
    /// Seberapa gelap latar di belakang orang.
    pub dim: f32,
    pub filter: Filter,
    /// Kekuatan filter dalam persen.
    pub filter_amount: f32,
    /// Cahaya dan warna, semuanya -100 sampai 100 dengan 0 = tidak diubah.
    pub exposure: f32,
    pub contrast: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub warmth: f32,
    pub tint: f32,
    pub saturation: f32,
    /// Pinggir yang menggelap (0-100).
    pub vignette: f32,
    /// Color grading: warna (0-360 derajat) dan kekuatannya (0-100) di bagian gelap, tengah, dan terang.
    pub shadow_hue: f32,
    pub shadow_color: f32,
    pub middle_hue: f32,
    pub middle_color: f32,
    pub light_hue: f32,
    pub light_color: f32,
    /// Bingkai, warnanya, dan stiker di pinggir gambar.
    pub frame: Frame,
    pub tone: Tone,
    pub scraps: Scraps,
    /// Berapa foto yang digabung menjadi satu, dan susunannya.
    pub collage: Collage,
    pub backdrop: Backdrop,
    /// Kekuatan latar kabur dalam persen.
    pub blur: f32,
    /// Cara memisahkan orang dari latarnya.
    pub cutout: Cutout,
    pub hat: Hat,
    pub glasses: Glasses,
    pub extra: Extra,
    /// Perbesaran gambar kamera, 1 sampai 4 kali.
    pub camera_zoom: f32,
    /// Ukuran foto dan video.
    pub quality: Quality,
    /// Bentuk gambar kamera, foto, dan videonya.
    pub shape: Shape,
    pub timer: Timer,
    /// Suara yang ikut direkam di video.
    pub sound: Sound,
    /// Jendela kamera selalu di depan jendela lain.
    pub camera_on_top: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: Language::Indonesia,
            guided: true,
            updates: true,
            theme: Theme::Santai,
            mode: Mode::Scatter,
            source: Source::Auto,
            timing: 0.0,
            song_shift: 0.0,
            romaji: false,
            volume: 80.0,
            shuffle: false,
            repeat: Repeat::Off,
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
            camera: String::new(),
            mirror: true,
            person: Person::Around,
            effect: Effect::Off,
            camera_move: Move::Off,
            move_power: 70.0,
            word_by_word: true,
            dim: 25.0,
            filter: Filter::Off,
            filter_amount: 100.0,
            exposure: 0.0,
            contrast: 0.0,
            highlights: 0.0,
            shadows: 0.0,
            warmth: 0.0,
            tint: 0.0,
            saturation: 0.0,
            vignette: 0.0,
            shadow_hue: 210.0,
            shadow_color: 0.0,
            middle_hue: 330.0,
            middle_color: 0.0,
            light_hue: 40.0,
            light_color: 0.0,
            frame: Frame::Off,
            tone: Tone::Cream,
            scraps: Scraps::Off,
            collage: Collage::Off,
            backdrop: Backdrop::Plain,
            blur: 50.0,
            cutout: Cutout::Auto,
            hat: Hat::Off,
            glasses: Glasses::Off,
            extra: Extra::Off,
            camera_zoom: 1.0,
            quality: Quality::Hd,
            shape: Shape::Wide,
            timer: Timer::Off,
            sound: Sound::Song,
            camera_on_top: false,
        }
    }
}

impl Settings {
    /// Mengembalikan cahaya dan warna seperti semula.
    pub fn reset_grade(&mut self) {
        let plain = Settings::default();
        (self.exposure, self.contrast, self.highlights, self.shadows) = (plain.exposure, plain.contrast, plain.highlights, plain.shadows);
        (self.warmth, self.tint, self.saturation, self.vignette) = (plain.warmth, plain.tint, plain.saturation, plain.vignette);
        (self.shadow_hue, self.middle_hue, self.light_hue) = (plain.shadow_hue, plain.middle_hue, plain.light_hue);
        (self.shadow_color, self.middle_color, self.light_color) = (0.0, 0.0, 0.0);
    }

    /// Menjaga setiap angka tetap di dalam batasnya.
    pub fn clamp(&mut self) {
        for (value, min, max) in [
            (&mut self.timing, -5.0, 5.0),
            (&mut self.song_shift, -5.0, 5.0),
            (&mut self.volume, 0.0, 100.0),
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
            (&mut self.camera_zoom, 1.0, 4.0),
            (&mut self.move_power, 10.0, 100.0),
            (&mut self.dim, 0.0, 80.0),
            (&mut self.filter_amount, 0.0, 100.0),
            (&mut self.exposure, -100.0, 100.0),
            (&mut self.contrast, -100.0, 100.0),
            (&mut self.highlights, -100.0, 100.0),
            (&mut self.shadows, -100.0, 100.0),
            (&mut self.warmth, -100.0, 100.0),
            (&mut self.tint, -100.0, 100.0),
            (&mut self.saturation, -100.0, 100.0),
            (&mut self.vignette, 0.0, 100.0),
            (&mut self.shadow_hue, 0.0, 360.0),
            (&mut self.shadow_color, 0.0, 100.0),
            (&mut self.middle_hue, 0.0, 360.0),
            (&mut self.middle_color, 0.0, 100.0),
            (&mut self.light_hue, 0.0, 360.0),
            (&mut self.light_color, 0.0, 100.0),
            (&mut self.blur, 0.0, 100.0),
            (&mut self.offset_x, -10000.0, 10000.0),
            (&mut self.offset_y, -10000.0, 10000.0),
        ] {
            *value = if value.is_finite() { value.clamp(min, max) } else { min };
        }
    }

    /// Seluruh geseran waktu lirik untuk lagu yang sekarang.
    pub fn delay(&self) -> f64 {
        (self.timing + self.song_shift) as f64
    }

    /// Kembali ke awal, kecuali bahasa dan tutorial yang sudah selesai.
    pub fn reset(&mut self) {
        *self = Settings { language: self.language, guided: self.guided, updates: self.updates, camera: std::mem::take(&mut self.camera), song_shift: self.song_shift, volume: self.volume, ..Settings::default() };
    }

    /// Nilai awal Utakaze Camera: teksnya lebih besar, karena jendelanya sering dikecilkan.
    pub fn reset_camera(&mut self) {
        self.reset();
        self.font_size = 36.0;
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

/// Yang bukan bagian dari tampilan, jadi tidak ikut disimpan di favorit.
const PERSONAL: &[&str] = &["language", "guided", "updates", "source", "timing", "romaji", "volume", "shuffle", "repeat", "alwaysOnTop", "performance", "offsetX", "offsetY", "camera", "mirror", "cameraZoom", "cameraOnTop", "quality", "shape", "timer", "sound", "cutout"];

/// Satu tampilan yang disimpan dengan nama: tema, warna, efek, aksesori, dan sebagainya.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Favorite {
    pub name: String,
    pub look: Value,
}

impl Favorite {
    pub fn new(name: String, settings: &Settings) -> Favorite {
        let mut look = serde_json::to_value(settings).unwrap_or_default();
        if let Some(fields) = look.as_object_mut() {
            PERSONAL.iter().for_each(|name| { fields.remove(*name); });
        }
        Favorite { name, look }
    }

    pub fn apply(&self, settings: &mut Settings) {
        let mut all = serde_json::to_value(&*settings).unwrap_or_default();
        if let (Some(all), Some(look)) = (all.as_object_mut(), self.look.as_object()) {
            all.extend(look.iter().filter(|(name, _)| !PERSONAL.contains(&name.as_str())).map(|(name, value)| (name.clone(), value.clone())));
        }
        let shift = settings.song_shift;
        *settings = Settings { song_shift: shift, ..Settings::from_json(&all) };
    }

    pub fn is_active(&self, settings: &Settings) -> bool {
        self.look == Favorite::new(String::new(), settings).look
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
    fn favorites_bring_back_the_look_but_not_personal_choices() {
        let pretty = Settings { effect: Effect::Neon, hat: Hat::Crown, font_size: 41.0, volume: 10.0, ..Default::default() };
        let favorite = Favorite::new("Malam".into(), &pretty);
        let mut now = Settings { volume: 55.0, song_shift: 0.4, language: Language::English, camera: "a".into(), ..Default::default() };
        assert!(!favorite.is_active(&now));
        favorite.apply(&mut now);
        assert!(favorite.is_active(&now) && now.effect == Effect::Neon && now.font_size == 41.0);
        assert!(now.volume == 55.0 && now.song_shift == 0.4 && now.language == Language::English && now.camera == "a");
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

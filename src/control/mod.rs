//! Jendela kontrol: menggambar tampilan dan menerjemahkan klik menjadi perintah.
//! Tidak bergantung pada Windows, jadi tampilannya bisa diuji lewat file PNG.
mod opening;
mod paint;

use crate::{
    art::Scene,
    language::{self, t},
    library::Tune,
    lyrics::Status,
    presets::{ANIMATIONS, COLORS, THEMES},
    settings::*,
    shelf::Tap,
    text::Fonts,
    update::Update,
};
use paint::{palette, Painter, Rect};
pub use resvg::tiny_skia::Pixmap;

pub const WIDTH: f32 = 800.0;
pub const HEIGHT: f32 = 680.0;
const PANEL: f32 = 480.0;
const PAD: f32 = 30.0;
/// Tinggi bagian judul halaman, yang tidak ikut tergulir.
const HEADER: f32 = 66.0;
const PAGES: [&str; 6] = ["Tampilan", "Teks", "Gerak", "Lagu", "Koleksi", "Panduan"];
/// Utakaze Camera punya satu halaman tambahan di depan.
const CAMERA_PAGES: [&str; 7] = ["Kamera", "Tampilan", "Teks", "Gerak", "Lagu", "Koleksi", "Panduan"];
/// Halaman koleksi lagu, dihitung tanpa halaman Kamera.
pub const SHELF: usize = 4;
/// Langkah tutorial yang dihitung di garis kemajuan. Yang terakhir menawarkan pintasan desktop.
const STEPS: usize = 6;
/// Catatan untuk yang belum mau membuat pintasan.
const NOTE: usize = STEPS;
const DONE: usize = NOTE + 1;
/// Jarak geser saat berganti halaman.
const SLIDE: f32 = 26.0;

/// Semua yang perlu diketahui jendela kontrol tentang lagu dan overlay.
#[derive(Clone, Debug)]
pub struct View {
    pub title: String,
    pub artist: String,
    pub status: Status,
    pub word_sync: bool,
    pub player: Player,
    pub position: f64,
    pub duration: f64,
    pub playing: bool,
    pub visible: bool,
    pub editing: bool,
    pub beat_error: bool,
    pub camera: CameraState,
    /// Alamat dan nama setiap kamera yang terpasang.
    pub cameras: Vec<(String, String)>,
    pub recording: bool,
    pub sharing: Sharing,
    /// Nama tetap lagu ini, untuk pilihan yang disimpan per lagu.
    pub key: String,
    /// Lirik tanpa waktu dari LRCLIB, kalau hanya itu yang ada.
    pub plain: std::sync::Arc<String>,
    /// Berkas lagu sendiri yang sedang diputar.
    pub file: String,
    /// Berkas terakhir tidak bisa diputar.
    pub broken: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraState {
    #[default]
    Opening,
    Live,
    Missing,
    /// Izin kamera dimatikan di Windows.
    Denied,
    Busy,
    /// Kamera yang dipilih sedang tidak ada.
    Lost,
}

/// Kamera virtual untuk Discord dan aplikasi lain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sharing {
    #[default]
    Missing,
    Ready,
    /// Sedang dilihat aplikasi lain.
    Used,
}

impl CameraState {
    pub fn message(self) -> &'static str {
        match self {
            CameraState::Opening => "Membuka kamera...",
            CameraState::Live => "Kamera menyala.",
            CameraState::Missing => "Kamera tidak ditemukan. Pasang webcam, lalu tunggu sebentar.",
            CameraState::Denied => "Izin kamera mati. Nyalakan di Pengaturan Windows, bagian Privasi, Kamera.",
            CameraState::Lost => "Kamera pilihan Anda tidak ada. Sambungkan lagi, atau pilih kamera lain di pengaturan.",
            CameraState::Busy => "Kamera tidak bisa dibuka. Tutup aplikasi lain yang memakainya.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Player {
    None,
    Spotify,
    YouTube,
    Browser,
    Other,
    /// Lagu dari koleksi pengguna.
    Own,
    Demo,
}

impl Default for View {
    fn default() -> Self {
        View { title: String::new(), artist: String::new(), status: Status::Idle, word_sync: false, player: Player::None, position: 0.0, duration: 0.0, playing: false, visible: true, editing: false, beat_error: false, camera: CameraState::Opening, cameras: Vec::new(), recording: false, sharing: Sharing::Missing, key: String::new(), plain: Default::default(), file: String::new(), broken: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Command {
    TogglePlay,
    Seek(f64),
    ToggleVisible,
    ToggleEditing,
    /// Tombol pemutar lagu sendiri.
    Next,
    Previous,
    StopTune,
    AddSongs,
    AddFolder,
    ImportPlaylist,
    /// Membuka satu daftar putar. None = seluruh koleksi.
    OpenList(Option<usize>),
    RemoveList(usize),
    /// Memutar lagu ke sekian di daftar yang sedang terbuka.
    PlayTune(usize),
    RemoveTune(usize),
    /// Mulai mengetik di kotak pencarian koleksi, atau mengosongkannya.
    Search,
    ClearSearch,
    SaveFavorite,
    UseFavorite(usize),
    /// Mengganti isinya dengan tampilan sekarang.
    UpdateFavorite(usize),
    RenameFavorite(usize),
    RemoveFavorite(usize),
    /// Nama favorit selesai diketik.
    NameFavorite,
    ChooseLyrics,
    PasteLyrics,
    /// Memberi waktu pada lirik biasa dari LRCLIB.
    SyncPlain,
    RemoveLyrics,
    TapLine,
    UndoTap,
    SaveTaps,
    CancelTaps,
    PickTextColor,
    PickHighlightColor,
    AddFont,
    OpenFontFolder,
    AddShortcut,
    Photo,
    Record,
    OpenAlbum,
    ShareCamera,
    UnshareCamera,
    CheckUpdate,
    /// Membuka versi baru yang sudah terpasang.
    Restart,
    OpenReleases,
    /// Editor foto di browser, sama dengan yang di HP.
    OpenEditor,
    Quit,
}

type Edit = Box<dyn Fn(&mut Settings)>;

/// Yang terjadi saat sebuah bagian ditekan.
enum Action {
    Edit(Edit),
    Slider { min: f32, max: f32, step: f32, set: fn(&mut Settings, f32) },
    Seek,
    Page(usize),
    /// Langkah tutorial.
    Step(usize),
    /// Membuka atau menutup daftar pilihan.
    Fold(&'static str),
    Command(Command),
}

struct Hit {
    area: Rect,
    in_panel: bool,
    action: Action,
}

/// Hasil dari satu klik atau geseran.
pub enum Outcome {
    Changed,
    /// Halaman lain dibuka, cukup digambar ulang.
    Page,
    Command(Command),
    Nothing,
}

/// Kotak yang sedang diketik.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Search,
    Favorite(usize),
}

pub struct Control {
    /// Isi daftar yang sedang terbuka, nama setiap daftar putar, dan banyak lagunya.
    pub tunes: Vec<Tune>,
    pub lists: Vec<(String, usize)>,
    pub list: Option<usize>,
    pub all_songs: usize,
    /// Kabar singkat di halaman Koleksi, misalnya selama berkasnya dibaca.
    pub news: String,
    pub favorites: Vec<Favorite>,
    pub typing: Option<(Field, String)>,
    pub search: String,
    /// Lirik yang sedang diberi waktu dengan mengetuk.
    pub tap: Option<Tap>,
    /// Jendela pengaturan milik Utakaze Camera.
    pub camera: bool,
    fonts: Fonts,
    scene: Option<Scene>,
    /// Gambar kecil setiap tema, dan ukurannya.
    thumbnails: (u32, Vec<Pixmap>),
    page: usize,
    step: usize,
    image: Pixmap,
    scale: f32,
    scroll: f32,
    scroll_to: f32,
    content: f32,
    hits: Vec<Hit>,
    hovered: Option<usize>,
    dragging: Option<usize>,
    /// Nama file font milik pengguna.
    pub own_fonts: Vec<String>,
    pub update: Update,
    /// Daftar pilihan yang sedang terbuka. Hanya satu, supaya halamannya tetap pendek.
    open: Option<&'static str>,
    opening: Option<opening::Opening>,
    /// Sisa geseran halaman yang baru dibuka.
    slide: f32,
    /// Garis di bawah judul halaman: letak dan lebarnya sekarang, lalu tujuannya.
    line: Option<[f32; 2]>,
    line_to: [f32; 2],
    /// Garis kemajuan tutorial yang sedang terlihat.
    progress: f32,
}

/// Mendekati tujuan dengan halus. Mengembalikan true selama belum sampai.
fn approach(value: &mut f32, target: f32, delta: f32, close: f32) -> bool {
    let rest = target - *value;
    if rest == 0.0 {
        return false;
    }
    *value = if rest.abs() < close { target } else { *value + rest * (1.0 - (-delta / 0.07).exp()) };
    true
}

impl Control {
    pub fn new(width: u32, height: u32, scale: f32) -> Control {
        Control {
            tunes: Vec::new(), lists: Vec::new(), list: None, all_songs: 0, news: String::new(), favorites: Vec::new(), typing: None, search: String::new(), tap: None,
            camera: false, fonts: Fonts::default(), scene: None, thumbnails: (0, Vec::new()), page: 0, step: 0,
            image: Pixmap::new(width.max(1), height.max(1)).unwrap(),
            scale, scroll: 0.0, scroll_to: 0.0, content: 0.0, hits: Vec::new(), hovered: None, dragging: None, own_fonts: Vec::new(), update: Update::default(), open: None,
            opening: None, slide: 0.0, line: None, line_to: [0.0; 2], progress: 0.0,
        }
    }

    pub fn resize(&mut self, width: u32, height: u32, scale: f32) {
        self.image = Pixmap::new(width.max(1), height.max(1)).unwrap();
        self.scale = scale;
    }

    pub fn image(&self) -> &Pixmap {
        &self.image
    }

    fn size(&self) -> (f32, f32) {
        (self.image.width() as f32 / self.scale, self.image.height() as f32 / self.scale)
    }

    /// Menggambar semuanya.
    pub fn draw(&mut self, view: &View, settings: &Settings) {
        language::set(settings.language);
        self.hits.clear();
        if let Some(opening) = &mut self.opening {
            return opening.draw(&mut self.image, &mut self.fonts, self.scale, settings.theme, self.camera);
        }
        self.draw_panel(settings, view);
        self.draw_player(view, settings);
    }

    /// Hanya bagian kiri, dipanggil beberapa kali per detik selama lagu berjalan.
    pub fn draw_player(&mut self, view: &View, settings: &Settings) {
        if self.opening.is_some() {
            return;
        }
        self.hits.retain(|hit| hit.in_panel);
        let (width, height) = self.size();
        let left = width - PANEL;
        let colors = palette(settings.theme);
        let demo = view.player == Player::Demo;
        let own = view.player == Player::Own;
        let progress = if view.duration > 0.0 { (view.position / view.duration) as f32 } else { 0.0 };

        let scene_height = (height - 246.0 - if own { 34.0 } else { 0.0 }).max(120.0);
        let pixels = ((left * self.scale) as u32, (scene_height * self.scale) as u32);
        if !self.scene.as_ref().is_some_and(|s| s.matches(settings.theme, pixels.0, pixels.1)) {
            self.scene = Some(Scene::new(settings.theme, pixels.0, pixels.1));
        }
        let hovered = self.hovered;
        let first = self.hits.len();
        let mut p = Painter::new(&mut self.image, &mut self.fonts, self.scale);
        p.fill(Rect::new(0.0, 0.0, left, height), 0.0, colors.panel, 1.0);
        p.image(self.scene.as_mut().unwrap().at(progress), 0.0, 0.0);

        let (x, limit) = (24.0, left - 48.0);
        let mut y = scene_height + 20.0;
        let title = if view.title.is_empty() { t("Belum ada lagu") } else { &view.title };
        p.text_in(if demo { t(title) } else { title }, x, y, limit, 23.0, Font::Mincho, Weight::Medium, colors.ink);
        y += 33.0;
        p.text_in(&view.artist, x, y, limit, 14.0, Font::Kaku, Weight::Normal, colors.ink);
        y += 21.0;
        p.text_in(&status_text(view), x, y, limit, 13.0, Font::Kaku, Weight::Normal, colors.soft);
        y += 31.0;

        let mut hits = Vec::new();
        let seconds = view.position.max(0.0) as u64;
        let time = format!("{}:{:02}", seconds / 60, seconds % 60);
        let time_width = p.width(&time, 13.0);
        let bar = Rect::new(x - 8.0, y, limit - 30.0, 18.0);
        p.track(bar, progress, demo || own, &colors);
        if demo || own {
            hits.push((bar, Action::Seek));
        }
        p.label(&time, x + limit - time_width, y + 1.0, 13.0, colors.soft);
        y += 32.0;

        // Tombol berupa teks saja
        if own {
            let mut at = x;
            for (label, command) in [("Sebelumnya", Command::Previous), (if view.playing { "Jeda" } else { "Putar" }, Command::TogglePlay), ("Berikutnya", Command::Next)] {
                let width = p.width(label, 14.0);
                let color = if hovered == Some(first + hits.len()) { colors.ink } else { colors.accent };
                p.label(label, at, y, 14.0, color);
                hits.push((Rect::new(at - 8.0, y - 6.0, width + 16.0, 30.0), Action::Command(command)));
                at += width + 22.0;
            }
            y += 34.0;
        }
        let mut commands = Vec::new();
        if demo {
            commands.push((if view.playing { "Jeda" } else { "Putar" }, Command::TogglePlay));
        }
        commands.push((if view.visible { "Sembunyikan" } else { "Tampilkan" }, Command::ToggleVisible));
        if settings.mode != Mode::Scatter && !self.camera {
            commands.push((if view.editing { "Selesai" } else { "Geser" }, Command::ToggleEditing));
        }
        commands.push(("Keluar", Command::Quit));
        let mut at = x;
        for (label, command) in commands {
            let width = p.width(label, 14.0);
            let area = Rect::new(at - 8.0, y - 6.0, width + 16.0, 30.0);
            let color = if hovered == Some(first + hits.len()) { colors.accent } else { colors.ink };
            p.label(label, at, y, 14.0, color);
            hits.push((area, Action::Command(command)));
            at += width + 22.0;
        }
        y += 34.0;
        let lines = if self.camera {
            ["Lirik tampil di jendela kamera.", "Klik kanan di sana untuk membuka jendela ini."]
        } else {
            ["Lirik tetap jalan walau jendela ini ditutup.", "Ctrl+Alt+L sembunyikan, Ctrl+Alt+M geser."]
        };
        if let Update::Ready(version) = &self.update {
            p.label(&format!("{} {version}.", t("Sudah terpasang: versi")), x, y, 12.0, colors.soft);
            let area = Rect::new(x, y + 13.0, p.width("Mulai ulang sekarang", 13.0), 24.0);
            let color = if hovered == Some(first + hits.len()) { colors.ink } else { colors.accent };
            p.label("Mulai ulang sekarang", x, y + 17.0, 13.0, color);
            hits.push((area, Action::Command(Command::Restart)));
        } else {
            for line in lines {
                p.label(line, x, y, 12.0, colors.soft);
                y += 17.0;
            }
        }
        self.hits.extend(hits.into_iter().map(|(area, action)| Hit { area, in_panel: false, action }));
    }

    fn draw_panel(&mut self, settings: &Settings, view: &View) {
        let (width, height) = self.size();
        let left = width - PANEL;
        let colors = palette(settings.theme);
        let thumbnail = ((PANEL - PAD * 2.0 - 36.0) / 4.0, 62.0);
        let pixels = ((thumbnail.0 * self.scale) as u32, (thumbnail.1 * self.scale) as u32);
        if settings.guided && self.content_page() == Some(0) && self.thumbnails.0 != pixels.0 {
            self.thumbnails = (pixels.0, THEMES.iter().map(|t| Scene::new(t.theme, pixels.0, pixels.0 * 6 / 5).at(0.45).clone()).map(|image| middle(&image, pixels.1)).collect());
        }
        // Selama mengetuk lirik, halamannya diganti seluruhnya
        let guided = settings.guided && self.tap.is_none();
        let limit = (self.content - height).max(0.0);
        (self.scroll, self.scroll_to) = (self.scroll.clamp(0.0, limit), self.scroll_to.clamp(0.0, limit));
        let mut panel = Panel {
            p: Painter::new(&mut self.image, &mut self.fonts, self.scale),
            x: left + PAD, width: PANEL - PAD * 2.0, y: HEADER + 14.0 - self.scroll,
            colors, hits: Vec::new(), hovered: self.hovered, open: self.open, progress: self.progress, height, favorites: &self.favorites, typing: self.typing.as_ref(),
        };
        panel.p.fill(Rect::new(left, 0.0, PANEL, height), 0.0, colors.panel, 1.0);

        // Judul halaman didaftarkan lebih dulu supaya menang atas isi yang tergulir di bawahnya
        // Enam judul hanya muat kalau sedikit lebih kecil
        let (pages, size, gap): (&[&str], f32, f32) = if self.camera { (&CAMERA_PAGES, 13.5, 15.0) } else { (&PAGES, 16.0, 17.0) };
        let page = if self.camera { self.page.checked_sub(1) } else { Some(self.page) };
        let mut x = panel.x;
        let mut tabs = Vec::new();
        for (i, name) in pages.iter().enumerate().filter(|_| guided) {
            let width = panel.p.fonts_width(t(name), Font::Mincho, Weight::Medium, size);
            tabs.push((x, width));
            panel.hits.push((Rect::new(x - 10.0, 12.0, width + 20.0, HEADER - 16.0), Action::Page(i)));
            x += width + gap;
        }

        panel.x += self.slide;
        match page {
            _ if self.tap.is_some() => panel.taps(self.tap.as_ref().unwrap(), view),
            _ if !settings.guided => panel.tutorial(self.step, settings, view, self.camera),
            None => panel.camera(settings, view),
            Some(0) => {
                panel.themes(settings, &self.thumbnails.1, thumbnail);
                if !self.camera {
                    panel.favorites(settings);
                }
                // Memilih mode berarti efek kameranya dimatikan
                panel.options("Mode lirik", Mode::ALL, settings.mode, Mode::label, |s, v| (s.mode, s.effect) = (v, Effect::Off));
                panel.rule();
                panel.palettes(settings);
                panel.hint("Berlaku untuk semua mode, intro, dan elemen.");
                panel.y += 6.0;
                panel.color("Warna teks", settings.text_color, Command::PickTextColor);
                panel.color("Warna sorotan", settings.highlight_color, Command::PickHighlightColor);
                panel.slider("Opasitas", settings.opacity, (20.0, 100.0, 1.0), "%", |s, v| s.opacity = v);
                panel.options("Kelancaran", Performance::ALL, settings.performance, Performance::label, |s, v| s.performance = v);
                panel.hint(match settings.performance {
                    Performance::Light => "30 gambar per detik dan elemen lebih sedikit.",
                    Performance::Balanced => "60 gambar per detik. Lebih ringan saat main game.",
                    Performance::Smooth => "Sampai 120 gambar per detik. Untuk komputer yang kuat.",
                });
                panel.rule();
                panel.folded("Elemen", Decor::ALL, settings.decor, Decor::label, |s, v| s.decor = v);
                if settings.decor != Decor::Off {
                    panel.slider("Jumlah", settings.decor_amount, (3.0, 30.0, 1.0), "", |s, v| s.decor_amount = v);
                    panel.slider("Ukuran elemen", settings.decor_size, (50.0, 250.0, 5.0), "%", |s, v| s.decor_size = v);
                }
            }
            Some(1) => {
                panel.fonts(settings, &self.own_fonts);
                panel.options("Ketebalan", Weight::ALL, settings.weight, Weight::label, |s, v| s.weight = v);
                panel.slider("Ukuran", settings.font_size, (15.0, 96.0, 1.0), " px", |s, v| s.font_size = v);
                panel.rule();
                if settings.mode == Mode::Scatter {
                    panel.slider("Kata sekaligus", settings.words_per_group, (1.0, 5.0, 1.0), "", |s, v| s.words_per_group = v);
                    panel.slider("Luas sebaran", settings.spread, (30.0, 100.0, 1.0), "%", |s, v| s.spread = v);
                    panel.slider("Lama bertahan", settings.hold, (0.0, 8.0, 0.5), " dtk", |s, v| s.hold = v);
                } else {
                    panel.options("Posisi", Place::ALL, settings.position, Place::label, |s, v| (s.position, s.offset_x, s.offset_y) = (v, 0.0, 0.0));
                    let whole_lines = settings.mode != Mode::Single;
                    if whole_lines {
                        panel.options("Rata", Align::ALL, settings.align, Align::label, |s, v| s.align = v);
                    }
                    panel.slider("Lebar", settings.width, (20.0, 100.0, 1.0), "%", |s, v| s.width = v);
                    if whole_lines && settings.mode != Mode::Compact {
                        panel.switch("Lirik sebelumnya", settings.show_previous, |s| s.show_previous = !s.show_previous);
                    }
                    if whole_lines {
                        panel.switch("Lirik berikutnya", settings.show_next, |s| s.show_next = !s.show_next);
                    }
                }
                if !self.camera {
                    panel.switch("Selalu di atas", settings.always_on_top, |s| s.always_on_top = !s.always_on_top);
                }
            }
            Some(2) => {
                panel.motions(settings);
                panel.rule();
                panel.folded("Animasi", Animation::ALL, settings.animation, Animation::label, |s, v| s.animation = v);
                panel.slider("Durasi", settings.duration, (200.0, 2000.0, 50.0), " ms", |s, v| s.duration = v);
                panel.slider("Kedalaman 3D", settings.depth, (0.0, 100.0, 1.0), "%", |s, v| s.depth = v);
                panel.hint("Teks berputar pelan di ruang 3D, untuk semua animasi.");
                panel.slider("Hentakan akhir", settings.punch, (0.0, 100.0, 1.0), "%", |s, v| s.punch = v);
                panel.hint("Kata terakhir setiap baris membesar dan bergetar.");
                panel.rule();
                panel.switch("Ikuti beat", settings.beat, |s| s.beat = !s.beat);
                panel.slider("Zoom", settings.zoom, (0.0, 100.0, 1.0), "%", |s, v| s.zoom = v);
                panel.slider("Shake", settings.shake, (0.0, 100.0, 1.0), "%", |s, v| s.shake = v);
                panel.hint(if view.beat_error { "Suara komputer tidak bisa dibaca." } else { "Dibaca dari suara komputer, tidak direkam." });
            }
            Some(3) => {
                panel.options("Sumber", Source::ALL, settings.source, Source::label, |s, v| s.source = v);
                panel.hint(match settings.source {
                    Source::Auto => "Spotify lebih dulu, lalu browser atau pemutar lain.",
                    Source::Spotify => "Hanya aplikasi Spotify di komputer ini.",
                    Source::YouTube => "Lagu dari browser atau aplikasi YouTube Music.",
                    Source::Demo => "Lagu buatan kami untuk mencoba tampilan, tanpa suara.",
                });
                panel.y += 8.0;
                let has_song = !view.key.is_empty() && view.player != Player::Demo;
                if has_song {
                    panel.slider("Geser lagu ini", settings.song_shift, (-5.0, 5.0, 0.1), " dtk", |s, v| s.song_shift = v);
                }
                panel.slider("Geser semua", settings.timing, (-5.0, 5.0, 0.1), " dtk", |s, v| s.timing = v);
                panel.hint("Ke kanan jika lirik terlambat, ke kiri jika terlalu cepat.");
                panel.hint("Untuk lagu ini saja: Ctrl+Alt+titik dan Ctrl+Alt+koma.");
                panel.y += 8.0;
                panel.switch("Romaji", settings.romaji, |s| s.romaji = !s.romaji);
                panel.hint("Cara baca lirik Jepang, tampil kecil di bawahnya.");
                panel.rule();
                panel.own_lyrics(view, has_song);
                panel.rule();
                if settings.mode != Mode::Compact {
                    panel.switch("Intro judul lagu", settings.intro, |s| s.intro = !s.intro);
                }
                panel.link("Kembalikan semua pengaturan ke awal", if self.camera { Settings::reset_camera } else { Settings::reset });
            }
            Some(SHELF) => panel.shelf(settings, view, &self.tunes, &self.lists, self.list, self.all_songs, &self.search, &self.news),
            _ => {
                panel.options("Bahasa", Language::ALL, settings.language, Language::label, |s, v| s.language = v);
                panel.link_to("Buat pintasan di desktop", Command::AddShortcut);
                panel.link("Ulangi tutorial awal", |s| s.guided = false);
                panel.updates(&self.update, settings.updates);
                panel.rule();
                for (title, text) in if self.camera { CAMERA_HELP } else { HELP } {
                    panel.topic(title, text);
                }
            }
        }

        if guided {
            panel.p.fill(Rect::new(left, 0.0, PANEL, HEADER), 0.0, colors.panel, 1.0);
        }
        for (i, (x, width)) in tabs.into_iter().enumerate() {
            let color = if i == self.page { colors.ink } else if panel.hovered == Some(i) { colors.accent } else { colors.soft };
            panel.p.text(t(pages[i]), x, 24.0 + (18.0 - size) * 0.6, size, Font::Mincho, Weight::Medium, color);
            if i == self.page {
                self.line_to = [x, width];
            }
        }
        if guided {
            let [x, width] = *self.line.get_or_insert(self.line_to);
            panel.p.fill(Rect::new(x, 52.0, width, 2.0), 0.0, colors.accent, 1.0);
        } else {
            self.line = None;
        }

        let (hits, bottom) = (std::mem::take(&mut panel.hits), panel.y + 24.0);
        let content = bottom + self.scroll;
        if content > height {
            let room = height - HEADER;
            let length = room * height / content;
            let top = HEADER + self.scroll / (content - height) * (room - length);
            panel.p.fill(Rect::new(width - 6.0, top, 2.0, length - 6.0), 0.0, colors.soft, 0.6);
        }
        self.content = content;
        self.hits = hits.into_iter().map(|(area, action)| Hit { area, in_panel: true, action }).collect();
    }

    /// Halaman yang sama di kedua aplikasi. None = halaman Kamera.
    fn content_page(&self) -> Option<usize> {
        if self.camera { self.page.checked_sub(1) } else { Some(self.page) }
    }

    fn find(&self, x: f32, y: f32) -> Option<usize> {
        let (x, y) = (x / self.scale, y / self.scale);
        self.hits.iter().position(|hit| hit.area.contains(x, y))
    }

    /// Mengembalikan true jika tampilan perlu digambar ulang.
    pub fn hover(&mut self, x: f32, y: f32) -> bool {
        let found = self.find(x, y);
        std::mem::replace(&mut self.hovered, found) != found
    }

    pub fn is_dragging(&self) -> bool {
        self.dragging.is_some()
    }

    pub fn is_hovering(&self) -> bool {
        self.hovered.is_some()
    }

    pub fn press(&mut self, x: f32, y: f32, settings: &mut Settings, view: &View) -> Outcome {
        if self.opening.take().is_some() {
            return Outcome::Page; // Klik melewati layar pembuka
        }
        let index = self.find(x, y);
        // Mengklik di tempat lain berarti selesai mengetik nama
        if let Some((Field::Favorite(_), _)) = &self.typing {
            return Outcome::Command(Command::NameFavorite);
        }
        self.typing = None;
        let Some(index) = index else { return Outcome::Page };
        match &self.hits[index].action {
            Action::Edit(edit) => {
                edit(settings);
                Outcome::Changed
            }
            Action::Command(command) => Outcome::Command(*command),
            Action::Step(step) => {
                let step = *step;
                self.slide = if step > self.step { SLIDE } else { -SLIDE };
                (self.step, self.scroll, self.scroll_to) = (step, 0.0, 0.0);
                if step >= DONE {
                    self.finish_tutorial(settings);
                    return Outcome::Changed;
                }
                Outcome::Page
            }
            Action::Fold(name) => {
                self.open = if self.open == Some(*name) { None } else { Some(*name) };
                Outcome::Page
            }
            Action::Page(page) => {
                let page = *page;
                self.slide = match page.cmp(&self.page) {
                    std::cmp::Ordering::Greater => SLIDE,
                    std::cmp::Ordering::Less => -SLIDE,
                    _ => 0.0,
                };
                self.open_page(page);
                Outcome::Page
            }
            Action::Slider { .. } | Action::Seek => {
                self.dragging = Some(index);
                self.drag(x, settings, view)
            }
        }
    }

    pub fn drag(&mut self, x: f32, settings: &mut Settings, view: &View) -> Outcome {
        let Some(hit) = self.dragging.and_then(|i| self.hits.get(i)) else { return Outcome::Nothing };
        let amount = ((x / self.scale - hit.area.x - 8.0) / (hit.area.w - 16.0)).clamp(0.0, 1.0);
        match hit.action {
            Action::Slider { min, max, step, set } => {
                let value = min + ((max - min) * amount / step).round() * step;
                set(settings, (value * 100.0).round() / 100.0);
                Outcome::Changed
            }
            Action::Seek => Outcome::Command(Command::Seek(amount as f64 * view.duration)),
            _ => Outcome::Nothing,
        }
    }

    /// Satu huruf dari papan tombol. Mengembalikan `None` kalau tidak sedang mengetik.
    pub fn type_letter(&mut self, letter: char) -> Option<Outcome> {
        let (field, text) = self.typing.as_mut()?;
        match letter {
            '\r' | '\u{1b}' => {
                if *field != Field::Search {
                    return Some(Outcome::Command(Command::NameFavorite));
                }
                self.typing = None;
            }
            '\u{8}' => { text.pop(); }
            letter if letter.is_control() => return Some(Outcome::Nothing),
            letter => if text.chars().count() < 60 { text.push(letter) },
        }
        if let Some((Field::Search, text)) = &self.typing {
            self.search = text.clone();
            return Some(Outcome::Command(Command::OpenList(self.list)));
        }
        Some(Outcome::Page)
    }

    pub fn release(&mut self) {
        self.dragging = None;
    }

    pub fn finish_tutorial(&mut self, settings: &mut Settings) {
        (self.step, self.progress, self.slide) = (0, 0.0, SLIDE);
        (self.page, self.scroll, self.scroll_to) = (0, 0.0, 0.0);
        settings.guided = true;
    }

    /// Menampilkan layar pembuka. Halaman utamanya disiapkan lebih dulu lewat `prepare`.
    pub fn start_opening(&mut self) {
        self.opening = Some(opening::Opening::new());
    }

    pub fn is_opening(&self) -> bool {
        self.opening.is_some()
    }

    /// Memuat font dan gambar selama layar pembuka tampil, supaya sesudahnya tidak tersendat.
    pub fn prepare(&mut self, view: &View, settings: &Settings) {
        let opening = self.opening.take();
        self.draw(view, settings);
        self.opening = opening;
        self.draw(view, settings);
    }

    pub fn open_step(&mut self, step: usize) {
        (self.step, self.progress) = (step, step as f32);
    }

    pub fn unfold(&mut self, name: &'static str) {
        self.open = Some(name);
    }

    pub fn open_page(&mut self, page: usize) {
        (self.page, self.scroll, self.scroll_to) = (page, 0.0, 0.0);
    }

    pub fn wheel(&mut self, steps: f32) {
        let limit = (self.content - self.size().1).max(0.0);
        self.scroll_to = (self.scroll_to - steps * 90.0).clamp(0.0, limit);
    }

    /// Satu langkah semua gerakan di jendela ini. Mengembalikan true jika perlu digambar ulang.
    pub fn glide(&mut self, delta: f32) -> bool {
        if let Some(opening) = &mut self.opening {
            opening.time += delta;
            if opening.time >= opening::LENGTH {
                self.opening = None;
            }
            return true;
        }
        let mut moving = approach(&mut self.scroll, self.scroll_to, delta, 0.4);
        moving |= approach(&mut self.slide, 0.0, delta, 0.3);
        moving |= approach(&mut self.progress, self.step.min(STEPS - 1) as f32, delta, 0.005);
        if let Some(line) = &mut self.line {
            for (value, target) in line.iter_mut().zip(self.line_to) {
                moving |= approach(value, target, delta, 0.3);
            }
        }
        moving
    }

    pub fn is_gliding(&self) -> bool {
        self.scroll != self.scroll_to
    }
}

/// Mengambil bagian tengah gambar setinggi `height`.
fn middle(image: &Pixmap, height: u32) -> Pixmap {
    let mut result = Pixmap::new(image.width(), height).unwrap();
    let top = (image.height().saturating_sub(height) as f32 * 0.55) as i32;
    result.draw_pixmap(0, -top, image.as_ref(), &Default::default(), Default::default(), None);
    result
}

fn status_text(view: &View) -> String {
    let status = match view.status {
        _ if view.broken => return t("Berkas ini tidak bisa diputar di Windows").into(),
        Status::Idle => return t("Putar lagu di Spotify atau YouTube Music.").into(),
        Status::Loading => "Mencari lirik...",
        Status::Own => "Lirik Anda sendiri",
        Status::Synced if view.word_sync => "Lirik tersinkron per kata",
        Status::Synced => "Lirik tersinkron",
        Status::Near => "Lirik dari versi lain, bisa meleset",
        Status::Plain => "Lirik ada, tetapi tanpa waktu",
        Status::Instrumental => "Lagu instrumental",
        Status::Missing => "Lirik tidak ditemukan di LRCLIB",
        Status::Error => "LRCLIB tidak terhubung, mencoba lagi...",
    };
    let player = match view.player {
        Player::None => return t(status).into(),
        Player::Spotify => "dari Spotify",
        Player::YouTube => "dari YouTube Music",
        Player::Browser => "dari browser",
        Player::Other => "dari pemutar lain",
        Player::Own => "dari koleksi Anda",
        Player::Demo => "lagu contoh tanpa suara",
    };
    format!("{}, {}", t(status), t(player))
}

/// Membantu menyusun isi panel dari atas ke bawah. Setiap baris: nama di kiri, pilihan di kanan.
struct Panel<'a> {
    p: Painter<'a>,
    x: f32,
    y: f32,
    width: f32,
    colors: paint::Palette,
    hits: Vec<(Rect, Action)>,
    hovered: Option<usize>,
    open: Option<&'static str>,
    progress: f32,
    /// Tinggi jendela, supaya daftar yang panjang hanya digambar di bagian yang terlihat.
    height: f32,
    favorites: &'a [Favorite],
    typing: Option<&'a (Field, String)>,
}

const ROW: f32 = 34.0;
const VALUES: f32 = 124.0;

/// Tanya jawab singkat di halaman Panduan.
const HELP: &[(&str, &str)] = &[
    ("Cara mulai", "1. Buka Spotify atau YouTube Music. 2. Putar satu lagu. 3. Tunggu beberapa detik. Judul lagunya muncul di kiri bawah jendela ini, dan liriknya tampil di layar."),
    ("Memakai YouTube Music", "Buka music.youtube.com di Chrome, Edge, atau Firefox, lalu putar lagu. Di halaman Lagu, pilih sumber YouTube Music. Jeda video di tab lain, karena video itu bisa ikut terbaca."),
    ("Mengganti tampilan", "Di halaman Tampilan, pilih mode lirik dan warnanya. Di halaman Gerak, pilih preset gerak. Semuanya langsung terlihat, jadi coba saja satu per satu."),
    ("Lirik tidak muncul", "Baca tulisan di bawah judul lagu, di kiri bawah. Kalau tertulis tidak ditemukan, lirik lagu itu memang belum ada di LRCLIB, gudang lirik gratis yang dipakai Utakaze. Coba lagu lain. Di YouTube Music, pilih versi lagu, bukan video."),
    ("Lirik terlambat atau terlalu cepat", "Terlambat: tekan Ctrl+Alt+titik. Terlalu cepat: tekan Ctrl+Alt+koma. Tekan beberapa kali sampai pas."),
    ("Terasa berat atau lag", "Di halaman Tampilan, pilih kelancaran Hemat. Kalau masih berat, ubah Elemen menjadi Mati."),
    ("Jendela ini hilang", "Klik ikon Utakaze di dekat jam Windows. Kalau tidak kelihatan, klik tanda panah kecil di sebelahnya, atau jalankan Utakaze.exe sekali lagi."),
    ("Mematikan Utakaze", "Tekan Keluar di kiri bawah. Tombol X hanya menutup jendela ini, dan liriknya tetap jalan."),
];

const CAMERA_PRIVACY: &str = "Gambar kamera hanya diolah di komputer ini dan tidak dikirim ke mana pun. Foto dan video baru disimpan kalau Anda menekan tombolnya. Aplikasi lain hanya melihatnya kalau Anda memilih kamera virtualnya di sana.";
const CAMERA_KEYS: &str = "Spasi mengambil foto. R mulai dan berhenti merekam. Panah kiri dan kanan mengganti filter. Roda mouse atau tombol + dan - untuk zoom. Tarik gambarnya untuk menggeser. F11 atau klik dua kali untuk layar penuh. Klik kanan membuka pengaturan.";

/// Tanya jawab di Utakaze Camera.
const CAMERA_HELP: &[(&str, &str)] = &[
    ("Cara mulai", "1. Buka Spotify atau YouTube Music. 2. Putar satu lagu. 3. Tunggu beberapa detik. Liriknya muncul di jendela kamera, di sekitar Anda."),
    ("Foto dan video", "Gerakkan mouse di jendela kamera, lalu tekan tombol putih untuk foto atau tombol merah untuk video. Hasilnya ada di folder Gambar, di dalam folder Utakaze Camera."),
    ("Tombol di jendela kamera", CAMERA_KEYS),
    ("Memakainya di Discord", "Pasang kamera virtual di halaman Kamera, lalu buka lagi Discord. Di Pengaturan Discord, bagian Suara & Video, pilih kamera Utakaze Camera. Cara yang sama berlaku di Zoom, Google Meet, dan OBS."),
    ("Tulisannya terbalik di Discord", "Itu hanya di pratinjau Anda sendiri, karena Discord mencerminkannya. Teman Anda melihat tulisannya dengan benar."),
    ("Teman tidak mendengar lagunya", "Kamera hanya mengirim gambar. Bagikan suaranya terpisah, misalnya lewat berbagi layar di Discord."),
    ("Memakai avatar VTuber", "Nyalakan kamera virtual di aplikasi avatar Anda, misalnya VTube Studio, lalu pilih kameranya di halaman Kamera. Beri latar hijau di aplikasi avatarnya, lalu pilih Layar hijau di Kenali orang, supaya liriknya bisa lewat di belakang avatar."),
    ("Topi atau kacamata tidak pas", "Hadapkan wajah ke kamera dan tambah cahaya dari depan. Kalau wajahnya sangat miring atau tertutup, aksesorinya bisa hilang sebentar."),
    ("Kamera tidak muncul", "Tutup aplikasi lain yang memakai kamera, misalnya Zoom atau Discord. Lalu buka Pengaturan Windows, bagian Privasi, Kamera, dan izinkan aplikasi desktop."),
    ("Orangnya kurang dikenali", "Tambah cahaya dari depan, dan jangan membelakangi jendela yang terang. Benda yang dipegang kadang ikut dianggap orang."),
    ("Lirik tidak muncul", "Baca tulisan di bawah judul lagu, di kiri bawah. Kalau tertulis tidak ditemukan, lirik lagu itu memang belum ada di LRCLIB, gudang lirik gratis yang dipakai Utakaze. Coba lagu lain. Di YouTube Music, pilih versi lagu, bukan video."),
    ("Lirik terlambat atau terlalu cepat", "Terlambat: tekan Ctrl+Alt+titik. Terlalu cepat: tekan Ctrl+Alt+koma. Tekan beberapa kali sampai pas."),
    ("Terasa berat atau lag", "Di halaman Tampilan, pilih kelancaran Hemat. Kalau masih berat, ubah Elemen menjadi Mati."),
    ("Aplikasinya berhenti sendiri", "Catatan penyebabnya ada di file crash.txt di folder %APPDATA%\\Utakaze Camera. Kirim isinya kepada pembuat Utakaze supaya bisa diperbaiki."),
    ("Mematikan kamera", "Tutup jendela kamera, atau tekan Keluar di kiri bawah. Kameranya langsung mati."),
];

impl Panel<'_> {
    fn edit(&mut self, area: Rect, edit: impl Fn(&mut Settings) + 'static) {
        self.hits.push((area, Action::Edit(Box::new(edit))));
    }

    /// Warna untuk bagian yang akan didaftarkan berikutnya.
    fn tone(&self, active: bool) -> Color {
        if active {
            self.colors.accent
        } else if self.hovered == Some(self.hits.len()) {
            self.colors.ink
        } else {
            self.colors.soft
        }
    }

    fn name(&mut self, text: &str) {
        self.p.label(text, self.x, self.y + 7.0, 14.0, self.colors.ink);
    }

    /// Satu pilihan berupa teks. Yang aktif berwarna dan bergaris bawah.
    fn word(&mut self, text: &str, x: f32, y: f32, active: bool) -> f32 {
        let color = self.tone(active);
        let width = self.p.width(text, 14.0);
        self.p.label(text, x, y + 7.0, 14.0, color);
        if active {
            self.p.fill(Rect::new(x, y + 27.0, width, 1.5), 0.0, color, 1.0);
        }
        width
    }

    fn rule(&mut self) {
        self.p.fill(Rect::new(self.x, self.y + 11.0, self.width, 1.0), 0.0, self.colors.line, 1.0);
        self.y += 23.0;
    }

    fn hint(&mut self, text: &str) {
        self.p.label(text, self.x + VALUES, self.y + 1.0, 12.0, self.colors.soft);
        self.y += 18.0;
    }

    fn topic(&mut self, title: &str, text: &str) {
        self.p.text(t(title), self.x, self.y, 15.0, Font::Kaku, Weight::Bold, self.colors.ink);
        self.y += 23.0;
        self.y += self.p.paragraph(text, self.x, self.y, self.width, 13.0, self.colors.soft) + 14.0;
    }

    /// Daftar pilihan ke bawah: nama di kiri, penjelasan di kanan.
    fn list(&mut self, rows: impl Iterator<Item = (&'static str, &'static str, bool, Edit)>, column: f32) {
        for (name, about, active, edit) in rows {
            self.word(name, self.x, self.y, active);
            let height = self.p.paragraph(about, self.x + column, self.y + 8.0, self.width - column, 13.0, self.colors.soft);
            self.hits.push((Rect::new(self.x - 8.0, self.y, self.width + 8.0, height + 14.0), Action::Edit(edit)));
            self.y += height + 16.0;
        }
    }

    /// Deretan perintah berupa teks, turun ke baris berikutnya kalau tidak muat.
    fn commands(&mut self, name: &str, all: &[(&str, Command)]) {
        self.name(name);
        let mut x = self.x + VALUES;
        for (label, command) in all {
            let width = self.p.width(label, 14.0);
            if x + width > self.x + self.width {
                x = self.x + VALUES;
                self.y += 30.0;
            }
            self.word(label, x, self.y, false);
            self.hits.push((Rect::new(x - 9.0, self.y, width + 18.0, 30.0), Action::Command(*command)));
            x += width + 18.0;
        }
        self.y += ROW;
    }

    /// Kotak ketikan: tulisannya dan garis penunjuk di ujungnya.
    fn typed(&mut self, text: &str, x: f32, limit: f32) {
        self.p.text_in(text, x, self.y + 7.0, limit, 14.0, Font::Kaku, Weight::Normal, self.colors.ink);
        let width = self.p.fonts_width(text, Font::Kaku, Weight::Normal, 14.0).min(limit);
        self.p.fill(Rect::new(x + width + 1.0, self.y + 7.0, 1.5, 17.0), 0.0, self.colors.accent, 1.0);
        self.p.fill(Rect::new(x, self.y + 28.0, limit, 1.0), 0.0, self.colors.line, 1.0);
    }

    /// Tampilan yang disimpan pengguna.
    fn favorites(&mut self, settings: &Settings) {
        self.name("Favorit");
        let (all, typing) = (self.favorites, self.typing);
        let left = self.x + VALUES;
        let mut x = left;
        let mut active = None;
        for (i, favorite) in all.iter().enumerate() {
            if let Some((Field::Favorite(at), text)) = typing.filter(|typing| typing.0 == Field::Favorite(i)) {
                if x > left {
                    self.y += 31.0;
                }
                if text.is_empty() {
                    // Nama sementaranya dipakai kalau tidak mengetik apa-apa
                    self.p.text(&favorite.name, left + 6.0, self.y + 7.0, 14.0, Font::Kaku, Weight::Normal, self.colors.soft);
                }
                self.typed(text, left, self.width - VALUES);
                (x, active) = (self.x + self.width, Some(*at));
                continue;
            }
            let width = self.p.fonts_width(&favorite.name, Font::Kaku, Weight::Normal, 14.0).min(self.width - VALUES);
            if x + width > self.x + self.width {
                x = left;
                self.y += 30.0;
            }
            let on = favorite.is_active(settings);
            let color = self.tone(on);
            self.p.text_in(&favorite.name, x, self.y + 7.0, width + 1.0, 14.0, Font::Kaku, Weight::Normal, color);
            if on {
                self.p.fill(Rect::new(x, self.y + 27.0, width, 1.5), 0.0, color, 1.0);
                active = Some(i);
            }
            self.hits.push((Rect::new(x - 9.0, self.y, width + 18.0, 30.0), Action::Command(Command::UseFavorite(i))));
            x += width + 18.0;
        }
        if !all.is_empty() {
            self.y += ROW - 3.0;
        }
        match active {
            Some(i) => self.commands("", &[("Ganti nama", Command::RenameFavorite(i)), ("Hapus", Command::RemoveFavorite(i))]),
            None => self.commands("", &[("Simpan tampilan sekarang", Command::SaveFavorite)]),
        }
        self.rule();
    }

    /// Lirik dari pengguna sendiri untuk lagu yang sedang diputar.
    fn own_lyrics(&mut self, view: &View, has_song: bool) {
        if !has_song {
            self.name("Lirik sendiri");
            self.y += self.p.paragraph("Putar satu lagu dulu. Sesudah itu liriknya bisa Anda isi sendiri di sini.", self.x + VALUES, self.y + 7.0, self.width - VALUES, 13.0, self.colors.soft) + 16.0;
            return;
        }
        let mut all = vec![("Pilih berkas .lrc", Command::ChooseLyrics), ("Tempel teks lirik", Command::PasteLyrics)];
        if !view.plain.is_empty() {
            all.insert(0, ("Ketuk lirik dari LRCLIB", Command::SyncPlain));
        }
        if view.status == Status::Own {
            all.push(("Hapus lirik ini", Command::RemoveLyrics));
        }
        self.commands("Lirik sendiri", &all);
        let about = if view.plain.is_empty() { "Salin dulu teks liriknya, lalu tekan Tempel. Waktunya diisi dengan mengetuk spasi mengikuti lagu." } else { "Lirik lagu ini sudah ada, tetapi belum punya waktu. Ketuk spasi mengikuti lagunya supaya sinkron." };
        self.y += self.p.paragraph(about, self.x + VALUES, self.y, self.width - VALUES, 12.0, self.colors.soft) + 8.0;
    }

    /// Memberi waktu pada setiap baris dengan mengetuk spasi.
    fn taps(&mut self, tap: &Tap, view: &View) {
        self.y -= HEADER - 24.0;
        self.p.text(t("Ketuk mengikuti lagunya"), self.x, self.y, 23.0, Font::Mincho, Weight::Medium, self.colors.ink);
        self.y += 40.0;
        let at = tap.times.len();
        let help = if tap.is_done() { "Semua baris sudah punya waktu. Tekan Simpan, lalu putar lagunya dari awal." } else { "Putar lagunya dari awal. Tekan spasi tepat saat baris yang berwarna mulai dinyanyikan." };
        self.y += self.p.paragraph(help, self.x, self.y, self.width, 14.0, self.colors.soft) + 14.0;
        self.p.fill(Rect::new(self.x, self.y, self.width, 2.0), 0.0, self.colors.line, 1.0);
        self.p.fill(Rect::new(self.x, self.y, self.width * at as f32 / tap.lines.len() as f32, 2.0), 0.0, self.colors.accent, 1.0);
        self.y += 22.0;
        for i in at.saturating_sub(3)..(at + 6).min(tap.lines.len()) {
            let now = i == at;
            let time = tap.times.get(i).map_or(String::new(), |time| format!("{}:{:04.1}", (time / 60.0) as u32, time % 60.0));
            self.p.text(&time, self.x, self.y + if now { 5.0 } else { 2.0 }, 13.0, Font::Kaku, Weight::Normal, self.colors.soft);
            let (size, color) = if now { (21.0, self.colors.accent) } else if i < at { (15.0, self.colors.soft) } else { (15.0, self.colors.ink) };
            self.p.text_in(&tap.lines[i], self.x + 62.0, self.y, self.width - 62.0, size, Font::Kaku, if now { Weight::Bold } else { Weight::Normal }, color);
            self.y += if now { 40.0 } else { 30.0 };
        }
        self.y += 10.0;
        self.rule();
        let mut all = Vec::new();
        if !tap.is_done() {
            all.push(("Ketuk (spasi)", Command::TapLine));
        }
        if at > 0 {
            all.push(("Mundur satu", Command::UndoTap));
            all.push(("Simpan", Command::SaveTaps));
        }
        all.push(("Batal", Command::CancelTaps));
        let mut x = self.x;
        for (i, (label, command)) in all.into_iter().enumerate() {
            let width = self.word(label, x, self.y, i == 0);
            self.hits.push((Rect::new(x - 9.0, self.y, width + 18.0, 34.0), Action::Command(command)));
            x += width + 26.0;
        }
        self.y += ROW + 6.0;
        if !view.playing {
            self.y += self.p.paragraph("Lagunya sedang berhenti. Putar dulu di pemutarnya.", self.x, self.y, self.width, 13.0, self.colors.soft);
        }
    }

    /// Koleksi lagu milik pengguna dan daftar putarnya.
    #[allow(clippy::too_many_arguments)]
    fn shelf(&mut self, settings: &Settings, view: &View, tunes: &[Tune], lists: &[(String, usize)], list: Option<usize>, all: usize, search: &str, news: &str) {
        self.commands("Tambah", &[("Lagu", Command::AddSongs), ("Satu folder", Command::AddFolder), ("Playlist", Command::ImportPlaylist)]);
        if all == 0 && lists.is_empty() {
            self.y += 6.0;
            self.topic("Lagu Anda, tanpa internet", "Tambahkan berkas musik yang sudah Anda punya: MP3, M4A, FLAC, atau WAV. Bisa juga ditarik ke jendela ini. Utakaze memutarnya langsung dari tempatnya, dan liriknya disimpan supaya tetap tampil saat offline.");
            self.topic("Playlist dari Spotify", "Di halaman akun Spotify, buka Pengaturan privasi, lalu minta unduhan data Anda. Pilih Playlist1.json dari unduhan itu di sini. Yang masuk hanya daftar judulnya, karena Spotify mengunci berkas lagunya. Judul yang berkasnya Anda punya langsung bisa diputar.");
            self.topic("Playlist lain", "Berkas M3U, CSV, dan teks berisi Penyanyi - Judul juga bisa dibaca.");
            return self.told(news);
        }
        self.told(news);
        let count = |count: usize| format!("{count} {}", t("lagu"));
        let shown = list.and_then(|i| lists.get(i)).map_or_else(|| format!("{} ({})", t("Semua lagu"), count(all)), |(name, songs)| format!("{name} ({})", count(*songs)));
        if self.select("Daftar", &shown, None) {
            let rows = std::iter::once((None, t("Semua lagu").to_string(), all)).chain(lists.iter().enumerate().map(|(i, (name, songs))| (Some(i), name.clone(), *songs)));
            for (i, name, songs) in rows {
                let color = self.tone(list == i);
                self.p.text_in(&name, self.x + VALUES, self.y + 7.0, self.width - VALUES - 80.0, 14.0, Font::Kaku, Weight::Normal, color);
                let songs = count(songs);
                let width = self.p.fonts_width(&songs, Font::Kaku, Weight::Normal, 12.0);
                self.p.text(&songs, self.x + self.width - width, self.y + 8.0, 12.0, Font::Kaku, Weight::Normal, self.colors.soft);
                self.hits.push((Rect::new(self.x + VALUES - 8.0, self.y, self.width - VALUES + 8.0, 30.0), Action::Command(Command::OpenList(i))));
                self.y += 30.0;
            }
            self.y += 6.0;
        }
        self.name("Cari");
        let typing = self.typing.is_some_and(|typing| typing.0 == Field::Search);
        if typing {
            self.typed(search, self.x + VALUES, self.width - VALUES - 60.0);
        } else {
            let color = if search.is_empty() { self.tone(false) } else { self.colors.accent };
            self.p.text_in(if search.is_empty() { t("Judul atau penyanyi") } else { search }, self.x + VALUES, self.y + 7.0, self.width - VALUES - 60.0, 14.0, Font::Kaku, Weight::Normal, color);
        }
        self.hits.push((Rect::new(self.x + VALUES - 8.0, self.y, self.width - VALUES - 60.0, 31.0), Action::Command(Command::Search)));
        if !search.is_empty() {
            let width = self.p.width("Hapus", 14.0);
            self.word("Hapus", self.x + self.width - width, self.y, false);
            self.hits.push((Rect::new(self.x + self.width - width - 8.0, self.y, width + 8.0, 31.0), Action::Command(Command::ClearSearch)));
        }
        self.y += ROW + 2.0;
        self.switch("Acak", settings.shuffle, |s| s.shuffle = !s.shuffle);
        self.options("Ulangi", Repeat::ALL, settings.repeat, Repeat::label, |s, v| s.repeat = v);
        self.slider("Volume", settings.volume, (0.0, 100.0, 1.0), "%", |s, v| s.volume = v);
        self.rule();
        let missing = tunes.iter().filter(|tune| tune.file.is_empty()).count();
        if missing > 0 {
            let text = format!("{missing} {}", t("lagu belum ada berkasnya. Tambahkan berkasnya kalau Anda punya, dan daftarnya terisi sendiri."));
            self.y += self.p.paragraph(&text, self.x, self.y, self.width, 12.0, self.colors.soft) + 8.0;
        }
        if tunes.is_empty() {
            self.y += self.p.paragraph("Tidak ada lagu yang cocok.", self.x, self.y, self.width, 13.0, self.colors.soft) + 8.0;
        }
        for (i, tune) in tunes.iter().enumerate() {
            // Daftarnya bisa ribuan, jadi yang tidak terlihat dilewati
            if self.y > -46.0 && self.y < self.height {
                let playing = !tune.file.is_empty() && tune.file == view.file;
                let removable = list.is_none();
                let hovered = self.hovered == Some(self.hits.len()) || removable && self.hovered == Some(self.hits.len() + 1);
                let color = if tune.file.is_empty() { self.colors.soft } else if playing { self.colors.accent } else { self.colors.ink };
                let limit = self.width - if removable { 62.0 } else { 0.0 };
                if hovered && !tune.file.is_empty() {
                    self.p.fill(Rect::new(self.x - 12.0, self.y, 2.0, 38.0), 0.0, self.colors.accent, 1.0);
                }
                self.p.text_in(&tune.title, self.x, self.y + 2.0, limit, 14.5, Font::Kaku, if playing { Weight::Medium } else { Weight::Normal }, color);
                let artist = if tune.file.is_empty() { format!("{}{}{}", tune.artist, if tune.artist.is_empty() { "" } else { ", " }, t("belum ada berkasnya")) } else { tune.artist.clone() };
                self.p.text_in(&artist, self.x, self.y + 21.0, limit, 12.0, Font::Kaku, Weight::Normal, self.colors.soft);
                if removable {
                    // Didaftarkan lebih dulu, supaya menang atas barisnya
                    let width = self.p.width("Hapus", 12.0);
                    if hovered {
                        self.p.label("Hapus", self.x + self.width - width, self.y + 12.0, 12.0, self.colors.soft);
                    }
                    self.hits.push((Rect::new(self.x + self.width - width - 8.0, self.y, width + 8.0, 42.0), Action::Command(Command::RemoveTune(i))));
                }
                self.hits.push((Rect::new(self.x - 8.0, self.y, self.width + 8.0, 43.0), Action::Command(Command::PlayTune(i))));
            }
            self.y += 44.0;
        }
        self.y += 6.0;
        match list {
            Some(i) => self.link_to("Hapus playlist ini dari koleksi", Command::RemoveList(i)),
            None => self.hint_left("Menghapus dari koleksi tidak menghapus berkasnya di komputer."),
        }
    }

    fn told(&mut self, news: &str) {
        if !news.is_empty() {
            self.y += self.p.paragraph(news, self.x + VALUES, self.y, self.width - VALUES, 13.0, self.colors.accent) + 10.0;
        }
    }

    fn hint_left(&mut self, text: &str) {
        self.y += self.p.paragraph(text, self.x, self.y, self.width, 12.0, self.colors.soft) + 6.0;
    }

    /// Halaman Kamera: pilihan kamera dan penataan lirik di sekitar orang.
    fn camera(&mut self, settings: &Settings, view: &View) {
        let chosen = view.cameras.iter().find(|(id, _)| *id == settings.camera).map(|(_, name)| name.as_str());
        if self.select("Kamera", chosen.unwrap_or(if settings.camera.is_empty() { "Otomatis" } else { "Tidak terhubung" }), None) {
            let automatic = (String::new(), t("Otomatis").to_string());
            for (id, name) in std::iter::once(&automatic).chain(&view.cameras) {
                let active = settings.camera == *id;
                let color = self.tone(active);
                self.p.text_in(name, self.x + VALUES, self.y + 7.0, self.width - VALUES, 14.0, Font::Kaku, Weight::Normal, color);
                let id = id.clone();
                self.edit(Rect::new(self.x + VALUES - 8.0, self.y, self.width - VALUES + 8.0, 31.0), move |s| s.camera = id.clone());
                self.y += 31.0;
            }
            self.y += 6.0;
        }
        self.y += self.p.paragraph(view.camera.message(), self.x + VALUES, self.y + 1.0, self.width - VALUES, 12.0, self.colors.soft) + 6.0;
        self.options("Bentuk", Shape::ALL, settings.shape, Shape::label, |s, v| s.shape = v);
        if settings.shape == Shape::Tall {
            self.hint("Siap untuk TikTok, Reels, dan Shorts.");
        }
        self.switch("Cermin", settings.mirror, |s| s.mirror = !s.mirror);
        self.slider("Zoom", settings.camera_zoom, (1.0, 4.0, 0.1), "x", |s, v| s.camera_zoom = v);
        self.rule();
        self.favorites(settings);
        self.folded("Efek", Effect::ALL, settings.effect, Effect::label, |s, v| s.effect = v);
        self.hint(match settings.effect {
            Effect::Off => "Lirik memakai mode di halaman Tampilan.",
            Effect::Ring => "Lirik berputar mengelilingi badan.",
            Effect::Halo => "Lingkaran kecil di atas kepala.",
            Effect::Spiral => "Pita lirik melilit dari bawah ke atas.",
            Effect::Burst => "Setiap kata melesat keluar dari balik badan.",
            Effect::Wall => "Lirik besar memenuhi latar di belakang.",
            Effect::Globe => "Kata-kata berputar di permukaan bola.",
            Effect::Atom => "Tiga lingkaran miring yang saling menyilang.",
            Effect::Tornado => "Kata berputar naik dan makin melebar.",
            Effect::Warp => "Kata datang dari kejauhan, lalu melesat melewati Anda.",
            Effect::Chat => "Lirik diketik di gelembung obrolan di dekat kepala.",
            Effect::Thought => "Lirik muncul di awan, seperti sedang dibayangkan.",
            Effect::Rain => "Kata jatuh, lalu mendarat di kepala dan bahu.",
            Effect::Wings => "Kata menjadi sayap yang mengepak mengikuti beat.",
            Effect::Drama => "Judul film lawas dengan sorot lampu dan kelopak bunga.",
            Effect::Tape => "Lirik berjalan di pita yang melintang di depan dan belakang.",
            Effect::Balloons => "Setiap kata menjadi balon yang talinya Anda pegang.",
            Effect::Constellation => "Kata menjadi bintang yang tersambung di atas kepala.",
            Effect::Game => "Wajah dibidik, dan kata menghantam layar.",
            Effect::Neon => "Lampu neon di dinding yang menyala kata demi kata.",
            Effect::Echo => "Kata besar yang garis luarnya menggema di belakang.",
        });
        if settings.effect == Effect::Off {
            self.options("Letak lirik", Person::ALL, settings.person, Person::label, |s, v| s.person = v);
            self.hint(match settings.person {
                Person::Around => "Mencari tempat kosong di sekitar orang.",
                Person::Behind => "Lirik mengintip dari belakang orang.",
                Person::Front => "Selalu di depan, tanpa menghindari orang.",
            });
        } else if !matches!(settings.effect, Effect::Game | Effect::Neon | Effect::Echo) {
            self.hint("Cara katanya muncul mengikuti Animasi di halaman Gerak.");
        }
        if matches!(settings.effect, Effect::Ring | Effect::Halo | Effect::Spiral | Effect::Wall | Effect::Chat | Effect::Thought | Effect::Drama | Effect::Constellation) {
            self.switch("Muncul per kata", settings.word_by_word, |s| s.word_by_word = !s.word_by_word);
        }
        self.rule();
        self.folded("Gerakan kamera", Move::ALL, settings.camera_move, Move::label, |s, v| s.camera_move = v);
        self.hint(match settings.camera_move {
            Move::Off => "Kameranya diam.",
            Move::Punch => "Kamera menerjang ke wajah di setiap beat.",
            Move::Shake => "Kamera terguncang seperti di konser.",
            Move::Swing => "Kamera miring ke kiri dan kanan bergantian.",
            Move::Push => "Kamera mendekat pelan di setiap baris.",
            Move::Spin => "Gambar berputar penuh saat barisnya berganti.",
            Move::Whip => "Kamera menyapu ke samping saat barisnya berganti.",
            Move::Glitch => "Warna terpisah dan gambar terpotong di setiap beat.",
            Move::Trail => "Bayangan gambar membesar keluar di setiap beat.",
        });
        if settings.camera_move != Move::Off {
            self.slider("Kekuatan gerakan", settings.move_power, (10.0, 100.0, 1.0), "%", |s, v| s.move_power = v);
            if matches!(settings.camera_move, Move::Spin | Move::Whip) {
                self.hint("Makin kuat, makin sering.");
            }
        }
        self.rule();
        self.folded("Filter", Filter::ALL, settings.filter, Filter::label, |s, v| s.filter = v);
        if settings.filter != Filter::Off {
            self.slider("Kekuatan filter", settings.filter_amount, (0.0, 100.0, 1.0), "%", |s, v| s.filter_amount = v);
        }
        let percent = (-100.0, 100.0, 1.0);
        let changed = |values: &[f32]| if values.iter().any(|v| *v != 0.0) { "Diubah" } else { "Asli" };
        if self.select("Cahaya", changed(&[settings.exposure, settings.contrast, settings.highlights, settings.shadows, settings.warmth, settings.tint, settings.saturation, settings.vignette]), None) {
            self.slider("Terang", settings.exposure, percent, "", |s, v| s.exposure = v);
            self.slider("Kontras", settings.contrast, percent, "", |s, v| s.contrast = v);
            self.slider("Sorotan terang", settings.highlights, percent, "", |s, v| s.highlights = v);
            self.slider("Bayangan", settings.shadows, percent, "", |s, v| s.shadows = v);
            self.slider("Suhu warna", settings.warmth, percent, "", |s, v| s.warmth = v);
            self.slider("Hijau ke ungu", settings.tint, percent, "", |s, v| s.tint = v);
            self.slider("Kepekatan", settings.saturation, percent, "", |s, v| s.saturation = v);
            self.slider("Pinggir gelap", settings.vignette, (0.0, 100.0, 1.0), "", |s, v| s.vignette = v);
        }
        if self.select("Color grading", changed(&[settings.shadow_color, settings.middle_color, settings.light_color]), None) {
            self.hue("Bagian gelap", settings.shadow_hue, settings.shadow_color, |s, v| s.shadow_hue = v, |s, v| s.shadow_color = v);
            self.hue("Bagian tengah", settings.middle_hue, settings.middle_color, |s, v| s.middle_hue = v, |s, v| s.middle_color = v);
            self.hue("Bagian terang", settings.light_hue, settings.light_color, |s, v| s.light_hue = v, |s, v| s.light_color = v);
        }
        if crate::look::Grade::of(settings) != Default::default() {
            self.link("Kembalikan cahaya dan warna", |s| s.reset_grade());
        }
        self.options("Kenali orang", Cutout::ALL, settings.cutout, Cutout::label, |s, v| {
            // Latar hijaunya langsung diganti, supaya tidak terlihat hijau di Discord
            match (v, s.backdrop) {
                (Cutout::Green, Backdrop::Plain) => s.backdrop = Backdrop::Theme,
                (Cutout::Auto, Backdrop::Theme) if s.cutout == Cutout::Green => s.backdrop = Backdrop::Plain,
                _ => {}
            }
            s.cutout = v;
        });
        if settings.cutout == Cutout::Green {
            self.hint("Untuk avatar atau kain hijau di belakang Anda.");
        }
        self.options("Latar", Backdrop::ALL, settings.backdrop, Backdrop::label, |s, v| s.backdrop = v);
        if settings.backdrop == Backdrop::Blur {
            self.slider("Kekuatan kabur", settings.blur, (0.0, 100.0, 1.0), "%", |s, v| s.blur = v);
        }
        self.slider("Gelapkan latar", settings.dim, (0.0, 80.0, 1.0), "%", |s, v| s.dim = v);
        self.rule();
        self.outfits(settings);
        self.folded("Kepala", Hat::ALL, settings.hat, Hat::label, |s, v| s.hat = v);
        self.folded("Kacamata", Glasses::ALL, settings.glasses, Glasses::label, |s, v| s.glasses = v);
        self.folded("Hiasan wajah", Extra::ALL, settings.extra, Extra::label, |s, v| s.extra = v);
        self.rule();
        self.folded("Bingkai", Frame::ALL, settings.frame, Frame::label, |s, v| s.frame = v);
        self.folded("Stiker", Scraps::ALL, settings.scraps, Scraps::label, |s, v| s.scraps = v);
        self.folded("Kolase", Collage::ALL, settings.collage, Collage::label, |s, v| s.collage = v);
        if settings.frame != Frame::Off || settings.collage != Collage::Off {
            self.folded("Warna kertas", Tone::ALL, settings.tone, Tone::label, |s, v| s.tone = v);
        }
        if settings.collage != Collage::Off {
            self.hint("Tekan tombol foto sekali. Setiap foto diambil bergantian, lalu digabung sendiri.");
        }
        self.link_to("Edit foto dan video", Command::OpenEditor);
        self.hint("Terbuka di browser. Fotonya tetap di komputer Anda.");
        self.rule();
        self.topic("Kamera virtual", match view.sharing {
            Sharing::Missing => "Tampil sebagai kamera di Discord, Zoom, OBS, dan aplikasi lain. Cukup dipasang sekali, dan Windows akan meminta izin Anda.",
            Sharing::Ready => "Sudah terpasang. Pilih kamera Utakaze Camera di Discord atau aplikasi lain, dan biarkan aplikasi ini tetap terbuka.",
            Sharing::Used => "Sedang dilihat aplikasi lain.",
        });
        if view.sharing == Sharing::Missing {
            self.link_to("Pasang kamera virtual", Command::ShareCamera);
        } else {
            self.link_to("Lepas kamera virtual", Command::UnshareCamera);
        }
        self.rule();
        self.link_to("Ambil foto", Command::Photo);
        self.link_to(if view.recording { "Berhenti merekam" } else { "Mulai merekam video" }, Command::Record);
        self.link_to("Buka folder foto dan video", Command::OpenAlbum);
        self.options("Kualitas", Quality::ALL, settings.quality, Quality::label, |s, v| s.quality = v);
        self.hint(match settings.quality {
            Quality::Light => "Pas seukuran jendela, paling ringan.",
            Quality::Hd => match settings.shape { Shape::Wide => "1280 x 720 piksel.", Shape::Tall => "720 x 1280 piksel.", Shape::Square => "720 x 720 piksel." },
            Quality::Full => match settings.shape { Shape::Wide => "1920 x 1080 piksel, untuk komputer yang kuat.", Shape::Tall => "1080 x 1920 piksel, untuk komputer yang kuat.", Shape::Square => "1080 x 1080 piksel, untuk komputer yang kuat." },
        });
        self.options("Hitung mundur", Timer::ALL, settings.timer, Timer::label, |s, v| s.timer = v);
        self.options("Suara video", Sound::ALL, settings.sound, Sound::label, |s, v| s.sound = v);
        self.rule();
        self.switch("Selalu di atas", settings.camera_on_top, |s| s.camera_on_top = !s.camera_on_top);
        self.y += 10.0;
        self.topic("Privasi", CAMERA_PRIVACY);
        self.topic("Tombol di jendela kamera", CAMERA_KEYS);
    }

    /// Tutorial untuk orang yang baru pertama kali membuka Utakaze.
    fn tutorial(&mut self, step: usize, settings: &Settings, view: &View, camera: bool) {
        self.y -= HEADER - 24.0;
        let title = ["Selamat datang", "Sambungkan musik Anda", "Lirik mau tampil seperti apa?", "Pilih gerakannya", "Sebelum mulai", "Tambahkan pintasan ke desktop?", "Tidak apa-apa"][step.min(NOTE)];
        self.p.text(t(title), self.x, self.y, 23.0, Font::Mincho, Weight::Medium, self.colors.ink);
        // Kemajuan: satu ruas garis untuk setiap langkah
        let part = (self.width - 8.0 * (STEPS - 1) as f32) / STEPS as f32;
        for i in 0..STEPS {
            let (x, filled) = (self.x + i as f32 * (part + 8.0), (self.progress + 1.0 - i as f32).clamp(0.0, 1.0));
            self.p.fill(Rect::new(x, self.y + 44.0, part, 2.0), 0.0, self.colors.line, 1.0);
            if filled > 0.01 {
                self.p.fill(Rect::new(x, self.y + 44.0, part * filled, 2.0), 0.0, self.colors.accent, 1.0);
            }
        }
        self.y += 70.0;
        let ink = self.colors.ink;
        match step {
            0 => {
                self.options("Bahasa", Language::ALL, settings.language, Language::label, |s, v| s.language = v);
                self.y += 10.0;
                let camera_text = ["Utakaze Camera menampilkan lirik lagu yang sedang Anda putar di gambar kamera, mengikuti nyanyiannya.", CAMERA_PRIVACY];
                for text in if camera { camera_text } else { ["Utakaze menampilkan lirik lagu yang sedang Anda putar, langsung di atas desktop dan mengikuti nyanyiannya.", "Lirik tidak menghalangi klik, jadi Anda tetap bisa bekerja atau bermain seperti biasa."] } {
                    self.y += self.p.paragraph(text, self.x, self.y, self.width, 15.0, ink) + 12.0;
                }
            }
            1 => {
                let mut x = self.x;
                for source in [Source::Spotify, Source::YouTube, Source::Auto, Source::Demo] {
                    let width = self.word(source.label(), x, self.y, settings.source == source);
                    self.edit(Rect::new(x - 9.0, self.y, width + 18.0, 30.0), move |s| s.source = source);
                    x += width + 22.0;
                }
                self.y += 50.0;
                let text = match settings.source {
                    Source::Spotify => "Buka aplikasi Spotify di komputer ini, lalu putar satu lagu. Tidak perlu login di sini.",
                    Source::YouTube => "Buka music.youtube.com di Chrome, Edge, atau Firefox, lalu putar satu lagu. Jeda dulu video di tab lain.",
                    Source::Auto => "Putar satu lagu di Spotify, browser, atau pemutar lain. Spotify didahulukan kalau ada dua yang berputar.",
                    Source::Demo => "Tidak perlu memutar apa pun. Lagu contoh ini tidak bersuara, hanya untuk melihat liriknya.",
                };
                self.y += self.p.paragraph(text, self.x, self.y, self.width, 15.0, ink) + 18.0;
                self.rule();
                self.y += 6.0;
                if view.title.is_empty() {
                    self.y += self.p.paragraph("Belum terbaca. Putar satu lagu, lalu tunggu sebentar.", self.x, self.y, self.width, 14.0, self.colors.soft);
                } else {
                    self.p.label("Terbaca", self.x, self.y, 14.0, self.colors.accent);
                    let title = if view.artist.is_empty() { view.title.clone() } else { format!("{}, {}", view.title, view.artist) };
                    self.p.text_in(&title, self.x + 76.0, self.y, self.width - 76.0, 14.0, Font::Kaku, Weight::Normal, ink);
                    self.y += 24.0;
                    self.p.text_in(&status_text(view), self.x + 76.0, self.y, self.width - 76.0, 13.0, Font::Kaku, Weight::Normal, self.colors.soft);
                    self.y += 22.0;
                }
            }
            2 => self.list(Mode::ALL.iter().map(|&mode| {
                let about = match mode {
                    Mode::Scatter => "Potongan lirik melayang di sekitar layar.",
                    Mode::Floating => "Satu baris penuh, dengan baris sebelum dan sesudahnya.",
                    Mode::Cinematic => "Teks besar yang menyala kata demi kata, seperti di film.",
                    Mode::Compact => "Panel kecil yang tidak banyak memakan tempat.",
                    Mode::Single => "Satu kata di tengah layar, berganti mengikuti lagu.",
                };
                (mode.label(), about, settings.mode == mode, Box::new(move |s: &mut Settings| s.mode = mode) as Edit)
            }), 116.0),
            3 => {
                self.list(ANIMATIONS.iter().take(10).map(|preset| (preset.name, preset.about, preset.is_active(settings), Box::new(move |s: &mut Settings| preset.apply(s)) as Edit)), 116.0);
                self.y += 6.0;
                self.y += self.p.paragraph("Semua bisa diatur lebih rinci nanti di halaman Gerak.", self.x, self.y, self.width, 13.0, self.colors.soft);
            }
            4 if camera => {
                self.topic("Letak lirik", "Utakaze mengenali Anda di kamera, lalu menaruh lirik di tempat yang kosong. Bisa juga di belakang Anda. Pilih di halaman Kamera.");
                self.topic("Foto dan video", "Gerakkan mouse di jendela kamera, lalu tekan tombol putih untuk foto atau tombol merah untuk video. Hasilnya ada di folder Gambar, di dalam folder Utakaze Camera.");
                self.topic("Filter dan aksesori", "Di halaman Kamera ada filter warna, latar kabur, topi, kacamata, dan hiasan wajah. Panah kiri dan kanan di jendela kamera mengganti filter.");
                self.topic("Privasi", CAMERA_PRIVACY);
            }
            4 => {
                self.topic("Menutup jendela ini", "Lirik tetap berjalan. Buka lagi lewat ikon Utakaze di dekat jam Windows. Untuk berhenti, tekan Keluar.");
                self.topic("Tombol cepat", "Ctrl+Alt+L menyembunyikan lirik. Ctrl+Alt+M menggeser letaknya, kecuali di mode Menyebar.");
                self.topic("Lirik terlambat atau terlalu cepat", "Terlambat: tekan Ctrl+Alt+titik. Terlalu cepat: tekan Ctrl+Alt+koma. Tekan beberapa kali sampai pas.");
                self.topic("Butuh bantuan?", "Jawaban singkat dan tutorial ini ada di halaman Panduan.");
            }
            NOTE => {
                self.y += self.p.paragraph("Pintasan bisa ditambahkan kapan saja. Buka halaman Panduan, lalu tekan Buat pintasan di desktop.", self.x, self.y, self.width, 15.0, ink) + 12.0;
            }
            _ => {
                self.y += self.p.paragraph("Dengan pintasan, Utakaze bisa dibuka langsung dari desktop, tanpa mencari filenya lagi.", self.x, self.y, self.width, 15.0, ink) + 12.0;
                self.y += self.p.paragraph("Kalau file aplikasinya nanti dipindahkan, buat pintasannya sekali lagi dari halaman Panduan.", self.x, self.y, self.width, 13.0, self.colors.soft);
            }
        }

        self.y += 20.0;
        self.rule();
        let mut buttons = match step {
            NOTE => vec![("Mulai pakai Utakaze", Action::Step(DONE), true)],
            _ if step + 1 == STEPS => vec![("Ya, tambahkan", Action::Command(Command::AddShortcut), true), ("Tidak, nanti saja", Action::Step(NOTE), false)],
            _ => vec![("Lanjut", Action::Step(step + 1), true)],
        };
        if step > 0 {
            buttons.push(("Kembali", Action::Step(step - 1), false));
        }
        if step + 1 < STEPS {
            buttons.push(("Lewati tutorial", Action::Step(DONE), false));
        }
        let mut x = self.x;
        for (label, action, main) in buttons {
            let width = self.word(label, x, self.y, main);
            self.hits.push((Rect::new(x - 9.0, self.y, width + 18.0, 34.0), action));
            x += width + 26.0;
        }
        self.y += ROW;
    }

    /// Baris yang menampilkan pilihan sekarang. Ditekan untuk membuka daftarnya.
    /// Mengembalikan true jika daftarnya sedang terbuka.
    fn select(&mut self, name: &'static str, value: &str, colors: Option<(Color, Color)>) -> bool {
        self.name(name);
        let open = self.open == Some(name);
        let tone = self.tone(false);
        let mut x = self.x + VALUES;
        if let Some((text, highlight)) = colors {
            self.p.swatch(x, self.y + 9.0, text, highlight);
            x += 22.0;
        }
        let button = if open { "Tutup" } else { "Ganti" };
        let right = self.x + self.width - self.p.width(button, 14.0);
        self.p.text_in(t(value), x, self.y + 7.0, right - x - 16.0, 14.0, Font::Kaku, Weight::Normal, self.colors.accent);
        self.p.label(button, right, self.y + 7.0, 14.0, tone);
        self.hits.push((Rect::new(self.x, self.y, self.width, 32.0), Action::Fold(name)));
        self.y += ROW;
        open
    }

    /// Sama seperti `options`, tetapi daftarnya tertutup sampai ditekan.
    fn folded<T: Copy + PartialEq + 'static>(&mut self, name: &'static str, all: &'static [T], current: T, label: fn(T) -> &'static str, set: fn(&mut Settings, T)) {
        if self.select(name, label(current), None) {
            self.options("", all, current, label, set);
        }
    }

    fn options<T: Copy + PartialEq + 'static>(&mut self, name: &str, all: &'static [T], current: T, label: fn(T) -> &'static str, set: fn(&mut Settings, T)) {
        self.name(name);
        let mut x = self.x + VALUES;
        for &value in all {
            let width = self.p.width(label(value), 14.0);
            if x + width > self.x + self.width {
                x = self.x + VALUES;
                self.y += 30.0;
            }
            self.word(label(value), x, self.y, value == current);
            self.edit(Rect::new(x - 9.0, self.y, width + 18.0, 30.0), move |s| set(s, value));
            x += width + 18.0;
        }
        self.y += ROW + 2.0;
    }

    /// Topi, kacamata, dan hiasan wajah yang serasi, dipasang dengan satu klik.
    fn outfits(&mut self, settings: &Settings) {
        self.name("Setelan");
        let mut x = self.x + VALUES;
        for (name, hat, glasses, extra) in crate::presets::OUTFITS {
            let width = self.p.width(t(name), 14.0);
            if x + width > self.x + self.width {
                x = self.x + VALUES;
                self.y += 30.0;
            }
            self.word(name, x, self.y, (settings.hat, settings.glasses, settings.extra) == (*hat, *glasses, *extra));
            self.edit(Rect::new(x - 9.0, self.y, width + 18.0, 30.0), move |s| (s.hat, s.glasses, s.extra) = (*hat, *glasses, *extra));
            x += width + 18.0;
        }
        self.y += ROW + 2.0;
    }

    /// Setiap nama ditulis dengan fontnya sendiri.
    fn fonts(&mut self, settings: &Settings, own: &[String]) {
        let own_name = settings.own_font.rsplit_once('.').map_or(settings.own_font.as_str(), |(name, _)| name);
        if !self.select("Font", if settings.font == Font::Own { own_name } else { settings.font.label() }, None) {
            return;
        }
        let mut x = self.x + VALUES;
        for &font in Font::ALL.iter().filter(|font| **font != Font::Own) {
            let active = settings.font == font;
            // Font piksel jauh lebih lebar dari yang lain
            let size = if font == Font::Pixel { 10.0 } else { 15.0 };
            let width = self.p.fonts_width(font.label(), font, Weight::Normal, size);
            if x + width > self.x + self.width {
                x = self.x + VALUES;
                self.y += 31.0;
            }
            let color = self.tone(active);
            self.p.text(font.label(), x, self.y + 7.0 + (15.0 - size) * 0.6, size, font, Weight::Normal, color);
            if active {
                self.p.fill(Rect::new(x, self.y + 28.0, width, 1.5), 0.0, color, 1.0);
            }
            self.edit(Rect::new(x - 8.0, self.y, width + 16.0, 31.0), move |s| s.font = font);
            x += width + 17.0;
        }
        self.y += ROW + 6.0;
        self.name("Font sendiri");
        for file in own {
            let label = file.rsplit_once('.').map_or(file.as_str(), |(name, _)| name);
            let active = settings.font == Font::Own && settings.own_font == *file;
            let color = self.tone(active);
            self.p.text_in(label, self.x + VALUES, self.y + 7.0, self.width - VALUES, 14.0, Font::Kaku, Weight::Normal, color);
            if active {
                let width = self.p.width(label, 14.0).min(self.width - VALUES);
                self.p.fill(Rect::new(self.x + VALUES, self.y + 27.0, width, 1.5), 0.0, color, 1.0);
            }
            let file = file.clone();
            self.edit(Rect::new(self.x + VALUES - 8.0, self.y, self.width - VALUES + 8.0, 30.0), move |s| (s.font, s.own_font) = (Font::Own, file.clone()));
            self.y += 30.0;
        }
        let mut x = self.x + VALUES;
        for (label, command) in [("Tambah font...", Command::AddFont), ("Buka foldernya", Command::OpenFontFolder)] {
            let width = self.word(label, x, self.y, false);
            self.hits.push((Rect::new(x - 8.0, self.y, width + 16.0, 30.0), Action::Command(command)));
            x += width + 20.0;
        }
        self.y += 32.0;
        self.hint("File .ttf atau .otf dari komputer Anda.");
        self.y += 8.0;
    }

    fn slider(&mut self, name: &str, value: f32, (min, max, step): (f32, f32, f32), unit: &str, set: fn(&mut Settings, f32)) {
        self.name(name);
        let area = Rect::new(self.x + VALUES - 8.0, self.y + 5.0, self.width - VALUES - 58.0, 24.0);
        self.p.track(area, (value - min) / (max - min), true, &self.colors);
        let shown = if step < 1.0 { format!("{value:.1}{}", t(unit)) } else { format!("{value:.0}{}", t(unit)) };
        let width = self.p.width(&shown, 14.0);
        self.p.label(&shown, self.x + self.width - width, self.y + 7.0, 14.0, self.colors.ink);
        self.hits.push((area, Action::Slider { min, max, step, set }));
        self.y += ROW;
    }

    /// Satu warna color grading: pilihan warnanya, lalu kekuatannya.
    fn hue(&mut self, name: &str, hue: f32, power: f32, set_hue: fn(&mut Settings, f32), set_power: fn(&mut Settings, f32)) {
        let part = |shift: f32| ((((hue / 60.0 + shift).rem_euclid(6.0) - 3.0).abs() - 1.0).clamp(0.0, 1.0) * 190.0 + 50.0) as u8;
        self.p.fill(Rect::new(self.x + VALUES - 34.0, self.y + 10.0, 18.0, 13.0), 0.0, Color(part(0.0), part(4.0), part(2.0)), 1.0);
        self.slider(name, hue, (0.0, 360.0, 1.0), "\u{b0}", set_hue);
        self.slider("", power, (0.0, 100.0, 1.0), "%", set_power);
    }

    fn switch(&mut self, name: &str, on: bool, toggle: fn(&mut Settings)) {
        self.name(name);
        let x = self.x + VALUES;
        let width = self.word("Nyala", x, self.y, on);
        self.word("Mati", x + width + 18.0, self.y, !on);
        self.edit(Rect::new(self.x, self.y, self.width, ROW), toggle);
        self.y += ROW;
    }

    fn color(&mut self, name: &str, color: Color, command: Command) {
        self.name(name);
        let area = Rect::new(self.x + VALUES, self.y, 130.0, 30.0);
        let tone = self.tone(false);
        self.p.fill(Rect::new(area.x, self.y + 9.0, 28.0, 14.0), 0.0, color, 1.0);
        self.p.label("Ganti", area.x + 40.0, self.y + 7.0, 14.0, tone);
        self.hits.push((area, Action::Command(command)));
        self.y += ROW;
    }

    fn updates(&mut self, now: &Update, automatic: bool) {
        self.rule();
        self.switch("Update otomatis", automatic, |s| s.updates = !s.updates);
        let text = match now {
            Update::Unknown => String::new(),
            Update::Checking => t("Memeriksa versi baru").into(),
            Update::Latest => t("Ini sudah versi terbaru.").into(),
            Update::Downloading(version) => format!("{} {version}", t("Mengunduh versi")),
            Update::Ready(version) => format!("{} {version}. {}", t("Sudah terpasang: versi"), t("Dipakai saat dibuka lagi.")),
            Update::Blocked(version) => format!("{} {version}. {}", t("Ada versi"), t("Foldernya tidak bisa ditulis, jadi unduh sendiri.")),
            Update::Failed => t("Versi baru tidak bisa diperiksa. Dicoba lagi nanti.").into(),
        };
        self.p.label(&format!("{} {}", t("Versi"), crate::update::VERSION), self.x, self.y + 7.0, 14.0, self.colors.soft);
        let height = self.p.paragraph(&text, self.x + VALUES, self.y + 7.0, self.width - VALUES, 13.0, self.colors.soft);
        self.y += (height + 12.0).max(ROW - 6.0);
        match now {
            Update::Checking | Update::Downloading(_) => {}
            Update::Ready(_) => self.link_to("Mulai ulang sekarang", Command::Restart),
            Update::Blocked(_) => self.link_to("Buka halaman unduhan", Command::OpenReleases),
            _ => self.link_to("Periksa pembaruan", Command::CheckUpdate),
        }
    }

    fn link(&mut self, text: &str, edit: fn(&mut Settings)) {
        self.link_with(text, Action::Edit(Box::new(edit)));
    }

    fn link_to(&mut self, text: &str, command: Command) {
        self.link_with(text, Action::Command(command));
    }

    fn link_with(&mut self, text: &str, action: Action) {
        self.y += 6.0;
        let color = self.tone(false);
        let width = self.p.width(text, 14.0);
        self.p.label(text, self.x, self.y + 7.0, 14.0, color);
        self.hits.push((Rect::new(self.x, self.y, width, 30.0), action));
        self.y += ROW;
    }

    fn themes(&mut self, settings: &Settings, images: &[Pixmap], (width, height): (f32, f32)) {
        for (i, theme) in THEMES.iter().enumerate() {
            let x = self.x + i as f32 * (width + 12.0);
            let active = settings.theme == theme.theme;
            self.p.image(&images[i], x, self.y);
            self.word(theme.theme.label(), x, self.y + height + 1.0, active);
            self.p.label(theme.about, x, self.y + height + 34.0, 12.0, self.colors.soft);
            self.edit(Rect::new(x, self.y, width, height + 52.0), move |s| (s.theme, s.text_color, s.highlight_color) = (theme.theme, theme.text, theme.highlight));
        }
        self.y += height + 68.0;
    }

    fn palettes(&mut self, settings: &Settings) {
        let current = COLORS.iter().find(|preset| settings.text_color == preset.text && settings.highlight_color == preset.highlight);
        if !self.select("Preset warna", current.map_or("Warna sendiri", |preset| preset.name), Some((settings.text_color, settings.highlight_color))) {
            return;
        }
        let column = (self.width - VALUES) / 3.0;
        for (i, preset) in COLORS.iter().enumerate() {
            let (x, y) = (self.x + VALUES + (i % 3) as f32 * column, self.y + (i / 3) as f32 * 30.0);
            let active = settings.text_color == preset.text && settings.highlight_color == preset.highlight;
            self.p.swatch(x, y + 9.0, preset.text, preset.highlight);
            self.word(preset.name, x + 22.0, y, active);
            self.edit(Rect::new(x, y, column, 30.0), move |s| (s.text_color, s.highlight_color) = (preset.text, preset.highlight));
        }
        self.y += COLORS.len().div_ceil(3) as f32 * 30.0 + 4.0;
    }

    fn motions(&mut self, settings: &Settings) {
        let current = ANIMATIONS.iter().find(|preset| preset.is_active(settings));
        if !self.select("Preset gerak", current.map_or("Buatan sendiri", |preset| preset.name), None) {
            return;
        }
        for preset in ANIMATIONS {
            self.word(preset.name, self.x + VALUES, self.y, preset.is_active(settings));
            self.p.label(preset.about, self.x + VALUES + 110.0, self.y + 8.0, 13.0, self.colors.soft);
            self.edit(Rect::new(self.x + VALUES, self.y, self.width - VALUES, 30.0), move |s| preset.apply(s));
            self.y += 30.0;
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    thread_local! {
        /// Setiap teks yang digambar, untuk memeriksa terjemahan.
        pub static SEEN: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    }

    #[test]
    fn everything_is_translated() {
        let draw_all = |language| {
            for (mode, source) in Mode::ALL.iter().zip(Source::ALL.iter().cycle()) {
                for (page, camera) in (0..PAGES.len() + DONE).map(|p| (p, false)).chain((0..CAMERA_PAGES.len() + DONE).map(|p| (p, true))) {
                    let count = if camera { CAMERA_PAGES.len() } else { PAGES.len() };
                    let settings = Settings { language, mode: *mode, source: *source, person: Person::ALL[page % 3], effect: Effect::ALL[if page == 0 { *mode as usize % 5 } else { 0 }], guided: page < count, ..Default::default() };
                    let mut control = Control::new(800, 4000, 1.0);
                    control.camera = camera;
                    let version = || "9.9.9".to_string();
                    control.update = [Update::Unknown, Update::Checking, Update::Latest, Update::Downloading(version()), Update::Ready(version()), Update::Blocked(version()), Update::Failed][*mode as usize % 5 + if camera { 2 } else { 0 }].clone();
                    for open in [None, Some("Kamera"), Some("Efek"), Some("Filter"), Some("Kepala"), Some("Kacamata"), Some("Hiasan wajah"), Some("Bingkai"), Some("Stiker"), Some("Kolase"), Some("Warna kertas"), Some("Cahaya"), Some("Color grading"), Some("Preset warna"), Some("Elemen"), Some("Font"), Some("Preset gerak"), Some("Animasi")] {
                    control.open = open;
                    (control.page, control.step) = (page.min(count - 1), page.saturating_sub(count));
                    control.draw(&View { player: Player::Demo, ..Default::default() }, &settings);
                    }
                    // Koleksi, lirik sendiri, favorit, dan mengetuk
                    let song = Tune { title: "Xyz".into(), ..Default::default() };
                    let states = [Status::Own, Status::Plain, Status::Missing];
                    for (i, status) in states.into_iter().enumerate() {
                        control.open = Some("Daftar");
                        (control.tunes, control.lists, control.all_songs) = (vec![song.clone(); i], vec![("Abc".into(), 3)], 1);
                        control.favorites = vec![Favorite::new("Abc".into(), &settings); i];
                        control.search = ["", "xyz", ""][i].into();
                        control.tap = [None, Tap::new("Xyz"), Some(Tap { lines: vec!["Xyz".into()], times: vec![1.0] })][i].clone().filter(|_| page % 2 == 0);
                        control.draw(&View { player: Player::Own, key: "x".into(), status, playing: i == 1, broken: i == 2, plain: std::sync::Arc::new(["", "Xyz", ""][i].into()), ..Default::default() }, &Settings { shape: Shape::ALL[i], quality: Quality::ALL[1 + page % 2], ..settings.clone() });
                    }
                    (control.tap, control.favorites) = (None, Vec::new());
                    if camera && page == 0 {
                        control.draw(&View::default(), &Settings { language, effect: Effect::Wall, ..Default::default() });
                        for (i, effect) in Effect::ALL.iter().enumerate() {
                            control.draw(&View { recording: i % 2 == 0, sharing: [Sharing::Missing, Sharing::Ready, Sharing::Used][i % 3], ..Default::default() }, &Settings { language, effect: *effect, quality: Quality::ALL[i % 3], backdrop: Backdrop::ALL[i % 4], exposure: i as f32, shadow_color: (i / 2) as f32, collage: Collage::ALL[i % 10], filter: Filter::ALL[i % Filter::ALL.len()], cutout: Cutout::ALL[i % 2], ..Default::default() });
                        }
                    }
                    for state in [CameraState::Opening, CameraState::Live, CameraState::Missing, CameraState::Denied, CameraState::Busy] {
                        SEEN.with_borrow_mut(|seen| seen.push(t(state.message()).into()));
                    }
                }
            }
            SEEN.with_borrow_mut(std::mem::take)
        };
        // Nama diri dan istilah yang memang sama di kedua bahasa
        let same = ["Zen Maru", "Zen Kaku", "Shippori", "Segoe UI", "Georgia", "Font", "Normal", "Floating", "Cinematic", "Compact", "Utakaze", "Camera", "Halo", "Spiral", "Atom", "Tornado", "Bubble chat", "Filter", "Pastel", "Film", "Noir", "Polaroid", "Scrapbook", "Mint", "Color grading", "Headphone", "HD", "Full HD", "Sakura",
            "Lavender", "Aurora", "Splash", "Neon", "Domino", "Puzzle", "Matcha", "Mint", "Retro", "Music edit", "Hype", "Error 404", "Glitch", "Zoom", "Shake", "Spotify", "YouTube Music", "Indonesia", "English", "Love", "Drama", "Volume", "Playlist", "Romaji"];
        let (indonesian, english) = (draw_all(Language::Indonesia), draw_all(Language::English));
        crate::language::set(Language::Indonesia);
        for text in english {
            let plain = text.chars().any(|c| c.is_alphabetic()) && !text.starts_with(|c: char| c.is_ascii_digit());
            assert!(!plain || same.contains(&text.as_str()) || !indonesian.contains(&text), "belum diterjemahkan: {text}");
        }
    }

    #[test]
    fn every_control_changes_something_or_sends_a_command() {
        for mode in Mode::ALL {
            let mut settings = Settings { mode: *mode, ..Default::default() };
            let mut control = Control::new(800, 4000, 1.0);
            control.own_fonts = vec!["Font Saya.ttf".into()];
            (control.tunes, control.all_songs) = (vec![Tune { title: "A".into(), file: "a".into(), ..Default::default() }; 3], 3);
            let view = View { player: Player::Demo, duration: 60.0, ..Default::default() };
            for page in 0..PAGES.len() + DONE {
            for open in [None, Some("Preset warna"), Some("Elemen"), Some("Font"), Some("Preset gerak"), Some("Animasi")] {
            (control.open, control.slide) = (open, 0.0);
            settings.guided = page < PAGES.len();
            (control.page, control.step) = (page.min(PAGES.len() - 1), page.saturating_sub(PAGES.len()));
            control.draw(&view, &settings);
            let places: Vec<(f32, f32)> = control.hits.iter().map(|h| (h.area.x + h.area.w * 0.9, h.area.y + h.area.h / 2.0)).collect();
            assert!(places.len() > 2);
            for (x, y) in places {
                assert!(!matches!(control.press(x, y, &mut settings, &view), Outcome::Nothing), "tidak bereaksi di {x},{y}");
                control.release();
                settings = Settings { mode: *mode, guided: page < PAGES.len(), ..Default::default() };
                (control.page, control.step) = (page.min(PAGES.len() - 1), page.saturating_sub(PAGES.len()));
                (control.open, control.slide) = (open, 0.0);
                control.draw(&view, &settings);
            }
            }
            }
        }
    }

    #[test]
    fn slider_follows_the_pointer() {
        let mut settings = Settings::default();
        let mut control = Control::new(800, 4000, 1.0);
        control.page = 1;
        control.draw(&View::default(), &settings);
        let area = control.hits.iter().find(|h| matches!(h.action, Action::Slider { max: 96.0, .. })).unwrap().area;
        control.press(area.x + 8.0, area.y + 5.0, &mut settings, &View::default());
        assert_eq!(settings.font_size, 15.0);
        control.drag(area.x + area.w - 8.0, &mut settings, &View::default());
        assert_eq!(settings.font_size, 96.0);
    }

    #[test]
    fn opening_ends_by_itself_or_with_a_click() {
        let (mut settings, view) = (Settings::default(), View::default());
        let mut control = Control::new(800, 680, 1.0);
        control.start_opening();
        control.prepare(&view, &settings);
        assert!(control.hits.is_empty());
        while control.is_opening() {
            control.glide(0.1);
        }
        control.draw(&view, &settings);
        assert!(!control.hits.is_empty());

        control.start_opening();
        assert!(matches!(control.press(5.0, 5.0, &mut settings, &view), Outcome::Page));
        assert!(!control.is_opening());
    }

    #[test]
    fn declining_the_shortcut_shows_a_note_first() {
        let (mut settings, view) = (Settings { guided: false, ..Default::default() }, View::default());
        let mut control = Control::new(800, 680, 1.0);
        control.open_step(STEPS - 1);
        for expected in [NOTE, 0] {
            control.draw(&view, &settings);
            let is_next = |hit: &&Hit| matches!(hit.action, Action::Step(step) if step >= NOTE);
            let area = control.hits.iter().find(is_next).unwrap().area;
            control.press(area.x + 5.0, area.y + 5.0, &mut settings, &view);
            assert_eq!(control.step, expected);
            assert_eq!(settings.guided, expected == 0);
        }
    }

    #[test]
    fn camera_page_picks_a_camera_and_a_place() {
        let view = View { cameras: vec![("a".into(), "Webcam A".into()), ("b".into(), "Webcam B".into())], ..Default::default() };
        let mut settings = Settings::default();
        let mut control = Control::new(800, 2400, 1.0);
        control.camera = true;
        control.unfold("Kamera");
        let (mut cameras, mut places) = (Vec::new(), Vec::new());
        control.draw(&view, &settings);
        let hits: Vec<(f32, f32)> = control.hits.iter().filter(|h| matches!(h.action, Action::Edit(_))).map(|h| (h.area.x + 5.0, h.area.y + 5.0)).collect();
        for (x, y) in hits {
            control.press(x, y, &mut settings, &view);
            cameras.push(settings.camera.clone());
            places.push(settings.person);
        }
        assert!(["", "a", "b"].iter().all(|id| cameras.iter().any(|c| c == id)));
        assert!(Person::ALL.iter().all(|place| places.contains(place)));
    }
}

//! Thread utama: jendela kontrol, ikon di dekat jam, dan shortcut keyboard.
use super::{album, songs, update, crash, core::{self, Message, Shared}, screen, wide, App as Kind, Mailbox, Window};
use crate::{
    art::Emblem,
    control::{Command, Control, Field, Outcome, View, HEIGHT, WIDTH},
    language::t,
    text,
    settings::{Color, Favorite, Font, Language, Settings, SettingsStore, Theme},
    shelf::{Shelf, Tap},
};
use std::{cell::RefCell, os::windows::ffi::OsStrExt, path::PathBuf, sync::{Arc, Mutex}, time::Instant};
use windows::{
    core::{w, Error, Interface, PCWSTR},
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        Globalization::GetUserDefaultUILanguage,
        System::{Com::*, LibraryLoader::GetModuleHandleW, Memory::{GetProcessHeap, HeapCompact, HEAP_FLAGS}},
        UI::{
            Controls::Dialogs::*,
            HiDpi::*,
            Input::KeyboardAndMouse::*,
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
};

pub const VIEW_CHANGED: u32 = WM_APP + 1;
pub const OPEN: u32 = WM_APP + 2;
const TRAY: u32 = WM_APP + 3;
/// Kabar baru tentang pembaruan aplikasi.
pub const UPDATED: u32 = WM_APP + 4;
/// Berkas musik selesai dibaca.
pub const LOADED: u32 = WM_APP + 5;
const CONTROL_CLASS: PCWSTR = w!("UtakazeControl");
const TICK: usize = 1;
const SAVE: usize = 2;
const MOVE: usize = 3;
/// Lama perpindahan dari tampilan lama ke yang baru, dalam detik.
const BLEND: f32 = 0.18;
const LONG_BLEND: f32 = 0.45;

/// Pekerjaan yang membuka jendela lain. Dijalankan setelah `App` tidak sedang dipakai.
enum Later {
    PickColor { highlight: bool, current: Color },
    TrayMenu,
    AddFont,
    AddShortcut,
    AddSongs,
    AddFolder,
    ImportPlaylist,
    ChooseLyrics,
    PasteLyrics,
}

struct App {
    kind: Kind,
    main: HWND,
    control: Option<(HWND, Control)>,
    settings: Settings,
    store: SettingsStore,
    /// Koleksi lagu, favorit, dan geseran per lagu, bersama dengan aplikasi satunya.
    shelf: Shelf,
    /// Lagu yang geserannya sedang ada di `settings`.
    key: String,
    /// Kabar terakhir di halaman Koleksi.
    news: String,
    view: View,
    view_at: Instant,
    second: i64,
    shared: Arc<Mutex<Shared>>,
    mailbox: Mailbox,
    icon: HICON,
    icon_theme: Option<Theme>,
    /// Kapan gerakan di jendela kontrol terakhir dihitung.
    moved_at: Option<Instant>,
}

/// Gambar terakhir jendela kontrol, dalam bentuk yang dipakai Windows.
#[derive(Default)]
struct Surface {
    width: i32,
    height: i32,
    /// Tampilan sebelumnya, hanya ada selama sedang berganti.
    before: Option<Before>,
}

struct Before {
    image: Vec<u8>,
    since: Instant,
    length: f32,
}

impl Surface {
    /// Mencampur sepotong tampilan lama dan baru. `start` = letak potongannya dalam byte.
    fn mix(&self, new: &[u8], start: usize, out: &mut Vec<u8>) {
        out.clear();
        match self.before.as_ref().filter(|before| before.image.len() >= start + new.len()) {
            Some(Before { image: before, since, length }) => {
                let amount = (crate::motion::ease_in_out(since.elapsed().as_secs_f32() / length) * 256.0) as u32;
                out.extend(before[start..].iter().zip(new).map(|(a, b)| ((*a as u32 * (256 - amount) + *b as u32 * amount) >> 8) as u8));
            }
            None => out.extend_from_slice(new),
        }
    }

    fn finished(&self) -> bool {
        self.before.as_ref().is_none_or(|before| before.since.elapsed().as_secs_f32() >= before.length)
    }
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    static SURFACE: RefCell<Surface> = RefCell::default();
}

/// Menjalankan sesuatu pada App. Dilewati jika App sedang dipakai oleh pesan lain.
fn with_app<T>(work: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|app| app.try_borrow_mut().ok().and_then(|mut app| app.as_mut().map(work)))
}

fn folder(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os("APPDATA").unwrap_or_else(|| ".".into())).join(name)
}

thread_local! {
    /// Nama aplikasi ini, juga nama folder datanya.
    static NAME: std::cell::Cell<&'static str> = const { std::cell::Cell::new("Utakaze") };
}

fn name() -> &'static str {
    NAME.get()
}

fn font_folder() -> PathBuf {
    folder(name()).join("fonts")
}

fn own_fonts() -> Vec<String> {
    let is_font = |name: &String| [".ttf", ".otf", ".ttc"].iter().any(|end| name.to_lowercase().ends_with(end));
    let files = std::fs::read_dir(font_folder()).into_iter().flatten().flatten();
    let mut names: Vec<String> = files.filter_map(|file| file.file_name().into_string().ok()).filter(is_font).collect();
    names.sort();
    names
}

/// Hanya nama filenya yang dipakai, jadi fontnya selalu dari folder Utakaze.
fn apply_font(settings: &Settings) {
    let name = std::path::Path::new(&settings.own_font).file_name();
    text::use_own_font(name.filter(|_| settings.font == Font::Own).map(|name| font_folder().join(name)));
}

/// Menyalin font pilihan ke folder Utakaze dan mengembalikan nama filenya.
fn add_font(file: &std::path::Path) -> Option<String> {
    let data = std::fs::read(file).ok()?;
    let name = file.file_name()?.to_str()?.to_string();
    if !text::is_font(&data) {
        return None;
    }
    std::fs::create_dir_all(font_folder()).ok()?;
    let target = font_folder().join(&name);
    // Font yang sama mungkin sedang dipakai, jadi tidak perlu ditulis ulang
    if std::fs::read(&target).ok().as_deref() != Some(&data[..]) {
        std::fs::write(&target, &data).ok()?;
    }
    Some(name)
}

/// Membuat pintasan ke file .exe ini di desktop. Pintasan yang lama ditimpa.
unsafe fn add_shortcut() -> windows::core::Result<()> {
    let program = std::env::current_exe().map_err(|_| Error::from(E_FAIL))?;
    // Ditanyakan ke Windows, karena desktop bisa berada di folder OneDrive
    let place = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)?;
    let desktop = place.to_string();
    CoTaskMemFree(Some(place.0 as _));
    let target = PathBuf::from(desktop.map_err(|_| Error::from(E_FAIL))?).join(format!("{}.lnk", name()));

    let path = |path: &std::path::Path| path.as_os_str().encode_wide().chain([0]).collect::<Vec<u16>>();
    let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
    link.SetPath(PCWSTR(path(&program).as_ptr()))?;
    if let Some(folder) = program.parent() {
        link.SetWorkingDirectory(PCWSTR(path(folder).as_ptr()))?;
    }
    link.cast::<IPersistFile>()?.Save(PCWSTR(path(&target).as_ptr()), true)
}

pub unsafe fn run(kind: Kind) {
    NAME.set(kind.name);
    let title = wide(kind.name);
    let title = PCWSTR(title.as_ptr());
    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    let instance: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
    let class = |name, procedure| WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(procedure),
        hInstance: instance,
        lpszClassName: name,
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        ..Default::default()
    };
    RegisterClassW(&class(kind.main_class, main_procedure as _));
    RegisterClassW(&class(CONTROL_CLASS, control_procedure as _));
    let main = CreateWindowExW(Default::default(), kind.main_class, title, WS_POPUP, 0, 0, 0, 0, None, None, Some(instance), None).expect("jendela utama");

    let data = folder(kind.name);
    crash::watch(data.clone());
    if !kind.camera {
        crate::settings::copy_old_data(&folder("Kangetsu Rust"), &data);
    }
    let store = SettingsStore::new(&data);
    let new = store.is_new();
    let old = folder("Kangetsu Desktop Lyrics").join("settings.json");
    let mut settings = store.load((!kind.camera).then_some(old.as_path()));
    if new {
        if kind.camera {
            settings.reset_camera();
        }
        // Pertama kali: ikuti bahasa Windows dan tampilkan tutorial
        let indonesian = GetUserDefaultUILanguage() & 0x3ff == 0x21;
        settings.language = if indonesian { Language::Indonesia } else { Language::English };
        settings.guided = false;
    }
    crate::language::set(settings.language);
    apply_font(&settings);
    // Sisa fitur di 0.23.0 yang sudah dihapus: modelnya sampai 190 MB dan tidak dipakai lagi
    let unused = data.with_file_name("Utakaze AI");
    for name in ["ggml-base-q5_1.bin", "ggml-small-q5_1.bin", "model.part"] {
        let _ = std::fs::remove_file(unused.join(name));
    }
    let _ = std::fs::remove_dir_all(unused.join("lyrics"));
    let _ = std::fs::remove_dir(unused);
    let (mailbox, receiver) = Mailbox::new();
    let shared = Arc::new(Mutex::new(Shared::default()));
    let overlay = core::spawn(receiver, mailbox.clone(), shared.clone(), Window(main.0 as isize), settings.clone(), data.join("lyrics-cache"), data.with_file_name("Utakaze Library"), kind.parts);
    let sessions = mailbox.clone();
    crate::music::session::watch(move |found| sessions.send(Message::Sessions(found)));

    update::allow(settings.updates);
    update::watch(kind.file, Window(main.0 as isize));
    APP.set(Some(App {
        kind, main, control: None, settings, store, shelf: Shelf::new(data.with_file_name("Utakaze Library")), key: String::new(), news: String::new(), view: View::default(), view_at: Instant::now(), second: -1,
        shared, mailbox: mailbox.clone(), icon: HICON::default(), icon_theme: None, moved_at: None,
    }));
    with_app(|app| {
        app.update_icon();
        app.open(true);
    });
    let keys = [(1, VK_L), (2, VK_M), (3, VK_OEM_PERIOD), (4, VK_OEM_COMMA)];
    for (id, key) in keys {
        // Gagal jika sudah dipakai aplikasi lain. Fitur yang sama tetap ada di jendela kontrol.
        let _ = RegisterHotKey(Some(main), id, MOD_CONTROL | MOD_ALT, key.0 as u32);
    }

    let mut message = MSG::default();
    while GetMessageW(&mut message, None, 0, 0).as_bool() {
        let _ = TranslateMessage(&message);
        DispatchMessageW(&message);
    }

    with_app(|app| {
        app.save();
        let _ = Shell_NotifyIconW(NIM_DELETE, &app.tray());
    });
    mailbox.send(Message::Quit);
    let _ = overlay.join();
}

impl App {
    /// Setiap perubahan pengaturan melewati sini: dikirim ke overlay dan disimpan.
    fn changed(&mut self) {
        self.settings.clamp();
        self.shelf.set_shift(&self.key, self.settings.song_shift);
        apply_font(&self.settings);
        update::allow(self.settings.updates);
        self.mailbox.send(Message::Settings(Box::new(self.settings.clone())));
        // Menggeser slider mengirim banyak perubahan, cukup simpan yang terakhir
        unsafe { SetTimer(Some(self.main), SAVE, 600, None); }
        self.update_icon();
        self.soften();
        self.redraw(true);
    }

    fn save(&self) {
        let _ = self.store.save(&self.settings);
    }

    fn command(&mut self, command: Command) -> Option<Later> {
        match command {
            Command::Quit => unsafe { PostQuitMessage(0) },
            Command::CheckUpdate => update::check(self.kind.file, Window(self.main.0 as isize)),
            Command::Restart => {
                if update::restart() {
                    unsafe { PostQuitMessage(0) }
                }
            }
            Command::OpenEditor => {
                let page = wide(crate::update::EDITOR);
                unsafe { ShellExecuteW(None, w!("open"), PCWSTR(page.as_ptr()), None, None, SW_SHOWNORMAL) };
            }
            Command::OpenReleases => {
                let page = wide(&format!("https://github.com/{}/releases/latest", crate::update::REPO));
                unsafe { ShellExecuteW(None, w!("open"), PCWSTR(page.as_ptr()), None, None, SW_SHOWNORMAL) };
            }
            Command::PickTextColor => return Some(Later::PickColor { highlight: false, current: self.settings.text_color }),
            Command::PickHighlightColor => return Some(Later::PickColor { highlight: true, current: self.settings.highlight_color }),
            Command::AddFont => return Some(Later::AddFont),
            Command::AddShortcut => return Some(Later::AddShortcut),
            Command::OpenFontFolder => {
                let folder = font_folder();
                let _ = std::fs::create_dir_all(&folder);
                let folder = wide(&folder.to_string_lossy());
                unsafe { ShellExecuteW(None, w!("open"), PCWSTR(folder.as_ptr()), None, None, SW_SHOWNORMAL) };
            }
            Command::OpenAlbum => {
                if let Some(folder) = album::folder() {
                    let folder = wide(&folder.to_string_lossy());
                    unsafe { ShellExecuteW(None, w!("open"), PCWSTR(folder.as_ptr()), None, None, SW_SHOWNORMAL) };
                }
            }
            Command::AddSongs => return Some(Later::AddSongs),
            Command::AddFolder => return Some(Later::AddFolder),
            Command::ImportPlaylist => return Some(Later::ImportPlaylist),
            Command::ChooseLyrics => return Some(Later::ChooseLyrics),
            Command::PasteLyrics => return Some(Later::PasteLyrics),
            Command::PlayTune(_) | Command::OpenList(_) | Command::RemoveList(_) | Command::RemoveTune(_) | Command::Search | Command::ClearSearch => self.browse(command),
            Command::SaveFavorite | Command::UseFavorite(_) | Command::UpdateFavorite(_) | Command::RenameFavorite(_) | Command::RemoveFavorite(_) | Command::NameFavorite => self.favorite(command),
            Command::SyncPlain => {
                let text = self.view.plain.clone();
                self.start_taps(&text);
            }
            Command::RemoveLyrics => {
                self.shelf.remove_lyrics(&self.key);
                self.mailbox.send(Message::LyricsChanged);
            }
            Command::TapLine | Command::UndoTap | Command::SaveTaps | Command::CancelTaps => self.tap(command),
            other => self.mailbox.send(Message::Command(other)),
        }
        None
    }

    // ---------- Koleksi lagu ----------

    /// Menyiapkan isi daftar yang sedang terbuka untuk jendelanya.
    fn fill_shelf(&mut self) {
        let Some((_, control)) = &mut self.control else { return };
        let library = &self.shelf.library;
        control.list = control.list.filter(|list| *list < library.lists.len());
        let words = control.search.to_lowercase();
        control.tunes = library.open(control.list);
        control.tunes.retain(|tune| words.split_whitespace().all(|word| tune.title.to_lowercase().contains(word) || tune.artist.to_lowercase().contains(word)));
        control.lists = library.lists.iter().map(|list| (list.name.clone(), list.songs.len())).collect();
        control.all_songs = library.songs.len();
        control.news = self.news.clone();
        control.favorites = self.shelf.memo.favorites.clone();
    }

    fn browse(&mut self, command: Command) {
        let Some((_, control)) = &mut self.control else { return };
        match command {
            Command::PlayTune(i) if control.tunes.get(i).is_some_and(|tune| !tune.file.is_empty()) => return self.mailbox.send(Message::Play(control.tunes.clone(), i)),
            Command::PlayTune(_) => return,
            Command::OpenList(list) => control.list = list,
            Command::Search => control.typing = Some((Field::Search, control.search.clone())),
            Command::ClearSearch => (control.search, control.typing) = (String::new(), None),
            Command::RemoveList(i) => {
                control.list = None;
                self.shelf.change_library(|library| if i < library.lists.len() { library.lists.remove(i); });
            }
            Command::RemoveTune(i) => {
                let file = control.tunes.get(i).map_or(String::new(), |tune| tune.file.clone());
                self.shelf.change_library(|library| library.songs.retain(|song| song.file != file));
            }
            _ => {}
        }
        self.fill_shelf();
        self.soften();
        self.redraw(true);
    }

    /// Kabar dari thread yang membaca berkas musik.
    fn loaded(&mut self) {
        for loaded in songs::take() {
            let lists = loaded.lists.len();
            let new = self.shelf.change_library(|library| {
                loaded.lists.into_iter().rev().for_each(|list| library.add_list(list));
                library.add(loaded.songs)
            });
            self.news = match (loaded.reading, lists, new) {
                (true, ..) => t("Membaca berkas musiknya...").into(),
                (_, 0, 0) if loaded.empty => t(if loaded.playlist { "Tidak ada daftar lagu di berkas itu." } else { "Tidak ada berkas musik di sana." }).into(),
                (_, 0, new) => format!("{new} {}", t("lagu ditambahkan.")),
                (_, lists, _) => format!("{lists} {}", t("playlist ditambahkan.")),
            };
        }
        self.fill_shelf();
        self.soften();
        self.redraw(true);
    }

    fn favorite(&mut self, command: Command) {
        let Some((_, control)) = &mut self.control else { return };
        let settings = &mut self.settings;
        match command {
            Command::UseFavorite(i) => {
                if let Some(favorite) = control.favorites.get(i) {
                    favorite.apply(settings);
                    return self.changed();
                }
            }
            Command::SaveFavorite => {
                let count = control.favorites.len();
                let name = (count + 1..).map(|i| format!("{} {i}", t("Favorit"))).find(|name| control.favorites.iter().all(|favorite| favorite.name != *name)).unwrap_or_default();
                // Namanya langsung bisa diketik
                control.typing = Some((Field::Favorite(count), String::new()));
                self.shelf.change_memo(|memo| memo.favorites.push(Favorite::new(name, settings)));
            }
            Command::UpdateFavorite(i) => self.shelf.change_memo(|memo| if let Some(old) = memo.favorites.get_mut(i) { *old = Favorite::new(old.name.clone(), settings) }),
            Command::RenameFavorite(i) => control.typing = control.favorites.get(i).map(|favorite| (Field::Favorite(i), favorite.name.clone())),
            Command::NameFavorite => {
                if let Some((Field::Favorite(i), name)) = control.typing.take().filter(|typing| !typing.1.trim().is_empty()) {
                    self.shelf.change_memo(|memo| if let Some(favorite) = memo.favorites.get_mut(i) { favorite.name = name.trim().into() });
                }
            }
            Command::RemoveFavorite(i) => {
                control.typing = None;
                self.shelf.change_memo(|memo| if i < memo.favorites.len() { memo.favorites.remove(i); });
            }
            _ => {}
        }
        self.fill_shelf();
        self.soften();
        self.redraw(true);
    }

    // ---------- Lirik buatan sendiri ----------

    fn position(&self) -> f64 {
        self.view.position + if self.view.playing { self.view_at.elapsed().as_secs_f64() } else { 0.0 }
    }

    fn start_taps(&mut self, text: &str) {
        if let Some((_, control)) = &mut self.control {
            control.tap = Tap::new(text);
        }
        self.soften();
        self.redraw(true);
    }

    fn tap(&mut self, command: Command) {
        let position = self.position();
        let Some((_, control)) = &mut self.control else { return };
        let Some(tap) = &mut control.tap else { return };
        match command {
            Command::TapLine => tap.tap(position),
            Command::UndoTap => { tap.times.pop(); }
            Command::SaveTaps => {
                let text = tap.to_lrc();
                control.tap = None;
                self.save_lyrics(&text);
            }
            _ => control.tap = None,
        }
        self.redraw(true);
    }

    fn save_lyrics(&mut self, text: &str) -> bool {
        let saved = self.shelf.write_lyrics(&self.key, text).is_ok();
        self.mailbox.send(Message::LyricsChanged);
        saved
    }

    /// Benar kalau hurufnya dipakai di jendela ini.
    fn letter(&mut self, letter: char) {
        let Some((_, control)) = &mut self.control else { return };
        if control.tap.is_some() && control.typing.is_none() {
            match letter {
                ' ' => self.tap(Command::TapLine),
                '\u{8}' => self.tap(Command::UndoTap),
                _ => {}
            }
            return;
        }
        match control.type_letter(letter) {
            Some(Outcome::Command(command)) => { self.command(command); }
            Some(Outcome::Page) => self.redraw(true),
            _ => {}
        }
    }

    /// Berkas ditarik ke jendela: lirik untuk lagu sekarang, playlist, atau berkas musik.
    fn dropped(&mut self, files: Vec<PathBuf>) {
        let kind = |file: &PathBuf| file.extension().map_or(String::new(), |kind| kind.to_string_lossy().to_lowercase());
        if let [file] = files.as_slice() {
            if kind(file) == "lrc" {
                return self.use_lyrics(file);
            }
        }
        if let Some((_, control)) = &mut self.control {
            control.open_page(crate::control::SHELF + self.kind.camera as usize);
        }
        songs::load(files, Window(self.main.0 as isize), self.shelf.folder().join("lyrics-cache"));
    }

    fn use_lyrics(&mut self, file: &std::path::Path) {
        let text = crate::shelf::read_text(file).filter(|text| !crate::shelf::timed(text, 0.0).is_empty());
        if self.key.is_empty() {
            return;
        }
        match text {
            Some(text) => { self.save_lyrics(&text); }
            // Berkasnya lirik biasa, jadi waktunya diketuk dulu
            None => if let Some(text) = crate::shelf::read_text(file) { self.start_taps(&text) },
        }
    }

    /// Dipanggil sebelum tampilan berubah, supaya perubahannya memudar dan tidak berkedip.
    fn soften(&self) {
        self.blend(BLEND);
    }

    fn blend(&self, length: f32) {
        let Some((window, control)) = &self.control else { return };
        if control.is_dragging() || control.is_gliding() {
            return;
        }
        SURFACE.with_borrow_mut(|surface| {
            let new = control.image().data();
            let mut now = Vec::with_capacity(new.len());
            surface.mix(new, 0, &mut now);
            surface.before = Some(Before { image: now, since: Instant::now(), length });
        });
        unsafe { SetTimer(Some(*window), MOVE, 10, None); }
    }

    /// Satu langkah guliran atau perpindahan tampilan.
    fn animate(&mut self) {
        let Some((window, control)) = &mut self.control else { return };
        let window = *window;
        // Waktu yang sebenarnya, supaya kecepatannya sama di komputer lambat dan cepat
        let now = Instant::now();
        let passed = self.moved_at.replace(now).map_or(0.016, |before| (now - before).as_secs_f32().min(0.05));
        let opening = control.is_opening();
        let moving = control.glide(passed);
        if opening && !control.is_opening() {
            self.blend(LONG_BLEND);
        }
        if moving {
            self.redraw(true);
        }
        let done = SURFACE.with_borrow_mut(|surface| {
            if surface.finished() {
                surface.before = None;
            }
            surface.before.is_none()
        });
        unsafe {
            let _ = InvalidateRect(Some(window), None, false);
            if done && !moving {
                let _ = KillTimer(Some(window), MOVE);
                self.moved_at = None;
            }
        }
    }

    fn nudge(&mut self, step: f32) {
        // Selama ada lagu, yang digeser hanya lagu itu
        let value = if self.key.is_empty() { &mut self.settings.timing } else { &mut self.settings.song_shift };
        *value = ((*value + step) * 10.0).round() / 10.0;
        self.changed();
    }

    /// `first` = aplikasi baru dijalankan, jadi tampilkan layar pembuka.
    fn open(&mut self, first: bool) {
        unsafe {
            if let Some((window, _)) = &self.control {
                let _ = ShowWindow(*window, SW_RESTORE);
                let _ = SetForegroundWindow(*window);
                return;
            }
            let scale = GetDpiForSystem() as f32 / 96.0;
            let mut area = RECT { left: 0, top: 0, right: (WIDTH * scale) as i32, bottom: (HEIGHT * scale) as i32 };
            let _ = AdjustWindowRectExForDpi(&mut area, WS_OVERLAPPEDWINDOW, false, Default::default(), (scale * 96.0) as u32);
            let (width, height) = (area.right - area.left, area.bottom - area.top);
            let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - width) / 2, (GetSystemMetrics(SM_CYSCREEN) - height) / 3);
            let (mut x, mut y) = (x, y);
            if self.kind.camera {
                // Di sebelah kanan jendela kamera, supaya liriknya tetap terlihat
                let mut work = RECT::default();
                let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut work as *mut RECT as _), Default::default());
                x = work.right - screen::margin(work, scale, screen::first_width(work, scale)) - width;
                y = work.top + (work.bottom - work.top - height).max(0) / 2;
            }
            let title = wide(&if self.kind.camera { format!("{} - {}", name(), t("Pengaturan")) } else { name().to_string() });
            let Ok(window) = CreateWindowExW(Default::default(), CONTROL_CLASS, PCWSTR(title.as_ptr()), WS_OVERLAPPEDWINDOW, x.max(0), y.max(0), width, height, None, None, None, None) else { return };
            SendMessageW(window, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(self.icon.0 as isize)));
            SendMessageW(window, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(self.icon.0 as isize)));
            let mut control = Control::new(1, 1, scale);
            control.camera = self.kind.camera;
            control.own_fonts = own_fonts();
            control.update = update::state();
            if first {
                control.start_opening();
            }
            if self.kind.camera && self.settings.camera_on_top {
                // Tanpa ini, jendela kamera akan menutupi pengaturannya
                let _ = SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
            }
            self.control = Some((window, control));
            self.shelf.refresh();
            self.fill_shelf();
            DragAcceptFiles(window, true);
            self.paint_title_bar();
            self.resize();
            // Pemandangan dan jam cukup diperbarui 4 kali per detik
            SetTimer(Some(window), TICK, 250, None);
            let _ = ShowWindow(window, SW_SHOW);
            let _ = SetForegroundWindow(window);
            if first {
                let _ = UpdateWindow(window);
                if let Some((_, control)) = &mut self.control {
                    control.prepare(&self.view, &self.settings);
                }
                self.moved_at = None;
                SetTimer(Some(window), MOVE, 10, None);
            }
        }
    }

    fn resize(&mut self) {
        if let Some((window, control)) = &mut self.control {
            let mut area = RECT::default();
            unsafe {
                let _ = GetClientRect(*window, &mut area);
                if area.right > 0 && area.bottom > 0 {
                    control.resize(area.right as u32, area.bottom as u32, GetDpiForWindow(*window) as f32 / 96.0);
                }
            }
            self.redraw(true);
        }
    }

    /// Dipanggil beberapa kali per detik. Menggambar hanya jika jamnya berganti detik.
    fn tick(&mut self) {
        let second = (self.view.position + self.view_at.elapsed().as_secs_f64()) as i64;
        if second != self.second {
            self.second = second;
            self.redraw(false);
        }
    }

    /// `everything` = seluruh jendela, selain itu hanya bagian lagu di kiri.
    fn redraw(&mut self, everything: bool) {
        let Some((window, control)) = &mut self.control else { return };
        if self.view.playing {
            // Posisi di `view` diambil beberapa saat lalu, jadi tambahkan waktu yang lewat
            let passed = self.view_at.elapsed().as_secs_f64();
            self.view_at = Instant::now();
            self.view.position += passed;
            if self.view.duration > 0.0 {
                self.view.position = self.view.position.min(self.view.duration);
            }
        } else {
            self.view_at = Instant::now();
        }
        if everything {
            control.draw(&self.view, &self.settings);
        } else {
            control.draw_player(&self.view, &self.settings);
        }
        let image = control.image();
        SURFACE.with_borrow_mut(|surface| {
            let size = (image.width() as i32, image.height() as i32);
            if (surface.width, surface.height) != size {
                surface.before = None;
            }
            (surface.width, surface.height) = size;
        });
        unsafe { let _ = InvalidateRect(Some(*window), None, false); }
    }

    fn view_changed(&mut self) {
        let mut shared = self.shared.lock().unwrap();
        self.view = shared.view.clone();
        self.view_at = Instant::now();
        // Setiap lagu punya geserannya sendiri
        let new_song = self.view.key != self.key;
        let moved = shared.moved.take();
        let changes = std::mem::take(&mut shared.changes);
        drop(shared);
        if new_song {
            self.shelf.refresh();
            self.key = self.view.key.clone();
            self.settings.song_shift = self.shelf.memo.shifts.get(&self.key).copied().unwrap_or(0.0);
            self.fill_shelf();
            if let Some((_, control)) = &mut self.control {
                control.tap = None;
            }
            self.changed();
        }
        if !changes.is_empty() {
            changes.into_iter().for_each(|change| change(&mut self.settings));
            return self.changed();
        }
        if let Some((x, y)) = moved {
            (self.settings.offset_x, self.settings.offset_y) = (x, y);
            self.changed();
        } else {
            self.soften();
            self.redraw(true);
        }
    }

    fn updated(&mut self) {
        if let Some((_, control)) = &mut self.control {
            control.update = update::state();
        }
        self.soften();
        self.redraw(true);
    }

    fn tray(&self) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.main,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: self.icon,
            ..Default::default()
        };
        for (target, letter) in data.szTip.iter_mut().zip(name().encode_utf16()) {
            *target = letter;
        }
        data
    }

    /// Judul jendela ikut gelap seperti temanya. Windows versi lama mengabaikan yang tidak dikenalnya.
    fn paint_title_bar(&self) {
        let Some((window, _)) = &self.control else { return };
        let dark = 1u32;
        let c = crate::presets::panel(self.settings.theme);
        let color = c.0 as u32 | (c.1 as u32) << 8 | (c.2 as u32) << 16;
        unsafe {
            let _ = DwmSetWindowAttribute(*window, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const u32 as _, 4);
            let _ = DwmSetWindowAttribute(*window, DWMWA_CAPTION_COLOR, &color as *const u32 as _, 4);
        }
    }

    /// Ikon mengikuti tema: matahari, bebek, kucing, atau bulan.
    fn update_icon(&mut self) {
        let theme = self.settings.theme;
        if self.icon_theme == Some(theme) {
            return;
        }
        let first = self.icon_theme.replace(theme).is_none();
        self.paint_title_bar();
        let old = std::mem::replace(&mut self.icon, make_icon(theme));
        unsafe {
            let _ = Shell_NotifyIconW(if first { NIM_ADD } else { NIM_MODIFY }, &self.tray());
            if let Some((window, _)) = &self.control {
                SendMessageW(*window, WM_SETICON, Some(WPARAM(ICON_BIG as usize)), Some(LPARAM(self.icon.0 as isize)));
                SendMessageW(*window, WM_SETICON, Some(WPARAM(ICON_SMALL as usize)), Some(LPARAM(self.icon.0 as isize)));
            }
            if !old.is_invalid() {
                let _ = DestroyIcon(old);
            }
        }
    }

    fn mouse(&mut self, message: u32, x: f32, y: f32) -> Option<Later> {
        let (window, control) = self.control.as_mut()?;
        let outcome = match message {
            WM_LBUTTONDOWN => {
                unsafe { SetCapture(*window); }
                control.press(x, y, &mut self.settings, &self.view)
            }
            WM_LBUTTONUP => {
                unsafe { let _ = ReleaseCapture(); }
                control.release();
                Outcome::Nothing
            }
            _ if control.is_dragging() => control.drag(x, &mut self.settings, &self.view),
            _ => {
                if control.hover(x, y) {
                    self.soften();
                    self.redraw(true);
                }
                return None;
            }
        };
        match outcome {
            Outcome::Changed => self.changed(),
            Outcome::Command(command) => return self.command(command),
            Outcome::Page => {
                self.soften();
                self.redraw(true);
            }
            Outcome::Nothing => {}
        }
        None
    }
}

fn make_icon(theme: Theme) -> HICON {
    let size = 32;
    let mut emblem = Emblem::new(theme, size);
    let image = emblem.image(1.0).0;
    // Ikon Windows memakai urutan warna biru, hijau, merah tanpa premultiply
    let pixels: Vec<u8> = image.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.blue(), c.green(), c.red(), c.alpha()] }).collect();
    unsafe {
        let color = CreateBitmap(size as i32, size as i32, 1, 32, Some(pixels.as_ptr() as _));
        let mask = CreateBitmap(size as i32, size as i32, 1, 1, Some([0u8; 128].as_ptr() as _));
        let icon = CreateIconIndirect(&ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color }).unwrap_or_default();
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        icon
    }
}

fn owner() -> HWND {
    with_app(|app| app.control.as_ref().map(|c| c.0)).flatten().unwrap_or_default()
}

/// Dijalankan di luar with_app, karena jendela dialog memproses pesan lain selama terbuka.
unsafe fn run_later(later: Later) {
    match later {
        Later::PickColor { highlight, current } => {
            let owner = with_app(|app| app.control.as_ref().map(|c| c.0)).flatten().unwrap_or_default();
            let mut custom = [COLORREF(0x00ffffff); 16];
            let mut dialog = CHOOSECOLORW {
                lStructSize: size_of::<CHOOSECOLORW>() as u32,
                hwndOwner: owner,
                rgbResult: COLORREF(current.0 as u32 | (current.1 as u32) << 8 | (current.2 as u32) << 16),
                lpCustColors: custom.as_mut_ptr(),
                Flags: CC_FULLOPEN | CC_RGBINIT,
                ..Default::default()
            };
            if ChooseColorW(&mut dialog).as_bool() {
                let value = dialog.rgbResult.0;
                let color = Color(value as u8, (value >> 8) as u8, (value >> 16) as u8);
                with_app(|app| {
                    if highlight { app.settings.highlight_color = color } else { app.settings.text_color = color }
                    app.changed();
                });
            }
        }
        Later::AddFont => {
            let owner = with_app(|app| app.control.as_ref().map(|c| c.0)).flatten().unwrap_or_default();
            let mut file = [0u16; 1024];
            let title = wide(t("Pilih file font"));
            let filter = wide("Font (*.ttf, *.otf, *.ttc)\0*.ttf;*.otf;*.ttc\0");
            let mut dialog = OPENFILENAMEW {
                lStructSize: size_of::<OPENFILENAMEW>() as u32,
                hwndOwner: owner,
                lpstrFilter: PCWSTR(filter.as_ptr()),
                lpstrFile: windows::core::PWSTR(file.as_mut_ptr()),
                nMaxFile: file.len() as u32,
                lpstrTitle: PCWSTR(title.as_ptr()),
                Flags: OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_HIDEREADONLY,
                ..Default::default()
            };
            if !GetOpenFileNameW(&mut dialog).as_bool() {
                return;
            }
            let length = file.iter().position(|c| *c == 0).unwrap_or(file.len());
            let Some(name) = add_font(std::path::Path::new(&String::from_utf16_lossy(&file[..length]))) else {
                let message = wide(t("File ini bukan font yang bisa dibaca."));
                MessageBoxW(Some(owner), PCWSTR(message.as_ptr()), PCWSTR(wide(name()).as_ptr()), MB_ICONWARNING);
                return;
            };
            with_app(|app| {
                (app.settings.font, app.settings.own_font) = (Font::Own, name);
                if let Some((_, control)) = &mut app.control {
                    control.own_fonts = own_fonts();
                }
                app.changed();
            });
        }
        Later::AddSongs | Later::ImportPlaylist | Later::ChooseLyrics => {
            let (title, kinds, many) = match later {
                Later::AddSongs => ("Pilih berkas musik", crate::tags::KINDS.iter().map(|kind| format!("*.{kind}")).collect::<Vec<_>>().join(";"), true),
                Later::ImportPlaylist => ("Pilih berkas playlist", "*.json;*.csv;*.m3u;*.m3u8;*.txt".to_string(), true),
                _ => ("Pilih berkas lirik", "*.lrc;*.txt".to_string(), false),
            };
            let files = songs::pick(owner(), t(title), &kinds, many);
            with_app(|app| if files.is_empty() {} else if many { app.dropped(files) } else { app.use_lyrics(&files[0]) });
        }
        Later::AddFolder => {
            if let Some(folder) = songs::pick_folder(owner()) {
                with_app(|app| app.dropped(vec![folder]));
            }
        }
        Later::PasteLyrics => {
            let text = songs::clipboard(owner()).unwrap_or_default();
            let done = with_app(|app| {
                if !crate::shelf::timed(&text, 0.0).is_empty() {
                    return app.save_lyrics(&text);
                }
                app.start_taps(&text);
                !text.trim().is_empty()
            });
            if done == Some(false) {
                let message = wide(t("Papan klipnya kosong. Salin dulu teks liriknya."));
                MessageBoxW(Some(owner()), PCWSTR(message.as_ptr()), PCWSTR(wide(name()).as_ptr()), MB_ICONINFORMATION);
            }
        }
        Later::AddShortcut => {
            let owner = with_app(|app| app.control.as_ref().map(|c| c.0)).flatten().unwrap_or_default();
            let done = add_shortcut();
            // Dari tutorial: langsung lanjut ke halaman utama
            let tutorial = with_app(|app| {
                let App { control: Some((_, control)), settings, .. } = app else { return false };
                if settings.guided {
                    return false;
                }
                control.finish_tutorial(settings);
                app.changed();
                true
            });
            if tutorial == Some(true) && done.is_ok() {
                return;
            }
            let (text, icon) = match done {
                Ok(()) => ("Pintasannya sudah ada di desktop. Kalau file aplikasinya nanti dipindahkan, buat pintasannya sekali lagi.", MB_ICONINFORMATION),
                Err(_) => ("Pintasan tidak bisa dibuat di desktop.", MB_ICONWARNING),
            };
            let message = wide(t(text));
            MessageBoxW(Some(owner), PCWSTR(message.as_ptr()), PCWSTR(wide(name()).as_ptr()), icon);
        }
        Later::TrayMenu => {
            let Some((main, visible, camera)) = with_app(|app| (app.main, app.view.visible, app.kind.camera)) else { return };
            let Ok(menu) = CreatePopupMenu() else { return };
            let items = [(1, "Buka pengaturan"), (2, if visible { "Sembunyikan lirik" } else { "Tampilkan lirik" }), (3, "Geser lirik"), (0, ""), (4, "Keluar")];
            for (id, label) in items.into_iter().filter(|item| !(camera && item.0 == 3)) {
                let label = wide(t(label));
                let _ = AppendMenuW(menu, if id == 0 { MF_SEPARATOR } else { MF_STRING }, id, PCWSTR(label.as_ptr()));
            }
            let mut cursor = POINT::default();
            let _ = GetCursorPos(&mut cursor);
            let _ = SetForegroundWindow(main); // Supaya menu tertutup saat klik di tempat lain
            let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, cursor.x, cursor.y, None, main, None);
            let _ = DestroyMenu(menu);
            with_app(|app| match chosen.0 {
                1 => app.open(false),
                2 => app.mailbox.send(Message::Command(Command::ToggleVisible)),
                3 => app.mailbox.send(Message::Command(Command::ToggleEditing)),
                4 => PostQuitMessage(0),
                _ => {}
            });
        }
    }
}

unsafe extern "system" fn main_procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        VIEW_CHANGED => { with_app(App::view_changed); }
        UPDATED => { with_app(App::updated); }
        LOADED => { with_app(App::loaded); }
        OPEN => { with_app(|app| app.open(false)); }
        WM_TIMER if w.0 == SAVE => {
            let _ = KillTimer(Some(window), SAVE);
            with_app(|app| app.save());
        }
        WM_HOTKEY => {
            with_app(|app| match w.0 {
                1 => app.mailbox.send(Message::Command(Command::ToggleVisible)),
                2 => app.mailbox.send(Message::Command(Command::ToggleEditing)),
                3 => app.nudge(0.1),
                4 => app.nudge(-0.1),
                _ => {}
            });
        }
        TRAY => match l.0 as u32 {
            WM_LBUTTONUP => { with_app(|app| app.open(false)); }
            WM_RBUTTONUP => run_later(Later::TrayMenu),
            _ => {}
        },
        WM_CLOSE => PostQuitMessage(0),
        WM_ENDSESSION => { with_app(|app| app.save()); }
        _ => return DefWindowProcW(window, message, w, l),
    }
    LRESULT(0)
}

unsafe extern "system" fn control_procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let point = || ((l.0 & 0xffff) as i16 as f32, (l.0 >> 16 & 0xffff) as i16 as f32);
    match message {
        WM_PAINT => {
            let mut area = PAINTSTRUCT::default();
            let screen = BeginPaint(window, &mut area);
            with_app(|app| {
                let Some((_, control)) = &app.control else { return };
                let image = control.image();
                let width = image.width();
                // Urutan warnanya merah, hijau, biru. Windows bisa membacanya langsung tanpa disalin.
                let draw = |pixels: &[u8], top: u32| {
                    let rows = pixels.len() as u32 / (width * 4);
                    let info = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: width as i32, biHeight: -(rows as i32), biPlanes: 1, biBitCount: 32, biCompression: BI_BITFIELDS.0, ..Default::default() };
                    let masks = [0x0000ffu32, 0x00ff00, 0xff0000];
                    let mut header = [0u32; (size_of::<BITMAPINFOHEADER>() + 12) / 4];
                    std::ptr::copy_nonoverlapping(&info as *const _ as *const u32, header.as_mut_ptr(), size_of::<BITMAPINFOHEADER>() / 4);
                    header[size_of::<BITMAPINFOHEADER>() / 4..].copy_from_slice(&masks);
                    SetDIBitsToDevice(screen, 0, top as i32, width, rows, 0, 0, 0, rows, pixels.as_ptr() as _, header.as_ptr() as _, DIB_RGB_COLORS);
                };
                SURFACE.with_borrow(|surface| {
                    if surface.finished() {
                        return draw(image.data(), 0);
                    }
                    // Dicampur per potongan 64 baris, supaya tidak perlu salinan seukuran jendela
                    let strip = (width * 4 * 64) as usize;
                    let mut mixed = Vec::with_capacity(strip);
                    for (i, new) in image.data().chunks(strip).enumerate() {
                        surface.mix(new, i * strip, &mut mixed);
                        draw(&mixed, i as u32 * 64);
                    }
                });
            });
            let _ = EndPaint(window, &area);
        }
        WM_ERASEBKGND => return LRESULT(1),
        WM_SIZE => { with_app(App::resize); }
        WM_DPICHANGED => {
            let area = &*(l.0 as *const RECT);
            let _ = SetWindowPos(window, None, area.left, area.top, area.right - area.left, area.bottom - area.top, SWP_NOZORDER | SWP_NOACTIVATE);
            with_app(App::resize);
        }
        WM_GETMINMAXINFO => {
            let scale = GetDpiForWindow(window).max(96) as f32 / 96.0;
            (*(l.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: (780.0 * scale) as i32, y: (480.0 * scale) as i32 };
        }
        WM_TIMER if w.0 == MOVE => { with_app(App::animate); }
        WM_TIMER => {
            if !IsIconic(window).as_bool() {
                with_app(|app| if app.view.playing { app.tick() });
            }
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE => {
            let (x, y) = point();
            if let Some(later) = with_app(|app| app.mouse(message, x, y)).flatten() {
                run_later(later);
            }
        }
        WM_CHAR => {
            if let Some(letter) = char::from_u32(w.0 as u32) {
                with_app(|app| app.letter(letter));
            }
        }
        WM_DROPFILES => {
            let files = songs::dropped(HDROP(w.0 as _));
            with_app(|app| app.dropped(files));
        }
        WM_MOUSEWHEEL => {
            let steps = (w.0 >> 16) as i16 as f32 / 120.0;
            with_app(|app| {
                if let Some((_, control)) = &mut app.control {
                    control.wheel(steps);
                    SetTimer(Some(window), MOVE, 10, None);
                }
            });
        }
        WM_SETCURSOR if (l.0 & 0xffff) as u32 == HTCLIENT => {
            let hand = with_app(|app| app.control.as_ref().is_some_and(|c| c.1.is_hovering())).unwrap_or(false);
            SetCursor(LoadCursorW(None, if hand { IDC_HAND } else { IDC_ARROW }).ok());
            return LRESULT(1);
        }
        WM_DESTROY => {
            // Menutup jendela melepas seluruh memorinya. Lirik tetap berjalan.
            with_app(|app| app.control = None);
            SURFACE.set(Surface::default());
            // Kembalikan sisa memori yang sudah kosong ke Windows
            if let Ok(heap) = GetProcessHeap() {
                HeapCompact(heap, HEAP_FLAGS(0));
            }
        }
        _ => return DefWindowProcW(window, message, w, l),
    }
    LRESULT(0)
}

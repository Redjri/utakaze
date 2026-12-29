//! Thread overlay: mengikuti lagu, meminta lirik, dan menggambar lirik di layar.
//! Terpisah dari jendela kontrol, jadi lirik tetap mulus saat jendela itu digeser.
use super::{album, bridge::{self, Bridge}, camera, http, player, layers::{Layer, Layers}, recorder, screen::{self, Display, Pointer}, ui, unix_ms, Mailbox, Parts, Window};
use crate::{
    canvas::{Affine, Canvas, Draw},
    collage::{self, compose, layout},
    control::{Command, Player, View, Sharing},
    language::t,
    library::{Queue, Tune},
    lyrics::{matching::{from_browser, song_key}, service::LyricsService, Lyrics, Status, Track},
    shelf::{lyrics_file, read_text, timed},
    music::{self, demo, demo::DemoPlayer, loopback, position::PositionEstimator, Session},
    overlay::{Frame, Overlay, Song, BACK, FRONT},
    person::{Follow, Seat},
    film::nv12,
    settings::{Move, Backdrop, Collage, Color, Cutout, Decor, Effect, Filter, Font, Frame as Border, Scraps, Tone, Mode, Performance, Person, Quality, Settings, Shape, Source, Timer, Weight},
    look::{Grade, Style},
    shutter::{hit, Button, Now, Shutter},
    stage::{develop, shaped, Stage},
    studio::Order,
    moves::{self, Moves, Reel, Score},
    upright::{self, Upright},
    wear::Outfit,
    text::{Fonts, MIDDLE},
};
use std::{
    cell::RefCell,
    path::PathBuf,
    sync::{atomic::{AtomicBool, Ordering}, mpsc::{channel, sync_channel, Receiver, Sender, SyncSender}, Arc, Mutex},
    time::Instant,
};
use windows::Win32::{
    Foundation::*,
    Graphics::Dwm::{DwmGetCompositionTimingInfo, DWM_TIMING_INFO},
    Graphics::Gdi::{GetDC, GetDeviceCaps, ReleaseDC, VREFRESH},
    System::{LibraryLoader::GetModuleHandleW, Performance::{QueryPerformanceCounter, QueryPerformanceFrequency}, Threading::*},
    UI::{Shell::{SHQueryUserNotificationState, QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN}, HiDpi::GetDpiForSystem, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub enum Message {
    Settings(Box<Settings>),
    Command(Command),
    Sessions(Vec<Session>),
    Lyrics(String, Result<Lyrics, String>),
    Heard(loopback::Heard),
    /// Memutar daftar ini, mulai dari lagu ke sekian.
    Play(Vec<Tune>, usize),
    Tune(player::State),
    /// Lirik buatan pengguna untuk lagu ini baru saja berubah.
    LyricsChanged,
    Camera(camera::Report),
    /// Tombol di jendela kamera ditekan.
    Press(Button),
    /// Gambar kamera yang sedang di-zoom ditarik sejauh ini, dalam piksel jendela.
    Pan(i32, i32),
    /// Kabar singkat untuk ditampilkan di jendela kamera.
    News(&'static str),
    /// Video selesai ditulis, atau gagal.
    Recorded(Result<(), i32>),
    /// Kamera virtual selesai dipasang atau dilepas.
    Setup { install: bool, done: bool },
    Quit,
}

/// Keadaan yang dibaca jendela kontrol.
#[derive(Default)]
pub struct Shared {
    pub view: View,
    /// Pergeseran lirik yang baru saja diubah lewat mouse.
    pub moved: Option<(f32, f32)>,
    /// Perubahan pengaturan dari tombol di jendela kamera.
    pub changes: Vec<fn(&mut Settings)>,
}

const SLEEP_AFTER: f64 = 4.0;
const FADE_OUT: f32 = 0.9;
const FADE_IN: f32 = 0.45;
const RETRY_LYRICS: f64 = 20.0;

enum EditEvent {
    Press,
    Drag,
    Release,
    Done,
}

thread_local! {
    static EDIT_EVENTS: RefCell<Vec<EditEvent>> = const { RefCell::new(Vec::new()) };
}

/// Hanya mencatat kejadian. Semuanya diolah nanti di putaran utama.
unsafe extern "system" fn window_procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let event = match message {
        WM_LBUTTONDOWN => {
            SetCapture(window);
            Some(EditEvent::Press)
        }
        WM_MOUSEMOVE => Some(EditEvent::Drag),
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            Some(EditEvent::Release)
        }
        WM_KEYDOWN if w.0 == VK_ESCAPE.0 as usize || w.0 == VK_RETURN.0 as usize => Some(EditEvent::Done),
        _ => None,
    };
    match event {
        Some(event) => {
            EDIT_EVENTS.with_borrow_mut(|events| events.push(event));
            LRESULT(0)
        }
        None => DefWindowProcW(window, message, w, l),
    }
}

struct Lookup {
    since: f64,
    changed_at: f64,
}

/// Info lagu untuk mencari lirik. Judul dari browser dirapikan dulu.
fn track_of(session: &Session) -> Track {
    let track = Track { title: session.title.clone(), artist: session.artist.clone(), album: session.album.clone(), duration: session.duration };
    if session.is_web() { from_browser(track) } else { track }
}

/// Panjang lagu yang berubah sebanyak ini berarti pencarian tadi memakai data lama.
const DURATION_CHANGED: f64 = 1.5;

/// Wajah biasanya sedikit di atas tengah gambar kamera.
const FACE: (f32, f32) = (0.5, 0.36);

/// Bagian khusus Utakaze Camera: lirik digambar di atas gambar kamera, bukan di desktop.
struct Studio {
    display: Display,
    stage: Stage,
    seat: Seat,
    upright: Upright,
    follow: Follow,
    /// Gerakan kamera, dan memori untuk menggambarnya.
    moves: Moves,
    reel: Reel,
    /// Ukuran jendela terakhir, dan sejak kapan.
    area: ((usize, usize), f64),
    shared: Arc<camera::Shared>,
    reader: Option<std::thread::JoinHandle<()>>,
    parts: Parts,
    pointer: Arc<Pointer>,
    /// Titik gambar kamera yang di-zoom.
    aim: (f32, f32),
    shutter: Shutter,
    /// Seberapa terlihat tombolnya (0-1).
    buttons: f32,
    /// Kapan foto diambil, selama masih menghitung mundur.
    photo_at: Option<f64>,
    flash: f32,
    news: Option<(String, f64)>,
    film: Option<Film>,
    /// Video yang masih ditulis sampai selesai.
    writing: Option<std::thread::JoinHandle<()>>,
    /// Jalan ke kamera virtual, kalau sudah dipasang.
    bridge: Option<Bridge>,
    small: Vec<u32>,
    /// Bingkai dan stiker yang sudah digambar, dan untuk pilihan apa.
    trim: Option<(Trim, Canvas)>,
    /// Foto kolase yang sudah diambil.
    shots: Vec<collage::Shot>,
}

type Trim = (Border, Tone, Scraps, usize, usize);

/// Video yang sedang direkam.
struct Film {
    shots: SyncSender<recorder::Shot>,
    used: Receiver<Vec<u32>>,
    size: (usize, usize),
    since: f64,
    next: f64,
}

const NEWS_TIME: f64 = 4.0;
/// Tombol menghilang setelah mouse diam selama ini, dalam milidetik.
const BUTTONS_TIME: f64 = 2500.0;

pub struct Core {
    studio: Option<Studio>,
    mailbox: Mailbox,
    shared: Arc<Mutex<Shared>>,
    ui: Window,
    cache: PathBuf,
    /// Folder koleksi lagu, bersama dengan aplikasi satunya.
    shelf: PathBuf,
    queue: Queue,
    player: Option<Sender<player::Order>>,
    /// Lagu dari koleksi yang sedang diputar.
    own: Option<Session>,
    /// Berapa berkas berturut-turut yang tidak bisa diputar.
    failures: usize,
    clock: Instant,
    settings: Settings,
    sessions: Vec<Session>,
    session: Option<Session>,
    estimator: PositionEstimator,
    demo: DemoPlayer,
    source: Option<Source>,
    track_key: String,
    lookup: Option<Lookup>,
    /// Panjang lagu yang dipakai saat mencari lirik.
    searched: f64,
    retry_at: Option<f64>,
    view: View,
    overlay: Overlay,
    layers: Layers,
    touches: RefCell<Vec<crate::overlay::Touch>>,
    editor: Option<Layer>,
    drag: Option<(POINT, (f32, f32))>,
    awake: bool,
    idle_since: Option<f64>,
    /// Seberapa terlihat seluruh lirik (0-1), selalu berubah perlahan.
    shown: f32,
    shown_at: f64,
    listening: Option<Arc<AtomicBool>>,
    area: RECT,
    scale: f32,
    refresh_time: f64,
    period: f64,
    /// Pengaturan yang dipakai menggambar. Bisa lebih ringan dari pilihan pengguna.
    drawn: Settings,
    fullscreen: bool,
    /// Rata-rata waktu kerja per gambar, dan apakah kecepatannya sedang diturunkan.
    load: f64,
    eased: bool,
    eased_at: f64,
    frames: u64,
    measured: f64,
}

pub fn spawn(receiver: Receiver<Message>, mailbox: Mailbox, shared: Arc<Mutex<Shared>>, ui: Window, settings: Settings, cache: PathBuf, shelf: PathBuf, parts: Option<Parts>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut core = Core {
            studio: None,
            mailbox, shared, ui, cache, shelf,
            queue: Queue::default(),
            player: None,
            own: None,
            failures: 0,
            drawn: settings.clone(),
            settings,
            clock: Instant::now(),
            sessions: Vec::new(),
            session: None,
            estimator: PositionEstimator::default(),
            demo: DemoPlayer::default(),
            source: None,
            track_key: String::new(),
            lookup: None,
            searched: 0.0,
            retry_at: None,
            view: View::default(),
            overlay: Overlay::default(),
            layers: Layers::default(),
            touches: RefCell::default(),
            editor: None,
            drag: None,
            awake: false,
            idle_since: None,
            shown: 0.0,
            shown_at: 0.0,
            listening: None,
            area: RECT::default(),
            scale: 1.0,
            refresh_time: 1.0 / 60.0,
            period: 1.0 / 60.0,
            fullscreen: false,
            load: 0.0,
            eased: false,
            eased_at: 0.0,
            frames: 0,
            measured: f64::MIN,
        };
        if let Some(parts) = parts {
            core.open_studio(parts);
        }
        core.run(receiver);
    })
}

impl Core {
    fn now(&self) -> f64 {
        self.clock.elapsed().as_secs_f64()
    }

    fn run(&mut self, receiver: Receiver<Message>) {
        unsafe {
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_procedure),
                hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
                lpszClassName: super::layers::CLASS,
                hCursor: LoadCursorW(None, IDC_SIZEALL).unwrap_or_default(),
                ..Default::default()
            };
            RegisterClassW(&class);
        }
        // Timer biasa Windows hanya teliti 15 ms. Yang ini cukup teliti untuk animasi halus.
        let timer = unsafe {
            CreateWaitableTimerExW(None, None, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0)
                .or_else(|_| CreateWaitableTimerExW(None, None, 0, TIMER_ALL_ACCESS.0))
        }.expect("timer Windows");
        let handles = [self.mailbox.event(), timer];

        self.measure_screen();
        self.refresh();
        let mut last = self.now();
        let mut next_frame = 0.0;
        loop {
            unsafe {
                let mut message = MSG::default();
                while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&message);
                }
            }
            while let Ok(message) = receiver.try_recv() {
                if matches!(message, Message::Quit) {
                    self.listen(false);
                    if let Some(mut studio) = self.studio.take() {
                        // Tunggu sampai kameranya benar-benar mati
                        studio.shared.stop.store(true, Ordering::Relaxed);
                        let _ = studio.reader.take().map(|reader| reader.join());
                        // Videonya diselesaikan dulu, supaya bisa diputar
                        studio.film = None;
                        let _ = studio.writing.take().map(|writing| writing.join());
                    }
                    self.editor = None;
                    self.layers.clear();
                    return;
                }
                self.receive(message);
            }
            let events = EDIT_EVENTS.with_borrow_mut(std::mem::take);
            events.into_iter().for_each(|event| self.edit(event));
            self.look_up_lyrics();

            let now = self.now();
            if now - self.measured > 2.0 {
                self.measure_screen();
            }
            let opacity = self.wakefulness(now);
            let wait = if self.awake || self.studio.is_some() {
                // Pesan Windows bisa membangunkan kita lebih awal. Tetap tunggu jadwalnya,
                // supaya tidak menggambar lebih sering dari yang bisa ditampilkan layar.
                if now >= next_frame {
                    // Pakai jam layar, bukan jam saat kita bangun yang selalu meleset sedikit.
                    // Dengan begitu jarak gerak di setiap gambar sama besar.
                    let time = if now - next_frame < self.period { next_frame } else { now };
                    let started = self.now();
                    self.frames += 1;
                    self.render(time, (time - last).clamp(0.001, 0.1) as f32, opacity);
                    self.watch_load(self.now() - started);
                    last = time;
                    next_frame = self.next_refresh(time + self.period);
                }
                (next_frame - self.now()).max(0.001)
            } else if self.lookup.is_some() || self.view.playing {
                0.1
            } else {
                2.0
            };
            unsafe {
                let due = -((wait * 1e7) as i64); // Minus berarti "sekian waktu dari sekarang"
                let _ = SetWaitableTimer(timer, &due, 0, None, None, false);
                MsgWaitForMultipleObjects(Some(&handles), false, INFINITE, QS_ALLINPUT);
            }
        }
    }

    fn measure_screen(&mut self) {
        self.measured = self.now();
        unsafe {
            let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut self.area as *mut RECT as _), Default::default());
            self.scale = GetDpiForSystem() as f32 / 96.0;
            let screen = GetDC(None);
            let rate = GetDeviceCaps(Some(screen), VREFRESH) as f64;
            ReleaseDC(None, screen);
            self.refresh_time = 1.0 / if (50.0..=500.0).contains(&rate) { rate } else { 60.0 };
            // Game atau video layar penuh sedang berjalan
            let state = SHQueryUserNotificationState();
            // Jendela kamera yang sedang layar penuh bukan game
            self.fullscreen = self.studio.is_none() && state.is_ok_and(|state| state == QUNS_BUSY || state == QUNS_RUNNING_D3D_FULL_SCREEN);
        }
        self.plan();
    }

    /// Menentukan berapa gambar per detik dan seberapa ramai layarnya.
    fn plan(&mut self) {
        let mut mode = self.settings.performance;
        if self.fullscreen && mode == Performance::Balanced {
            mode = Performance::Light;
        }
        let rate = 1.0 / self.refresh_time;
        // Berapa kali layar berganti untuk satu gambar baru
        let every = match mode {
            _ if self.eased => (rate / 30.0).round(),
            Performance::Light => (rate / 30.0).round(),
            Performance::Balanced => (rate / 60.0).round(),
            // Kamera paling cepat 60 gambar per detik
            Performance::Smooth if self.studio.is_some() => (rate / 60.0).round(),
            Performance::Smooth => (rate / 121.0).ceil(),
        };
        // Selalu kelipatan dari layar, supaya jarak antargambar tetap sama
        self.period = every.max(1.0) * self.refresh_time;
        self.drawn = self.settings.clone();
        if mode == Performance::Light {
            self.drawn.decor_amount = (self.settings.decor_amount * 0.5).max(3.0);
            if self.fullscreen {
                self.drawn.decor = Decor::Off;
            }
        }
    }

    /// Kalau komputernya tidak sanggup, turunkan kecepatan daripada tersendat-sendat.
    fn watch_load(&mut self, spent: f64) {
        self.load += (spent - self.load) * 0.05;
        let now = self.now();
        let share = self.load / self.period;
        let change = if self.eased { share < 0.12 && now - self.eased_at > 20.0 } else { share > 0.6 && now - self.eased_at > 3.0 };
        if change {
            (self.eased, self.eased_at) = (!self.eased, now);
            self.plan();
        }
    }

    /// Saat layar berganti gambar yang paling dekat dengan `ideal`.
    fn next_refresh(&self, ideal: f64) -> f64 {
        let now = self.now();
        let mut info = DWM_TIMING_INFO { cbSize: size_of::<DWM_TIMING_INFO>() as u32, ..Default::default() };
        let (mut counter, mut frequency) = (0, 0);
        let known = unsafe {
            DwmGetCompositionTimingInfo(HWND::default(), &mut info).is_ok()
                && QueryPerformanceCounter(&mut counter).is_ok()
                && QueryPerformanceFrequency(&mut frequency).is_ok()
        };
        let (blank, refresh) = (info.qpcVBlank, info.qpcRefreshPeriod);
        if !known || blank == 0 || refresh == 0 || frequency == 0 {
            return ideal.max(now);
        }
        let step = refresh as f64 / frequency as f64;
        let last = now - (counter as f64 - blank as f64) / frequency as f64;
        // Info yang janggal (layar lain atau driver tertentu) diabaikan
        if (step / self.refresh_time - 1.0).abs() > 0.2 || (now - last).abs() > 1.0 {
            return ideal.max(now);
        }
        let mut next = last + ((ideal - last) / step).round() * step;
        while next <= now {
            next += step;
        }
        next
    }

    fn receive(&mut self, message: Message) {
        match message {
            Message::Settings(settings) => {
                if let Some(player) = self.player.as_ref().filter(|_| settings.volume != self.settings.volume) {
                    let _ = player.send(player::Order::Volume(settings.volume));
                }
                let zoom = (settings.camera_zoom != self.settings.camera_zoom).then_some(settings.camera_zoom);
                self.settings = *settings;
                crate::language::set(self.settings.language);
                if let Some(studio) = self.studio.as_mut().filter(|_| zoom == Some(1.0)) {
                    studio.aim = FACE;
                }
                self.plan();
                self.direct_camera();
                if let Some(zoom) = zoom {
                    self.tell_text(format!("{zoom:.1}x"));
                }
                if self.settings.mode == Mode::Scatter {
                    self.set_editing(false);
                }
                if self.source != Some(self.settings.source) {
                    self.refresh();
                }
            }
            Message::Sessions(sessions) => {
                self.sessions = sessions;
                self.refresh();
            }
            Message::Lyrics(key, result) if key == format!("{}\n{}", self.track_key, self.searched) => match result {
                Ok(lyrics) => {
                    (self.view.status, self.view.word_sync) = (lyrics.status, lyrics.word_sync);
                    self.view.plain = Arc::new(lyrics.plain);
                    self.set_song(lyrics.lines);
                }
                Err(_) => {
                    self.view.status = Status::Error;
                    self.retry_at = Some(self.now() + RETRY_LYRICS);
                    self.publish();
                }
            },
            Message::Lyrics(..) | Message::Quit => {}
            Message::Play(songs, at) => {
                self.queue = Queue::new(songs, at, unix_ms() as u64);
                self.failures = 0;
                self.open_tune();
            }
            Message::Tune(state) => self.follow_tune(state),
            Message::LyricsChanged => {
                if self.session.is_some() {
                    self.start_lookup();
                    self.publish();
                }
            }
            Message::Heard(loopback::Heard::Beat(strength)) => {
                if self.view.playing && self.drag.is_none() {
                    if self.settings.beat {
                        self.overlay.hit(strength);
                    }
                    if let Some(studio) = self.studio.as_mut().filter(|_| self.settings.camera_move != Move::Off) {
                        studio.moves.hit(strength, self.clock.elapsed().as_secs_f64());
                    }
                }
            }
            Message::Heard(loopback::Heard::Working(working)) => {
                self.view.beat_error = !working;
                self.publish();
            }
            Message::Camera((state, cameras)) => {
                (self.view.camera, self.view.cameras) = (state, cameras);
                self.publish();
            }
            Message::Press(button) => self.press(button),
            Message::Pan(x, y) => self.pan(x as f32, y as f32),
            Message::News(text) => self.tell(text),
            Message::Setup { install, done } => {
                self.share_camera();
                self.tell(match (done, install) {
                    (false, _) => "Kamera virtual tidak bisa diubah. Izinkan saat Windows bertanya.",
                    (true, true) => "Kamera virtual terpasang. Buka lagi Discord supaya kameranya muncul.",
                    (true, false) => "Kamera virtual dilepas.",
                });
            }
            Message::Recorded(done) => {
                if let Some(studio) = &mut self.studio {
                    studio.film = None;
                    let _ = studio.writing.take().map(|writing| writing.join());
                }
                self.view.recording = false;
                self.publish();
                match done {
                    Ok(()) => self.tell("Video tersimpan"),
                    // Kodenya membantu mencari penyebabnya
                    Err(code) => self.tell_text(format!("{} ({code:08X})", t("Video tidak bisa direkam. Di Windows edisi N, pasang Media Feature Pack dulu."))),
                }
            }
            Message::Command(command) => match command {
                Command::Photo => self.press(Button::Photo),
                Command::Record => self.press(Button::Record),
                Command::ShareCamera | Command::UnshareCamera => {
                    if let Some(studio) = &self.studio {
                        (studio.parts.share)(command == Command::ShareCamera, self.mailbox.clone());
                    }
                }
                Command::ToggleVisible => {
                    self.view.visible = !self.view.visible;
                    if !self.view.visible {
                        self.set_editing(false);
                    }
                    self.publish();
                }
                Command::ToggleEditing => self.set_editing(!self.view.editing),
                Command::TogglePlay if self.view.player == Player::Own => {
                    if let Some(player) = &self.player {
                        let _ = player.send(player::Order::Toggle);
                    }
                }
                Command::Seek(position) if self.view.player == Player::Own => {
                    if let Some(player) = &self.player {
                        let _ = player.send(player::Order::Seek(position));
                    }
                }
                Command::Next | Command::Previous => {
                    if self.queue.step(command == Command::Next, false, self.settings.shuffle, self.settings.repeat) {
                        self.failures = 0;
                        self.open_tune();
                    }
                }
                Command::StopTune => self.stop_tune(),
                Command::TogglePlay if self.view.player == Player::Demo => {
                    self.demo.toggle();
                    self.refresh();
                }
                Command::Seek(position) if self.view.player == Player::Demo => {
                    self.demo.seek(position);
                    self.refresh();
                }
                _ => {}
            },
        }
    }

    /// Menentukan lagu yang aktif dari sumber yang dipilih.
    fn refresh(&mut self) {
        let source = self.settings.source;
        if self.source.replace(source) != Some(source) {
            self.track_key.clear();
        }
        if source == Source::Demo {
            if self.track_key != "demo" {
                self.track_key = "demo".into();
                self.lookup = None;
                self.demo = DemoPlayer::default();
                self.view.title = t(demo::TITLE).into();
                self.view.artist = "Utakaze".into();
                (self.view.player, self.view.status, self.view.word_sync) = (Player::Demo, Status::Synced, false);
                (self.view.duration, self.session) = (demo::DURATION, None);
                self.set_song(demo::lines());
            }
            self.view.playing = self.demo.playing;
            self.publish();
            return;
        }
        let all: Vec<Session> = self.own.iter().chain(&self.sessions).cloned().collect();
        self.session = music::choose(&all, source).cloned();
        self.estimator.update(self.session.as_ref(), unix_ms() as i64);
        match &self.session {
            None => {
                if !self.track_key.is_empty() || self.view.status != Status::Idle {
                    self.track_key.clear();
                    self.lookup = None;
                    self.view = View { visible: self.view.visible, editing: self.view.editing, beat_error: self.view.beat_error, camera: self.view.camera, cameras: std::mem::take(&mut self.view.cameras), recording: self.view.recording, sharing: self.view.sharing, broken: self.view.broken, ..View::default() };
                    self.set_song(Vec::new());
                }
            }
            Some(session) => {
                (self.view.playing, self.view.duration) = (session.playing, session.duration);
                let key = format!("{}\n{}\n{}\n{}", session.app, session.title, session.artist, session.album);
                if key != self.track_key {
                    self.track_key = key;
                    self.view.title = session.title.clone();
                    self.view.artist = session.artist.clone();
                    self.view.key = song_key(&track_of(session).title, &track_of(session).artist);
                    self.view.plain = Default::default();
                    self.view.file = if session.is_own() { self.queue.now().map_or(String::new(), |tune| tune.file.clone()) } else { String::new() };
                    self.view.player = match session {
                        s if s.is_own() => Player::Own,
                        s if s.is_spotify() => Player::Spotify,
                        s if s.is_youtube_app() => Player::YouTube,
                        s if s.is_browser() => Player::Browser,
                        _ => Player::Other,
                    };
                    self.start_lookup();
                    self.set_song(Vec::new());
                } else if self.lookup.is_none() && session.duration > 0.0 && (session.duration - self.searched).abs() > DURATION_CHANGED {
                    // Browser sering mengabarkan judul baru sebelum panjang lagunya
                    self.start_lookup();
                }
            }
        }
        self.publish();
    }

    fn start_lookup(&mut self) {
        (self.view.status, self.view.word_sync) = (Status::Loading, false);
        self.lookup = Some(Lookup { since: self.now(), changed_at: unix_ms() });
        self.retry_at = None;
    }

    fn look_up_lyrics(&mut self) {
        let now = self.now();
        if self.retry_at.is_some_and(|time| now >= time) {
            self.start_lookup();
        }
        let (Some(lookup), Some(session)) = (&self.lookup, &self.session) else { return };
        // Durasi sering baru terisi sesaat setelah lagu berganti. Tunggu sampai Windows
        // mengabarkan posisi lagu yang baru, tetapi tidak lebih dari 0,7 detik.
        let ready = session.duration > 0.0 && session.updated_at as f64 > lookup.changed_at - 1000.0;
        if now - lookup.since < if ready { 0.1 } else { 0.7 } {
            return;
        }
        self.lookup = None;
        self.searched = session.duration;
        let track = track_of(session);
        // Lirik untuk lagu sendiri disimpan di folder bersama, supaya tetap ada tanpa internet
        let cache_folder = if session.is_own() { self.shelf.join("lyrics-cache") } else { self.cache.clone() };
        let service = LyricsService { cache_folder, fetch: http::fetch };
        let (mailbox, key) = (self.mailbox.clone(), format!("{}\n{}", self.track_key, self.searched));
        // Yang dibuat atau dipilih pengguna selalu didahulukan, lalu berkas .lrc di samping lagunya
        let mut files = vec![lyrics_file(&self.shelf, &self.view.key)];
        if session.is_own() && !self.view.file.is_empty() {
            files.push(PathBuf::from(&self.view.file).with_extension("lrc"));
        }
        std::thread::spawn(move || {
            let own = files.iter().filter_map(|file| read_text(file)).map(|text| timed(&text, track.duration)).find(|lines| !lines.is_empty());
            let found = match own {
                Some(lines) => Ok(Lyrics { lines, ..Lyrics::empty(Status::Own) }),
                None => service.find(&track),
            };
            mailbox.send(Message::Lyrics(key, found));
        });
    }

    /// Memutar lagu yang sedang ditunjuk antrean.
    fn open_tune(&mut self) {
        let Some(tune) = self.queue.now().cloned() else { return self.stop_tune() };
        let mailbox = self.mailbox.clone();
        let volume = self.settings.volume;
        let player = self.player.get_or_insert_with(|| player::start(volume, move |state| mailbox.send(Message::Tune(state))));
        let _ = player.send(player::Order::Open(tune.file));
        self.view.broken = false;
        // Lagu yang sama diputar lagi tetap dianggap baru, supaya posisinya mulai dari awal
        self.own = Some(Session { app: music::OWN.into(), title: tune.title, artist: tune.artist, album: tune.album, playing: false, duration: tune.duration, updated_at: unix_ms() as i64, ..Default::default() });
        self.refresh();
        self.view.file = self.queue.now().map_or(String::new(), |tune| tune.file.clone());
        self.publish();
    }

    fn follow_tune(&mut self, state: player::State) {
        let Some(own) = &mut self.own else { return };
        if state.failed {
            self.failures += 1;
            self.view.broken = true;
            // Lewati yang rusak, tetapi jangan berputar terus kalau semuanya rusak
            if self.failures < self.queue.songs.len().min(5) && self.queue.step(true, true, self.settings.shuffle, self.settings.repeat) {
                self.open_tune();
                self.view.broken = true;
                return self.publish();
            }
            return self.stop_tune();
        }
        if state.ended {
            if self.queue.step(true, true, self.settings.shuffle, self.settings.repeat) { self.open_tune() } else { self.stop_tune() }
            return;
        }
        if state.playing {
            self.failures = 0;
        }
        // Panjang dari info berkasnya selalu sama, jadi lirik yang tersimpan mudah ditemukan lagi
        let duration = if own.duration > 0.0 { own.duration } else { state.duration };
        *own = Session { playing: state.playing, position: state.position, duration, updated_at: unix_ms() as i64, ..own.clone() };
        self.refresh();
    }

    fn stop_tune(&mut self) {
        (self.player, self.own) = (None, None);
        self.refresh();
    }

    fn set_song(&mut self, lines: Vec<crate::lyrics::Line>) {
        self.overlay.set_song(Song { title: self.view.title.clone(), artist: self.view.artist.clone(), duration: self.view.duration, lines });
        self.publish();
    }

    fn position(&self) -> f64 {
        if self.view.player == Player::Demo { self.demo.position() } else { self.estimator.position(unix_ms()) }
    }

    /// Mengabarkan keadaan terbaru ke jendela kontrol.
    fn publish(&mut self) {
        self.view.position = self.position();
        self.shared.lock().unwrap().view = self.view.clone();
        unsafe { let _ = PostMessageW(Some(self.ui.handle()), ui::VIEW_CHANGED, WPARAM(0), LPARAM(0)); }
    }

    /// Setelah musik berhenti atau liriknya habis, overlay memudar lalu tidur. Saat tidur,
    /// tidak ada jendela, tidak ada gambar, dan suara komputer tidak dibaca.
    fn wakefulness(&mut self, now: f64) -> f32 {
        let position = self.position() + self.settings.delay();
        let singing = self.view.playing && self.overlay.is_needed(position, &self.drawn);
        let needed = self.view.visible && (self.view.editing || singing);
        let mut target = 1.0;
        if needed {
            self.idle_since = None;
            if !self.awake {
                (self.awake, self.shown, self.shown_at) = (true, 0.0, now);
            }
        } else if self.awake {
            let idle = now - *self.idle_since.get_or_insert(now);
            if idle >= if self.view.visible { SLEEP_AFTER } else { 0.0 } {
                target = 0.0;
            }
        }
        let passed = (now - self.shown_at).max(0.0) as f32;
        self.shown_at = now;
        self.shown = if target > self.shown { (self.shown + passed / FADE_IN).min(1.0) } else { (self.shown - passed / FADE_OUT).max(target) };
        if self.awake && target == 0.0 && self.shown <= 0.0 {
            self.awake = false;
            self.overlay.clear();
            self.layers.clear();
        }
        let moving = self.studio.is_some() && self.settings.camera_move != Move::Off && self.view.playing;
        self.listen(self.awake && self.settings.beat || moving);
        self.settings.opacity / 100.0 * crate::motion::ease_in_out(self.shown)
    }

    fn listen(&mut self, wanted: bool) {
        match (wanted, &self.listening) {
            (true, None) => {
                let flag = Arc::new(AtomicBool::new(true));
                let mailbox = self.mailbox.clone();
                loopback::listen(flag.clone(), move |heard| mailbox.send(Message::Heard(heard)));
                self.listening = Some(flag);
            }
            (false, Some(flag)) => {
                flag.store(false, Ordering::Relaxed);
                self.listening = None;
            }
            _ => {}
        }
    }

    fn open_studio(&mut self, parts: Parts) {
        let Some((window, pointer)) = screen::open(self.ui, self.mailbox.clone()) else { return };
        let shared = Arc::new(camera::Shared::default());
        self.studio = Some(Studio {
            display: Display::new(window), stage: Stage::default(), seat: Seat::default(), upright: Upright::default(), follow: Follow::default(), moves: Moves::default(), reel: Reel::default(), area: ((0, 0), 0.0), shared: shared.clone(), reader: None,
            parts, pointer, aim: FACE, shutter: Shutter::default(), buttons: 0.0, photo_at: None, flash: 0.0, news: None, film: None, writing: None, bridge: None, small: Vec::new(), trim: None, shots: Vec::new(),
        });
        let studio = self.studio.as_ref().unwrap();
        *studio.shared.area.lock().unwrap() = studio.display.area();
        self.direct_camera();
        let reader = (parts.watch)(shared, self.mailbox.clone());
        self.studio.as_mut().unwrap().reader = Some(reader);
        self.share_camera();
    }

    /// Meneruskan pilihan pengguna ke thread kamera.
    fn direct_camera(&mut self) {
        let (settings, Some(studio)) = (&self.settings, &self.studio) else { return };
        *studio.shared.wanted.lock().unwrap() = camera::Wanted {
            id: settings.camera.clone(),
            // Gambar tegak hanya memakai bagian tengahnya, jadi perlu kamera yang lebih tajam
            tall: if settings.quality == Quality::Full || settings.shape != Shape::Wide && settings.quality == Quality::Hd { 1080 } else { 720 },
            order: Order {
                size: (0, 0),
                mirror: settings.mirror,
                zoom: settings.camera_zoom,
                aim: studio.aim,
                green: settings.cutout == Cutout::Green,
                shape: settings.shape,
                detect: settings.effect != Effect::Off || settings.person != Person::Front || settings.dim > 0.0 || settings.backdrop != Backdrop::Plain,
                outfit: Outfit { hat: settings.hat, glasses: settings.glasses, extra: settings.extra },
                style: Style { filter: settings.filter, amount: settings.filter_amount / 100.0, grade: Grade::of(settings), backdrop: settings.backdrop, blur: settings.blur / 100.0, dim: settings.dim / 100.0, wall: wall(settings) },
            },
        };
        studio.display.set_topmost(settings.camera_on_top);
    }

    /// Menyiapkan kamera virtual sesuai yang terpasang sekarang.
    fn share_camera(&mut self) {
        let Some(studio) = &mut self.studio else { return };
        let ready = (studio.parts.is_shared)();
        studio.bridge = if ready { studio.bridge.take().or_else(Bridge::create) } else { None };
        self.view.sharing = if ready { Sharing::Ready } else { Sharing::Missing };
        self.publish();
    }

    fn tell(&mut self, text: &'static str) {
        self.tell_text(t(text).into());
    }

    fn tell_text(&mut self, text: String) {
        let now = self.now();
        if let Some(studio) = &mut self.studio {
            studio.news = Some((text, now));
        }
    }

    fn pan(&mut self, x: f32, y: f32) {
        let zoom = self.settings.camera_zoom;
        // Bagian lebar kamera yang terlihat. Gambar tegak bisa digeser walaupun tidak di-zoom.
        let share = match self.settings.shape { Shape::Wide => 1.0, Shape::Square => 9.0 / 16.0, Shape::Tall => 81.0 / 256.0 };
        let Some(studio) = self.studio.as_mut().filter(|_| zoom > 1.0 || share < 1.0) else { return };
        let (area, stage) = (studio.area.0, (studio.stage.width as f32, studio.stage.height as f32));
        let shown = (area.0 as f32 / stage.0).min(area.1 as f32 / stage.1).max(0.01) * zoom;
        let x = if self.settings.mirror { -x } else { x };
        let (edge, side) = (0.5 / zoom, 0.5 * share / zoom);
        studio.aim = ((studio.aim.0 - x * share / (stage.0 * shown)).clamp(side, 1.0 - side), (studio.aim.1 - y / (stage.1 * shown)).clamp(edge, 1.0 - edge));
        self.direct_camera();
    }

    fn press(&mut self, button: Button) {
        let now = self.now();
        let Some(studio) = &mut self.studio else { return };
        let live = studio.shared.photo.lock().unwrap().is_some();
        let change: fn(&mut Settings) = match button {
            Button::Photo if live => {
                let wait = seconds(self.settings.timer) as f64;
                // Ditekan sekali lagi selama menghitung mundur: batal
                studio.photo_at = if studio.photo_at.is_some() { None } else { Some(now + wait) };
                studio.shots.clear();
                return;
            }
            Button::Record if studio.film.is_some() => {
                studio.film = None; // Perekamnya menyelesaikan videonya sendiri, lalu memberi kabar
                return self.tell("Menyimpan video...");
            }
            Button::Record if live && studio.writing.is_none() => return self.start_film(now),
            Button::Photo | Button::Record => return,
            Button::Menu => {
                unsafe { let _ = PostMessageW(Some(self.ui.handle()), ui::OPEN, WPARAM(0), LPARAM(0)); }
                return;
            }
            Button::Timer => |s| s.timer = after(Timer::ALL, s.timer, 1),
            Button::Closer => |s| s.camera_zoom = (s.camera_zoom * 1.08).min(4.0),
            Button::Farther => |s| s.camera_zoom = if s.camera_zoom < 1.1 { 1.0 } else { s.camera_zoom / 1.08 },
            Button::Next => |s| s.filter = after(Filter::ALL, s.filter, 1),
            Button::Previous => |s| s.filter = after(Filter::ALL, s.filter, Filter::ALL.len() - 1),
        };
        self.shared.lock().unwrap().changes.push(change);
        unsafe { let _ = PostMessageW(Some(self.ui.handle()), ui::VIEW_CHANGED, WPARAM(0), LPARAM(0)); }
    }

    fn start_film(&mut self, now: f64) {
        let Some(studio) = &mut self.studio else { return };
        let Some(file) = album::new_file("mp4") else { return self.tell("Folder Gambar tidak bisa dibuka.") };
        let size = (studio.stage.width, studio.stage.height);
        // Paling banyak 3 gambar menunggu. Kalau penyandinya kewalahan, sebagian gambar dilewati.
        let ((shots, waiting), (used, spare)) = (sync_channel(3), channel());
        let job = recorder::Job { file, size, sound: self.settings.sound, shots: waiting, used };
        studio.writing = Some((studio.parts.record)(job, self.mailbox.clone()));
        studio.film = Some(Film { shots, used: spare, size, since: now, next: now });
        self.view.recording = true;
        self.publish();
    }

    /// Menggambar kamera, lalu lirik di atasnya.
    fn render_studio(&mut self, now: f64, delta: f32, opacity: f32) {
        let position = self.position() + self.settings.delay();
        let panel = crate::presets::panel(self.settings.theme);
        let Some(studio) = &mut self.studio else { return };
        let watched = studio.bridge.as_ref().is_some_and(Bridge::is_read);
        let sharing = match &studio.bridge {
            Some(_) if watched => Sharing::Used,
            Some(_) => Sharing::Ready,
            None => Sharing::Missing,
        };
        if self.view.sharing != sharing {
            self.view.sharing = sharing;
            self.publish();
        }
        let Some(studio) = &mut self.studio else { return };
        if studio.display.is_hidden() && studio.film.is_none() && !watched {
            return;
        }
        // Selama jendelanya ditarik, tunggu dulu. Ukuran baru berarti liriknya disusun ulang.
        let area = studio.display.area();
        if area != studio.area.0 {
            studio.area = (area, now);
        }
        let ready = now - studio.area.1 > 0.25 && area.0 > 0 && area.1 > 0;
        let wanted = match self.settings.quality {
            Quality::Light => Some(area).filter(|_| ready),
            Quality::Hd => Some(shaped(720, self.settings.shape)),
            Quality::Full => Some(shaped(1080, self.settings.shape)),
        };
        // Ukuran video tidak bisa berubah di tengah rekaman
        if let Some(wanted) = wanted.filter(|_| studio.film.is_none()) {
            *studio.shared.area.lock().unwrap() = wanted;
        }
        let area = *studio.shared.area.lock().unwrap();
        let photo = studio.shared.photo.lock().unwrap().clone();
        let photo = photo.as_deref();
        studio.stage.begin(photo, crate::stage::fit(crate::stage::crop(area, self.settings.shape), area), panel);
        let screen = (studio.stage.width as f32, studio.stage.height as f32);
        // Foto untuk kolase diambil tanpa bingkai, karena bingkainya dipasang di hasil akhirnya
        let shoot = photo.is_some() && studio.photo_at.is_some_and(|time| now >= time);
        let part = shoot && self.settings.collage != Collage::Off;
        let wanted = (self.settings.frame, self.settings.tone, self.settings.scraps, studio.stage.width, studio.stage.height);
        if wanted.0 == Border::Off && wanted.2 == Scraps::Off {
            studio.trim = None;
        } else if photo.is_some() && !part {
            if studio.trim.as_ref().is_none_or(|trim| trim.0 != wanted) {
                studio.trim = Some((wanted, collage::trim(wanted.0, wanted.1, wanted.2, wanted.3, wanted.4)));
            }
            if self.settings.camera_move == Move::Off {
                studio.stage.add(&studio.trim.as_ref().unwrap().1, None, false);
            }
        }
        let tall = screen.1 > screen.0;
        let scale = if tall { upright::scale(screen.0, screen.1) } else { screen.1 / 800.0 };
        let person = photo.and_then(|photo| photo.person.as_ref()).filter(|person| person.found);
        let body = studio.follow.step(person, delta);
        let mut settings = self.drawn.clone();
        let mut avoid = person.filter(|_| settings.person == Person::Around).map(|person| person.grid);
        if tall && settings.person != Person::Behind {
            avoid = Some(studio.upright.arrange(person, &body, delta, &mut settings, screen, scale));
        } else {
            studio.seat.arrange(person, now, delta, &mut settings, screen, scale);
            if tall {
                (settings.width, settings.offset_x) = (88.0, 0.0);
            }
        }
        settings.width *= moves::room(self.settings.camera_move, self.settings.move_power / 100.0);
        if self.awake {
            let frame = Frame {
                now, delta, position, screen, scale, opacity,
                playing: self.view.playing,
                settings: &settings,
                touches: &self.touches,
                turn: None, // Gambarnya selalu baru, jadi semua bagian digambar setiap kali
                avoid: avoid.as_ref(),
                body: Some(if tall { upright::narrow(body) } else { body }),
                outline: person.map(|person| &person.grid),
            };
            let (stage, behind) = (&mut studio.stage, if tall { settings.person == Person::Behind } else { settings.person != Person::Front });
            self.overlay.draw(&frame, &mut |key, canvas| stage.add(canvas, photo, key & BACK != 0 || (key & FRONT == 0 && behind)));
        }
        if photo.is_some() {
            // Kamera yang bergerak membawa liriknya, tetapi bingkainya tetap diam
            let score = Score { position, playing: self.view.playing, lines: self.overlay.lines() };
            let shot = studio.moves.step(now, delta, &score, self.settings.camera_move, self.settings.move_power / 100.0, person.map(|_| body.head));
            if let Some(shot) = shot {
                let stage = &mut studio.stage;
                studio.reel.film(&shot, &mut stage.pixels, stage.width, stage.height);
            }
            if self.settings.camera_move == Move::Off {
                studio.reel = Reel::default();
            } else if let Some(trim) = studio.trim.as_ref().filter(|_| !part) {
                studio.stage.add(&trim.1, None, false);
            }
        }
        if photo.is_none() {
            studio.stage.add(&notice(t(self.view.camera.message()), scale, screen), None, false);
        }
        if shoot {
            (studio.photo_at, studio.flash) = (None, 1.0);
            let shot = (studio.stage.pixels.clone(), studio.stage.width, studio.stage.height);
            let look = (self.settings.collage, self.settings.frame, self.settings.tone, self.settings.scraps);
            let count = layout(look.0).0.len();
            if part {
                studio.shots.push(shot.clone());
                if studio.shots.len() < count {
                    // Beri waktu untuk berganti gaya
                    studio.photo_at = Some(now + seconds(self.settings.timer).max(3) as f64);
                    studio.news = Some((format!("{} {}/{count}", t("Foto"), studio.shots.len() + 1), now));
                }
            }
            if !part || studio.shots.len() >= count {
            let shots = std::mem::take(&mut studio.shots);
            let mailbox = self.mailbox.clone();
            std::thread::spawn(move || {
                let (pixels, width, height) = if part { framed(&shots, look) } else { shot };
                let saved = album::save_photo(&pixels, width, height).is_some();
                mailbox.send(Message::News(if saved { "Foto tersimpan" } else { "Foto tidak bisa disimpan. Periksa ruang kosong di komputer." }));
            });
            }
        }
        studio.film(now);
        if watched {
            studio.share();
        }

        // Tombol dan kabar hanya di layar
        let (size, scale) = (studio.display.area(), studio.display.scale());
        let quiet = unix_ms() - studio.pointer.moved.load(Ordering::Relaxed) as f64;
        let hover = hit(size, scale, studio.pointer.x.load(Ordering::Relaxed) as f32, studio.pointer.y.load(Ordering::Relaxed) as f32).filter(|_| quiet < BUTTONS_TIME);
        studio.buttons = (studio.buttons + if quiet < BUTTONS_TIME { delta / 0.15 } else { -delta / 0.4 }).clamp(0.0, 1.0);
        studio.flash = (studio.flash - delta / 0.35).max(0.0);
        studio.news.take_if(|(_, since)| now - *since >= NEWS_TIME);
        let state = Now {
            shown: studio.buttons,
            hover,
            filter: t(self.settings.filter.label()),
            timer: seconds(self.settings.timer),
            recording: studio.film.as_ref().map(|film| now - film.since),
            countdown: studio.photo_at.map(|time| time - now).filter(|left| *left > 0.0),
            flash: studio.flash,
            news: studio.news.as_ref().map(|(text, since)| (text.as_str(), ((NEWS_TIME - (now - since)) / 0.4) as f32)),
        };
        let shutter = &mut studio.shutter;
        studio.display.show(&studio.stage, panel, |view| shutter.draw(view, scale, &state));
    }

    fn render(&mut self, now: f64, delta: f32, opacity: f32) {
        if self.studio.is_some() {
            return self.render_studio(now, delta, opacity);
        }
        let position = self.position() + self.settings.delay();
        let frame = Frame {
            now, delta, position,
            playing: self.view.playing,
            settings: &self.drawn,
            screen: ((self.area.right - self.area.left) as f32, (self.area.bottom - self.area.top) as f32),
            scale: self.scale,
            opacity,
            touches: &self.touches,
            turn: (self.drawn.performance != Performance::Smooth && !self.eased).then_some(self.frames),
            avoid: None,
            body: None,
            outline: None,
        };
        let origin = (self.area.left, self.area.top);
        self.layers.set_topmost(self.settings.always_on_top);
        if self.view.editing {
            let area = self.overlay.line_box(&frame);
            if let Some(editor) = &mut self.editor {
                editor.show(&edit_frame(area, self.scale, frame.screen, crate::presets::panel(self.settings.theme)), origin);
            }
        }
        let layers = &mut self.layers;
        self.overlay.draw(&frame, &mut |key, canvas| layers.show(key, canvas, origin));
        self.layers.finish();
    }

    /// Mode geser: sebuah bingkai muncul di belakang lirik dan bisa diseret dengan mouse.
    fn set_editing(&mut self, editing: bool) {
        let editing = editing && self.settings.mode != Mode::Scatter && self.studio.is_none();
        if editing == self.view.editing {
            return;
        }
        self.view.editing = editing;
        self.drag = None;
        self.editor = None;
        if editing {
            self.view.visible = true;
            self.editor = Layer::new(true, true).ok();
            if let Some(editor) = &self.editor {
                unsafe {
                    let _ = SetForegroundWindow(editor.window);
                    let _ = SetFocus(Some(editor.window));
                }
            }
            self.layers.clear(); // Dibuat ulang supaya lirik berada di depan bingkai
        }
        self.publish();
    }

    fn edit(&mut self, event: EditEvent) {
        let mut cursor = POINT::default();
        unsafe { let _ = GetCursorPos(&mut cursor); }
        match event {
            EditEvent::Press => self.drag = Some((cursor, (self.settings.offset_x, self.settings.offset_y))),
            EditEvent::Drag => {
                if let Some((start, offset)) = self.drag {
                    self.settings.offset_x = offset.0 + (cursor.x - start.x) as f32 / self.scale;
                    self.settings.offset_y = offset.1 + (cursor.y - start.y) as f32 / self.scale;
                    (self.drawn.offset_x, self.drawn.offset_y) = (self.settings.offset_x, self.settings.offset_y);
                }
            }
            EditEvent::Release => {
                if self.drag.take().is_some() {
                    self.shared.lock().unwrap().moved = Some((self.settings.offset_x, self.settings.offset_y));
                    self.publish();
                }
            }
            EditEvent::Done => self.set_editing(false),
        }
    }
}

/// Warna tema untuk mengganti latar kamera, sedikit lebih terang di bawah.
fn wall(settings: &Settings) -> (u32, u32) {
    let (dark, light) = (crate::presets::panel(settings.theme), settings.highlight_color);
    let part = |a: u8, b: u8, share: f32| (a as f32 + (b as f32 - a as f32) * share) as u32;
    let color = |share: f32| 0xff000000 | part(dark.0, light.0, share) << 16 | part(dark.1, light.1, share) << 8 | part(dark.2, light.2, share);
    (color(0.06), color(0.34))
}

impl Studio {
    /// Menitipkan gambar terbaru ke kamera virtual. Hanya saat ada yang melihatnya.
    fn share(&mut self) {
        let (Some(bridge), stage) = (&self.bridge, &self.stage) else { return };
        let size = (stage.width, stage.height);
        if size.0 <= bridge::MOST.0 && size.1 <= bridge::MOST.1 {
            return bridge.write(size, |out| nv12(&stage.pixels, size.0, size.1, out));
        }
        let fitted = crate::stage::fit(size, bridge::MOST);
        develop(|y| &stage.pixels[y * size.0..][..size.0], size, fitted, false, &mut self.small);
        bridge.write(fitted, |out| nv12(&self.small, fitted.0, fitted.1, out));
    }

    /// Menyerahkan gambar terbaru ke perekam, 30 kali per detik.
    fn film(&mut self, now: f64) {
        let (Some(film), stage) = (&mut self.film, &self.stage) else { return };
        if now + 0.002 < film.next {
            return;
        }
        film.next = (film.next + 1.0 / 30.0).max(now);
        let mut pixels = film.used.try_recv().unwrap_or_default();
        // Bentuk gambarnya bisa berubah kalau kameranya diganti
        develop(|y| &stage.pixels[y * stage.width..][..stage.width], (stage.width, stage.height), film.size, false, &mut pixels);
        let _ = film.shots.try_send(recorder::Shot { pixels, time: Instant::now() });
    }
}

/// Kolase dari foto-foto yang sudah diambil, lengkap dengan bingkai dan stikernya.
fn framed(shots: &[collage::Shot], (cells, frame, tone, scraps): (Collage, Border, Tone, Scraps)) -> collage::Shot {
    let (pixels, width, height) = compose(shots, cells, frame, tone, 2160);
    let mut stage = Stage { width, height, pixels };
    if frame != Border::Off || scraps != Scraps::Off {
        stage.add(&collage::trim(frame, tone, scraps, width, height), None, false);
    }
    (stage.pixels, width, height)
}

fn seconds(timer: Timer) -> u32 {
    match timer {
        Timer::Off => 0,
        Timer::Three => 3,
        Timer::Ten => 10,
    }
}

/// Pilihan sesudah `now` di daftarnya, memutar kembali ke awal.
fn after<T: Copy + PartialEq>(all: &[T], now: T, step: usize) -> T {
    all[(all.iter().position(|v| *v == now).unwrap_or(0) + step) % all.len()]
}

/// Tulisan di bagian bawah jendela kamera selama gambarnya belum ada.
fn notice(text: &str, scale: f32, screen: (f32, f32)) -> Canvas {
    let (mut canvas, size) = (Canvas::default(), 20.0 * scale);
    let sprite = Fonts::default().sprite(text, Font::Kaku, Weight::Normal, size);
    let width = (sprite.advance + size * 2.0).min(screen.0);
    let (left, top) = ((screen.0 - width) / 2.0, screen.1 - size * 5.0);
    canvas.reset(left as i32, top as i32, width as usize, (size * 2.4) as usize);
    canvas.draw_all(&[Draw {
        place: Affine::new(screen.0 / 2.0, top + size * 1.2, 0.0, 0.0, 1.0, 1.0),
        center: (sprite.origin.0 + sprite.advance / 2.0, sprite.origin.1 - size * MIDDLE),
        sprite: &sprite, color: Color::hex(0xffffff), glow: None, alpha: 0.85, blur: 0.0, ghost: 0.0,
    }]);
    canvas
}

fn edit_frame((x, y, w, h): (f32, f32, f32, f32), scale: f32, screen: (f32, f32), color: Color) -> Canvas {
    let mut canvas = Canvas::default();
    let (hint, pad) = (30.0 * scale, 10.0 * scale);
    let (left, top) = ((x - pad).max(0.0), (y - pad - hint).max(0.0));
    let (right, bottom) = ((x + w + pad).min(screen.0), (y + h + pad).min(screen.1));
    canvas.reset(left as i32, top as i32, (right - left) as usize, (bottom - top) as usize);
    let (width, height) = (right - left, bottom - top);
    let line = 2.0 * scale;
    canvas.rounded(left, top, width, height, 4.0 * scale, color, 0.7);
    canvas.rounded(left + line, top + line, width - line * 2.0, 3.0 * scale, 1.5 * scale, Color::hex(0xffffff), 0.5);
    let size = 14.0 * scale;
    let sprite = Fonts::default().sprite(t("Seret ke tempat yang Anda mau, lalu tekan Esc"), Font::Maru, Weight::Normal, size);
    canvas.draw_all(&[Draw {
        place: Affine::new(left + width / 2.0, top + hint * 0.6, 0.0, 0.0, 1.0, 1.0),
        center: (sprite.origin.0 + sprite.advance / 2.0, sprite.origin.1 - size * MIDDLE),
        sprite: &sprite, color: Color::hex(0xffffff), glow: None, alpha: 1.0, blur: 0.0, ghost: 0.0,
    }]);
    canvas
}

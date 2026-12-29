//! Jembatan antara inti Utakaze dan halaman web di aplikasi Android.
//!
//! JavaScript menulis data ke memori dari `space(panjang)`, memanggil fungsinya, lalu membaca
//! hasilnya. Modul ini dipakai dua kali: di halaman utama untuk lirik dan warna, dan di
//! pekerja latar belakang untuk mengenali orang dan wajah.
#![allow(clippy::missing_safety_doc)]
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{cell::RefCell, collections::{BTreeSet, HashMap}, io::{Read, Seek, SeekFrom}};
use utakaze::{
    collage::{self, layout, pieces, STICKERS},
    library::{self, Library},
    look::{Grade, Look},
    lyrics::{matching::{from_browser, song_key}, service::LyricsService, Line, Track},
    music::{beat::BeatTracker, demo, position::PositionEstimator, Session},
    moves::{self, Moves, Score, Take},
    overlay::{reading, Frame, Overlay, Song, Touch, BACK, FRONT},
    person::{head::{Head, Heads}, Body, Detector, Follow, Person, Seat, COLUMNS, ROWS},
    presets,
    settings::*,
    shelf, tags,
    text::{give_font, take_missing},
    upright::{self, Upright},
    wear::{face_light, shape::Shape, Outfit},
};

#[link(wasm_import_module = "env")]
extern "C" {
    /// Satu potongan lirik siap ditampilkan. Piksel 0xAARRGGBB, sudah dikalikan transparansinya.
    fn piece(pixels: *const u32, x: i32, y: i32, width: usize, height: usize, behind: i32);
}

#[derive(Default)]
struct Answer {
    head: Vec<f32>,
    edges: Vec<f32>,
}

#[derive(Default)]
struct App {
    input: Vec<u8>,
    output: Vec<u8>,
    settings: Settings,
    look: Look,
    /// Tabel warna dan angka lain untuk kartu grafis.
    curves: Vec<u8>,
    tone: Vec<f32>,
    outfit: Outfit,
    parts: Vec<(Vec<f32>, Vec<u32>)>,
    overlay: Overlay,
    song: Option<(Track, Vec<Line>)>,
    estimator: PositionEstimator,
    touches: RefCell<Vec<Touch>>,
    seat: Seat,
    follow: Follow,
    person: Option<Person>,
    upright: Upright,
    moves: Moves,
    /// Kepala orang di gambar terakhir, supaya kameranya bergerak ke arahnya.
    face: Option<(f32, f32)>,
    shot: Vec<f32>,
    beats: BeatTracker,
    shown: f32,
    // Bagian pekerja latar belakang
    pixels: Vec<u32>,
    detector: Option<Detector>,
    heads: Option<Heads>,
    light: Option<f32>,
    answer: Answer,
    /// Liriknya ditata sendiri oleh pengguna di mode edit.
    placed: bool,
}

thread_local!(static APP: RefCell<App> = RefCell::new(App::default()));

fn with<T>(work: impl FnOnce(&mut App) -> T) -> T {
    APP.with_borrow_mut(work)
}

impl App {
    fn text<T: for<'a> Deserialize<'a>>(&self, length: usize) -> Option<T> {
        serde_json::from_slice(self.input.get(..length)?).ok()
    }

    fn say(&mut self, value: &impl Serialize) -> usize {
        self.output = serde_json::to_vec(value).unwrap_or_default();
        self.output.len()
    }

    fn show_song(&mut self) {
        let (track, lines) = self.song.clone().unwrap_or_default();
        self.overlay.set_song(Song { title: track.title, artist: track.artist, duration: track.duration, lines });
    }
}

/// Tempat JavaScript menulis masukan.
#[no_mangle]
pub extern "C" fn space(length: usize) -> *mut u8 {
    with(|app| {
        // Font bisa sebesar 20 MB. Sesudahnya memorinya dilepas lagi.
        if app.input.capacity() > length * 4 + (1 << 20) {
            app.input = Vec::new();
        }
        app.input.resize(length, 0);
        app.input.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn output() -> *const u8 {
    with(|app| app.output.as_ptr())
}

/// Daftar semua pilihan dengan namanya dalam dua bahasa, dan pengaturan awalnya.
#[no_mangle]
pub extern "C" fn menu() -> usize {
    fn names(label: &str) -> [String; 2] {
        [Language::Indonesia, Language::English].map(|language| {
            utakaze::language::set(language);
            utakaze::language::t(label).to_string()
        })
    }
    fn list<T: Copy + Serialize>(all: &[T], label: fn(T) -> &'static str) -> Value {
        all.iter().map(|v| json!([v, names(label(*v))])).collect()
    }
    let mut start = Settings { person: utakaze::settings::Person::Around, font_size: 30.0, dim: 0.0, mode: Mode::Cinematic, decor: Decor::Off, ..Settings::default() };
    start.guided = false;
    let menu = json!({
        "settings": start,
        "filter": list(Filter::ALL, Filter::label),
        "backdrop": list(Backdrop::ALL, Backdrop::label),
        "frame": utakaze::settings::Frame::ALL.iter().map(|frame| json!([frame, names(frame.label()), collage::inset(*frame, true), collage::inset(*frame, false)])).collect::<Vec<_>>(),
        "tone": utakaze::settings::Tone::ALL.iter().map(|tone| json!([tone, names(tone.label()), collage::tone(*tone).0, collage::tone(*tone).1])).collect::<Vec<_>>(),
        "stickers": STICKERS.iter().map(|(key, name, _)| json!([key, names(name)])).collect::<Vec<_>>(),
        "scraps": Scraps::ALL.iter().map(|set| json!([set, names(set.label()), pieces(*set).iter().map(|p| json!([p.key, p.x, p.y, p.size, p.turn])).collect::<Vec<_>>()])).collect::<Vec<_>>(),
        "collage": Collage::ALL.iter().map(|set| json!([set, names(set.label()), layout(*set).0, layout(*set).1])).collect::<Vec<_>>(),
        "hat": list(Hat::ALL, Hat::label),
        "glasses": list(Glasses::ALL, Glasses::label),
        "extra": list(Extra::ALL, Extra::label),
        "outfits": presets::OUTFITS.iter().map(|(name, hat, glasses, extra)| json!([names(name), { "hat": hat, "glasses": glasses, "extra": extra }])).collect::<Vec<_>>(),
        "effect": list(Effect::ALL, Effect::label),
        "cameraMove": list(Move::ALL, Move::label),
        "mode": list(Mode::ALL, Mode::label),
        "person": list(utakaze::settings::Person::ALL, utakaze::settings::Person::label),
        "decor": list(Decor::ALL, Decor::label),
        "animation": list(Animation::ALL, Animation::label),
        // Dua font ini hanya ada di Windows
        "font": list(&Font::ALL.iter().copied().filter(|font| !matches!(font, Font::Segoe | Font::Georgia | Font::Own)).collect::<Vec<_>>(), Font::label),
        "colors": presets::COLORS.iter().map(|c| json!([names(c.name), c.text, c.highlight])).collect::<Vec<_>>(),
        "motions": presets::ANIMATIONS.iter().map(|preset| {
            let mut after = start.clone();
            preset.apply(&mut after);
            let (before, after) = (serde_json::to_value(&start).unwrap(), serde_json::to_value(&after).unwrap());
            // Hanya nilai milik preset geraknya, supaya pilihan lain tidak ikut berubah
            let keys = ["animation", "duration", "wordsPerGroup", "spread", "hold", "beat", "zoom", "shake", "punch", "depth"];
            let mut change: serde_json::Map<String, Value> = keys.iter().map(|key| (key.to_string(), after[key].clone())).collect();
            if before["decor"] != after["decor"] {
                change.insert("decor".into(), after["decor"].clone());
            }
            json!([names(preset.name), change])
        }).collect::<Vec<_>>(),
    });
    with(|app| app.say(&menu))
}

/// Menerima seluruh pengaturan. Hasilnya: apakah bentuk aksesorinya berubah.
#[no_mangle]
pub extern "C" fn settings(length: usize) -> bool {
    with(|app| {
        let Some(saved) = app.text::<Value>(length) else { return false };
        app.settings = Settings::from_json(&saved);
        utakaze::language::set(app.settings.language);
        let s = &app.settings;
        app.look.choose(s.filter, s.filter_amount / 100.0, Grade::of(s));
        app.curves = (0..256).flat_map(|i| [app.look.curves[0][i], app.look.curves[1][i], app.look.curves[2][i], 255]).collect();
        let (dark, light) = (presets::panel(s.theme), s.highlight_color);
        let wall = |share: f32| [(dark.0, light.0), (dark.1, light.1), (dark.2, light.2)].map(|(a, b)| (a as f32 + (b as f32 - a as f32) * share) / 255.0);
        let backdrop = Backdrop::ALL.iter().position(|v| *v == s.backdrop).unwrap_or(0) as f32;
        app.tone = vec![app.look.color as f32 / 256.0, app.look.edge, app.look.grain, s.dim / 100.0, backdrop, s.blur / 100.0];
        app.tone.extend(wall(0.06));
        app.tone.extend(wall(0.34));
        let outfit = Outfit { hat: s.hat, glasses: s.glasses, extra: s.extra };
        let changed = outfit != app.outfit;
        if changed {
            app.outfit = outfit;
            app.parts = if outfit.is_empty() { Vec::new() } else { outfit.build().iter().map(flat).collect() };
        }
        changed
    })
}

/// Titik-titik satu bentuk: letak, arah, warna, kilap, logam, dan tembus pandang.
fn flat(shape: &Shape) -> (Vec<f32>, Vec<u32>) {
    let vertices = shape.vertices.iter().flat_map(|v| {
        let s = v.stuff;
        [v.at[0], v.at[1], v.at[2], v.normal[0], v.normal[1], v.normal[2], s.color[0], s.color[1], s.color[2], s.gloss, s.metal, s.alpha]
    }).collect();
    (vertices, shape.triangles.iter().flatten().copied().collect())
}

#[no_mangle]
pub extern "C" fn curves() -> *const u8 {
    with(|app| app.curves.as_ptr())
}

#[no_mangle]
pub extern "C" fn tone() -> *const f32 {
    with(|app| app.tone.as_ptr())
}

/// Bagian aksesori ke-`i` (0 = kepala yang menutupi, 1 = padat, 2 = bening). Hasilnya alamat dan
/// banyaknya angka untuk titik dan segitiganya, atau kosong.
#[no_mangle]
pub extern "C" fn gear(i: usize) -> *const u32 {
    with(|app| {
        let numbers = app.parts.get(i).map_or([0; 4], |(v, t)| [v.as_ptr() as u32, v.len() as u32, t.as_ptr() as u32, t.len() as u32]);
        app.output = numbers.iter().flat_map(|n| n.to_le_bytes()).collect();
        // Vec<u8> tidak selalu sejajar 4 bita, jadi JavaScript membacanya dengan DataView
        app.output.as_ptr() as *const u32
    })
}

/// Menyimpan gambar untuk JavaScript sebagai RGBA biasa, bentuk yang dipakai ImageData.
fn show(app: &mut App, image: Option<resvg::tiny_skia::Pixmap>) -> *const u8 {
    app.output = image.map_or(Vec::new(), |image| image.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect());
    app.output.as_ptr()
}

/// Bingkai yang dipilih di pengaturan.
#[no_mangle]
pub extern "C" fn frame_image(width: u32, height: u32) -> *const u8 {
    with(|app| {
        let image = collage::frame(app.settings.frame, app.settings.tone, width, height);
        show(app, image)
    })
}

/// Satu stiker. Masukan: kuncinya.
#[no_mangle]
pub extern "C" fn sticker_image(length: usize, size: u32) -> *const u8 {
    with(|app| {
        let image = app.text::<String>(length).and_then(|key| collage::sticker(&key, size));
        show(app, image)
    })
}

/// Mencari lirik. Masukan: lagu dan jawaban LRCLIB sejauh ini. Hasil: alamat yang masih perlu
/// diambil, atau liriknya.
#[no_mangle]
pub extern "C" fn find_lyrics(length: usize) -> usize {
    #[derive(Deserialize)]
    struct Question {
        title: String,
        artist: String,
        album: String,
        duration: f64,
        web: bool,
        answers: HashMap<String, (u32, String)>,
    }
    thread_local! {
        static ANSWERS: RefCell<HashMap<String, (u32, String)>> = RefCell::default();
        static NEEDED: RefCell<BTreeSet<String>> = RefCell::default();
    }
    fn fetch(path: &str) -> Result<(u32, Vec<u8>), String> {
        ANSWERS.with_borrow(|answers| answers.get(path).map(|(code, body)| (*code, body.clone().into_bytes()))).ok_or_else(|| {
            NEEDED.with_borrow_mut(|needed| needed.insert(path.into()));
            "belum diambil".into()
        })
    }
    with(|app| {
        let Some(question) = app.text::<Question>(length) else { return app.say(&json!({ "error": "masukan" })) };
        let track = Track { title: question.title, artist: question.artist, album: question.album, duration: question.duration };
        let track = if question.web { from_browser(track) } else { track };
        ANSWERS.set(question.answers);
        NEEDED.set(BTreeSet::new());
        let found = LyricsService { cache_folder: Default::default(), fetch }.download(&track);
        ANSWERS.set(HashMap::new());
        let needed = NEEDED.take();
        match found {
            _ if !needed.is_empty() => app.say(&json!({ "need": needed })),
            Ok(lyrics) => app.say(&json!({ "lyrics": lyrics })),
            Err(error) => app.say(&json!({ "error": error })),
        }
    })
}

/// Awal dan akhir sebuah berkas musik. Bagian tengahnya hanya suara, jadi tidak perlu ikut disalin.
struct Ends<'a> {
    head: &'a [u8],
    tail: &'a [u8],
    length: u64,
    at: u64,
}

impl Read for Ends<'_> {
    fn read(&mut self, out: &mut [u8]) -> std::io::Result<usize> {
        let tail = self.length - self.tail.len() as u64;
        let from = if self.at < self.head.len() as u64 {
            &self.head[self.at as usize..]
        } else if self.at >= tail && self.at < self.length {
            &self.tail[(self.at - tail) as usize..]
        } else {
            &[]
        };
        let count = from.len().min(out.len());
        out[..count].copy_from_slice(&from[..count]);
        self.at += count as u64;
        Ok(count)
    }
}

impl Seek for Ends<'_> {
    fn seek(&mut self, to: SeekFrom) -> std::io::Result<u64> {
        let to = match to {
            SeekFrom::Start(at) => at as i64,
            SeekFrom::End(at) => self.length as i64 + at,
            SeekFrom::Current(at) => self.at as i64 + at,
        };
        self.at = u64::try_from(to).map_err(|_| std::io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}

/// Judul, penyanyi, dan panjang lagu. Masukan: nama berkas (`name` bita), awal berkas (`head` bita),
/// lalu akhirnya. `total` = ukuran berkas seluruhnya.
#[no_mangle]
pub extern "C" fn read_tags(length: usize, name: usize, head: usize, total: f64) -> usize {
    with(|app| {
        let (title, data) = app.input[..length].split_at(name);
        let (head, tail) = data.split_at(head);
        let found = tags::read(Ends { head, tail, length: total as u64, at: 0 }, &String::from_utf8_lossy(title));
        let answer = json!({ "title": found.title, "artist": found.artist, "album": found.album, "duration": found.duration });
        app.say(&answer)
    })
}

/// Membaca berkas playlist. Masukan: nama dan isinya.
#[no_mangle]
pub extern "C" fn read_lists(length: usize) -> usize {
    with(|app| {
        let (name, text) = app.text::<(String, String)>(length).unwrap_or_default();
        app.say(&library::parse(&name, text.as_bytes()))
    })
}

/// Isi satu playlist, dengan berkas yang cocok dari koleksi.
#[no_mangle]
pub extern "C" fn open_list(length: usize) -> usize {
    with(|app| {
        let (library, list) = app.text::<(Library, Option<usize>)>(length).unwrap_or_default();
        app.say(&library.open(list))
    })
}

/// Nama tetap untuk satu lagu, dari judul dan penyanyinya.
#[no_mangle]
pub extern "C" fn name_song(length: usize) -> usize {
    with(|app| {
        let (title, artist) = app.text::<(String, String)>(length).unwrap_or_default();
        app.say(&song_key(&title, &artist))
    })
}

/// Lirik buatan pengguna, dari teks LRC dan panjang lagunya.
#[no_mangle]
pub extern "C" fn read_lyrics(length: usize) -> usize {
    with(|app| {
        let (text, duration) = app.text::<(String, f64)>(length).unwrap_or_default();
        app.say(&shelf::timed(&text, duration))
    })
}

/// Kamus cara baca huruf Jepang untuk romaji.
#[no_mangle]
pub extern "C" fn reading_book() {
    with(|app| reading::give_book(std::mem::take(&mut app.input)));
}

/// Memasang lagu dan liriknya. Tanpa masukan: tidak ada lagu.
#[no_mangle]
pub extern "C" fn song(length: usize) {
    #[derive(Deserialize)]
    struct Playing {
        title: String,
        artist: String,
        duration: f64,
        lines: Vec<Line>,
    }
    with(|app| {
        app.song = app.text::<Playing>(length).map(|p| (Track { title: p.title, artist: p.artist, album: String::new(), duration: p.duration }, p.lines));
        app.show_song();
    });
}

#[no_mangle]
pub extern "C" fn demo_song() -> usize {
    with(|app| app.say(&json!({ "title": demo::TITLE, "artist": "Utakaze", "duration": demo::DURATION, "lines": demo::lines() })))
}

/// Kabar terbaru dari pemutar musik. Waktu dalam milidetik Unix.
#[no_mangle]
pub extern "C" fn music(length: usize, now: f64) {
    #[derive(Deserialize)]
    struct Playing {
        app: String,
        title: String,
        artist: String,
        album: String,
        playing: bool,
        position: f64,
        duration: f64,
    }
    with(|app| {
        let session = app.text::<Playing>(length).map(|p| Session { app: p.app, title: p.title, artist: p.artist, album: p.album, playing: p.playing, position: p.position, duration: p.duration, rate: 1.0, updated_at: now as i64 });
        app.estimator.update(session.as_ref(), now as i64);
    });
}

#[no_mangle]
pub extern "C" fn position(now: f64) -> f64 {
    with(|app| app.estimator.position(now))
}

/// Letak orang dari pekerja latar belakang, seperti yang ditulis `look`.
#[no_mangle]
pub extern "C" fn person(length: usize) {
    with(|app| {
        let numbers: Vec<f32> = app.input[..length].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        app.person = (numbers.len() >= FIXED && numbers[1] > 0.0).then(|| {
            let body = (numbers[2] > 0.0).then(|| Body { head: (numbers[3], numbers[4]), head_width: numbers[5], width: numbers[6] });
            Person::known(std::array::from_fn(|i| numbers[HEAD + i]), true, body)
        });
    });
}

/// Mode edit: lirik disusun di tengah gambar, lalu JavaScript memindahkannya sesuai keinginan pengguna.
#[no_mangle]
pub extern "C" fn place_lyrics(on: bool) {
    with(|app| app.placed = on);
}

/// Menggambar lirik di posisi lagu `position`. Setiap potongannya dikirim lewat `piece`.
#[no_mangle]
pub extern "C" fn draw(now: f64, delta: f32, position: f64, playing: bool, width: f32, height: f32) {
    with(|app| {
        let position = position + app.settings.timing as f64;
        let needed = playing && app.overlay.is_needed(position, &app.settings);
        app.shown = (app.shown + if needed { delta / 0.45 } else { -delta / 0.9 }).clamp(0.0, 1.0);
        let person = app.person.as_ref();
        let body = app.follow.step(person, delta);
        app.face = person.map(|_| body.head);
        if app.shown <= 0.0 {
            return;
        }
        let mut settings = app.settings.clone();
        // Gambar tegak lebih sempit, jadi ukuran hurufnya mengikuti lebarnya
        // Layar HP kecil, jadi hurufnya lebih besar dari versi Windows.
        let scale = if height > width { upright::scale(width, height) } else { height / 600.0 };
        let place = settings.person;
        let tall = height > width;
        let mut safe = person.map(|person| person.grid);
        if app.placed {
            safe = None;
            (settings.position, settings.width, settings.offset_x, settings.offset_y) = (Place::Center, if tall { 88.0 } else { 80.0 }, 0.0, 0.0);
        } else if tall && place != utakaze::settings::Person::Behind {
            safe = Some(app.upright.arrange(person, &body, delta, &mut settings, (width, height), scale));
        } else {
            app.seat.arrange(person, now, delta, &mut settings, (width, height), scale);
            // Baris paling atas sering tertutup tombol aplikasi
            if let Some(grid) = &mut safe {
                grid[..COLUMNS * 2].fill(1.0);
            }
            if tall {
                (settings.width, settings.offset_x) = (88.0, 0.0);
            }
        }
        settings.width *= moves::room(settings.camera_move, settings.move_power / 100.0);
        let frame = Frame {
            now, delta, position, playing, scale,
            screen: (width, height),
            opacity: app.shown * settings.opacity / 100.0,
            settings: &settings,
            touches: &app.touches,
            turn: None,
            avoid: safe.as_ref().filter(|_| place == utakaze::settings::Person::Around || (tall && place == utakaze::settings::Person::Front)),
            body: Some(if tall { upright::narrow(body) } else { body }),
            outline: person.map(|person| &person.grid),
        };
        let behind = if tall || app.placed { place == utakaze::settings::Person::Behind } else { place != utakaze::settings::Person::Front };
        app.overlay.draw(&frame, &mut |key, canvas| {
            if canvas.pixels.is_empty() {
                return;
            }
            // Elemen bergerak bukan bagian dari liriknya, jadi tidak ikut dipindahkan
            let loose = (key & (BACK | FRONT) == 0 && key >= 600_000) as i32;
            let behind = key & BACK != 0 || (key & FRONT == 0 && behind);
            // Aman: JavaScript hanya membaca pikselnya selama panggilan ini
            unsafe { piece(canvas.pixels.as_ptr(), canvas.x, canvas.y, canvas.width, canvas.height, behind as i32 | loose << 1) };
        });
    });
}

/// Kerasnya bass dari lagu yang diputar sendiri. Lagu aplikasi lain tidak bisa didengar di HP,
/// jadi gerakan kameranya mengikuti awal setiap kata.
#[no_mangle]
pub extern "C" fn bass(level: f64, now: f64) {
    with(|app| if let Some(strength) = app.beats.process(level, now) {
        app.moves.hit(strength, now);
    });
}

/// Gerakan kamera untuk gambar ini: 13 angka untuk kartu grafis, atau kosong kalau kameranya diam.
#[no_mangle]
pub extern "C" fn camera(now: f64, delta: f32, position: f64, playing: bool) -> *const f32 {
    with(|app| {
        let score = Score { position: position + app.settings.timing as f64, playing, lines: app.overlay.lines() };
        let shot = app.moves.step(now, delta, &score, app.settings.camera_move, app.settings.move_power / 100.0, app.face);
        let Some(shot) = shot else { return std::ptr::null() };
        let take = |take: Take| [take.center.0, take.center.1, take.zoom, take.turn];
        app.shot = [take(shot.from), take(shot.to)].concat();
        app.shot.extend([shot.split, shot.ghost.0, shot.ghost.1, shot.slice, shot.seed as f32]);
        app.shot.as_ptr()
    })
}

/// Huruf yang belum punya font: 0 = tidak ada, atau kode hurufnya.
#[no_mangle]
pub extern "C" fn missing_letter() -> u32 {
    take_missing().map_or(0, |c| c as u32)
}

/// Font titipan dari HP: 0 = huruf Latin dan Kiril, 1 = Jepang, Korea, dan Mandarin, 2 = lainnya.
#[no_mangle]
pub extern "C" fn font(kind: usize) {
    with(|app| {
        give_font(["latin", "cjk", "other"][kind.min(2)], std::mem::take(&mut app.input));
        app.overlay = Overlay::default();
        app.show_song();
    });
}

/// Banyaknya angka sebelum kisi orang di hasil `look`.
const HEAD: usize = 10;
const FIXED: usize = HEAD + COLUMNS * ROWS;

/// Pekerja latar belakang: mengenali orang dan wajah di gambar kecil RGBA dari `space`.
/// `want`: 1 = orang, 2 = kepala. Hasilnya: banyak kepala, ada orang, ada badan, badan (4), terang,
/// lebar dan tinggi peta tepi, kisi, lalu 13 angka untuk setiap kepala.
#[no_mangle]
pub extern "C" fn look(width: usize, height: usize, want: u32) -> *const f32 {
    with(|app| {
        app.pixels.clear();
        app.pixels.extend(app.input.chunks_exact(4).take(width * height).map(|c| 0xff000000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32));
        let mut out = vec![0.0; FIXED];
        let mut body = None;
        app.answer.edges.clear();
        if want & 1 != 0 {
            let person = app.detector.get_or_insert_with(Detector::default).look(&app.pixels, width, height);
            let ((w, h), a, b) = person.edges();
            (out[8], out[9]) = (w as f32, h as f32);
            app.answer.edges.extend(a.iter().zip(b).flat_map(|(a, b)| [*a, *b]));
            out[1] = person.found as u8 as f32;
            out[HEAD..].copy_from_slice(&person.grid);
            body = person.body;
            if let Some(body) = body {
                out[2..7].copy_from_slice(&[1.0, body.head.0, body.head.1, body.head_width, body.width]);
            }
        }
        if want & 2 != 0 {
            let heads = app.heads.get_or_insert_with(Heads::default).look(&app.pixels, width, height, body.as_ref());
            if !heads.is_empty() {
                let light = heads.iter().map(|head| face_light(head, &app.pixels, (width, height))).sum::<f32>() / heads.len() as f32;
                let light = app.light.map_or(light, |old| old + (light - old) * 0.12);
                (app.light, out[7]) = (Some(light), light);
            }
            out[0] = heads.len() as f32;
            heads.iter().for_each(|head| out.extend(numbers(head, width as f32, height as f32)));
        } else {
            app.heads = None;
        }
        app.answer.head = out;
        app.answer.head.as_ptr()
    })
}

#[no_mangle]
pub extern "C" fn look_length() -> usize {
    with(|app| app.answer.head.len())
}

#[no_mangle]
pub extern "C" fn edges() -> *const f32 {
    with(|app| app.answer.edges.as_ptr())
}

/// Letak dan ukuran dibanding lebar dan tinggi gambar, lalu arahnya.
fn numbers(head: &Head, width: f32, height: f32) -> [f32; 13] {
    let m = head.matrix();
    [head.center.0 / width, head.center.1 / height, head.scale / height, head.shown, m[0][0], m[0][1], m[0][2], m[1][0], m[1][1], m[1][2], m[2][0], m[2][1], m[2][2]]
}

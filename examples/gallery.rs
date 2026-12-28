//! Mengeluarkan video mentah (rgb24) untuk gambar bergerak di README.
//! cargo run --release --example gallery -- elements   (720x456, 15 gambar per detik)
//! cargo run --release --example gallery -- animations (720x360)
//! cargo run --release --example gallery -- cartoon    (720x360)
//! cargo run --release --example gallery -- settings en (800x860, 20 gambar per detik)
use utakaze::{canvas::Canvas, control::{Control, Outcome, Player, View, HEIGHT, WIDTH}, lyrics::Status, music::demo, overlay::{Frame, Overlay, Song}, presets::{panel, THEMES}, settings::*};
use std::io::Write;

/// Satu kotak kecil dengan warna latar tema dan lirik di atasnya.
struct Cell {
    settings: Settings,
    overlay: Overlay,
    back: Vec<[u8; 3]>,
    size: (usize, usize),
}

impl Cell {
    fn new(settings: Settings, size: (usize, usize)) -> Cell {
        let mut overlay = Overlay::default();
        overlay.set_song(Song { title: demo::TITLE.into(), artist: "Utakaze".into(), duration: demo::DURATION, lines: demo::lines() });
        let back = back(settings.theme, size);
        Cell { settings, overlay, back, size }
    }

    fn draw(&mut self, now: f64, delta: f32, position: f64, out: &mut [u8], stride: usize, at: (usize, usize)) {
        let (width, height) = self.size;
        for y in 0..height {
            for x in 0..width {
                let i = ((at.1 + y) * stride + at.0 + x) * 3;
                out[i..i + 3].copy_from_slice(&self.back[y * width + x]);
            }
        }
        let touches = Default::default();
        let frame = Frame { now, delta, position, playing: true, settings: &self.settings, screen: (width as f32, height as f32), scale: 1.0, opacity: 1.0, touches: &touches, turn: None, avoid: None, body: None, outline: None };
        self.overlay.draw(&frame, &mut |_, c: &Canvas| for (j, p) in c.pixels.iter().enumerate() {
            let (x, y) = (c.x + (j % c.width) as i32, c.y + (j / c.width) as i32);
            if x < 0 || y < 0 || x >= width as i32 || y >= height as i32 || *p == 0 { continue; }
            let i = ((at.1 + y as usize) * stride + at.0 + x as usize) * 3;
            let keep = 255 - (p >> 24);
            for (n, shift) in [16, 8, 0].into_iter().enumerate() {
                out[i + n] = ((p >> shift & 255) + out[i + n] as u32 * keep / 255).min(255) as u8;
            }
        });
    }
}

fn back(theme: Theme, (width, height): (usize, usize)) -> Vec<[u8; 3]> {
    let color = panel(theme);
    vec![[color.0, color.1, color.2]; width * height]
}

fn themed(i: usize) -> Settings {
    let theme = &THEMES[i % THEMES.len()];
    Settings { theme: theme.theme, text_color: theme.text, highlight_color: theme.highlight, intro: false, font_size: 26.0, mode: Mode::Single, ..Default::default() }
}

fn grid(cells: Vec<Settings>, columns: usize, size: (usize, usize), from: f64) {
    let mut out = std::io::stdout().lock();
    let rows = cells.len().div_ceil(columns);
    let (stride, gap) = (columns * size.0, 24);
    let mut cells: Vec<Cell> = cells.into_iter().map(|settings| Cell::new(settings, size)).collect();
    // Tiga detik pertama hanya untuk memulai gerakannya
    for i in 0..345 {
        let now = i as f64 / 60.0;
        let mut image = vec![17u8; stride * rows * (size.1 + gap) * 3];
        for (n, cell) in cells.iter_mut().enumerate() {
            if i % 36 == 0 { cell.overlay.hit(0.8); }
            cell.draw(now, 1.0 / 60.0, from + now, &mut image, stride, (n % columns * size.0, n / columns * (size.1 + gap)));
        }
        if i >= 105 && i % 4 == 0 { out.write_all(&image).unwrap(); }
    }
}

type Wanted = fn(&Settings) -> bool;

enum Do {
    Tab(usize),
    /// Membuka daftar pilihan paling bawah atau paling atas di halaman itu.
    Fold(&'static str),
    Pick(Wanted),
    Wheel(f32),
    Wait,
}

/// Mencari letak sebuah pilihan dengan mencoba menekannya di jendela tiruan.
fn locate(settings: &Settings, view: &View, page: usize, open: Option<&'static str>, scroll: f32, wanted: impl Fn(&Settings, &Outcome) -> bool) -> (f32, f32) {
    let make = || {
        let mut control = Control::new(WIDTH as u32, HEIGHT as u32, 1.0);
        control.open_page(page);
        if let Some(name) = open { control.unfold(name); }
        control.draw(view, settings);
        control.wheel(scroll);
        for _ in 0..60 { control.glide(0.05); }
        control.draw(view, settings);
        control
    };
    let mut control = make();
    for y in (76..676).step_by(6) {
        for x in (354..770).step_by(10) {
            let mut scratch = settings.clone();
            let outcome = control.press(x as f32, y as f32, &mut scratch, view);
            control.release();
            if wanted(&scratch, &outcome) { return (x as f32 + 14.0, y as f32 + 10.0); }
            if let Outcome::Page = outcome { control = make(); }
        }
    }
    panic!("pilihan tidak ditemukan di halaman {page}");
}

/// Orang yang memakai jendela pengaturan, dengan hasilnya langsung terlihat di atas.
fn settings_tour(language: Language) {
    let (width, height, strip) = (WIDTH as usize, HEIGHT as usize, 180usize);
    let shown = |settings: &Settings| Settings { mode: Mode::Single, font_size: 40.0, decor_size: 80.0, intro: false, ..settings.clone() };
    let mut settings = Settings { language, animation: Animation::Slide, font_size: 40.0, ..themed(3) };
    let mut view = View { title: demo::TITLE.into(), artist: "Utakaze".into(), status: Status::Synced, word_sync: true, player: Player::Demo, duration: demo::DURATION, playing: true, ..Default::default() };
    let mut control = Control::new(WIDTH as u32, HEIGHT as u32, 1.0);
    control.draw(&view, &settings);
    let mut lyric = Cell::new(shown(&settings), (width, strip));
    let script = [
        (0.9, Do::Wait), (0.8, Do::Pick(|s| s.theme == Theme::Kucing)), (1.2, Do::Wait),
        (0.8, Do::Fold("Elemen")), (0.6, Do::Wheel(-6.0)), (0.8, Do::Pick(|s| s.decor == Decor::Lanterns)), (1.6, Do::Wait),
        (0.8, Do::Tab(2)), (0.7, Do::Fold("Preset gerak")), (0.8, Do::Pick(|s| s.animation == Animation::Tunnel)), (2.6, Do::Wait),
        (0.8, Do::Tab(1)), (0.7, Do::Fold("Font")), (0.8, Do::Pick(|s| s.font == Font::Pacifico)), (2.2, Do::Wait),
    ];
    let (mut page, mut open, mut scroll) = (0, None, 0.0);
    let mut out = std::io::stdout().lock();
    let (mut cursor, mut now, mut before): ((f32, f32), f64, Option<(Vec<u8>, f64)>) = ((640.0, 420.0), 0.0, None);
    for (length, step) in script {
        let goal = match step {
            Do::Tab(index) => {
                let x = if language == Language::English { [372.0, 439.0, 515.0] } else { [372.0, 475.0, 554.0] }[index];
                (page, open, scroll) = (index, None, 0.0);
                (x, 35.0)
            }
            Do::Fold(name) => {
                let y = if name == "Elemen" { 551.0 } else { 88.0 };
                open = Some(name);
                (746.0, y)
            }
            Do::Pick(wanted) => locate(&settings, &view, page, open, scroll, |s, o| matches!(o, Outcome::Changed) && wanted(s)),
            _ => cursor,
        };
        let start = cursor;
        if let Do::Wheel(steps) = step { control.wheel(steps); scroll = steps; }
        let frames = (length * 20.0) as i32;
        for i in 1..=frames {
            now += 0.05;
            let p = utakaze::motion::ease_in_out((i as f32 / (frames as f32 * 0.8)).min(1.0));
            cursor = (start.0 + (goal.0 - start.0) * p, start.1 + (goal.1 - start.1) * p);
            let pressed = i == frames && matches!(step, Do::Tab(_) | Do::Fold(_) | Do::Pick(_));
            let hovered = control.hover(cursor.0, cursor.1);
            if pressed || hovered { before = Some((control.image().data().to_vec(), now)); }
            if pressed {
                if let Outcome::Changed = control.press(cursor.0, cursor.1, &mut settings, &view) {
                    if settings.theme != lyric.settings.theme { lyric.back = back(settings.theme, (width, strip)); }
                    lyric.settings = shown(&settings);
                }
                control.release();
            }
            view.position = 4.0 + now;
            control.glide(0.05);
            control.draw(&view, &settings);
            let mut image = vec![0u8; width * (height + strip) * 3];
            for k in 0..3 {
                if k == 0 && (now * 20.0) as i32 % 11 == 0 { lyric.overlay.hit(0.7); }
                let sub = now + k as f64 / 60.0;
                lyric.draw(sub, 1.0 / 60.0, 4.0 + sub, &mut image, width, (0, 0));
            }
            let mix = before.as_ref().map_or(1.0, |(_, since)| (((now - since) / 0.18) as f32).min(1.0));
            let old = before.as_ref().map(|(old, _)| old);
            for (j, p) in control.image().data().chunks_exact(4).enumerate() {
                for n in 0..3 {
                    let from = old.map_or(p[n], |old| old[j * 4 + n]) as f32;
                    image[(strip * width + j) * 3 + n] = (from + (p[n] as f32 - from) * mix) as u8;
                }
            }
            pointer(&mut image, width, height + strip, cursor.0, cursor.1 + strip as f32);
            out.write_all(&image).unwrap();
        }
    }
}

/// Panah penunjuk sederhana: putih dengan tepi gelap.
fn pointer(image: &mut [u8], width: usize, height: usize, x: f32, y: f32) {
    let corners = [(0.0, 0.0), (0.0, 17.0), (4.0, 13.2), (6.8, 19.6), (9.4, 18.5), (6.6, 12.2), (12.0, 12.0)];
    let inside = |x: f32, y: f32| (0..corners.len()).filter(|&i| {
        let ((ax, ay), (bx, by)): ((f32, f32), (f32, f32)) = (corners[i], corners[(i + 1) % corners.len()]);
        (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax
    }).count() % 2 == 1;
    for dy in -2..22 {
        for dx in -2..16 {
            let (px, py) = (x as i32 + dx, y as i32 + dy);
            if px < 0 || py < 0 || px as usize >= width || py as usize >= height { continue; }
            let i = (py as usize * width + px as usize) * 3;
            let (dx, dy) = (dx as f32, dy as f32);
            let near = [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)].iter().any(|(ox, oy)| inside(dx + ox + 0.3, dy + oy + 0.3));
            if inside(dx + 0.3, dy + 0.3) { image[i..i + 3].fill(245); } else if near { image[i..i + 3].fill(20); }
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("elements") => {
            let cells = Decor::ALL.iter().filter(|decor| !matches!(decor, Decor::Theme | Decor::Off));
            grid(cells.enumerate().map(|(i, decor)| Settings { decor: *decor, decor_amount: 10.0, decor_size: 60.0, opacity: 100.0, animation: Animation::Fade, font_size: 15.0, ..themed(i) }).collect(), 5, (144, 128), -6.0);
        }
        Some("animations") => {
            let list = [Animation::Tunnel, Animation::Cube, Animation::Carousel, Animation::Splash, Animation::Refract, Animation::Domino, Animation::Neon, Animation::Alternate];
            grid(list.iter().enumerate().map(|(i, animation)| Settings { decor: Decor::Off, animation: *animation, duration: 900.0, font_size: 23.0, ..themed(i + i / 4) }).collect(), 4, (180, 156), 9.0);
        }
        Some("cartoon") => {
            let list = [Animation::Cloud, Animation::Comic, Animation::Dash, Animation::Hop, Animation::Balloon, Animation::Doodle, Animation::Pancake, Animation::Rubber];
            grid(list.iter().enumerate().map(|(i, animation)| Settings { decor: Decor::Off, animation: *animation, duration: 900.0, font_size: 23.0, ..themed(i + i / 4) }).collect(), 4, (180, 156), 9.0);
        }
        _ => settings_tour(if args.get(2).is_some_and(|l| l == "en") { Language::English } else { Language::Indonesia }),
    }
}

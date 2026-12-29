//! Overlay lirik. Setiap potongan lirik digambar di kanvas kecilnya sendiri, lalu
//! Windows menampilkannya sebagai jendela transparan kecil. Karena tidak ada jendela
//! seluas layar, RAM dan beban kartu grafis tetap rendah.
mod around;
mod decor;
mod intro;
mod lines;
mod liquid;
mod playful;
mod scatter;
pub mod reading;
mod scenes;
mod signs;
mod single;
mod toon;
mod water;

pub use water::Touch;

use std::cell::{Cell, RefCell};
use crate::{
    canvas::{Affine, Canvas, Draw},
    lyrics::Line,
    motion::{self, Pose},
    settings::{Animation, Color, Decor, Effect, Mode, Performance, Settings},
    text::{split_letters, Fonts, Sprite, MIDDLE},
};

pub struct Song {
    pub title: String,
    pub artist: String,
    pub duration: f64,
    pub lines: Vec<Line>,
}

/// Keadaan saat satu frame digambar.
pub struct Frame<'a> {
    /// Jam terus-menerus dalam detik, untuk animasi.
    pub now: f64,
    pub delta: f32,
    /// Posisi lagu dalam detik.
    pub position: f64,
    pub playing: bool,
    pub settings: &'a Settings,
    /// Ukuran layar dan skala tampilan Windows (1.0 = 100%).
    pub screen: (f32, f32),
    pub scale: f32,
    /// Transparansi seluruh lirik (0-1).
    pub opacity: f32,
    /// Letak kata-kata yang baru saja dinyanyikan, untuk elemen yang mengikuti lirik.
    pub touches: &'a RefCell<Vec<Touch>>,
    /// Nomor gambar, jika elemen boleh diperbarui bergantian. None = semuanya setiap kali.
    pub turn: Option<u64>,
    /// Letak orang di gambar kamera yang harus dihindari lirik.
    pub avoid: Option<&'a crate::person::Grid>,
    /// Letak kepala dan badan orang, untuk efek yang mengelilinginya.
    pub body: Option<crate::person::Body>,
    /// Bentuk kasar orang, tempat kata bisa mendarat.
    pub outline: Option<&'a crate::person::Grid>,
}

/// Penanda di nomor kanvas: selalu di depan atau selalu di belakang orang. Tanpa penanda,
/// letaknya mengikuti pilihan pengguna.
pub const FRONT: u64 = 1 << 62;
pub const BACK: u64 = 1 << 61;

impl Frame<'_> {
    /// Elemen ini giliran istirahat, jadi jendelanya dibiarkan seperti gambar sebelumnya.
    fn rests(&self, i: usize) -> bool {
        self.turn.is_some_and(|turn| (turn + i as u64) % 2 == 1)
    }
}

/// Meminta jendela ini tetap tampil tanpa digambar ulang.
fn keep(key: u64, sink: &mut Sink) {
    sink(key, &Canvas::default());
}

/// Menerima setiap kanvas yang selesai digambar: (nomor jendela, kanvas).
/// Kanvas kosong berarti jendelanya tetap tampil seperti sebelumnya.
pub type Sink<'a> = dyn FnMut(u64, &Canvas) + 'a;

/// Zoom dan getaran dari beat, berlaku untuk semua lirik.
#[derive(Clone, Copy)]
pub struct Camera {
    center: (f32, f32),
    zoom: f32,
    shift: (f32, f32),
    angle: f32,
}

impl Camera {
    pub fn point(&self, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = ((x - self.center.0) * self.zoom, (y - self.center.1) * self.zoom);
        let (sin, cos) = self.angle.sin_cos();
        (self.center.0 + dx * cos - dy * sin + self.shift.0, self.center.1 + dx * sin + dy * cos + self.shift.1)
    }
}

/// Nilai yang ditarik kembali ke 0 seperti pegas. Beat hanya memberi dorongan, jadi
/// gerakannya tidak pernah melompat walaupun beat berikutnya datang sebelum selesai.
#[derive(Clone, Copy, Default)]
struct Spring {
    value: f32,
    speed: f32,
}

impl Spring {
    fn step(&mut self, delta: f32, rate: f32, damping: f32) {
        let steps = (delta / 0.004).ceil().max(1.0);
        let dt = delta / steps;
        for _ in 0..steps as usize {
            self.speed += (-rate * rate * self.value - 2.0 * damping * rate * self.speed) * dt;
            self.value += self.speed * dt;
        }
    }
}

const ZOOM_RATE: f32 = 13.0;
const SHAKE_RATE: f32 = 30.0;
const SHAKE_DAMPING: f32 = 0.3;

#[derive(Default)]
struct Beat {
    zoom: Spring,
    shift: [Spring; 2],
    direction: f32,
}

impl Beat {
    fn hit(&mut self, strength: f32) {
        self.direction = (self.direction + 2.4) % std::f32::consts::TAU; // Arah berbeda di setiap beat
        // Dorongan dihitung supaya puncaknya kira-kira sama dengan kekuatan beat
        let room = (1.0 - self.zoom.value / strength.max(0.01)).clamp(0.0, 1.0);
        self.zoom.speed = self.zoom.speed.max(0.0) * (1.0 - room) + strength * ZOOM_RATE * std::f32::consts::E * room;
        let push = strength * SHAKE_RATE * 1.45;
        for (spring, amount) in self.shift.iter_mut().zip([self.direction.cos(), self.direction.sin()]) {
            spring.speed = spring.speed * 0.4 + push * amount;
        }
    }

    fn step(&mut self, delta: f32) {
        self.zoom.step(delta, ZOOM_RATE, 1.0);
        self.shift.iter_mut().for_each(|spring| spring.step(delta, SHAKE_RATE, SHAKE_DAMPING));
    }

    fn camera(&self, frame: &Frame, center: (f32, f32)) -> Camera {
        let shake = frame.settings.shake / 100.0 * 20.0 * frame.scale;
        let shift = (self.shift[0].value * shake, self.shift[1].value * shake);
        Camera {
            center,
            zoom: 1.0 + self.zoom.value.max(0.0) * frame.settings.zoom / 100.0 * 0.12,
            shift,
            angle: (shift.0 / frame.scale * 0.03).to_radians(),
        }
    }
}

/// Satu kata yang bergerak: satu sprite, atau satu sprite per huruf.
pub(crate) struct WordView {
    parts: Vec<(Sprite, f32)>, // sprite dan jarak pusatnya dari awal kata
    pub width: f32,
    pub time: f64,
    pub shown: Option<f64>,
    pub heat: f32,
    /// Kata terakhir di barisnya, yang mendapat hentakan.
    pub last: bool,
    struck: Option<f64>,
    since: Option<f32>,
    /// Sudah dinyanyikan, dan apakah itu baru saja terjadi.
    sung: bool,
    fresh: Cell<bool>,
    /// Tetesan untuk gaya Splash, kapan mulai mengalir, dan seberapa basah.
    liquid: Option<liquid::Liquid>,
    flowing: Option<f64>,
    flow: f32,
    wet: f32,
    /// Awan, ledakan, atau debu untuk animasi kartun.
    prop: Option<toon::Prop>,
}

impl WordView {
    fn new(fonts: &mut Fonts, text: &str, time: f64, style: Animation, settings: &Settings, size: f32) -> WordView {
        WordView::build(fonts, text, time, style, settings, size, motion::moves_letters(style) || settings.depth > 0.0)
    }

    /// `letters` = setiap huruf menjadi gambar sendiri, supaya bisa bergerak sendiri-sendiri.
    fn build(fonts: &mut Fonts, text: &str, time: f64, style: Animation, settings: &Settings, size: f32, letters: bool) -> WordView {
        let text = text.trim();
        let pieces = if letters { split_letters(text) } else { vec![text] };
        let mut width = 0.0;
        let mut parts: Vec<(Sprite, f32)> = pieces
            .into_iter()
            .map(|piece| {
                let sprite = if matches!(style, Animation::Splash | Animation::Balloon) {
                    fonts.thick_sprite(piece, settings.font, settings.weight, size)
                } else {
                    fonts.sprite(piece, settings.font, settings.weight, size)
                };
                let center = width + sprite.advance / 2.0;
                width += sprite.advance;
                (sprite, center)
            })
            .collect();
        // Panel Compact terlalu sempit untuk tetesan
        let liquid = (style == Animation::Splash && settings.mode != Mode::Compact).then(|| liquid::Liquid::new(&parts, text, size));
        // Di mode baris, awannya akan menutupi baris lain
        let prop = matches!(settings.mode, Mode::Scatter | Mode::Single).then(|| toon::Prop::new(style, text, width, size)).flatten();
        if prop.as_ref().is_some_and(toon::Prop::is_page) {
            parts.iter_mut().for_each(|(sprite, _)| sprite.shade = Vec::new());
        }
        WordView { prop, liquid, flowing: None, flow: 0.0, wet: 0.0, parts, width, time, shown: None, heat: 0.0, last: false, sung: false, fresh: Cell::new(false), struck: None, since: None }
    }

    /// Memulai hentakan dan tetesan tepat saat kata dinyanyikan. Dipanggil di setiap frame.
    /// `active` = barisnya masih dinyanyikan, jadi masih boleh menetes.
    fn strike(&mut self, frame: &Frame, active: bool) {
        let sung = active && frame.position >= self.time - motion::HIGHLIGHT_LEAD;
        if sung && !self.sung && frame.position < self.time + 0.3 {
            self.fresh.set(true);
        }
        self.sung = sung;
        if self.liquid.is_some() {
            let sung = frame.position >= self.time - motion::HIGHLIGHT_LEAD;
            if active && sung {
                self.flow = (frame.now - *self.flowing.get_or_insert(frame.now)) as f32;
            }
            let target = if active && sung { 1.0 } else { 0.0 };
            self.wet += (target - self.wet) * (1.0 - (-frame.delta / if target > 0.0 { 0.03 } else { 0.2 }).exp());
            if self.wet < 0.01 {
                self.flowing = None;
            }
        }
        if !self.last || frame.settings.punch <= 0.0 || frame.position < self.time {
            self.struck = None;
        } else if self.struck.is_none() && frame.position < self.time + 0.3 {
            self.struck = Some(frame.now);
        }
        self.since = self.struck.map(|start| (frame.now - start) as f32);
    }

    /// `place` memetakan titik (x, y) di sekitar pusat kata ke layar.
    #[allow(clippy::too_many_arguments)]
    fn draw<'a>(&'a self, out: &mut Vec<Draw<'a>>, size: f32, place: impl Fn(f32, f32) -> Spot, pose: impl Fn(usize) -> Pose, frame: &Frame, alpha: f32) {
        let settings = frame.settings;
        if self.fresh.take() {
            let spot = place(0.0, 0.0);
            frame.touches.borrow_mut().push(Touch { x: spot.x, y: spot.y, width: self.width * spot.scale_x.abs(), size: size * spot.scale_y.abs() });
        }
        let ink = self.prop.as_ref().and_then(|prop| prop.ink(settings, self.heat));
        let color = ink.unwrap_or_else(|| blend(settings.text_color, settings.highlight_color, self.heat));
        let punch = self.since.map(motion::punch);
        let strength = settings.punch / 100.0;
        // Di mode baris ruangnya sempit, jadi hentakannya lebih kecil
        let (pulse, stay) = match settings.mode {
            Mode::Single => (0.55, 0.35),
            Mode::Scatter => (0.45, 0.2),
            Mode::Compact => (0.12, 0.0),
            _ => (0.35, 0.1),
        };
        let (grow, turn, flash) = punch.map_or((1.0, 0.0, 0.0), |p| (1.0 + (p.pulse * pulse + p.stay * stay) * strength, p.turn * 0.07 * strength, p.pulse * strength));
        // Selain di mode Per kata, kata membesar ke kanan supaya tidak menabrak kata sebelumnya
        let shift = if settings.mode == Mode::Single { 0.0 } else { (grow - 1.0) * self.width / 2.0 };
        let echo = punch.filter(|p| p.echo < 1.0 && settings.mode != Mode::Compact).map(|p| p.echo);
        let mut echoes = Vec::new();
        let mut words = Vec::with_capacity(self.parts.len());
        for (i, (sprite, center)) in self.parts.iter().enumerate() {
            let mut pose = pose(i);
            // Tetesan menempel di huruf yang datar, jadi Splash tidak ikut berputar
            if settings.depth > 0.0 && self.liquid.is_none() {
                motion::drift_in_space(&mut pose.solid, settings.depth / 100.0, frame.now, self.time);
                // Mundur sedikit, supaya ujung kata yang mendekat tidak menabrak kata sebelahnya
                pose.solid.away += settings.depth / 100.0 * (0.9 + 0.3 * self.width / 2.0 / size);
            }
            let seen = pose.solid.project((center - self.width / 2.0) / size * (1.0 + pose.spread), self.width / 2.0 / size);
            let draw = |grow: f32| {
                let spot = place(seen.x * size * grow + shift + pose.x * size, (pose.y + seen.y) * size);
                Draw {
                    sprite,
                    place: Affine::new(spot.x, spot.y, spot.angle + pose.turn + turn, pose.skew, spot.scale_x * pose.scale_x * seen.scale_x * grow, spot.scale_y * pose.scale_y * seen.scale_y * grow),
                    center: (sprite.origin.0 + sprite.advance / 2.0, sprite.origin.1 - size * MIDDLE),
                    color,
                    glow: Some((settings.highlight_color, (self.heat * 0.55 + flash * 0.4 + pose.glow * 0.7).min(1.0))).filter(|_| ink.is_none()),
                    alpha: pose.alpha * seen.alpha * alpha,
                    blur: pose.blur,
                    ghost: if pose.ghost == 0.0 && flash > 0.05 { flash * 0.05 * size } else { pose.ghost * size },
                }
            };
            if let Some(echo) = echo {
                let spread = draw(grow * (1.0 + 0.7 * echo * strength));
                echoes.push(Draw { color: settings.highlight_color, glow: None, alpha: spread.alpha * (1.0 - echo) * 0.5 * strength, blur: echo, ghost: 0.0, ..spread });
            }
            words.push(draw(grow));
        }
        if let Some(prop) = &self.prop {
            prop.draw(out, self.width, size, grow, shift, &pose(0), alpha, &place, frame);
        }
        if let Some(liquid) = self.liquid.as_ref().filter(|_| self.wet > 0.01) {
            liquid.draw(out, &self.parts, self.width, size, self.flow, self.wet, grow, shift, color, alpha, &place, &pose);
        }
        out.extend(echoes); // Di belakang katanya
        out.extend(words);
    }
}

/// Letak satu titik di layar beserta skala dan kemiringannya.
#[derive(Clone, Copy)]
pub(crate) struct Spot {
    x: f32,
    y: f32,
    scale_x: f32,
    scale_y: f32,
    angle: f32,
}

pub(crate) fn blend(from: Color, to: Color, amount: f32) -> Color {
    let mix = |a: u8, b: u8| motion::mix(a as f32, b as f32, amount.clamp(0.0, 1.0)).round() as u8;
    Color(mix(from.0, to.0), mix(from.1, to.1), mix(from.2, to.2))
}

/// Angka "acak" yang selalu sama untuk masukan yang sama.
pub(crate) fn random(seed: usize, salt: usize) -> f32 {
    let value = ((seed * 97 + salt) as f64 * 127.1 + 311.7).sin() * 43758.5453;
    (value - value.floor()) as f32
}

/// Menggambar kumpulan sprite di kanvas yang pas ukurannya, lalu mengirimnya.
pub(crate) fn publish(key: u64, draws: &[Draw], canvas: &mut Canvas, frame: &Frame, sink: &mut Sink) {
    let mut area = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for draw in draws.iter().filter(|d| d.alpha > 0.004 && d.sprite.width > 0) {
        let b = draw.bounds();
        area = (area.0.min(b.0), area.1.min(b.1), area.2.max(b.2), area.3.max(b.3));
    }
    let (left, top) = (area.0.max(0.0).floor() as i32, area.1.max(0.0).floor() as i32);
    let (right, bottom) = (area.2.min(frame.screen.0).ceil() as i32, area.3.min(frame.screen.1).ceil() as i32);
    if right <= left || bottom <= top {
        return;
    }
    canvas.reset(left, top, (right - left) as usize, (bottom - top) as usize);
    canvas.draw_all(draws);
    canvas.fade(frame.opacity);
    sink(key, canvas);
}

pub struct Overlay {
    fonts: Fonts,
    canvas: Canvas,
    song: Song,
    beat: Beat,
    scatter: scatter::Scatter,
    around: around::Around,
    playful: playful::Playful,
    scenes: scenes::Scenes,
    signs: signs::Signs,
    caption: reading::Caption,
    single: single::Single,
    lines: lines::LinesView,
    intro: intro::Intro,
    decor: decor::DecorView,
    appearance: Option<Settings>,
    screen: (f32, f32, f32),
    position: f64,
}

impl Default for Overlay {
    fn default() -> Self {
        Overlay {
            fonts: Fonts::default(),
            canvas: Canvas::default(),
            song: Song { title: String::new(), artist: String::new(), duration: 0.0, lines: Vec::new() },
            beat: Beat::default(),
            scatter: Default::default(),
            around: Default::default(),
            playful: Default::default(),
            scenes: Default::default(),
            signs: Default::default(),
            caption: Default::default(),
            single: Default::default(),
            lines: Default::default(),
            intro: Default::default(),
            decor: Default::default(),
            appearance: None,
            screen: (0.0, 0.0, 0.0),
            position: 0.0,
        }
    }
}

impl Overlay {
    pub fn set_song(&mut self, song: Song) {
        self.intro.set_song(&song);
        self.song = song;
        self.caption = Default::default();
        self.clear();
    }

    /// Melepas semua gambar dari memori.
    pub fn clear(&mut self) {
        self.scatter = Default::default();
        self.around = Default::default();
        self.playful = Default::default();
        self.scenes = Default::default();
        self.signs = Default::default();
        self.caption.clear();
        self.single = Default::default();
        self.lines.clear();
        self.decor.clear();
        self.canvas = Canvas::default();
    }

    pub fn lines(&self) -> &[crate::lyrics::Line] {
        &self.song.lines
    }

    pub fn hit(&mut self, strength: f32) {
        self.beat.hit(strength);
        self.decor.hit(strength);
    }

    /// Apakah masih ada yang perlu ditampilkan pada posisi ini.
    pub fn is_needed(&self, position: f64, settings: &Settings) -> bool {
        // Elemen bergerak menemani lagu, juga saat liriknya tidak ada
        if settings.decor != Decor::Off && !self.song.title.is_empty() {
            return true;
        }
        match self.song.lines.last() {
            Some(line) => position < line.time + 12.0,
            None => !self.song.title.is_empty() && settings.intro && settings.mode != Mode::Compact && position < 9.0,
        }
    }

    /// Kotak lirik (x, y, lebar, tinggi) untuk mode selain Menyebar.
    pub fn line_box(&self, frame: &Frame) -> (f32, f32, f32, f32) {
        lines::layout_box(frame)
    }

    pub fn draw(&mut self, frame: &Frame, sink: &mut Sink) {
        // Susun ulang lirik hanya jika tampilannya memang berubah
        let mut appearance = frame.settings.clone();
        for value in [&mut appearance.timing, &mut appearance.song_shift, &mut appearance.volume, &mut appearance.punch, &mut appearance.decor_amount, &mut appearance.decor_size, &mut appearance.zoom, &mut appearance.shake, &mut appearance.opacity, &mut appearance.offset_x, &mut appearance.offset_y] {
            *value = 0.0;
        }
        // Pilihan kamera tidak mengubah susunan lirik
        let plain = Settings::default();
        (appearance.camera, appearance.mirror, appearance.person, appearance.dim) = (plain.camera, plain.mirror, plain.person, plain.dim);
        (appearance.filter, appearance.filter_amount, appearance.backdrop, appearance.camera_on_top) = (plain.filter, plain.filter_amount, plain.backdrop, plain.camera_on_top);
        appearance.cutout = plain.cutout;
        appearance.reset_grade();
        appearance.blur = plain.blur;
        (appearance.hat, appearance.glasses, appearance.extra) = (plain.hat, plain.glasses, plain.extra);
        (appearance.quality, appearance.timer, appearance.sound) = (plain.quality, plain.timer, plain.sound);
        (appearance.shuffle, appearance.repeat) = (plain.shuffle, plain.repeat);
        appearance.depth = appearance.depth.signum(); // Hanya pecahan hurufnya yang berpengaruh
        appearance.decor = Decor::Off;
        appearance.performance = Performance::Balanced;
        (appearance.beat, appearance.intro, appearance.always_on_top) = (true, true, true);
        (appearance.camera_move, appearance.move_power) = (crate::settings::Move::Off, 0.0);
        (appearance.text_color, appearance.highlight_color) = (Color(0, 0, 0), Color(0, 0, 0));
        let screen = (frame.screen.0, frame.screen.1, frame.scale);
        if self.appearance.as_ref() != Some(&appearance) || self.screen != screen {
            self.appearance = Some(appearance);
            self.screen = screen;
            self.clear();
        }

        // Layar ikut terhentak di kata terakhir, tetapi tidak saat lagu dilompati
        let before = std::mem::replace(&mut self.position, frame.position);
        if frame.settings.punch > 0.0 && frame.settings.beat && (0.0..0.3).contains(&(frame.position - before)) {
            let ends = self.song.lines.iter().filter_map(|line| line.words.last());
            if ends.into_iter().any(|word| word.time > before && word.time <= frame.position) {
                self.beat.hit(frame.settings.punch / 100.0);
            }
        }
        self.beat.step(frame.delta);
        let middle = (frame.screen.0 / 2.0, frame.screen.1 / 2.0);
        // Digambar lebih dulu, supaya biasanya berada di belakang lirik
        self.decor.draw(frame, self.beat.zoom.value.max(0.0), &mut self.canvas, sink);
        let mode = frame.settings.mode;
        let show_intro = frame.settings.intro && mode != Mode::Compact;
        let camera = self.beat.camera(frame, middle);
        let intro = self.intro.draw(frame, show_intro, &camera, &mut self.fonts, &mut self.canvas, sink);
        let has_caption = self.caption.is_ready(frame, &self.song);
        self.lines.room = if has_caption { reading::Caption::size(frame) * 1.5 } else { 0.0 };
        self.draw_lyrics(frame, intro, &camera, sink);
        if has_caption && !intro {
            let room = self.lines.room;
            let (x, y, w, h) = lines::layout_box(frame);
            let under = (y + h + room * 0.5).min(frame.screen.1 - room * 0.5);
            let place = match (frame.settings.effect, mode) {
                (Effect::Off, Mode::Compact) if y + h + room > frame.screen.1 => (x + w / 2.0, y - room * 0.5),
                (Effect::Off, Mode::Compact | Mode::Single) => (x + w / 2.0, under),
                (Effect::Off, Mode::Floating | Mode::Cinematic) => (x + w / 2.0, y + self.lines.bottom(frame) + room * 0.45),
                // Lirik yang tersebar atau mengelilingi orang: di tepi bawah
                _ => (frame.screen.0 / 2.0, frame.screen.1 * if frame.screen.1 > frame.screen.0 { 0.90 } else { 0.95 }),
            };
            self.caption.draw(frame, &self.song, place, &camera, &mut self.fonts, &mut self.canvas, sink);
        }
    }

    fn draw_lyrics(&mut self, frame: &Frame, intro: bool, camera: &Camera, sink: &mut Sink) {
        let (camera, mode) = (*camera, frame.settings.mode);
        if matches!(frame.settings.effect, Effect::Chat | Effect::Rain | Effect::Wings | Effect::Thought) {
            self.playful.draw(frame, &self.song, &camera, &mut self.fonts, &mut self.canvas, sink);
        } else if matches!(frame.settings.effect, Effect::Drama | Effect::Tape | Effect::Balloons | Effect::Constellation) {
            self.scenes.draw(frame, &self.song, &camera, &mut self.fonts, &mut self.canvas, sink);
        } else if matches!(frame.settings.effect, Effect::Game | Effect::Neon | Effect::Echo) {
            self.signs.draw(frame, &self.song, &camera, &mut self.fonts, &mut self.canvas, sink);
        } else if frame.settings.effect != Effect::Off {
            self.around.draw(frame, &self.song, &camera, &mut self.fonts, &mut self.canvas, sink);
        } else if mode == Mode::Scatter {
            self.scatter.draw(frame, &self.song, &camera, &mut self.fonts, &mut self.canvas, sink);
        } else {
            let (x, y, w, h) = lines::layout_box(frame);
            let camera = self.beat.camera(frame, (x + w / 2.0, y + h / 2.0));
            if mode == Mode::Single {
                self.single.draw(frame, &self.song, &camera, &mut self.fonts, &mut self.canvas, sink);
                return;
            }
            self.lines.draw(frame, &self.song, intro, &camera, &mut self.fonts, &mut self.canvas, sink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beats_push_smoothly_even_when_they_overlap() {
        let mut beat = Beat::default();
        let (mut last, mut peak, mut jump) = (0.0f32, 0.0f32, 0.0f32);
        for i in 0..600 {
            if i % 11 == 0 && i < 300 {
                beat.hit(1.0);
            }
            beat.step(1.0 / 60.0);
            peak = peak.max(beat.zoom.value);
            jump = jump.max((beat.zoom.value - last).abs());
            last = beat.zoom.value;
        }
        assert!((0.7..1.5).contains(&peak), "puncak {peak}");
        assert!(jump < 0.45, "lompatan {jump}");
        assert!(beat.zoom.value.abs() < 0.001 && beat.shift[0].value.abs() < 0.001);
    }
}

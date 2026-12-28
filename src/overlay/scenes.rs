//! Efek kamera yang menjadi satu adegan: judul film lawas, pita peringatan, balon, dan rasi bintang.
use super::{around::{ease_edge, enter_time, reveal, style_of}, playful::{current_line, fresh}, toon::{flat, light, INK, WHITE}, *};
use crate::{canvas::over, person::Body, settings::Effect, text::Sprite};
use resvg::tiny_skia::PathBuilder;
use std::f32::consts::{PI, TAU};

const CREAM: Color = Color(255, 244, 224);

#[derive(Default)]
pub struct Scenes {
    lines: Vec<Line>,
    sung: Option<usize>,
    /// Lama efek ini berjalan, dalam detik.
    seen: f32,
    /// Seberapa jelas latarnya (0-1), dan sisa hentakan dari kata terakhir.
    shown: f32,
    kick: f32,
    /// Putaran sinar di Drama, atau jarak gulung di Pita.
    turn: f32,
    petals: Vec<Petal>,
    made: u64,
    balloons: Vec<Balloon>,
    shapes: Option<Shapes>,
}

/// Bentuk kecil yang dipakai berulang kali.
struct Shapes {
    petal: Sprite,
    dash: Sprite,
    star: Sprite,
    glow: Sprite,
    size: f32,
}

/// Satu baris lirik yang disusun menjadi beberapa baris rata tengah.
struct Line {
    line: usize,
    words: Vec<WordView>,
    /// Letak setiap kata: baris ke berapa, dan jarak tengahnya dari tengah baris itu.
    places: Vec<(usize, f32)>,
    rows: usize,
    width: f32,
    size: f32,
    shown: f32,
}

struct Petal {
    key: u64,
    at: (f32, f32),
    speed: (f32, f32),
    size: f32,
    born: f32,
}

struct Balloon {
    key: u64,
    slot: usize,
    word: WordView,
    style: Animation,
    body: Sprite,
    half: (f32, f32),
    grow: f32,
    at: (f32, f32),
    speed: (f32, f32),
    born: f32,
    popped: Option<f32>,
}

impl Line {
    fn new(line: usize, song: &Song, frame: &Frame, fonts: &mut Fonts, size: f32, most: f32, rows: f32) -> Line {
        let settings = frame.settings;
        let words: Vec<_> = song.lines[line].words.iter().filter(|word| !word.text.trim().is_empty()).collect();
        let widths: Vec<f32> = words.iter().map(|word| fonts.width(word.text.trim(), settings.font, settings.weight, size)).collect();
        let longest = widths.iter().copied().fold(1.0, f32::max);
        let total = widths.iter().sum::<f32>() + size * 0.3 * widths.len() as f32;
        // Baris yang panjang mengecil, supaya jumlah barisnya terbatas
        let fit = (most / longest).min(most * rows * 0.86 / total).min(1.0);
        let size = size * fit;
        let count = (total * fit / most).ceil().max(1.0);
        let most = (total * fit / count * 1.14).clamp(longest * fit + 1.0, most.max(longest * fit + 1.0));
        let letters = motion::moves_letters(style_of(settings, line));
        let mut views: Vec<WordView> = words.iter().map(|word| WordView::build(fonts, &word.text, word.time, Animation::Fade, settings, size, letters)).collect();
        if let Some(last) = views.last_mut() {
            last.last = true;
        }
        let gap = size * 0.3;
        let (mut places, mut ends, mut at) = (Vec::new(), Vec::new(), 0.0);
        for view in &views {
            if at > 0.0 && at + view.width > most {
                ends.push(at - gap);
                at = 0.0;
            }
            places.push((ends.len(), at + view.width / 2.0));
            at += view.width + gap;
        }
        ends.push(at - gap);
        places.iter_mut().for_each(|place| place.1 -= ends[place.0] / 2.0);
        Line { line, words: views, places, rows: ends.len(), width: ends.iter().copied().fold(1.0, f32::max), size, shown: 0.0 }
    }
}

impl Shapes {
    fn new(size: f32) -> Shapes {
        let mut petal = PathBuilder::new();
        petal.move_to(0.0, size * 0.34);
        petal.cubic_to(-size * 0.42, size * 0.1, -size * 0.3, -size * 0.36, -size * 0.05, -size * 0.3);
        petal.quad_to(0.0, -size * 0.2, size * 0.05, -size * 0.3);
        petal.cubic_to(size * 0.3, -size * 0.36, size * 0.42, size * 0.1, 0.0, size * 0.34);
        let mut star = PathBuilder::new();
        for i in 0..4 {
            let (sin, cos) = (i as f32 * PI / 2.0).sin_cos();
            let (tip, next) = ((sin * size * 0.5, -cos * size * 0.5), (cos * size * 0.5, sin * size * 0.5));
            if i == 0 { star.move_to(tip.0, tip.1) }
            star.quad_to(0.0, 0.0, next.0, next.1);
        }
        star.close();
        let dash = resvg::tiny_skia::Rect::from_xywh(0.0, -1.0, 40.0, 2.0).map(PathBuilder::from_rect);
        Shapes { petal: sharp(petal.finish(), size), dash: sharp(dash, 8.0), star: sharp(star.finish(), size), glow: Sprite::light(PathBuilder::from_circle(0.0, 0.0, size * 0.16), size * 1.5), size }
    }
}

/// Bentuk tajam di lapis paling bawah, jadi tulisannya selalu di atas.
fn sharp(path: Option<resvg::tiny_skia::Path>, size: f32) -> Sprite {
    flat(path, size)
}

fn shape<'a>(sprite: &'a Sprite, at: (f32, f32), turn: f32, scale: (f32, f32), color: Color, alpha: f32) -> Draw<'a> {
    Draw { sprite, place: Affine::new(at.0, at.1, turn, 0.0, scale.0, scale.1), center: sprite.origin, color, glow: Some((color, 1.0)), alpha, blur: 0.0, ghost: 0.0 }
}

/// Garis lurus dari `a` ke `b` setebal `thick` piksel.
fn stroke<'a>(dash: &'a Sprite, a: (f32, f32), b: (f32, f32), thick: f32, color: Color, alpha: f32) -> Draw<'a> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    shape(dash, a, dy.atan2(dx), (dx.hypot(dy).max(0.01) / 40.0, thick / 2.0), color, alpha)
}

/// Sinar yang memancar dari `center`. Setiap baris piksel diisi per ruas, jadi tetap ringan.
fn rays(canvas: &mut Canvas, screen: (f32, f32), center: (f32, f32), (inner, outer): (f32, f32), turn: f32, color: Color, alpha: f32) {
    const COUNT: usize = 24; // 12 terang dan 12 kosong
    let from = ((center.0 - outer).clamp(0.0, screen.0).floor(), (center.1 - outer).clamp(0.0, screen.1).floor());
    let to = ((center.0 + outer).clamp(0.0, screen.0).ceil(), (center.1 + outer).clamp(0.0, screen.1).ceil());
    canvas.reset(from.0 as i32, from.1 as i32, (to.0 - from.0) as usize, (to.1 - from.1) as usize);
    let fade: Vec<u32> = (0..=256).map(|i| {
        let r = (i as f32 / 256.0).sqrt() * outer;
        over(0, color, alpha * ease_edge((r - inner * 0.6) / inner.max(1.0)) * (1.0 - r / outer).powf(1.3))
    }).collect();
    let step = TAU / COUNT as f32;
    let scale = 256.0 / (outer * outer);
    let width = canvas.width;
    let mut cuts = Vec::with_capacity(COUNT + 2);
    for (y, row) in canvas.pixels.chunks_exact_mut(width.max(1)).enumerate() {
        let dy = from.1 + y as f32 + 0.5 - center.1;
        let half = (outer * outer - dy * dy).max(0.0).sqrt();
        cuts.clear();
        cuts.extend([center.0 - half, center.0 + half]);
        cuts.extend((0..COUNT).filter_map(|i| {
            let (sin, cos) = (turn + i as f32 * step).sin_cos();
            (sin * dy > 0.0).then(|| center.0 + dy * cos / sin).filter(|x| (x - center.0).abs() < half)
        }));
        cuts.sort_by(f32::total_cmp);
        for pair in cuts.windows(2) {
            let angle = dy.atan2((pair[0] + pair[1]) / 2.0 - center.0) - turn;
            if (angle / step).rem_euclid(2.0) >= 1.0 {
                continue;
            }
            let (a, b) = ((pair[0] - from.0).max(0.0), (pair[1] - from.0).min(width as f32));
            let (first, last) = (a.floor() as usize, (b.ceil().max(0.0) as usize).min(width));
            if first >= last {
                continue;
            }
            // Tepinya dihaluskan, dan bagian tengahnya diisi langsung
            let shade = |x: usize| {
                let dx = from.0 + x as f32 + 0.5 - center.0;
                fade[(((dx * dx + dy * dy) * scale) as usize).min(256)]
            };
            for x in [first, last - 1].into_iter().take(last - first) {
                let cover = ((b.min(x as f32 + 1.0) - a.max(x as f32)).clamp(0.0, 1.0) * 256.0) as u32;
                let color = shade(x);
                let part = ((color & 0x00ff00ff) * cover >> 8 & 0x00ff00ff) | ((color >> 8 & 0x00ff00ff) * cover & 0xff00ff00);
                row[x] = row[x].max(part);
            }
            // Cahayanya berubah pelan, jadi cukup dihitung setiap empat piksel
            let mut x = first + 1;
            while x + 1 < last {
                let next = (x + 4).min(last - 1);
                row[x..next].fill(shade(x));
                x = next;
            }
        }
    }
}

/// Letak dan bentuk satu pita di layar.
#[derive(Clone, Copy)]
struct Tape {
    middle: (f32, f32),
    slope: f32,
    half: f32,
    /// Gelombang kecil: tinggi dan fasenya.
    wave: (f32, f32),
    /// Bagian layar yang sudah dilewati ujungnya, dari kiri atau dari kanan.
    reach: f32,
    left: bool,
}

impl Tape {
    fn height(&self, x: f32) -> f32 {
        self.middle.1 + (x - self.middle.0) * self.slope + self.wave.0 * (x * 0.011 + self.wave.1).sin()
    }

    fn lean(&self, x: f32) -> f32 {
        (self.slope + self.wave.0 * 0.011 * (x * 0.011 + self.wave.1).cos()).atan()
    }

    /// Menggambar pitanya di kanvas baru: warna polos dengan garis miring di kedua tepi.
    fn paint(&self, canvas: &mut Canvas, screen: (f32, f32), paint: Color, ink: Color, slide: f32) -> bool {
        let shadow = self.half * 0.16;
        let ends = [self.height(0.0), self.height(screen.0)];
        let spare = self.half * 1.1 + self.wave.0.abs() + shadow + 2.0;
        let (top, bottom) = ((ends[0].min(ends[1]) - spare).clamp(0.0, screen.1).floor(), (ends[0].max(ends[1]) + spare).clamp(0.0, screen.1).ceil());
        if bottom <= top || self.reach <= 0.0 {
            return false;
        }
        canvas.reset(0, top as i32, screen.0 as usize, (bottom - top) as usize);
        let width = canvas.width;
        let columns: Vec<(f32, f32, f32)> = (0..width).map(|x| {
            let x = x as f32 + 0.5;
            let cos = self.lean(x).cos();
            // Ujung pitanya terpotong miring
            let end = if self.left { self.reach * screen.0 * 1.1 - x } else { x - (1.0 - self.reach) * screen.0 * 1.1 + screen.0 * 0.1 };
            (self.height(x), cos, end)
        }).collect();
        let bright = [blend(paint, WHITE, 0.16), paint, blend(paint, INK, 0.14)];
        let tones: [u32; 64] = std::array::from_fn(|i| {
            let part = (i as f32 + 0.5) / 32.0 - 1.0;
            over(0, if part < 0.0 { blend(bright[1], bright[0], -part) } else { blend(bright[1], bright[2], part) }, 1.0)
        });
        for (y, row) in canvas.pixels.chunks_exact_mut(width.max(1)).enumerate() {
            let y = top + y as f32 + 0.5;
            // Hanya kolom yang mungkin dilewati pitanya di baris ini
            let ends = [-spare, spare].map(|off| self.middle.0 + (y - self.middle.1 + off * 1.05) / self.slope);
            let (first, last) = (ends[0].min(ends[1]).clamp(0.0, screen.0) as usize, (ends[0].max(ends[1]).clamp(0.0, screen.0).ceil() as usize).min(width));
            for (x, (pixel, (middle, cos, end))) in row.iter_mut().zip(&columns).enumerate().take(last).skip(first) {
                let v = (y - middle) * cos;
                if v.abs() > self.half + shadow || *end < v * 0.4 {
                    continue;
                }
                if v > self.half - 1.0 {
                    *pixel = over(0, INK, 0.34 * (1.0 - (v - self.half) / shadow).clamp(0.0, 1.0));
                }
                let cover = (self.half - v.abs() + 0.5).min(1.0);
                if cover <= 0.0 {
                    continue;
                }
                let part = v / self.half;
                let color = tones[((part + 1.0) * 32.0) as usize & 63];
                if part.abs() <= 0.74 {
                    *pixel = color;
                } else {
                    let color = Color((color >> 16) as u8, (color >> 8) as u8, color as u8);
                    let across = (x as f32 + slide - v * 1.0) / (self.half * 0.62);
                    let edge = (across.rem_euclid(2.0) - 1.0).abs() - 0.5;
                    *pixel = over(*pixel, blend(color, ink, (edge * self.half * 0.62 + 0.5).clamp(0.0, 1.0)), cover);
                }
            }
        }
        true
    }
}

impl Scenes {
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let body = frame.body.unwrap_or_default();
        self.seen += frame.delta;
        self.kick *= (-frame.delta / 0.32).exp();
        let size = frame.scale * frame.settings.font_size;
        if self.shapes.as_ref().is_none_or(|shapes| shapes.size != size) {
            self.shapes = Some(Shapes::new(size));
        }
        match frame.settings.effect {
            Effect::Drama => self.drama(&body, frame, song, camera, fonts, canvas, sink),
            Effect::Tape => self.tape(&body, frame, song, camera, fonts, canvas, sink),
            Effect::Balloons => self.balloons(&body, frame, song, camera, fonts, canvas, sink),
            _ => self.stars(&body, frame, song, camera, fonts, canvas, sink),
        }
    }

    /// Menyiapkan baris yang sedang dinyanyikan, dan memudarkan baris sebelumnya.
    fn follow(&mut self, frame: &Frame, song: &Song, fonts: &mut Fonts, size: f32, most: f32, rows: f32, (enter, leave): (f32, f32)) {
        let current = current_line(frame, song);
        if let Some(line) = current.filter(|line| self.lines.last().is_none_or(|old| old.line != *line)) {
            self.lines.push(Line::new(line, song, frame, fonts, size, most, rows));
        }
        let newest = self.lines.last().map(|line| line.line);
        for line in &mut self.lines {
            let on = current == Some(line.line) && newest == current;
            line.shown = (line.shown + if on { frame.delta / enter } else { -frame.delta / leave }).clamp(0.0, 1.0);
            for word in &mut line.words {
                reveal(word, frame);
                word.strike(frame, on);
                word.heat = motion::heat(word.heat, on && (word.time - motion::HIGHLIGHT_LEAD..word.time + 0.45).contains(&frame.position), frame.delta);
            }
        }
        self.lines.retain(|line| line.shown > 0.0 || current == Some(line.line));
        self.shown = (self.shown + if current.is_some() { frame.delta / 0.6 } else { -frame.delta / 0.9 }).clamp(0.0, 1.0);
    }

    /// Judul film lawas: tulisan besar yang miring dan tebal, sorot lampu berputar, dan kelopak bunga.
    #[allow(clippy::too_many_arguments)]
    fn drama(&mut self, body: &Body, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let (w, h) = frame.screen;
        let size = frame.scale * frame.settings.font_size * 2.7;
        self.follow(frame, song, fonts, size, w * 0.84, if w > h { 1.7 } else { 2.6 }, (0.25, 0.28));
        let head = body.head_width * w;
        let (x, y) = (body.head.0 * w, body.head.1 * h);
        let ends = fresh(&mut self.sung, frame, song).iter().any(|(_, _, last)| *last);
        if ends {
            self.kick = 1.0;
        }
        let highlight = frame.settings.highlight_color;

        // Sorot lampunya melaju setiap ada hentakan
        self.turn += frame.delta * (0.10 + 1.5 * self.kick + (camera.zoom - 1.0) * 6.0);
        let shine = ease_edge(self.shown);
        if shine > 0.01 {
            let outer = w.max(h) * (0.56 + 0.1 * shine + 0.08 * self.kick);
            rays(canvas, frame.screen, (x, y + head * 0.15), (head * 0.5, outer), self.turn, blend(highlight, CREAM, 0.6), (0.42 + 0.3 * self.kick) * shine);
            if canvas.width * canvas.height > 0 {
                canvas.fade(frame.opacity);
                sink(BACK | 1, canvas);
            }
        }

        // Kelopak: jatuh perlahan, dan terlempar dari belakang kepala di akhir baris
        let burst = if ends { 9 } else { 0 };
        let rain = self.shown > 0.3 && (self.seen * 4.5) as u32 != ((self.seen - frame.delta) * 4.5) as u32;
        for i in 0..burst + rain as usize {
            self.made += 1;
            let key = self.made as usize;
            let thrown = i < burst;
            let angle = (random(key, 21) - 0.5) * 2.6;
            self.petals.push(Petal {
                key: self.made,
                at: if thrown { (x + angle.sin() * head * 0.5, y - head * 0.4) } else { (random(key, 22) * w * 1.1 - w * 0.1, -size * 0.3) },
                speed: if thrown { (angle.sin() * h * 0.75, -h * (0.45 + 0.35 * random(key, 23))) } else { (w * 0.04, h * 0.12) },
                size: 0.55 + 0.6 * random(key, 24),
                born: self.seen,
            });
        }
        if self.petals.len() > 48 {
            self.petals.drain(..self.petals.len() - 48);
        }
        let Some(shapes) = &self.shapes else { return };
        for petal in &mut self.petals {
            let age = self.seen - petal.born;
            // Udara menahan kelopak, lalu membawanya bergoyang
            let sway = (age * 2.3 + petal.key as f32).cos();
            let want = (w * 0.05 + sway * w * 0.07, h * (0.16 + 0.05 * sway * sway));
            let hold = 1.0 - (-frame.delta / 0.45).exp();
            petal.speed = (petal.speed.0 + (want.0 - petal.speed.0) * hold, petal.speed.1 + (want.1 - petal.speed.1) * hold);
            petal.at = (petal.at.0 + petal.speed.0 * frame.delta, petal.at.1 + petal.speed.1 * frame.delta);
            let flip = (age * 3.1 + petal.key as f32 * 1.7).sin();
            let tint = blend(blend(highlight, WHITE, 0.84), blend(highlight, WHITE, 0.5), (1.0 - flip.abs()) * 0.8);
            let scale = petal.size * (0.6 + 0.4 * ease_edge(age / 0.2));
            let draw = shape(&shapes.petal, petal.at, age * 1.3 + petal.key as f32, (scale, scale * (0.25 + 0.75 * flip.abs())), tint, 0.95 * ease_edge(age / 0.12) * ease_edge((9.0 - age) / 0.8));
            let layer = if petal.key % 3 == 0 { BACK } else { FRONT };
            publish(layer | (1000 + petal.key % 64), &[draw], canvas, frame, sink);
        }
        self.petals.retain(|petal| petal.at.1 < h * 1.05 && self.seen - petal.born < 9.0);

        let dark = blend(highlight, Color(26, 12, 20), 0.78);
        for line in &self.lines {
            let row = line.size * 1.08;
            let block = row * line.rows as f32;
            let center = (w / 2.0 + (x - w / 2.0) * 0.35, (y + head * 0.98 + block / 2.0).max(h * 0.6).min(h - block / 2.0 - line.size * 0.45).max(block / 2.0));
            let room = ((w - line.width) / 2.0).max(0.0);
            let center = ((center.0 - w / 2.0).clamp(-room, room) + w / 2.0, center.1);
            let newest = self.lines.last().is_some_and(|last| last.line == line.line);
            // Judul yang pergi membesar ke arah penonton
            let away = if newest { 0.0 } else { 1.0 - line.shown };
            let angle = -0.075 - 0.02 * self.kick;
            let (sin, cos) = angle.sin_cos();
            let mut words = Vec::new();
            for (n, (word, (at_row, at))) in line.words.iter().zip(&line.places).enumerate() {
                let Some(since) = word.shown else { continue };
                let age = (frame.now - since) as f32;
                // Kata menghantam layar dari dekat, lalu memantul sedikit
                let slam = 1.0 + 1.3 * (1.0 - (age / 0.17).min(1.0)).powi(2) - 0.07 * (PI * ((age - 0.17) / 0.16).clamp(0.0, 1.0)).sin();
                let grow = slam * (1.0 + 0.35 * away) * (1.0 + 0.04 * self.kick);
                let (px, py) = (*at, (*at_row as f32 - (line.rows as f32 - 1.0) / 2.0) * row);
                let place = |dx: f32, dy: f32| {
                    let (dx, dy) = (px * (1.0 + 0.3 * away) + dx * grow, py + dy * grow);
                    let (x, y) = camera.point(center.0 + dx * cos - dy * sin, center.1 + dx * sin + dy * cos);
                    Spot { x, y, scale_x: grow * camera.zoom, scale_y: grow * camera.zoom, angle: angle + camera.angle }
                };
                let style = style_of(frame.settings, line.line * 31 + n);
                word.draw(&mut words, line.size, place, |letter| motion::enter(style, age as f64, enter_time(frame.settings), letter), frame, line.shown.min(ease_edge(age / 0.08)));
            }
            // Ketebalan hurufnya: salinan gelap yang bergeser ke kanan bawah
            let deep = line.size * 0.028;
            let mut draws: Vec<Draw> = (1..=3).rev().flat_map(|step| words.iter().map(move |draw| {
                let place = Affine { e: draw.place.e + deep * step as f32, f: draw.place.f + deep * step as f32, ..draw.place };
                Draw { sprite: draw.sprite, place, center: draw.center, color: dark, glow: None, alpha: draw.alpha, blur: draw.blur, ghost: 0.0 }
            })).collect();
            draws.append(&mut words);
            publish(FRONT | (2000 + line.line as u64), &draws, canvas, frame, sink);
        }
    }

    /// Pita peringatan yang melintang di belakang dan di depan orang, dengan lirik yang terus berjalan.
    #[allow(clippy::too_many_arguments)]
    fn tape(&mut self, body: &Body, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let (w, h) = frame.screen;
        let size = frame.scale * frame.settings.font_size * 1.3;
        self.follow(frame, song, fonts, size, w * 8.0, 1.0, (0.3, 0.22));
        if fresh(&mut self.sung, frame, song).iter().any(|(_, _, last)| *last) {
            self.kick = 1.0;
        }
        self.turn += frame.delta * size * (1.9 + 7.0 * self.kick);
        let head = body.head_width * w;
        let (x, y) = (body.head.0 * w, body.head.1 * h);
        let paint = frame.settings.highlight_color;
        let ink = if light(paint) > 125 { INK } else { WHITE };
        let settings = Settings { text_color: ink, highlight_color: ink, punch: 0.0, ..frame.settings.clone() };
        let inner = Frame { settings: &settings, avoid: None, outline: None, ..*frame };
        let half = size * 0.98;
        let wave = half * (0.10 + 0.3 * self.kick);
        // Pita depan melintang di dada, dan tidak pernah menutupi wajah
        let chest = (y + head * 1.05 + half * 2.0).max(h * 0.66).min(h - half * 1.5);
        let tapes = [
            (BACK, Tape { middle: (x, (y - head * 0.62).max(half * 1.4)), slope: 0.20, half: half * 0.86, wave: (wave, self.seen * 1.3), reach: 0.0, left: false }, -0.8, 0.0),
            (BACK, Tape { middle: (x, y + head * 0.55), slope: -0.26, half: half * 0.86, wave: (wave, 2.0 - self.seen * 1.1), reach: 0.0, left: true }, 0.7, 0.12),
            (FRONT, Tape { middle: (x, chest), slope: 0.085, half, wave: (wave, 4.0 + self.seen), reach: 0.0, left: true }, 1.0, 0.24),
        ];
        for (n, (layer, tape, way, late)) in tapes.into_iter().enumerate() {
            let tape = Tape { reach: ease_edge((self.shown * 1.5 - late).clamp(0.0, 1.0)), ..tape };
            let slide = self.turn * way;
            if !tape.paint(canvas, frame.screen, paint, ink, -slide) {
                continue;
            }
            let mut draws = Vec::new();
            let small = tape.half / half;
            for line in &self.lines {
                // Saat berganti baris, tulisannya membalik seperti papan jadwal
                let newest = self.lines.last().is_some_and(|last| last.line == line.line);
                let flip = if newest { ease_edge((line.shown - 0.45) / 0.55) } else { ease_edge((line.shown - 0.4) / 0.6) };
                if flip < 0.02 {
                    continue;
                }
                let gap = line.size * 1.5;
                let period = (line.width + gap) * small;
                let first = (slide - line.width * small / 2.0 + tape.middle.0).rem_euclid(period) - period;
                for copy in 0..((w / period).ceil() as usize + 2).min(12) {
                    let from = first + copy as f32 * period;
                    for (word, (_, at)) in line.words.iter().zip(&line.places) {
                        let middle = from + (line.width / 2.0 + at) * small;
                        if middle + word.width < 0.0 || middle - word.width > w {
                            continue;
                        }
                        let sung = ease_edge(((frame.position - word.time + motion::HIGHLIGHT_LEAD) / 0.18) as f32);
                        let grow = small * (1.0 + 0.10 * word.heat);
                        let seen = if tape.left { tape.reach * w * 1.1 - middle } else { middle - (1.0 - tape.reach) * w * 1.1 + w * 0.1 };
                        let place = |dx: f32, dy: f32| {
                            let px = middle + dx * grow;
                            let lean = tape.lean(px);
                            Spot { x: px - lean.sin() * dy * grow, y: tape.height(px) + lean.cos() * dy * grow * flip, scale_x: grow, scale_y: grow * flip, angle: lean }
                        };
                        let still = |_: usize| motion::enter(Animation::Fade, 10.0, 1.0, 0);
                        word.draw(&mut draws, line.size, place, still, &inner, (0.36 + 0.64 * sung) * ease_edge(seen / (size * 2.0)));
                    }
                    let dot = from - gap * small / 2.0;
                    if let Some(shapes) = self.shapes.as_ref().filter(|_| (0.0..w).contains(&dot)) {
                        draws.push(shape(&shapes.star, (dot, tape.height(dot)), self.seen * 0.8, (0.62, 0.62 * flip), ink, 0.8));
                    }
                }
            }
            // Pitanya sudah menjadi latar, jadi hurufnya tanpa garis luar
            draws.iter_mut().filter(|draw| !draw.sprite.shade.is_empty()).for_each(|draw| draw.glow = None);
            canvas.draw_plain(&draws);
            canvas.fade(frame.opacity);
            sink(layer | (1 + n as u64), canvas);
        }
        let _ = camera;
    }

    /// Setiap kata menjadi balon yang talinya dipegang orangnya.
    #[allow(clippy::too_many_arguments)]
    fn balloons(&mut self, body: &Body, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        const LIFE: f32 = 8.0;
        const ORDER: [usize; 7] = [2, 5, 0, 4, 1, 6, 3];
        let (w, h) = frame.screen;
        let size = frame.scale * frame.settings.font_size * 1.15;
        let head = body.head_width * w;
        let (x, y) = (body.head.0 * w, body.head.1 * h);
        let hand = (x, (y + head * 1.5).min(h * 0.92));
        for (key, word, _) in fresh(&mut self.sung, frame, song) {
            let style = style_of(frame.settings, key);
            let mut view = WordView::build(fonts, &word.text, word.time, Animation::Fade, frame.settings, size, motion::moves_letters(style));
            view.parts.iter_mut().for_each(|(sprite, _)| sprite.shade = Vec::new());
            let grow = (w * 0.27 / view.width.max(1.0)).min(1.0);
            let wide = (view.width * grow / 2.0 + size * 0.55).max(size * 1.05);
            let half = (wide, (wide * 0.62).max(size * 1.25));
            let slot = ORDER[key % ORDER.len()];
            self.balloons.iter_mut().filter(|balloon| balloon.slot == slot).for_each(|balloon| balloon.popped = balloon.popped.or(Some(self.seen)));
            let mut path = PathBuilder::new();
            for i in 0..=48 {
                let (sin, cos) = (i as f32 / 48.0 * TAU).sin_cos();
                // Sedikit mengerucut ke bawah
                let point = (half.0 * sin * (1.0 - 0.16 * (-cos).max(0.0).powi(2)), -half.1 * cos * if cos < 0.0 { 1.08 } else { 1.0 });
                if i == 0 { path.move_to(point.0, point.1) } else { path.line_to(point.0, point.1) }
            }
            path.close();
            let knot = half.1 * 1.05;
            path.move_to(0.0, knot);
            path.line_to(-size * 0.16, knot + size * 0.2);
            path.line_to(size * 0.16, knot + size * 0.2);
            path.close();
            self.balloons.push(Balloon { key: key as u64, slot, word: view, style, body: sharp(path.finish(), size), half, grow, at: hand, speed: (0.0, -h * 0.3), born: self.seen, popped: None });
        }
        let seen = self.seen;
        for balloon in &mut self.balloons {
            if seen - balloon.born > LIFE {
                balloon.popped = balloon.popped.or(Some(seen));
            }
        }
        self.balloons.retain(|balloon| balloon.popped.is_none_or(|start| seen - start < 0.45));
        let Some(shapes) = &self.shapes else { return };
        let highlight = frame.settings.highlight_color;
        let paints = [highlight, blend(highlight, WHITE, 0.72), blend(highlight, Color(214, 72, 92), 0.6), blend(frame.settings.text_color, highlight, 0.2), blend(highlight, Color(82, 128, 196), 0.62)];
        for balloon in &mut self.balloons {
            let age = seen - balloon.born;
            let angle = (balloon.slot as f32 - 3.0) * 0.47;
            let far = if balloon.slot % 2 == 0 { 1.0 } else { 1.34 };
            let (rx, ry) = ((head * 1.75).max(w * 0.2).min(w * 0.37), (head * 1.7).max(h * 0.24).min(h * 0.42));
            let phase = seen * 1.1 + balloon.key as f32 * 1.9;
            let lift = (camera.zoom - 1.0) * h * 0.5;
            let want = (x + angle.sin() * rx * far + phase.sin() * size * 0.25, y + head * 0.35 - angle.cos() * ry * far + (phase * 0.8).cos() * size * 0.18 - lift);
            let (hx, hy) = (balloon.half.0 + size * 0.15, balloon.half.1 + size * 0.2);
            let want = (want.0.min(w - hx).max(hx), want.1.max(hy));
            // Balon di samping kepala digeser keluar, supaya katanya tetap terbaca
            let side = if want.0 >= x { 1.0 } else { -1.0 };
            let clear = head * 0.62 + balloon.half.0;
            let want = if (want.0 - x).abs() < clear && want.1 + balloon.half.1 > y - head * 0.75 { ((x + side * clear).min(w - hx).max(hx), want.1) } else { want };
            // Wajah yang memenuhi gambar tidak menyisakan tempat di samping, jadi balonnya turun ke depan badan
            let front = (want.0 - x).abs() < clear * 0.85 && want.1 + balloon.half.1 > y - head * 0.75;
            let want = if front { (want.0, (y + head * (0.95 + 0.16 * (balloon.slot % 3) as f32) + balloon.half.1).min(h - hy * 1.3)) } else { want };
            // Pegas yang lembut, jadi balonnya tertinggal sedikit saat orangnya bergerak
            let steps = (frame.delta / 0.01).ceil().clamp(1.0, 20.0);
            let dt = (frame.delta / steps).min(0.02);
            for _ in 0..steps as usize {
                balloon.speed.0 += ((want.0 - balloon.at.0) * 9.0 - balloon.speed.0 * 3.6) * dt;
                balloon.speed.1 += ((want.1 - balloon.at.1) * 9.0 - balloon.speed.1 * 3.6) * dt;
                balloon.at = (balloon.at.0 + balloon.speed.0 * dt, balloon.at.1 + balloon.speed.1 * dt);
            }
            balloon.word.strike(frame, true);
            balloon.word.heat = motion::heat(balloon.word.heat, age < 0.6, frame.delta);
            let blown = motion::settle((age / 0.5).min(1.0)).max(0.05);
            let pop = balloon.popped.map(|start| (seen - start) / 0.45);
            let lean = (balloon.speed.0 / w * 0.9).clamp(-0.35, 0.35) + phase.cos() * 0.035;
            let (sin, cos) = lean.sin_cos();
            let at = camera.point(balloon.at.0, balloon.at.1);
            let paint = paints[balloon.key as usize % paints.len()];
            let ink = if light(paint) > 125 { INK } else { WHITE };
            let alpha = pop.map_or(1.0, |t| ease_edge(1.0 - t * 4.0));
            let scale = blown * pop.map_or(1.0, |t| 1.0 + 0.9 * t);
            let mut draws = Vec::new();
            // Tali melengkung dari simpul ke tangan
            let start = (at.0 - sin * balloon.half.1 * 1.2 * blown, at.1 + cos * balloon.half.1 * 1.2 * blown);
            let bend = (start.0 + (hand.0 - start.0) * 0.15 - balloon.speed.0 * 0.12, start.1 + (hand.1 - start.1) * 0.6);
            let point = |t: f32| { let a = 1.0 - t; (a * a * start.0 + 2.0 * a * t * bend.0 + t * t * hand.0, a * a * start.1 + 2.0 * a * t * bend.1 + t * t * hand.1) };
            for i in 0..12 {
                draws.push(stroke(&shapes.dash, point(i as f32 / 12.0), point((i as f32 + 1.0) / 12.0), (frame.scale * 1.9).max(1.0), CREAM, 0.8 * alpha));
            }
            draws.push(shape(&balloon.body, at, lean, (scale, scale), paint, alpha * 0.97));
            // Kilau di kiri atas
            let shine = (-balloon.half.0 * 0.5, -balloon.half.1 * 0.58);
            let shine = (at.0 + (shine.0 * cos - shine.1 * sin) * scale, at.1 + (shine.0 * sin + shine.1 * cos) * scale);
            let wide = balloon.half.0 / size * 0.9;
            draws.push(shape(&shapes.petal, shine, lean + 1.2, (0.42 * scale, wide * scale), WHITE, alpha * 0.5));
            if let Some(t) = pop {
                for i in 0..10 {
                    let (sin, cos) = (i as f32 / 10.0 * TAU + balloon.key as f32).sin_cos();
                    let out = 0.7 + 1.1 * (1.0 - (1.0 - t).powi(2));
                    let bit = (at.0 + sin * balloon.half.0 * out, at.1 + cos * balloon.half.1 * out + t * t * size);
                    draws.push(shape(&shapes.petal, bit, i as f32 + t * 5.0, (0.42 * (1.0 - t * 0.5), 0.3), paint, ease_edge((1.0 - t) * 2.0)));
                }
            }
            let settings = Settings { text_color: ink, highlight_color: ink, punch: 0.0, ..frame.settings.clone() };
            let inner = Frame { settings: &settings, avoid: None, outline: None, ..*frame };
            let grow = balloon.grow * scale * (1.0 + 0.1 * balloon.word.heat);
            let place = |dx: f32, dy: f32| Spot { x: at.0 + (dx * cos - dy * sin) * grow, y: at.1 + (dx * sin + dy * cos) * grow, scale_x: grow, scale_y: grow, angle: lean };
            let from = draws.len();
            balloon.word.draw(&mut draws, size, place, |letter| motion::enter(balloon.style, age as f64, enter_time(frame.settings), letter), &inner, alpha);
            draws[from..].iter_mut().for_each(|draw| draw.glow = None);
            publish(if front { FRONT } else { BACK } | (100 + balloon.key), &draws, canvas, frame, sink);
        }
    }

    /// Setiap kata menjadi bintang di atas kepala, dan garisnya tersambung saat dinyanyikan.
    #[allow(clippy::too_many_arguments)]
    fn stars(&mut self, body: &Body, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let (w, h) = frame.screen;
        let size = frame.scale * frame.settings.font_size * 1.05;
        self.follow(frame, song, fonts, size, w * 8.0, 1.0, (0.5, 0.9));
        let head = body.head_width * w;
        let center = (body.head.0 * w, body.head.1 * h + head * 0.3);
        let (rx, ry) = ((head * 1.9).max(w * 0.22).min(w * 0.38), (head * 1.75).max(h * 0.26).min(h * 0.44));
        let highlight = frame.settings.highlight_color;
        let pale = blend(highlight, WHITE, 0.7);
        let Some(shapes) = &self.shapes else { return };

        let mut sky = Vec::new();
        // Bintang kecil yang berkelip di sekeliling
        for i in 0..34 {
            let (angle, far) = ((random(i, 61) - 0.5) * 4.6, 0.75 + 0.75 * random(i, 62));
            let at = (center.0 + angle.sin() * rx * far * 1.15, center.1 - angle.cos() * ry * far);
            let twinkle = 0.5 + 0.5 * (self.seen * (1.0 + 1.6 * random(i, 63)) + i as f32 * 2.1).sin();
            sky.push(shape(&shapes.star, camera.point(at.0, at.1), 0.0, (0.16 + 0.2 * random(i, 64), 0.16 + 0.2 * random(i, 64)), pale, (0.15 + 0.6 * twinkle) * ease_edge(self.shown)));
        }
        let mut labels = Vec::new();
        for line in &self.lines {
            // Baris yang panjang dibagi menjadi beberapa rasi, supaya katanya tidak berdesakan
            let most = if w > h { 8 } else { 5 };
            let parts = line.words.len().div_ceil(most).max(1);
            let each = line.words.len().div_ceil(parts).max(1);
            let newest = self.lines.last().is_some_and(|last| last.line == line.line);
            let fade = ease_edge(line.shown);
            // Rasi lama naik perlahan sambil memudar
            let lift = if newest { 0.0 } else { (1.0 - line.shown) * h * 0.08 };
            let spots: Vec<(f32, f32, f32)> = line.words.iter().enumerate().map(|(i, word)| {
                let count = (line.words.len() - i / each * each).min(each);
                let reach = [0.0, 0.0, 0.95, 1.3, 1.5][count.min(4)] + if count > 4 { 0.25 } else { 0.0 };
                let t = if count > 1 { (i % each) as f32 / (count - 1) as f32 * 2.0 - 1.0 } else { 0.0 };
                let seed = line.line * 13 + i;
                let far = 1.0 + if i % 2 == 0 { 0.13 } else { -0.13 } + 0.1 * (random(seed, 65) - 0.5);
                let angle = t * reach;
                // Kalau katanya banyak, setiap label mendapat ruang yang lebih sempit
                let grow = (w * if count > 6 { 0.17 } else { 0.25 } / word.width.max(1.0)).min(1.0);
                let half = word.width * grow / 2.0 + size * 0.3;
                let drift = (self.seen * 0.7 + seed as f32).sin() * size * 0.08;
                let at = (center.0 + angle.sin() * rx * far, center.1 - angle.cos() * ry * far + drift - lift);
                (at.0.min(w - half).max(half), at.1.min(h - size * 1.6).max(size * 0.7), grow)
            }).collect();
            // Rasi yang sudah selesai memudar saat kata pertama rasi berikutnya muncul
            let part_fade = |i: usize| line.words.get((i / each + 1) * each).and_then(|next| next.shown).map_or(1.0, |since| ease_edge(1.0 - (frame.now - since) as f32 / 0.5)) * fade;
            for (i, pair) in spots.windows(2).enumerate().filter(|(i, _)| i / each == (i + 1) / each) {
                let fade = part_fade(i);
                let Some(since) = line.words[i + 1].shown else { continue };
                let drawn = ease_edge((frame.now - since) as f32 / 0.4);
                let (a, b) = (camera.point(pair[0].0, pair[0].1), camera.point(pair[1].0, pair[1].1));
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let long = dx.hypot(dy).max(1.0);
                // Garisnya berhenti sedikit sebelum bintangnya
                let trim = (size * 0.4 / long).min(0.4);
                let end = trim + (1.0 - trim * 2.0) * drawn;
                sky.push(stroke(&shapes.dash, (a.0 + dx * trim, a.1 + dy * trim), (a.0 + dx * end, a.1 + dy * end), (frame.scale * 2.2).max(1.0), pale, 0.75 * fade));
            }
            for (i, (word, (x, y, grow))) in line.words.iter().zip(&spots).enumerate() {
                let Some(since) = word.shown else { continue };
                let fade = part_fade(i);
                if fade < 0.01 {
                    continue;
                }
                let age = (frame.now - since) as f32;
                let at = camera.point(*x, *y);
                let born = motion::settle((age / 0.45).min(1.0));
                let shine = 1.0 + 0.5 * word.heat + 0.8 * (1.0 - (age / 0.5).min(1.0));
                let mut draws = vec![
                    shape(&shapes.glow, at, 0.0, (2.2 * shine, 2.2 * shine), highlight, 0.75 * fade),
                    shape(&shapes.star, at, 0.0, (0.95 * born * shine.sqrt(), 0.95 * born * shine.sqrt()), WHITE, fade),
                ];
                let down = size * 0.95;
                let place = |dx: f32, dy: f32| {
                    let (x, y) = camera.point(x + dx * grow, y + down + dy * grow);
                    Spot { x, y, scale_x: *grow, scale_y: *grow, angle: camera.angle }
                };
                let style = style_of(frame.settings, line.line * 31 + i);
                word.draw(&mut draws, line.size, place, |letter| motion::enter(style, age as f64, enter_time(frame.settings), letter), frame, fade);
                // Di depan wajah, bintangnya lewat di belakang kepala
                let face = (*x - center.0).abs() < head * 0.62 && (*y + down - center.1 + head * 0.3).abs() < head * 0.75;
                labels.push((if face { BACK } else { FRONT } | (1000 + (line.line * 64 + i) as u64), draws));
            }
        }
        publish(BACK | 1, &sky, canvas, frame, sink);
        for (key, draws) in labels {
            publish(key, &draws, canvas, frame, sink);
        }
    }
}

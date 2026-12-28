//! Efek khusus kamera: lirik yang bergerak mengelilingi orangnya.
//!
//! Tiga efek pertama memakai satu pita panjang berisi seluruh lirik. Pitanya melilit badan
//! dan bergeser mengikuti lagu, jadi kata yang sedang dinyanyikan selalu ada di depan.
use super::*;
use crate::{person::Body, settings::Effect};
use std::f32::consts::{PI, TAU};

/// Bentuk lilitan pita di sekitar orang, dalam piksel.
pub(super) struct Wrap {
    center: (f32, f32),
    pub(super) radius: f32,
    /// Seberapa jauh sisi depan turun dan sisi belakang naik.
    tilt: f32,
    /// Naik sebanyak ini setiap satu putaran.
    rise: f32,
    /// Berapa jauh pitanya terlihat dari titik depan, dalam radian.
    reach: f32,
    /// Ukuran teks dibanding ukuran aslinya.
    zoom: f32,
    /// Kotak wajah (kiri, atas, kanan, bawah). Lirik di sini selalu lewat di belakang kepala.
    face: (f32, f32, f32, f32),
}

/// Satu kata di pita: baris, nomor kata, letak tengahnya, dan kapan dinyanyikan.
struct Knot {
    line: usize,
    word: usize,
    at: f32,
    time: f64,
}

/// Satu kata yang bergerak sendiri sejak dinyanyikan.
struct Ray {
    key: u64,
    word: WordView,
    style: Animation,
    born: f64,
}

/// Satu baris lirik yang memenuhi dinding di belakang orang.
struct Wall {
    line: usize,
    words: Vec<WordView>,
    width: f32,
    size: f32,
    style: Animation,
    shown: f32,
}

#[derive(Default)]
pub struct Around {
    ribbon: Option<Vec<Knot>>,
    words: Vec<(usize, WordView)>,
    /// Bagian pita yang sekarang ada di depan.
    front: Option<f32>,
    rays: Vec<Ray>,
    sung: Option<usize>,
    walls: Vec<Wall>,
    seen: f32,
}

/// Lama gerakan masuk dalam detik. Lebih cepat dari mode biasa, karena katanya terus bergerak.
pub(super) fn enter_time(settings: &Settings) -> f64 {
    settings.duration as f64 / 1000.0 * 0.6
}

pub(super) fn style_of(settings: &Settings, index: usize) -> Animation {
    match settings.animation {
        Animation::Random => motion::RANDOM[(random(index, 4) * motion::RANDOM.len() as f32) as usize],
        other => other,
    }
}

/// Mencatat kapan kata mulai terlihat, supaya kata muncul satu per satu saat dinyanyikan.
pub(super) fn reveal(word: &mut WordView, frame: &Frame) {
    let time = enter_time(frame.settings);
    if !frame.settings.word_by_word {
        word.shown = Some(frame.now - 1e3);
    } else if frame.position < word.time - motion::enter_lead(time) {
        word.shown = None;
    } else if word.shown.is_none() {
        // Kata yang sudah lama lewat tidak perlu masuk lagi, misalnya setelah lagu dilompati
        let late = frame.position > word.time + time;
        word.shown = Some(if late { frame.now - 1e3 } else { frame.now });
    }
}

/// Huruf yang hampir dilihat dari samping memudar, supaya tidak tampak seperti serpihan.
fn soften_edge(draw: &mut Draw) {
    let place = &draw.place;
    let thin = place.a.hypot(place.b) / place.c.hypot(place.d).max(0.001);
    draw.alpha *= ease_edge((thin - 0.08) / 0.3);
}

/// Huruf yang tercermin berarti ada di belakang. Di depan wajah juga dianggap di belakang.
fn is_behind(draw: &Draw, face: (f32, f32, f32, f32)) -> bool {
    let (place, x, y) = (&draw.place, draw.place.e, draw.place.f);
    place.a * place.d < place.b * place.c || (x > face.0 && x < face.2 && y > face.1 && y < face.3)
}

fn size(frame: &Frame, effect: Effect) -> f32 {
    frame.scale * frame.settings.font_size * match effect {
        Effect::Halo => 1.05,
        Effect::Burst => 1.5,
        Effect::Warp => 2.1,
        _ => 1.45,
    }
}

fn ribbon(song: &Song, settings: &Settings, size: f32, fonts: &mut Fonts) -> Vec<Knot> {
    let (mut knots, mut at) = (Vec::new(), 0.0);
    for (line, content) in song.lines.iter().enumerate() {
        for (word, content) in content.words.iter().enumerate().filter(|(_, w)| !w.text.trim().is_empty()) {
            let width = fonts.width(content.text.trim(), settings.font, settings.weight, size);
            knots.push(Knot { line, word, at: at + width / 2.0, time: content.time });
            at += width + size * 0.32;
        }
        at += size * 1.1; // Jeda antarbaris
    }
    knots
}

/// Bagian pita yang seharusnya di depan pada posisi lagu ini.
fn target(knots: &[Knot], position: f64) -> f32 {
    let after = knots.partition_point(|knot| knot.time <= position);
    match (after.checked_sub(1).map(|i| &knots[i]), knots.get(after)) {
        (Some(a), Some(b)) => {
            // Setelah kata panjang, pitanya menunggu dulu supaya kata itu sempat terbaca
            let length = (b.time - a.time).clamp(0.001, 1.6);
            let part = ((position - (b.time - length)) / length).clamp(0.0, 1.0) as f32;
            a.at + (b.at - a.at) * part
        }
        (Some(only), None) | (None, Some(only)) => only.at,
        (None, None) => 0.0,
    }
}

pub(super) fn wrap(effect: Effect, body: &Body, frame: &Frame) -> Wrap {
    let (w, h) = frame.screen;
    let head = body.head_width * w;
    let (x, y) = (body.head.0 * w, body.head.1 * h);
    let shoulders = (body.width * w * 0.6).max(head * 1.35).min(w * 0.4).max(w * 0.12);
    // Orang yang jauh dari kamera mendapat teks yang sedikit lebih kecil
    let zoom = |radius: f32| (radius / (w * 0.26)).clamp(0.65, 1.15);
    // Kalau wajahnya memenuhi gambar, bagian bawah tetap disisakan untuk lirik
    let face = (x - head * 0.75, y - head * 0.35, x + head * 0.75, (y + head * 0.8).min(h * 0.7));
    match effect {
        Effect::Halo => {
            let radius = (head * 0.95).min(w * 0.3).max(w * 0.07);
            // Sisi depannya lewat di atas dahi, bukan di depan mata
            let tilt = radius * 0.22;
            let front = (y - head * 0.5).max(h * 0.08);
            Wrap { center: (x, front - tilt), radius, tilt, rise: 0.0, reach: PI, zoom: (radius / (w * 0.12)).clamp(0.6, 1.2), face }
        }
        Effect::Spiral => {
            let radius = shoulders * 0.95;
            Wrap { center: (x, (y + head * 0.75).min(h * 0.7)), radius, tilt: radius * 0.16, rise: (h * 0.3).min(head * 1.6).max(h * 0.2), reach: PI * 2.6, zoom: zoom(radius) * 0.9, face }
        }
        _ => {
            let tilt = shoulders * 0.26;
            Wrap { center: (x, (y + head * 1.15).min(h * 0.86 - tilt)), radius: shoulders, tilt, rise: 0.0, reach: PI, zoom: zoom(shoulders), face }
        }
    }
}

impl Around {
    pub fn draw(&mut self, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let body = frame.body.unwrap_or_default();
        self.seen = (self.seen + frame.delta / 0.6).min(1.0);
        match frame.settings.effect {
            Effect::Burst | Effect::Globe | Effect::Tornado | Effect::Warp | Effect::Atom => self.release(&body, frame, song, camera, fonts, canvas, sink),
            Effect::Wall => self.wall(frame, song, camera, fonts, canvas, sink),
            effect => self.wrap_around(&wrap(effect, &body, frame), size(frame, effect), frame, song, camera, fonts, canvas, sink),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn wrap_around(&mut self, wrap: &Wrap, size: f32, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let knots = self.ribbon.get_or_insert_with(|| ribbon(song, frame.settings, size, fonts));
        let goal = target(knots, frame.position + motion::HIGHLIGHT_LEAD);
        let turn = TAU * wrap.radius / wrap.zoom;
        let front = self.front.get_or_insert(goal);
        if (goal - *front).abs() > turn {
            *front = goal; // Lagunya dilompati
        }
        *front += (goal - *front) * (1.0 - (-frame.delta / 0.16).exp());
        let front = *front;
        let angle = |at: f32| (at - front) * wrap.zoom / wrap.radius;

        // Hanya kata yang sedang terlihat yang disimpan di memori
        let (first, last) = (knots.partition_point(|k| angle(k.at) < -wrap.reach - 0.4), knots.partition_point(|k| angle(k.at) < wrap.reach + 0.4));
        self.words.retain(|(i, _)| (first..last).contains(i));
        let current = knots.partition_point(|k| k.time <= frame.position + motion::HIGHLIGHT_LEAD).checked_sub(1);
        let mut halves = [Vec::new(), Vec::new()];
        for i in first..last {
            if !self.words.iter().any(|(known, _)| *known == i) {
                let line = &song.lines[knots[i].line];
                let word = &line.words[knots[i].word];
                let mut view = WordView::build(fonts, &word.text, word.time, Animation::Fade, frame.settings, size, true);
                view.last = knots[i].word + 1 == line.words.len();
                self.words.push((i, view));
            }
        }
        for (i, word) in &mut self.words {
            reveal(word, frame);
            word.strike(frame, true);
            word.heat = motion::heat(word.heat, Some(*i) == current, frame.delta);
        }
        for (i, word) in &self.words {
            let Some(shown) = word.shown else { continue };
            let style = style_of(frame.settings, *i);
            let middle = angle(knots[*i].at);
            let place = |dx: f32, dy: f32| {
                let turned = middle + dx * wrap.zoom / wrap.radius;
                let (sin, cos) = turned.sin_cos();
                // Sisi depan lebih dekat ke kamera, jadi sedikit lebih besar
                let near = 1.0 / (1.0 - 0.18 * cos);
                let scale = near * wrap.zoom * camera.zoom;
                let y = wrap.center.1 + wrap.tilt * cos - wrap.rise * turned / TAU;
                let (x, y) = camera.point(wrap.center.0 + wrap.radius * sin * near, y + dy * near * wrap.zoom);
                // Garis pitanya miring di kiri dan kanan
                let slope = (-wrap.tilt * sin - wrap.rise / TAU).atan2(wrap.radius * cos.abs().max(0.35)) * cos.signum();
                // Huruf di belakang terlihat dari baliknya. Pas di pinggir, hurufnya setipis garis.
                let thin = if cos.abs() < 0.04 { 0.04_f32.copysign(cos) } else { cos };
                Spot { x, y, scale_x: scale * thin, scale_y: scale, angle: slope + camera.angle }
            };
            // Ujung pita memudar di belakang, dan bagian belakang lebih redup
            let edge = ease_edge((wrap.reach - middle.abs()) / 0.7);
            let depth = 0.72 + 0.28 * middle.cos();
            let mut draws = Vec::new();
            word.draw(&mut draws, size, place, |letter| motion::enter(style, frame.now - shown, enter_time(frame.settings), letter), frame, edge * depth * self.seen);
            for mut draw in draws {
                soften_edge(&mut draw);
                halves[is_behind(&draw, wrap.face) as usize].push(draw);
            }
        }
        let [near, far] = halves;
        publish(BACK | 1, &far, canvas, frame, sink);
        publish(FRONT | 1, &near, canvas, frame, sink);
    }

    /// Efek yang melepaskan kata satu per satu tepat saat dinyanyikan.
    #[allow(clippy::too_many_arguments)]
    fn release(&mut self, body: &Body, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let effect = frame.settings.effect;
        let size = size(frame, effect);
        let life = match effect {
            Effect::Burst => 2.6,
            Effect::Warp => 2.7,
            _ => 6.4,
        };
        let words = song.lines.iter().flat_map(|line| line.words.iter().enumerate().map(move |(i, word)| (word, i + 1 == line.words.len())));
        let count = words.clone().take_while(|(word, _)| word.time <= frame.position + motion::HIGHLIGHT_LEAD).count();
        let before = self.sung.replace(count).unwrap_or(count);
        // Lebih dari beberapa kata sekaligus berarti lagunya dilompati
        if count > before && count - before <= 4 {
            for (index, (word, last)) in words.enumerate().take(count).skip(before).filter(|(_, (word, _))| !word.text.trim().is_empty()) {
                let bent = effect != Effect::Burst && effect != Effect::Warp;
                let style = style_of(frame.settings, index);
                let mut view = WordView::build(fonts, &word.text, word.time, Animation::Fade, frame.settings, size, bent || motion::moves_letters(style));
                view.last = last;
                self.rays.push(Ray { key: index as u64, word: view, style, born: frame.now });
            }
        }
        self.rays.retain(|ray| ((frame.now - ray.born) as f32) < life);
        let path = Path::new(effect, body, frame, life);
        let newest = self.rays.last().map(|ray| ray.key);
        for ray in &mut self.rays {
            let age = (frame.now - ray.born) as f32;
            ray.word.strike(frame, true);
            ray.word.heat = motion::heat(ray.word.heat, newest == Some(ray.key) && age < 0.6, frame.delta);
            let place = |dx: f32, dy: f32| {
                let mut spot = path.spot(ray.key as usize, age, dx, dy, ray.word.width);
                (spot.x, spot.y) = camera.point(spot.x, spot.y);
                (spot.scale_x, spot.scale_y, spot.angle) = (spot.scale_x * camera.zoom, spot.scale_y * camera.zoom, spot.angle + camera.angle);
                spot
            };
            let fade = ease_edge((life - age) / if effect == Effect::Warp { 0.35 } else { 0.9 }) * path.alpha(age);
            let enter = enter_time(frame.settings).min(0.5);
            let mut draws = Vec::new();
            ray.word.draw(&mut draws, size, place, |letter| motion::enter(ray.style, age as f64, enter, letter), frame, fade);
            let whole = path.whole_word(age);
            let mut halves = [Vec::new(), Vec::new()];
            for mut draw in draws {
                soften_edge(&mut draw);
                halves[whole.unwrap_or_else(|| is_behind(&draw, path.face)) as usize].push(draw);
            }
            publish(BACK | (100 + ray.key), &halves[1], canvas, frame, sink);
            publish(FRONT | (100 + ray.key), &halves[0], canvas, frame, sink);
        }
    }

    /// Baris yang sedang dinyanyikan memenuhi latar, berjalan ke dua arah di belakang orang.
    fn wall(&mut self, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        const ROWS: usize = 5;
        let (w, h) = frame.screen;
        let row = h / ROWS as f32;
        let lead = 0.25;
        let current = song.lines.partition_point(|line| line.time <= frame.position + lead).checked_sub(1);
        let current = current.filter(|i| !song.lines[*i].words.is_empty());
        if let Some(line) = current.filter(|i| self.walls.last().is_none_or(|wall| wall.line != *i)) {
            let size = row * 0.72;
            let content = &song.lines[line].words;
            let mut words: Vec<WordView> = content.iter().filter(|word| !word.text.trim().is_empty())
                .map(|word| {
                    let mut view = WordView::build(fonts, &word.text, word.time, Animation::Fade, frame.settings, size, false);
                    view.parts.iter_mut().for_each(|(sprite, _)| sprite.shade = Vec::new()); // Sebesar ini tidak perlu bayangan
                    view
                }).collect();
            if let Some(last) = words.last_mut() {
                last.last = true;
            }
            let width = words.iter().map(|word| word.width + size * 0.35).sum::<f32>() + size * 0.6;
            self.walls.push(Wall { line, words, width, size, style: style_of(frame.settings, line), shown: 0.0 });
        }
        for wall in &mut self.walls {
            let on = Some(wall.line) == current;
            wall.shown += if on { frame.delta / 0.4 } else { -frame.delta / 0.4 };
            wall.shown = wall.shown.min(1.0);
        }
        self.walls.retain(|wall| wall.shown > 0.0 || Some(wall.line) == current);
        for (n, wall) in self.walls.iter_mut().enumerate() {
            let sung = wall.words.iter().rposition(|word| word.time <= frame.position + motion::HIGHLIGHT_LEAD);
            for (i, word) in wall.words.iter_mut().enumerate() {
                reveal(word, frame);
                word.strike(frame, true);
                word.heat = motion::heat(word.heat, sung == Some(i), frame.delta);
            }
            let mut draws = Vec::new();
            for r in 0..ROWS {
                let way = if r % 2 == 0 { -1.0 } else { 1.0 };
                let drift = (frame.now as f32 * way * row * 0.28 + r as f32 * wall.width * 0.37).rem_euclid(wall.width);
                let y = (r as f32 + 0.5) * row;
                let mut left = drift - wall.width;
                while left < w {
                    for word in &wall.words {
                        let x = left + word.width / 2.0;
                        left += word.width + wall.size * 0.35;
                        if x + word.width / 2.0 < 0.0 || x - word.width / 2.0 > w {
                            continue;
                        }
                        let Some(shown) = word.shown else { continue };
                        let place = |dx: f32, dy: f32| {
                            let (x, y) = camera.point(x + dx, y + dy);
                            Spot { x, y, scale_x: camera.zoom, scale_y: camera.zoom, angle: camera.angle }
                        };
                        // Kata yang belum dinyanyikan samar, supaya mata tertuju ke yang menyala
                        let alpha = (0.26 + 0.74 * word.heat) * ease_edge(wall.shown);
                        word.draw(&mut draws, wall.size, place, |_| motion::enter(wall.style, frame.now - shown, enter_time(frame.settings), 0), frame, alpha);
                    }
                    left += wall.size * 0.6;
                }
            }
            publish(BACK | (10 + n as u64), &draws, canvas, frame, sink);
        }
    }
}

/// Jalur gerak kata di ruang 3D sekitar orang.
struct Path {
    effect: Effect,
    screen: (f32, f32),
    size: f32,
    /// Tengah kepala, lebar kepala, dan jari-jari badan.
    head: (f32, f32),
    width: f32,
    radius: f32,
    face: (f32, f32, f32, f32),
    life: f32,
}

impl Path {
    fn new(effect: Effect, body: &Body, frame: &Frame, life: f32) -> Path {
        let around = wrap(Effect::Ring, body, frame);
        let (w, h) = frame.screen;
        Path { effect, screen: (w, h), size: size(frame, effect), head: (body.head.0 * w, body.head.1 * h), width: body.head_width * w, radius: around.radius, face: around.face, life }
    }

    /// Terang tambahan menurut umur kata.
    fn alpha(&self, age: f32) -> f32 {
        if self.effect == Effect::Warp { ease_edge(age / 0.18) } else { 1.0 }
    }

    /// Untuk kata yang seluruhnya di depan atau di belakang. None = ditentukan per huruf.
    fn whole_word(&self, age: f32) -> Option<bool> {
        match self.effect {
            Effect::Burst => Some(true),
            Effect::Warp => Some(self.distance(age) > 0.0),
            _ => None,
        }
    }

    /// Jarak kata ke orangnya di efek Hiperruang: datang dari jauh, berhenti sebentar, lalu lewat.
    fn distance(&self, age: f32) -> f32 {
        let arrive = 7.0 * (-age / 0.1).exp();
        let pass = (age / self.life).powi(3) * 2.4;
        1.0 + arrive - pass
    }

    /// Letak titik (dx, dy) dari sebuah kata. `n` = nomor kata, supaya jalurnya berbeda-beda.
    fn spot(&self, n: usize, age: f32, dx: f32, dy: f32, width: f32) -> Spot {
        let ((w, h), head) = (self.screen, self.width);
        // Kata yang melingkar di sebuah lingkaran, dilihat sedikit dari atas
        let circle = |center: (f32, f32), radius: f32, tilt: f32, lean: f32, turned: f32, scale: f32| {
            let radius = radius.max(1.0);
            let turned = turned + dx * scale / radius;
            let (sin, cos) = turned.sin_cos();
            let near = 1.0 / (1.0 - 0.2 * cos);
            let thin = if cos.abs() < 0.04 { 0.04_f32.copysign(cos) } else { cos };
            let slope = (-tilt * sin).atan2(cos.abs().max(0.35)) * cos.signum();
            let (x, y) = (radius * sin * near, radius * tilt * cos + dy * scale * near);
            let (lean_sin, lean_cos) = lean.sin_cos();
            Spot { x: center.0 + x * lean_cos - y * lean_sin, y: center.1 + x * lean_sin + y * lean_cos, scale_x: scale * near * thin, scale_y: scale * near, angle: slope + lean }
        };
        match self.effect {
            Effect::Globe => {
                // Lima garis lintang yang berputar bergantian arah
                let latitude = [0.35_f32, -0.2, 0.75, -0.62, 0.08][n % 5];
                let ball = (self.radius * 1.12).min(h * 0.5);
                let center = (self.head.0, (self.head.1 + head * 0.75).min(h * 0.58));
                let y = center.1 + ball * latitude.sin();
                let way = if n % 2 == 0 { -1.0 } else { 1.0 };
                // Kalau di depan ada wajah, katanya mulai dari samping
                let start = if y > self.face.1 && y < self.face.3 { -way * 1.0 } else { -way * 0.25 };
                circle((center.0, y), ball * latitude.cos(), 0.16, 0.0, start + way * age * 0.95, 1.0)
            }
            Effect::Tornado => {
                let up = (age / self.life).min(1.0);
                let (low, high) = ((self.head.1 + head * 2.4).min(h * 0.9), (self.head.1 - head * 1.0).max(h * 0.06));
                circle((self.head.0, low + (high - low) * up), self.radius * (0.62 + 0.75 * up), 0.2, 0.0, -age * 2.3, 0.8 + 0.35 * up)
            }
            Effect::Atom => {
                let lean = [0.5_f32, -0.5, 0.0][n % 3];
                let way = if n % 3 == 1 { 1.0 } else { -1.0 };
                let center = (self.head.0, (self.head.1 + head * 0.95).min(h * 0.62));
                circle(center, self.radius * 1.2, 0.34, lean, way * (age * 1.05 - 0.3), 1.0)
            }
            Effect::Warp => {
                let angle = n as f32 * 2.4;
                let (side, rise) = (angle.cos(), angle.sin());
                let near = 1.0 / (1.0 + self.distance(age)).max(0.22);
                // Selalu cukup jauh ke samping, supaya tidak bersembunyi di balik badan
                let side = side.signum() * (0.55 + 0.45 * side.abs());
                let reach = (self.radius * 2.3).min(w * 0.72);
                let yaw = (0.75 * side).cos();
                Spot { x: self.head.0 + (side * reach + dx * yaw) * near, y: h * 0.45 + (rise * h * 0.6 + dy + dx * 0.12 * side) * near, scale_x: near * yaw, scale_y: near, angle: 0.1 * side }
            }
            _ => {
                // Bergantian kiri dan kanan, dari samping sampai hampir tegak lurus ke atas
                let side = if n % 2 == 0 { 1.0 } else { -1.0 };
                let angle: f32 = side * (0.35 + 0.95 * ((n / 2) as f32 * 0.618).fract());
                // Cepat di awal, lalu terus melayang pelan
                let out = 1.0 - (-age / 0.28).exp() + age * 0.07;
                let far = (h * 0.52).max(head * 1.9);
                let (sin, cos) = angle.sin_cos();
                // Kata yang panjang tidak boleh keluar dari gambar
                let room = (w * 0.94 - width * 1.15).max(0.0) / 2.0;
                let x = (self.head.0 + sin * far * 1.45 * out - w / 2.0).clamp(-room, room) + w / 2.0;
                let y = (self.head.1 + head * 1.1 - cos * far * out).min(h - self.size).max(self.size);
                let grow = 0.35 + 0.65 * out.min(1.0) + 0.05 * age;
                Spot { x: x + dx * grow, y: y + dy * grow, scale_x: grow, scale_y: grow, angle: angle * 0.12 }
            }
        }
    }
}

pub(super) fn ease_edge(value: f32) -> f32 {
    motion::ease_in_out(value.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::demo;

    fn song() -> Song {
        Song { title: "x".into(), artist: "y".into(), duration: demo::DURATION, lines: demo::lines() }
    }

    #[test]
    fn the_sung_word_is_in_front() {
        let (song, settings) = (song(), Settings::default());
        let knots = ribbon(&song, &settings, 30.0, &mut Fonts::default());
        let mut last = f32::MIN;
        for i in 0..(demo::DURATION * 60.0) as usize {
            let at = target(&knots, i as f64 / 60.0);
            assert!(at >= last, "pitanya mundur");
            last = at;
        }
        for knot in &knots {
            assert!((target(&knots, knot.time) - knot.at).abs() < 0.01);
        }
    }

    #[test]
    fn effects_split_front_and_back() {
        for effect in Effect::ALL.iter().copied().filter(|effect| *effect != Effect::Off) {
            let settings = Settings { effect, intro: false, decor: Decor::Off, ..Default::default() };
            let (mut overlay, touches) = (Overlay::default(), Default::default());
            overlay.set_song(song());
            let (mut front, mut back) = (0, 0);
            for i in 0..600 {
                let now = i as f64 / 60.0;
                let frame = Frame { now, delta: 1.0 / 60.0, position: 6.0 + now, playing: true, settings: &settings, screen: (640.0, 360.0), scale: 0.45, opacity: 1.0, touches: &touches, turn: None, avoid: None, body: None, outline: None };
                overlay.draw(&frame, &mut |key, canvas| {
                    assert!(canvas.width <= 640 && canvas.height <= 360);
                    if key & FRONT != 0 { front += 1 } else if key & BACK != 0 { back += 1 } else { panic!("nomor {key} tidak jelas letaknya") }
                });
            }
            assert!(back > 100 || matches!(effect, Effect::Chat | Effect::Rain | Effect::Thought | Effect::Neon), "{effect:?}");
            // Di Hiperruang, sebagian besar kata keluar lewat pinggir sebelum sampai di depan
            if effect != Effect::Warp {
                assert_eq!(front > 20, !matches!(effect, Effect::Burst | Effect::Wall | Effect::Wings | Effect::Balloons), "{effect:?}");
            }
        }
    }

    #[test]
    fn words_wait_until_they_are_sung() {
        for (word_by_word, effect) in [(true, Effect::Ring), (false, Effect::Ring), (true, Effect::Wall)] {
            let settings = Settings { effect, word_by_word, decor: Decor::Off, intro: false, ..Default::default() };
            let (mut around, touches, song) = (Around::default(), Default::default(), song());
            let first = song.lines[0].words[0].time;
            for (position, expected) in [(first - 1.0, 0), (first + 0.05, 1)] {
                let frame = Frame { now: position, delta: 0.016, position, playing: true, settings: &settings, screen: (1280.0, 720.0), scale: 0.9, opacity: 1.0, touches: &touches, turn: None, avoid: None, body: None, outline: None };
                let camera = Camera { center: (640.0, 360.0), zoom: 1.0, shift: (0.0, 0.0), angle: 0.0 };
                around.draw(&frame, &song, &camera, &mut Fonts::default(), &mut Canvas::default(), &mut |_, _| {});
                let shown = around.words.iter().map(|(_, word)| word).chain(around.walls.iter().flat_map(|wall| &wall.words)).filter(|word| word.shown.is_some()).count();
                assert!(if word_by_word { shown == expected } else { shown > 3 }, "{effect:?} {shown}");
            }
        }
    }

    /// Keadaan yang tidak biasa: orang sangat dekat atau jauh, jendela kecil, dan lirik aneh.
    #[test]
    fn nothing_breaks_in_unusual_situations() {
        use crate::person::Body;
        let bodies = [
            Body { head: (0.5, 0.5), head_width: 0.45, width: 1.0 }, Body { head: (0.0, 0.0), head_width: 0.016, width: 0.016 },
            Body { head: (1.0, 1.0), head_width: 0.3, width: 0.3 }, Body { head: (0.4, 0.2), head_width: 0.2, width: 0.9 },
        ];
        let mut odd = song();
        odd.lines[0].words[0].text = "   ".into();
        odd.lines[1].words[0].text = "kata-yang-sangat-panjang-sekali-tanpa-spasi-".repeat(4);
        odd.lines[2].words.clear();
        odd.lines[3].words[0].text = "\u{1f3b5} \u{6b4c}\u{98a8} \u{0e40}\u{0e1e}\u{0e25}\u{0e07}".into();
        for effect in Effect::ALL.iter().copied() {
            for (n, body) in bodies.iter().enumerate() {
                let (mut overlay, touches) = (Overlay::default(), Default::default());
                overlay.set_song(Song { title: "x".into(), artist: String::new(), duration: 60.0, lines: odd.lines.clone() });
                let size = [15.0, 36.0, 96.0][n % 3];
                let settings = Settings { effect, font_size: size, depth: n as f32 * 30.0, animation: Animation::ALL[(n * 7 + effect as usize * 5) % Animation::ALL.len()], ..Default::default() };
                let outline = (n % 2 == 0).then(|| std::array::from_fn(|i| if i % 5 < 3 && i > 32 * (n * 4) { 1.0 } else { 0.0 }));
                for (i, screen) in [(64.0, 64.0), (640.0, 360.0), (320.0, 700.0)].into_iter().enumerate() {
                    for step in 0..60 {
                        let now = (i * 60 + step) as f64 * 0.25;
                        // Lagu diputar, lalu dilompati ke depan dan ke belakang
                        let position = if step % 20 == 19 { 0.0 } else { now * 1.3 };
                        let frame = Frame { now, delta: 0.1, position, playing: true, settings: &settings, screen, scale: screen.1 / 800.0, opacity: 0.7, touches: &touches, turn: None, avoid: None, body: Some(*body), outline: outline.as_ref() };
                        overlay.hit(1.0);
                        overlay.draw(&frame, &mut |_, _| {});
                    }
                }
            }
        }
    }
}

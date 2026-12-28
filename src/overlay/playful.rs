//! Efek kamera yang bermain-main dengan orangnya: gelembung obrolan, awan pikiran, hujan kata, dan sayap.
use super::{toon::{cloud_colors, cloud_ink, lump, lumps}, around::{ease_edge, enter_time, reveal, style_of, wrap}, *};
use crate::{person::{Body, Grid, COLUMNS, ROWS}, settings::Effect};

#[derive(Default)]
pub struct Playful {
    chat: Vec<Message>,
    /// Sisi gelembung: -1 kiri, 1 kanan.
    side: f32,
    drops: Vec<Drop>,
    /// Tinggi kepala dan bahu di setiap kolom gambar, dibanding tinggi gambar.
    ground: Vec<f32>,
    feathers: Vec<Feather>,
    sung: Option<usize>,
    seen: f64,
}

/// Satu baris lirik di dalam gelembung obrolan.
struct Message {
    line: usize,
    words: Vec<WordView>,
    /// Letak setiap kata: baris ke berapa, dan jarak tengahnya dari kiri.
    places: Vec<(usize, f32)>,
    size: f32,
    width: f32,
    height: f32,
    lift: f32,
    /// 0 = pesan terbaru, 1 = pesan lama yang sudah meredup.
    old: f32,
    shown: f32,
}

/// Baris yang sedang atau sebentar lagi dinyanyikan.
pub(super) fn current_line(frame: &Frame, song: &Song) -> Option<usize> {
    song.lines.iter().enumerate().rev().find(|(i, line)| {
        let before = i.checked_sub(1).and_then(|i| song.lines[i].words.last()).map_or(line.time - 2.0, |word| word.time);
        line.time - ((line.time - before) * 0.55).clamp(0.1, 1.3) <= frame.position && line.words.iter().any(|word| !word.text.trim().is_empty())
    }).map(|(i, _)| i).filter(|i| frame.position < song.lines[*i].words.last().map_or(0.0, |word| word.time) + 7.0)
}

/// Kata-kata yang baru saja dinyanyikan: (nomor, kata, terakhir di barisnya).
pub(super) fn fresh<'a>(sung: &mut Option<usize>, frame: &Frame, song: &'a Song) -> Vec<(usize, &'a crate::lyrics::Word, bool)> {
    let words = || song.lines.iter().flat_map(|line| line.words.iter().enumerate().map(move |(i, word)| (word, i + 1 == line.words.len()))).enumerate();
    let count = words().take_while(|(_, (word, _))| word.time <= frame.position + motion::HIGHLIGHT_LEAD).count();
    let before = sung.replace(count).unwrap_or(count);
    if count <= before || count - before > 4 {
        return Vec::new(); // Tidak ada yang baru, atau lagunya dilompati
    }
    words().take(count).skip(before).filter(|(_, (word, _))| !word.text.trim().is_empty()).map(|(i, (word, last))| (i, word, last)).collect()
}

impl Message {
    /// Menyusun kata-katanya menjadi beberapa baris yang paling lebar `most`.
    fn new(line: usize, song: &Song, frame: &Frame, fonts: &mut Fonts, size: f32, most: f32) -> Message {
        let mut size = size;
        let words = &song.lines[line].words;
        let longest = words.iter().map(|word| fonts.width(word.text.trim(), frame.settings.font, frame.settings.weight, size)).fold(1.0, f32::max);
        size *= (most.max(20.0) / longest).min(1.0);
        let mut views: Vec<WordView> = words.iter().filter(|word| !word.text.trim().is_empty()).map(|word| {
            let mut view = WordView::build(fonts, &word.text, word.time, Animation::Fade, frame.settings, size, false);
            view.parts.iter_mut().for_each(|(sprite, _)| sprite.shade = Vec::new()); // Gelembungnya sudah menjadi latar
            view
        }).collect();
        if let Some(last) = views.last_mut() {
            last.last = false;
        }
        let (mut places, mut at, mut line_count) = (Vec::new(), 0.0, 0);
        for view in &views {
            if at > 0.0 && at + view.width > most {
                (at, line_count) = (0.0, line_count + 1);
            }
            places.push((line_count, at + view.width / 2.0));
            at += view.width + size * 0.28;
        }
        Message { line, words: views, places, size, width: 0.0, height: 0.0, lift: 0.0, old: 0.0, shown: 0.0 }
    }
}

struct Drop {
    key: u64,
    word: WordView,
    style: Animation,
    born: f64,
    x: f32,
    y: f32,
    speed: (f32, f32),
    angle: f32,
}

struct Feather {
    key: u64,
    slot: usize,
    word: WordView,
    style: Animation,
    born: f64,
    leaving: Option<f64>,
}

const SLOTS: usize = 6;

impl Playful {
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let body = frame.body.unwrap_or_default();
        self.seen += frame.delta as f64;
        match frame.settings.effect {
            Effect::Chat => self.talk(&body, frame, song, camera, fonts, canvas, sink),
            Effect::Thought => self.think(&body, frame, song, camera, fonts, canvas, sink),
            Effect::Rain => self.rain(&body, frame, song, camera, fonts, canvas, sink),
            _ => self.fly(&body, frame, song, camera, fonts, canvas, sink),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn talk(&mut self, body: &Body, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let (w, h) = frame.screen;
        let size = frame.scale * frame.settings.font_size * 0.92;
        let (row, pad, margin) = (size * 1.32, size * 0.62, 14.0 * frame.scale);
        let head = body.head_width * w;
        let (x, y) = (body.head.0 * w, body.head.1 * h);
        let room = |side: f32| if side > 0.0 { w - (x + head * 0.62) } else { x - head * 0.62 } - margin * 2.0;
        if self.side == 0.0 || room(-self.side) > room(self.side) * 1.3 {
            self.side = if self.side == 0.0 { if room(1.0) >= room(-1.0) { 1.0 } else { -1.0 } } else { -self.side };
        }
        // Wajah yang memenuhi gambar tidak menyisakan tempat di samping, jadi pakai bagian bawah
        let beside = room(self.side) > w * 0.2;
        let most = if beside { room(self.side).min(w * 0.36) } else { w * 0.6 } - pad * 2.0;

        // Gelembung muncul sedikit lebih awal dengan tiga titik, seperti orang yang sedang mengetik
        let current = current_line(frame, song);
        if let Some(line) = current.filter(|line| self.chat.last().is_none_or(|message| message.line != *line)) {
            if self.chat.last().is_some_and(|message| message.line > line || message.line + 2 < line) {
                self.chat.clear();
            }
            self.chat.push(Message::new(line, song, frame, fonts, size, most));
        }
        let count = self.chat.len();
        let newest = self.chat.last().map(|message| message.line);
        for (i, message) in self.chat.iter_mut().enumerate() {
            let on = newest == Some(message.line);
            let keep = current.is_some() && i + 3 >= count;
            message.shown = (message.shown + if keep { frame.delta / 0.18 } else { -frame.delta / 0.35 }).clamp(0.0, 1.0);
            message.old += (if on { 0.0 } else { 1.0 } - message.old) * (1.0 - (-frame.delta / 0.18).exp());
            let mut extent = (size * 1.9, 1);
            for (word, place) in message.words.iter_mut().zip(&message.places) {
                reveal(word, frame);
                word.strike(frame, true);
                if word.shown.is_some() {
                    extent = (extent.0.max(place.1 + word.width / 2.0), extent.1.max(place.0 + 1));
                }
            }
            let step = 1.0 - (-frame.delta / 0.07).exp();
            message.width += (extent.0 + pad * 2.0 - message.width) * step;
            message.height += (extent.1 as f32 * row + pad * 1.1 - message.height) * step;
        }
        self.chat.retain(|message| message.shown > 0.0 || newest == Some(message.line));

        // Dari yang terbaru di bawah, pesan lama naik ke atas
        let mut above = 0.0;
        for i in (0..self.chat.len()).rev() {
            let side = self.side;
            let message = &mut self.chat[i];
            message.lift += (above - message.lift) * (1.0 - (-frame.delta / 0.03).exp());
            above += message.height + size * 0.3;
            let grow = 0.7 + 0.3 * ease_edge(message.shown);
            let (width, height) = (message.width * grow, message.height * grow);
            let mouth = (x + side * head * 0.42, y + head * 0.42);
            let bottom = if beside { (y + head * 0.34).min(h - margin * 3.0).max(message.height + margin) } else { h - margin * 2.0 } - message.lift;
            let left = if !beside { x - width / 2.0 } else if side > 0.0 { x + head * 0.74 } else { x - head * 0.74 - width };
            let left = left.min(w - margin - width).max(margin);
            let (left, top) = camera.point(left, bottom - height);
            if top + height < 0.0 {
                continue;
            }
            let bright = frame.settings.highlight_color;
            let back = blend(bright, Color(46, 48, 58), message.old);
            let light = (bright.0 as u32 * 77 + bright.1 as u32 * 150 + bright.2 as u32 * 29) >> 8;
            let ink = blend(if light > 120 { Color(24, 22, 28) } else { Color(250, 250, 252) }, Color(236, 236, 240), message.old);
            let radius = (size * 0.72).min(height / 2.0);

            // Ekor kecil menuju mulut, hanya di pesan terbaru
            let corner = (if side > 0.0 { left + radius * 0.4 } else { left + width - radius * 0.4 }, top + height - radius * 0.35);
            let tail: Vec<(f32, f32, f32)> = if message.old < 0.5 && beside {
                [(0.12, 0.34), (0.55, 0.17)].iter().map(|(part, r)| (corner.0 + (mouth.0 - corner.0) * part, corner.1 + size * 0.42 * (part + 0.4), size * r * (1.0 - message.old))).collect()
            } else {
                Vec::new()
            };
            let mut edges = (left, top, left + width, top + height);
            for (cx, cy, r) in &tail {
                edges = (edges.0.min(cx - r), edges.1.min(cy - r), edges.2.max(cx + r), edges.3.max(cy + r));
            }
            let (from_x, from_y) = (edges.0.max(0.0).floor(), edges.1.max(0.0).floor());
            let (to_x, to_y) = (edges.2.min(w).ceil(), edges.3.min(h).ceil());
            if to_x <= from_x || to_y <= from_y {
                continue;
            }
            canvas.reset(from_x as i32, from_y as i32, (to_x - from_x) as usize, (to_y - from_y) as usize);
            for (cx, cy, r) in &tail {
                canvas.rounded(cx - r, cy - r, r * 2.0, r * 2.0, *r, back, 1.0);
            }
            canvas.rounded(left, top, width, height, radius, back, 1.0);
            if message.words.iter().all(|word| word.shown.is_none()) {
                for dot in 0..3 {
                    let jump = ((self.seen * 7.0 - dot as f64 * 0.9).sin().max(0.0) * size as f64 * 0.16) as f32;
                    let r = size * 0.15 * grow;
                    let cx = left + width / 2.0 + (dot as f32 - 1.0) * size * 0.52 * grow;
                    canvas.rounded(cx - r, top + height / 2.0 - r - jump, r * 2.0, r * 2.0, r, ink, 0.8);
                }
            }
            let settings = Settings { text_color: ink, highlight_color: ink, punch: 0.0, ..frame.settings.clone() };
            let inner = Frame { settings: &settings, touches: frame.touches, avoid: None, outline: None, ..*frame };
            let mut draws = Vec::new();
            for (n, (word, place)) in message.words.iter().zip(&message.places).enumerate() {
                let Some(shown) = word.shown else { continue };
                let style = style_of(frame.settings, message.line * 31 + n);
                let center = (left + (pad + place.1) * grow, top + (pad * 0.55 + (place.0 as f32 + 0.5) * row) * grow);
                let spot = |dx: f32, dy: f32| Spot { x: center.0 + dx * grow, y: center.1 + dy * grow, scale_x: grow, scale_y: grow, angle: 0.0 };
                word.draw(&mut draws, message.size, spot, |letter| motion::enter(style, frame.now - shown, enter_time(frame.settings) * 0.8, letter), &inner, 1.0);
            }
            canvas.draw_all(&draws);
            canvas.fade(frame.opacity * ease_edge(message.shown) * (1.0 - 0.22 * message.old));
            sink(FRONT | (300 + message.line as u64), canvas);
        }
    }

    /// Awan pikiran di dekat kepala, dengan bulatan kecil yang naik dari kepala ke awannya.
    #[allow(clippy::too_many_arguments)]
    fn think(&mut self, body: &Body, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let (w, h) = frame.screen;
        let size = frame.scale * frame.settings.font_size * 1.05;
        let row = size * 1.3;
        let head = body.head_width * w;
        let (x, y) = (body.head.0 * w, body.head.1 * h);
        let room = |side: f32| if side > 0.0 { w - x } else { x } - head * 0.7;
        if self.side == 0.0 || room(-self.side) > room(self.side) * 1.3 {
            self.side = if self.side == 0.0 { if room(1.0) >= room(-1.0) { 1.0 } else { -1.0 } } else { -self.side };
        }
        let side = self.side;
        let most = (room(side) - size * 2.4).min(w * 0.34).max(w * 0.18);
        let current = current_line(frame, song);
        if let Some(line) = current.filter(|line| self.chat.last().is_none_or(|message| message.line != *line)) {
            self.chat.push(Message::new(line, song, frame, fonts, size, most));
        }
        for message in &mut self.chat {
            let on = current == Some(message.line);
            message.shown = (message.shown + if on { frame.delta / 0.55 } else { -frame.delta / 0.6 }).clamp(0.0, 1.0);
            message.old += if on { 0.0 } else { frame.delta };
            let mut extent = (size * 2.0, 1);
            for (word, place) in message.words.iter_mut().zip(&message.places) {
                reveal(word, frame);
                word.strike(frame, true);
                word.heat = motion::heat(word.heat, on && (word.time - motion::HIGHLIGHT_LEAD..word.time + 0.4).contains(&frame.position), frame.delta);
                if word.shown.is_some() {
                    extent = (extent.0.max(place.1 + word.width / 2.0), extent.1.max(place.0 + 1));
                }
            }
            let step = 1.0 - (-frame.delta / 0.12).exp();
            message.width += (extent.0 - message.width) * step;
            message.height += (extent.1 as f32 * row - message.height) * step;
        }
        self.chat.retain(|message| message.shown > 0.0 || current == Some(message.line));

        let (pale, dim) = cloud_colors(frame.settings);
        for message in &self.chat {
            let half = (message.width / 2.0 + size * 1.25, message.height / 2.0 + size * 0.85);
            let bob = (self.seen * 1.3).sin() as f32 * size * 0.07;
            // Setinggi dahi, dan sepenuhnya di dalam gambar
            let edge = (half.0 * 1.0 + half.1 * 0.3, half.1 * 1.15 + size * 0.2);
            let cx = (x + side * (head * 0.72 + size * 0.5 + edge.0)).min(w - edge.0).max(edge.0);
            let cy = (y - head * 0.45 - half.1 * 0.3).max(edge.1).min(h * 0.6) + bob - message.old * size * 0.9;
            let (cx, cy) = camera.point(cx, cy);
            let shown = message.shown;
            let mut lumps_now: Vec<(f32, f32, f32)> = Vec::new();
            // Bulatan dari kepala muncul lebih dulu
            let start = (x + side * head * 0.5, y - head * 0.42);
            let end = (cx - side * half.0 * 0.86, cy + half.1 * 0.62);
            for (i, (part, r)) in [(0.05, 0.16), (0.4, 0.25), (0.8, 0.36)].into_iter().enumerate() {
                let grown = ease_edge((shown * 2.6 - i as f32 * 0.35).clamp(0.0, 1.0)) * if message.old > 0.0 { shown } else { 1.0 };
                let float = (self.seen * 1.8 - i as f64).sin() as f32 * size * 0.05;
                lumps_now.push((start.0 + (end.0 - start.0) * part, start.1 + (end.1 - start.1) * part + float, size * r * grown));
            }
            let steps = (half.0 / half.1 * 1.8).ceil().max(1.0) as usize;
            let body = ease_edge((shown * 2.0 - 0.6).clamp(0.0, 1.0));
            lumps_now.extend((0..=steps).map(|i| (cx + (i as f32 / steps as f32 * 2.0 - 1.0) * half.0 * 0.66, cy, half.1 * 0.8 * body)));
            let count = lumps(half.0, half.1);
            for i in 0..count {
                let (dx, dy, r) = lump(i, count, message.line);
                let late = ease_edge((shown * 2.4 - 0.8 - 0.6 * random(message.line + i, 44)).clamp(0.0, 1.0));
                let breath = 1.0 + 0.05 * (self.seen * 1.6 + i as f64 * 1.9).sin() as f32;
                let apart = 1.0 + 0.3 * (message.old / 0.6).min(1.0);
                lumps_now.push((cx + dx * half.0 * apart, cy + dy * half.1 * apart, r * half.1 * late * breath));
            }
            lumps_now.retain(|lump| lump.2 > 0.5);
            let shade = size * 0.1;
            let area = lumps_now.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |a, (x, y, r)| (a.0.min(x - r), a.1.min(y - r), a.2.max(x + r), a.3.max(y + r + shade)));
            let (from, to) = ((area.0.max(0.0).floor(), area.1.max(0.0).floor()), (area.2.min(w).ceil(), area.3.min(h).ceil()));
            if to.0 <= from.0 || to.1 <= from.1 {
                continue;
            }
            canvas.reset(from.0 as i32, from.1 as i32, (to.0 - from.0) as usize, (to.1 - from.1) as usize);
            for (color, down) in [(dim, shade), (pale, 0.0)] {
                for (x, y, r) in &lumps_now {
                    canvas.rounded(x - r, y - r + down, r * 2.0, r * 2.0, *r, color, 1.0);
                }
            }
            if message.words.iter().all(|word| word.shown.is_none()) {
                for dot in 0..3 {
                    let jump = ((self.seen * 6.0 - dot as f64 * 0.9).sin().max(0.0) * size as f64 * 0.16) as f32;
                    let r = size * 0.14 * body;
                    canvas.rounded(cx + (dot as f32 - 1.0) * size * 0.52 - r, cy - r - jump, r * 2.0, r * 2.0, r, cloud_ink(frame.settings, 0.0), 0.8);
                }
            }
            let settings = Settings { text_color: cloud_ink(frame.settings, 0.0), highlight_color: cloud_ink(frame.settings, 1.0), punch: 0.0, ..frame.settings.clone() };
            let inner = Frame { settings: &settings, avoid: None, outline: None, ..*frame };
            let mut draws = Vec::new();
            for (n, (word, place)) in message.words.iter().zip(&message.places).enumerate() {
                let Some(since) = word.shown else { continue };
                let style = style_of(frame.settings, message.line * 31 + n);
                let center = (cx - message.width / 2.0 + place.1, cy + (place.0 as f32 + 0.5) * row - message.height / 2.0);
                let spot = |dx: f32, dy: f32| Spot { x: center.0 + dx, y: center.1 + dy, scale_x: 1.0, scale_y: 1.0, angle: 0.0 };
                word.draw(&mut draws, message.size, spot, |letter| motion::enter(style, frame.now - since, enter_time(frame.settings) * 0.8, letter), &inner, shown);
            }
            draws.iter_mut().for_each(|draw| draw.glow = None);
            canvas.draw_all(&draws);
            canvas.fade(frame.opacity * (shown * 3.0).min(1.0));
            sink(FRONT | (300 + message.line as u64), canvas);
        }
    }

    /// Tinggi permukaan di `x`: kepala, bahu, atau kata yang sudah mendarat lebih dulu.
    fn surface(&self, x: f32, screen: (f32, f32), before: usize, size: f32) -> f32 {
        let at = (x / screen.0 * COLUMNS as f32 - 0.5).clamp(0.0, COLUMNS as f32 - 1.001);
        let (i, part) = (at as usize, at.fract());
        let mut top = (self.ground[i] + (self.ground[i + 1] - self.ground[i]) * part) * screen.1;
        for drop in &self.drops[..before] {
            if (x - drop.x).abs() < drop.word.width * 0.42 && drop.speed.1.abs() < screen.1 * 0.25 {
                top = top.min(drop.y - size * 0.4);
            }
        }
        top
    }

    #[allow(clippy::too_many_arguments)]
    fn rain(&mut self, body: &Body, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        const LIFE: f32 = 6.0;
        let (w, h) = frame.screen;
        let size = frame.scale * frame.settings.font_size * 1.25;
        self.ground.resize(COLUMNS, 2.0);
        for (column, top) in self.ground.iter_mut().enumerate() {
            let new = frame.outline.map_or(2.0, |grid| height_at(grid, column));
            // Naik dan turun perlahan, supaya kata di atasnya tidak terlempar
            *top += (new - *top) * (1.0 - (-frame.delta / 0.09).exp());
        }
        for (key, word, _) in fresh(&mut self.sung, frame, song) {
            let style = style_of(frame.settings, key);
            let view = WordView::build(fonts, &word.text, word.time, Animation::Fade, frame.settings, size, motion::moves_letters(style));
            let reach = (body.width * w * 0.55).max(w * 0.14);
            let x = (body.head.0 * w + (random(key, 7) - 0.5) * 2.0 * reach).min(w - view.width / 2.0).max(view.width / 2.0);
            self.drops.push(Drop { key: key as u64, word: view, style, born: frame.now, x, y: h * 0.07, speed: ((random(key, 8) - 0.5) * w * 0.05, h * 0.1), angle: (random(key, 9) - 0.5) * 0.5 });
        }
        self.drops.retain(|drop| ((frame.now - drop.born) as f32) < LIFE && drop.y < h * 1.2);
        let steps = (frame.delta / 0.008).ceil().clamp(1.0, 16.0);
        let dt = frame.delta / steps;
        for _ in 0..steps as usize {
            for i in 0..self.drops.len() {
                let Drop { x, y, speed, angle, .. } = self.drops[i];
                let half = self.drops[i].word.width * 0.4;
                let (mut speed, mut angle) = (speed, angle);
                speed.1 += h * 1.7 * dt;
                let (mut x, mut y) = (x + speed.0 * dt, y + speed.1 * dt);
                let deepest = [-1.0, 0.0, 1.0].iter().map(|t| {
                    let (px, py) = (x + angle.cos() * half * t, y + angle.sin() * half * t + size * 0.4);
                    py - self.surface(px, frame.screen, i, size)
                }).fold(f32::MIN, f32::max);
                if deepest > 0.0 && deepest < h * 0.35 {
                    let (left, right) = (self.surface(x - half, frame.screen, i, size), self.surface(x + half, frame.screen, i, size));
                    let slope = (right - left).atan2(half * 2.0);
                    y -= deepest.min(h * 1.5 * dt);
                    speed.1 = if speed.1 > h * 0.35 { -speed.1 * 0.28 } else { speed.1.min(0.0) * 0.5 };
                    // Di bahu yang miring, katanya meluncur turun
                    speed.0 = (speed.0 + slope.sin() * h * 0.9 * dt) * (1.0 - 2.2 * dt);
                    angle += (slope.clamp(-0.8, 0.8) - angle) * (1.0 - (-dt / 0.06).exp());
                }
                x = x.min(w * 1.1).max(-w * 0.1);
                let drop = &mut self.drops[i];
                (drop.x, drop.y, drop.speed, drop.angle) = (x, y, speed, angle);
            }
        }
        let newest = self.drops.last().map(|drop| drop.key);
        for drop in &mut self.drops {
            let age = (frame.now - drop.born) as f32;
            drop.word.strike(frame, true);
            drop.word.heat = motion::heat(drop.word.heat, newest == Some(drop.key) && age < 0.6, frame.delta);
            let (sin, cos) = drop.angle.sin_cos();
            let place = |dx: f32, dy: f32| {
                let (x, y) = camera.point(drop.x + dx * cos - dy * sin, drop.y + dx * sin + dy * cos);
                Spot { x, y, scale_x: camera.zoom, scale_y: camera.zoom, angle: drop.angle + camera.angle }
            };
            let enter = enter_time(frame.settings).min(0.35);
            let mut draws = Vec::new();
            drop.word.draw(&mut draws, size, place, |letter| motion::enter(drop.style, age as f64, enter, letter), frame, ease_edge((LIFE - age) / 0.8));
            publish(FRONT | (100 + drop.key), &draws, canvas, frame, sink);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn fly(&mut self, body: &Body, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        const LIFE: f64 = 10.0;
        let (w, h) = frame.screen;
        let size = frame.scale * frame.settings.font_size * 1.35;
        for (key, word, last) in fresh(&mut self.sung, frame, song) {
            let style = style_of(frame.settings, key);
            let mut view = WordView::build(fonts, &word.text, word.time, Animation::Fade, frame.settings, size, motion::moves_letters(style));
            view.last = last;
            let slot = key % (SLOTS * 2);
            self.feathers.iter_mut().filter(|feather| feather.slot == slot).for_each(|feather| feather.leaving = feather.leaving.or(Some(frame.now)));
            self.feathers.push(Feather { key: key as u64, slot, word: view, style, born: frame.now, leaving: None });
        }
        for feather in &mut self.feathers {
            if frame.now - feather.born > LIFE {
                feather.leaving = feather.leaving.or(Some(frame.now));
            }
        }
        self.feathers.retain(|feather| feather.leaving.is_none_or(|start| frame.now - start < 0.5));
        let ring = wrap(Effect::Ring, body, frame);
        let head = body.head_width * w;
        let root = (body.head.0 * w, (body.head.1 * h + head * 1.05).min(h * 0.66));
        // Mengepak pelan, dan lebih kuat saat ada beat
        let flap = (frame.now * 2.4).sin() as f32 * 0.09 + ((camera.zoom - 1.0) * 5.0).min(0.35);
        let newest = self.feathers.last().map(|feather| feather.key);
        for feather in &mut self.feathers {
            let age = frame.now - feather.born;
            feather.word.strike(frame, true);
            feather.word.heat = motion::heat(feather.word.heat, newest == Some(feather.key) && age < 0.6, frame.delta);
            let (row, side) = (feather.slot / 2, if feather.slot % 2 == 0 { 1.0 } else { -1.0 });
            let part = row as f32 / (SLOTS - 1) as f32;
            let angle = -1.02 + 1.4 * part - flap * (1.0 - part * 0.7);
            // Bulu di atas lebih panjang dan lebih besar
            let grow = (1.12 - 0.3 * part) * (w * 0.33 / feather.word.width).min(1.0);
            let start = ring.radius * (0.62 + 0.1 * part);
            let thin = (0.25 + flap).cos();
            let middle = start + feather.word.width * grow * thin / 2.0;
            let (sin, cos) = angle.sin_cos();
            let center = (root.0 + side * (ring.radius * 0.18 + middle * cos), root.1 + middle * sin + part * h * 0.05);
            let turned = angle * side;
            let (turn_sin, turn_cos) = turned.sin_cos();
            let place = |dx: f32, dy: f32| {
                let (dx, dy) = (dx * grow * thin, dy * grow);
                let (x, y) = camera.point(center.0 + dx * turn_cos - dy * turn_sin, center.1 + dx * turn_sin + dy * turn_cos);
                Spot { x, y, scale_x: grow * thin, scale_y: grow, angle: turned }
            };
            let fade = feather.leaving.map_or(1.0, |start| ease_edge(1.0 - (frame.now - start) as f32 / 0.5));
            let mut draws = Vec::new();
            feather.word.draw(&mut draws, size, place, |letter| motion::enter(feather.style, age, enter_time(frame.settings), letter), frame, fade);
            publish(BACK | (100 + feather.key), &draws, canvas, frame, sink);
        }
    }
}

/// Titik tertinggi orang di sebuah kolom, dibanding tinggi gambar. Lebih dari 1 = tidak ada orang.
fn height_at(grid: &Grid, column: usize) -> f32 {
    let value = |row: usize| grid[row * COLUMNS + column];
    let Some(row) = (0..ROWS).find(|row| value(*row) > 0.5) else { return 2.0 };
    let above = if row > 0 { value(row - 1) } else { 0.0 };
    (row as f32 - above) / ROWS as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::demo;

    #[test]
    fn falling_words_land_on_the_shoulders() {
        // Orang selebar 12 kolom, mulai dari tengah gambar
        let mut grid = [0.0; COLUMNS * ROWS];
        for (i, v) in grid.iter_mut().enumerate() {
            *v = if (6..26).contains(&(i % COLUMNS)) && i / COLUMNS >= 9 { 1.0 } else { 0.0 };
        }
        let settings = Settings { effect: Effect::Rain, ..Default::default() };
        let song = Song { title: "x".into(), artist: "y".into(), duration: 60.0, lines: demo::lines() };
        let (mut playful, touches, mut fonts, mut canvas) = (Playful::default(), Default::default(), Fonts::default(), Canvas::default());
        let camera = Camera { center: (640.0, 360.0), zoom: 1.0, shift: (0.0, 0.0), angle: 0.0 };
        let first = song.lines[0].time;
        let mut landed = 0;
        for i in 0..400 {
            let now = i as f64 / 60.0;
            let frame = Frame { now, delta: 1.0 / 60.0, position: first - 0.3 + now, playing: true, settings: &settings, screen: (1280.0, 720.0), scale: 0.9, opacity: 1.0, touches: &touches, turn: None, avoid: None, body: None, outline: Some(&grid) };
            playful.draw(&frame, &song, &camera, &mut fonts, &mut canvas, &mut |key, _| assert!(key & FRONT != 0));
            landed += playful.drops.iter().filter(|drop| (drop.y - 340.0).abs() < 40.0 && drop.speed.1.abs() < 60.0 && now - drop.born > 1.5).count();
        }
        assert!(landed > 100, "hanya {landed}");
    }
}

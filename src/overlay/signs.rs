//! Efek kamera dari huruf yang dibentuk sendiri: tampilan game, papan neon, dan gema.
use super::{around::ease_edge, playful::{current_line, fresh}, toon::{flat, light, INK, WHITE}, *};
use crate::{settings::{Effect, Weight}, text::Sprite};
use resvg::tiny_skia::{LineCap, LineJoin, Path, PathBuilder, Rect, Stroke};
use std::f32::consts::{PI, TAU};

/// Warna darah yang hampir habis.
const DANGER: Color = Color(238, 72, 84);

#[derive(Default)]
pub struct Signs {
    blocks: Vec<Block>,
    feed: Vec<Row>,
    sung: Option<usize>,
    seen: f32,
    shown: f32,
    /// Sisa hentakan: dari setiap kata, dan dari kata terakhir di baris.
    hit: f32,
    kick: f32,
    /// Letak kepala yang diikuti dengan sedikit terlambat.
    aim: Option<(f32, f32, f32)>,
    health: f32,
    trail: f32,
    combo: usize,
    count: Option<(usize, Sprite)>,
    label: Option<Sprite>,
    square: Option<Sprite>,
    glow: Option<Sprite>,
    size: f32,
}

/// Sekumpulan kata yang tampil bersama: satu baris penuh, atau beberapa kata yang rapat.
struct Block {
    key: (usize, usize),
    words: Vec<Glyphs>,
    size: f32,
    /// Setengah lebar dan setengah tinggi.
    half: (f32, f32),
    shown: f32,
    born: f32,
    /// Papan neon: bidang gelapnya dan lampu di tepinya.
    frame: Option<(Sprite, Sprite)>,
}

struct Glyphs {
    time: f64,
    /// Isi huruf, dan garis di sekelilingnya.
    solid: Sprite,
    edge: Sprite,
    center: (f32, f32),
    at: (f32, f32),
    /// Kapan katanya mulai tampil, dalam jam efek ini.
    lit: Option<f32>,
}

/// Satu baris yang sudah lewat, di daftar pojok layar.
struct Row {
    text: Sprite,
    line: usize,
    born: f32,
    place: f32,
}

fn line_stroke(path: Option<Path>, width: f32) -> Option<Path> {
    path?.stroke(&Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() }, 1.0)
}

/// Kotak dengan sudut membulat, berpusat di (0, 0).
fn board((a, b): (f32, f32), r: f32) -> Option<Path> {
    let mut path = PathBuilder::new();
    path.move_to(-a + r, -b);
    for ((x, y), (cx, cy)) in [((a, -b), (0.0, 1.0)), ((a, b), (-1.0, 0.0)), ((-a, b), (0.0, -1.0)), ((-a, -b), (1.0, 0.0))] {
        path.line_to(x - if cx == 0.0 { r * x.signum() } else { 0.0 }, y - if cx == 0.0 { 0.0 } else { r * y.signum() });
        path.quad_to(x, y, x + cx * r, y + cy * r);
    }
    path.close();
    path.finish()
}

/// Cahaya bundar yang memudar halus sampai habis di tepinya.
fn haze() -> Sprite {
    const SIDE: usize = 96;
    let soft = (0..SIDE * SIDE).map(|i| {
        let far = |v: usize| (v as f32 + 0.5) / SIDE as f32 * 2.0 - 1.0;
        let left = 1.0 - far(i % SIDE).powi(2) - far(i / SIDE).powi(2);
        (left.max(0.0).powi(2) * 255.0) as u8
    }).collect();
    Sprite { width: SIDE, height: SIDE, origin: (SIDE as f32 / 2.0, SIDE as f32 / 2.0), advance: 0.0, fill: Vec::new(), shade: Vec::new(), soft, inside: (0, 0, SIDE, SIDE) }
}

fn put<'a>(sprite: &'a Sprite, center: (f32, f32), place: Affine, color: Color, alpha: f32) -> Draw<'a> {
    Draw { sprite, place, center, color, glow: None, alpha, blur: 0.0, ghost: 0.0 }
}

/// Bentuk tanpa bayangan, yang digambar sebelum semua tulisan.
fn under<'a>(sprite: &'a Sprite, center: (f32, f32), place: Affine, color: Color, alpha: f32) -> Draw<'a> {
    Draw { glow: Some((color, 1.0)), ..put(sprite, center, place, color, alpha) }
}

/// Kotak berwarna dari (x, y) selebar `w` dan setinggi `h`.
fn bar(square: &Sprite, (x, y): (f32, f32), (w, h): (f32, f32), color: Color, alpha: f32) -> Draw<'_> {
    under(square, square.origin, Affine::new(x + w / 2.0, y + h / 2.0, 0.0, 0.0, w.max(0.1) / 32.0, h.max(0.1) / 32.0), color, alpha)
}

/// Kata pertama setiap kumpulan. Kata yang rapat digabung, supaya sempat dibaca.
fn starts(words: &[&crate::lyrics::Word]) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    let mut letters = 0;
    for (i, word) in words.iter().enumerate() {
        let size: usize = word.text.trim().chars().map(|c| if c.is_ascii() { 1 } else { 2 }).sum();
        let new = out.last().is_none_or(|first| word.time - words[*first].time > 0.55 || letters + size > 13);
        if new {
            out.push(i);
            letters = 0;
        }
        letters += size + 1;
    }
    out
}

impl Block {
    /// `edge` = tebal garis di sekeliling huruf dibanding ukurannya.
    #[allow(clippy::too_many_arguments)]
    fn new(key: (usize, usize), words: &[&crate::lyrics::Word], frame: &Frame, fonts: &mut Fonts, size: f32, (most, tall): (f32, f32), rows: usize, edge: f32, loud: bool) -> Block {
        let settings = frame.settings;
        let weight = if loud { Weight::Bold } else { settings.weight };
        let texts: Vec<String> = words.iter().map(|word| if loud { word.text.trim().to_uppercase() } else { word.text.trim().to_string() }).collect();
        let widths: Vec<f32> = texts.iter().map(|text| fonts.width(text, settings.font, weight, 1.0)).collect();
        let gap = 0.32;
        // Mencoba setiap jumlah baris, lalu memakai yang hurufnya paling besar
        let layout = |count: usize| {
            let total = widths.iter().sum::<f32>() + gap * (widths.len() as f32 - 1.0);
            let (mut places, mut ends, mut at) = (Vec::new(), Vec::new(), 0.0);
            for width in &widths {
                if at > 0.0 && ends.len() + 1 < count && at + width / 2.0 > total / count as f32 {
                    ends.push(at - gap);
                    at = 0.0;
                }
                places.push((ends.len(), at + width / 2.0));
                at += width + gap;
            }
            ends.push(at - gap);
            let wide = ends.iter().copied().fold(0.01, f32::max);
            (size.min(most / wide).min(tall / (ends.len() as f32 * 1.16)), wide, places, ends)
        };
        let (size, wide, places, ends) = (1..=rows).map(layout).reduce(|a, b| if b.0 > a.0 * 1.08 { b } else { a }).unwrap();
        let row = size * 1.16;
        let words = texts.iter().zip(words).zip(&places).map(|((text, word), (line, x))| {
            let (path, advance) = fonts.outline(text, settings.font, weight, size);
            let edge = line_stroke(path.clone(), size * edge);
            let (solid, edge) = (Sprite::light(path, size), if loud { flat(edge, size) } else { Sprite::light(edge, size) });
            Glyphs { time: word.time, solid, edge, center: (advance / 2.0, -size * MIDDLE), at: ((x - ends[*line] / 2.0) * size, (*line as f32 - (ends.len() as f32 - 1.0) / 2.0) * row), lit: None }
        }).collect();
        Block { key, words, size, half: (wide * size / 2.0, row * ends.len() as f32 / 2.0), shown: 0.0, born: 0.0, frame: None }
    }
}

impl Glyphs {
    /// Titik tengah kata di dalam salah satu gambarnya.
    fn middle(&self, sprite: &Sprite) -> (f32, f32) {
        (sprite.origin.0 + self.center.0, sprite.origin.1 + self.center.1)
    }
}

impl Signs {
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let body = frame.body.unwrap_or_default();
        self.seen += frame.delta;
        self.hit *= (-frame.delta / 0.14).exp();
        self.kick *= (-frame.delta / 0.35).exp();
        self.size = frame.scale * frame.settings.font_size;
        self.square.get_or_insert_with(|| flat(Rect::from_xywh(-16.0, -16.0, 32.0, 32.0).map(PathBuilder::from_rect), 8.0));
        for (_, _, last) in fresh(&mut self.sung, frame, song) {
            self.hit = 1.0;
            self.combo += 1;
            if last {
                self.kick = 1.0;
            }
        }
        // Bingkainya mengikuti kepala dengan halus
        let (w, h) = frame.screen;
        let want = (body.head.0 * w, body.head.1 * h, body.head_width * w);
        let aim = self.aim.get_or_insert(want);
        let near = 1.0 - (-frame.delta / 0.10).exp();
        *aim = (aim.0 + (want.0 - aim.0) * near, aim.1 + (want.1 - aim.1) * near, aim.2 + (want.2 - aim.2) * near);
        let aim = *aim;
        match frame.settings.effect {
            Effect::Game => self.game(aim, frame, song, camera, fonts, canvas, sink),
            Effect::Neon => self.neon(aim, frame, song, camera, fonts, canvas, sink),
            _ => self.echo(aim, frame, song, camera, fonts, canvas, sink),
        }
    }

    /// Menyiapkan kumpulan kata yang sedang dinyanyikan. Mengembalikan nomor barisnya.
    #[allow(clippy::too_many_arguments)]
    fn follow(&mut self, frame: &Frame, song: &Song, fonts: &mut Fonts, size: f32, most: (f32, f32), rows: usize, edge: f32, loud: bool, (enter, leave): (f32, f32)) -> Option<usize> {
        let line = current_line(frame, song);
        let mut now = None;
        if let Some(line) = line {
            let words: Vec<_> = song.lines[line].words.iter().filter(|word| !word.text.trim().is_empty()).collect();
            if loud {
                let firsts = starts(&words);
                let at = firsts.iter().rposition(|first| words[*first].time - motion::HIGHLIGHT_LEAD <= frame.position);
                if let Some(at) = at {
                    let (from, to) = (firsts[at], firsts.get(at + 1).copied().unwrap_or(words.len()));
                    now = Some(((line, from), words[from..to].to_vec()));
                }
            } else {
                now = Some(((line, 0), words));
            }
        }
        let key = now.as_ref().map(|now| now.0);
        if let Some((key, words)) = now.filter(|now| self.blocks.last().is_none_or(|block| block.key != now.0)) {
            let block = Block::new(key, &words, frame, fonts, size, most, rows, edge, loud);
            self.blocks.push(Block { born: self.seen, ..block });
        }
        for block in &mut self.blocks {
            block.shown = (block.shown + if key == Some(block.key) { frame.delta / enter } else { -frame.delta / leave }).clamp(0.0, 1.0);
            for word in &mut block.words {
                let on = word.time - motion::HIGHLIGHT_LEAD <= frame.position;
                word.lit = if on { word.lit.or(Some(self.seen)) } else { None };
            }
        }
        self.blocks.retain(|block| block.shown > 0.0 || key == Some(block.key));
        self.shown = (self.shown + if line.is_some() { frame.delta / 0.5 } else { -frame.delta / 0.6 }).clamp(0.0, 1.0);
        line
    }

    /// Tampilan game: bidikan di wajah, bar darah, daftar baris yang lewat, dan kata yang menghantam.
    #[allow(clippy::too_many_arguments)]
    fn game(&mut self, (x, y, head): (f32, f32, f32), frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let (w, h) = frame.screen;
        let (size, highlight) = (self.size, frame.settings.highlight_color);
        let line = self.follow(frame, song, fonts, size * 4.2, (w * 0.80, h * if w > h { 0.34 } else { 0.22 }), 2, 0.17, true, (0.05, 0.09));
        let small = size * 0.72;
        // Baris yang selesai masuk ke daftar di pojok
        if let Some(line) = line.filter(|line| self.feed.last().is_none_or(|row| row.line != *line)) {
            if !song.lines[line].words.is_empty() && song.lines[line].words.last().unwrap().time - motion::HIGHLIGHT_LEAD <= frame.position {
                let text = song.lines[line].words.iter().map(|word| word.text.as_str()).collect::<String>();
                let text = text.trim();
                let fit = (w * 0.44 / fonts.width(text, frame.settings.font, Weight::Medium, small).max(1.0)).min(1.0);
                let sprite = if fit > 0.62 { fonts.sprite(text, frame.settings.font, Weight::Medium, small * fit) } else {
                    let short: String = text.chars().take((text.chars().count() as f32 * fit / 0.62) as usize).collect();
                    fonts.sprite(&format!("{}...", short.trim()), frame.settings.font, Weight::Medium, small * 0.62)
                };
                self.feed.push(Row { text: sprite, line, born: self.seen, place: 0.0 });
            }
        }
        if self.feed.len() > 4 {
            self.feed.remove(0);
        }
        let shown = ease_edge(self.shown);
        let square = self.square.as_ref().unwrap();
        let thin = (frame.scale * 2.4).max(1.5);

        let mut hud = Vec::new();
        // Bidikannya mengunci lebih rapat setiap ada kata, dan membuka lagi perlahan
        let open = 1.0 + 0.5 * (1.0 - shown) - 0.10 * self.hit + 0.22 * self.kick;
        let half = (head * 0.78 * open, head * 0.94 * open);
        let arm = head * 0.24;
        let (wide, tall) = ((head * 1.5).max(size * 5.0), (size * 0.36).max(4.0));
        // Di dekat tepi atas, barnya tetap utuh dan bidikannya mengalah
        let tall_screen = h > w;
        let ideal = y - half.1 - size * 0.95;
        // Di layar tegak, bagian atasnya dipakai tombol. Barnya pindah ke bawah bidikan
        let below = tall_screen && ideal < h * 0.13;
        let bar_top = if below { y + half.1 + size * 1.5 } else { ideal.max(small * 1.6) };
        let top = if below { (y - half.1).max(h * 0.02) } else { (y - half.1).max(bar_top + tall + size * 0.45) };
        let bright = blend(highlight, WHITE, 0.35 + 0.65 * self.hit);
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let (cx, cy) = (x + sx * half.0, if sy < 0.0 { top } else { y + half.1 });
            for (grow, color, alpha) in [(thin, INK, 0.5), (0.0, bright, 0.95)] {
                let wide = thin * 1.6 + grow;
                hud.push(bar(square, (cx - if sx > 0.0 { arm } else { 0.0 } - wide / 2.0, cy - wide / 2.0), (arm + wide, wide), color, alpha * shown));
                hud.push(bar(square, (cx - wide / 2.0, cy - if sy > 0.0 { arm } else { 0.0 } - wide / 2.0), (wide, arm + wide), color, alpha * shown));
            }
        }

        // Darahnya berkurang setiap kata, dan penuh lagi di baris baru
        if let Some(line) = line {
            let words = &song.lines[line].words;
            let left = words.iter().filter(|word| word.time - motion::HIGHLIGHT_LEAD > frame.position).count();
            let want = left as f32 / words.len().max(1) as f32;
            self.health += (want - self.health) * (1.0 - (-frame.delta / 0.06).exp());
            let slow = if want > self.trail { 0.08 } else { 0.4 };
            self.trail += (want - self.trail) * (1.0 - (-frame.delta / slow).exp());
        }
        let low = self.health < 0.3;
        let paint = if low { DANGER } else { highlight };
        let blink = if low { 0.6 + 0.4 * (self.seen * 14.0).sin() } else { 1.0 };
        let shake = if self.hit > 0.25 { ((self.seen * 40.0).sin() * self.hit * size * 0.10).round() } else { 0.0 };
        let at = ((x - wide / 2.0 + shake).clamp(size, (w - wide - size).max(size)), bar_top);
        hud.push(bar(square, (at.0 - thin, at.1 - thin), (wide + thin * 2.0, tall + thin * 2.0), INK, 0.72 * shown));
        hud.push(bar(square, (at.0 + wide * self.health, at.1), (wide * (self.trail - self.health).max(0.0), tall), WHITE, 0.85 * shown));
        hud.push(bar(square, at, (wide * self.health, tall), paint, blink * shown));
        for i in 1..10 {
            hud.push(bar(square, (at.0 + wide * i as f32 / 10.0 - thin / 2.0, at.1), (thin, tall), INK, 0.6 * shown));
        }
        let label = self.label.get_or_insert_with(|| fonts.sprite("HP", frame.settings.font, Weight::Bold, small));
        let middle = |sprite: &Sprite, size: f32| (sprite.origin.0, sprite.origin.1 - size * MIDDLE);
        hud.push(put(label, middle(label, small), Affine::new(at.0, at.1 - small * 0.78, 0.0, 0.0, 1.0, 1.0), if low { DANGER } else { WHITE }, shown));
        // Hitungan kata, seperti combo
        if self.count.as_ref().is_none_or(|count| count.0 != self.combo) {
            self.count = Some((self.combo, fonts.sprite(&format!("COMBO x{}", self.combo), frame.settings.font, Weight::Bold, small)));
        }
        let count = &self.count.as_ref().unwrap().1;
        let grow = 1.0 + 0.25 * self.hit;
        let from = middle(count, small);
        hud.push(put(count, (from.0 + count.advance, from.1), Affine::new(at.0 + wide, at.1 - small * 0.78, 0.0, 0.0, grow, grow), blend(highlight, WHITE, 0.4 + 0.6 * self.hit), shown));
        publish(FRONT | 1, &hud, canvas, frame, sink);

        // Daftar di pojok kanan atas, di belakang orangnya
        let mut list = Vec::new();
        let count = self.feed.len();
        for (i, row) in self.feed.iter_mut().enumerate() {
            let age = self.seen - row.born;
            row.place += ((count - 1 - i) as f32 - row.place) * (1.0 - (-frame.delta / 0.09).exp());
            let fade = ease_edge(age / 0.12) * ease_edge((9.0 - age) / 0.6) * (1.0 - 0.22 * row.place).max(0.0);
            let (wide, tall) = (row.text.advance + small * 1.3, small * 1.55);
            let slide = (1.0 - (1.0 - (age / 0.2).min(1.0)).powi(3) - 1.0) * wide;
            let at = if h > w { (size * 0.5 + slide, h * 0.12 + row.place * tall * 1.14) } else { (w - size * 0.7 - wide - slide, size * 0.7 + row.place * tall * 1.14) };
            list.push(bar(square, at, (wide, tall), INK, 0.66 * fade));
            let flash = 1.0 - (age / 0.5).min(1.0);
            list.push(bar(square, at, (wide, tall), highlight, 0.7 * flash * fade));
            list.push(bar(square, at, (small * 0.2, tall), highlight, fade));
            list.push(put(&row.text, (row.text.origin.0, row.text.origin.1 - small * 0.8 * MIDDLE), Affine::new(at.0 + small * 0.72, at.1 + tall / 2.0, 0.0, 0.0, 1.0, 1.0), WHITE, fade));
        }
        publish(BACK | 2, &list, canvas, frame, sink);
        self.feed.retain(|row| self.seen - row.born < 9.0);

        // Kata yang sedang dinyanyikan: miring, tebal, dan bergetar patah-patah saat menghantam
        let dark = blend(highlight, Color(16, 14, 30), 0.86);
        for (n, block) in self.blocks.iter().enumerate() {
            let newest = n + 1 == self.blocks.len();
            let alpha = if newest { ease_edge(block.shown) } else { ease_edge(block.shown) * 0.7 };
            let away = if newest { 0.0 } else { 1.0 - block.shown };
            let spare = (w / 2.0 - block.half.0 - block.size * 0.35).max(0.0);
            let low = if tall_screen { head * 1.02 + size * 2.4 } else { head * 1.02 };
            let center = (w / 2.0 + ((x - w / 2.0) * 0.4).clamp(-spare, spare), (y + low + block.half.1).max(h * 0.66).min(h - block.half.1 - size * 0.5));
            let mut draws = Vec::new();
            let mut tops = Vec::new();
            for (i, word) in block.words.iter().enumerate() {
                let Some(lit) = word.lit else { continue };
                let age = self.seen - lit;
                let slam = 1.0 + 0.9 * (1.0 - (age / 0.11).min(1.0)).powi(2) - 0.06 * (PI * ((age - 0.11) / 0.13).clamp(0.0, 1.0)).sin() + 0.035 * (camera.zoom - 1.0) * 10.0;
                // Getarannya berpindah 24 kali per detik, seperti gambar yang tersendat
                let step = (age * 24.0) as usize;
                let rough = ease_edge(1.0 - age / 0.30);
                let jolt = |salt: usize| (random(block.key.0 * 31 + i * 7 + step, salt) - 0.5) * block.size * 0.22 * rough;
                let at = camera.point(center.0 + word.at.0 + jolt(71), center.1 + word.at.1 + jolt(72) * 0.5 + away * block.size * 0.12);
                let grow = slam * camera.zoom * (1.0 - 0.12 * away);
                let place = |off: f32| Affine::new(at.0 + off, at.1 + off, -0.045 + camera.angle, -0.17, grow, grow);
                for step in (0..=3).rev() {
                    draws.push(under(&word.edge, word.middle(&word.edge), place(block.size * 0.026 * step as f32), dark, alpha));
                }
                let latest = block.words.get(i + 1).is_none_or(|next| next.lit.is_none());
                let color = if latest { blend(blend(highlight, WHITE, 0.12), WHITE, ease_edge(1.0 - age / 0.14)) } else { WHITE };
                tops.push(Draw { ghost: block.size * 0.09 * (rough + 0.35 * self.kick), ..put(&word.solid, word.middle(&word.solid), place(0.0), color, alpha) });
            }
            draws.append(&mut tops);
            publish(FRONT | (100 + (block.key.0 * 64 + block.key.1) as u64), &draws, canvas, frame, sink);
        }
    }

    /// Papan lampu neon di dinding belakang. Setiap kata berkedip, lalu menyala saat dinyanyikan.
    #[allow(clippy::too_many_arguments)]
    fn neon(&mut self, (x, y, head): (f32, f32, f32), frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let (w, h) = frame.screen;
        let size = self.size;
        let margin = size * 1.5;
        // Ruang di atas kepala. Kalau sempit, papannya pindah ke depan dada
        let room = y - head * 0.72 - margin * 1.7;
        let above = room > h * 0.17;
        let most = (w * if w > h { 0.62 } else { 0.8 }, if above { room.min(h * 0.34) } else { h * 0.24 });
        self.follow(frame, song, fonts, size * 2.6, most, 3, 0.052, false, (0.3, 0.3));
        self.glow.get_or_insert_with(haze);
        let square = self.square.as_ref().unwrap();
        let highlight = frame.settings.highlight_color;
        // Warna neon harus pekat, juga kalau warna temanya pucat
        let vivid = |color: Color, most: f32| {
            let (low, high) = (color.0.min(color.1).min(color.2) as f32, color.0.max(color.1).max(color.2) as f32);
            let part = |v: u8| if high > low { ((v as f32 - low) / (high - low) * (1.0 - most) + most) * 255.0 } else { 235.0 } as u8;
            Color(part(color.0), part(color.1), part(color.2))
        };
        let tube = vivid(highlight, 0.30);
        let other = vivid(Color(tube.2, tube.0, tube.1), 0.36);
        let seen = self.seen;
        for (n, block) in self.blocks.iter_mut().enumerate() {
            let pad = (block.size * 0.62, block.size * 0.42);
            let half = (block.half.0 + pad.0, block.half.1 + pad.1);
            if block.frame.is_none() {
                let shape = board(half, block.size * 0.4);
                block.frame = Some((flat(shape.clone(), block.size), Sprite::light(line_stroke(shape, block.size * 0.06), block.size)));
            }
            let on = ease_edge(block.shown);
            // Saat berganti, papan lama padam sebelum yang baru menyala
            let power = if block.shown < 1.0 { on * if ((seen + n as f32) * 26.0).sin() > 0.2 { 1.0 } else { 0.45 } } else { 1.0 };
            let spare = (w / 2.0 - half.0 - size * 0.5).max(0.0);
            let middle = (w / 2.0 + ((x - w / 2.0) * 0.6).clamp(-spare, spare), if above { (y - head * 0.78 - half.1).max(half.1 + size * 0.8) } else { (y + head * 1.15 + half.1).max(h * 0.68).min(h - half.1 - size * 0.4) });
            // Papannya berayun sedikit di kabelnya
            let sway = (seen * 0.9).sin() * 0.006 + 0.012 * self.kick * (seen * 13.0).sin();
            let turn = |px: f32, py: f32| camera.point(middle.0 + px - py * sway, middle.1 + py + px * sway);
            let place = |px: f32, py: f32| { let at = turn(px, py); Affine::new(at.0, at.1, sway + camera.angle, 0.0, camera.zoom, camera.zoom) };
            let mut draws = Vec::new();
            let lit = block.words.iter().filter(|word| word.lit.is_some()).count() as f32 / block.words.len().max(1) as f32;
            // Cahaya yang jatuh ke dinding
            let glow = self.glow.as_ref().unwrap();
            let spread = (half.0 * 2.7 / glow.width as f32, half.1 * 3.6 / glow.height as f32);
            let spill = turn(0.0, 0.0);
            draws.push(Draw { alpha: (0.18 + 0.30 * lit + 0.22 * self.kick) * power, ..under(glow, glow.origin, Affine::new(spill.0, spill.1, 0.0, 0.0, spread.0, spread.1), tube, 1.0) });
            if above {
                for side in [-0.62, 0.62] {
                    let top = turn(half.0 * side, -half.1);
                    draws.push(bar(square, (top.0 - frame.scale, 0.0), ((frame.scale * 2.0).max(1.5), top.1.max(0.0)), INK, 0.75 * on));
                }
            }
            let (back, plate) = block.frame.as_ref().unwrap();
            draws.push(under(back, back.origin, place(0.0, 0.0), Color(12, 10, 20), 0.62 * on));
            let breath = 0.85 + 0.15 * (seen * 2.1).sin() + 1.2 * (camera.zoom - 1.0);
            draws.push(Draw { glow: Some((other, 0.9)), ..put(plate, plate.origin, place(0.0, 0.0), blend(other, WHITE, 0.42), power * breath.min(1.0)) });
            for (i, word) in block.words.iter().enumerate() {
                let level = word.lit.map_or(0.0, |lit| {
                    let age = seen - lit;
                    let step = (age * 30.0) as usize;
                    // Lampu neon berkedip beberapa kali sebelum menyala penuh
                    let start = if age > 0.34 { 1.0 } else { [1.0, 0.15, 0.9, 0.9, 0.2, 0.55, 1.0, 1.0, 0.6, 1.0, 1.0][step.min(10)] };
                    let tired = random(block.key.0 * 17 + i, 81) < 0.12 && (seen * 1.7 + i as f32).sin() > 0.93 && (seen * 47.0).sin() > 0.0;
                    if tired { 0.4 } else { start }
                }) * power;
                let place = place(word.at.0, word.at.1);
                let center = word.middle(&word.edge);
                draws.push(put(&word.edge, center, place, blend(tube, Color(150, 148, 166), 0.7), 0.62 * on * (1.0 - level)));
                if level > 0.01 {
                    let warm = word.lit.map_or(0.0, |lit| ease_edge(1.0 - (seen - lit) / 0.7));
                    draws.push(Draw { glow: Some((tube, 1.0)), ..put(&word.edge, center, place, blend(tube, WHITE, 0.62 + 0.3 * warm), level) });
                    draws.push(put(&word.solid, word.middle(&word.solid), place, tube, (0.20 + 0.25 * warm) * level));
                }
            }
            publish(if above { BACK } else { FRONT } | (10 + block.key.0 as u64), &draws, canvas, frame, sink);
        }
    }

    /// Kata besar di depan, dan garis luarnya menggema berbaris-baris di belakang orangnya.
    #[allow(clippy::too_many_arguments)]
    fn echo(&mut self, (x, y, head): (f32, f32, f32), frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let (w, h) = frame.screen;
        let size = self.size;
        self.follow(frame, song, fonts, size * if w > h { 5.4 } else { 4.6 }, (w * 0.9, h * 0.24), if w > h { 1 } else { 2 }, 0.036, true, (0.04, 0.22));
        let highlight = frame.settings.highlight_color;
        for (n, block) in self.blocks.iter().enumerate() {
            let newest = n + 1 == self.blocks.len();
            let age = self.seen - block.born;
            let row = block.half.1 * 2.0;
            let spare = (w / 2.0 - block.half.0 - size * 0.5).max(0.0);
            let front = (w / 2.0 + ((x - w / 2.0) * 0.4).clamp(-spare, spare), (y + head * 1.02 + block.half.1).max(h * 0.68).min(h - block.half.1 - size * 0.4));
            let leave = if newest { 1.0 } else { ease_edge(block.shown) };
            // Baris gema merambat ke atas satu per satu, seperti suara yang memantul
            let rows = ((front.1 / row).ceil() as usize).min(7);
            for k in 1..=rows {
                let late = age - k as f32 * 0.075;
                if late <= 0.0 {
                    continue;
                }
                let wave = ease_edge(1.0 - late / 0.38);
                let gone = if newest { 1.0 } else { ease_edge(block.shown * 1.6 - k as f32 * 0.08) };
                let alpha = (0.80 - 0.075 * k as f32 + 0.35 * wave) * gone;
                let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                let shift = side * (size * 0.5 * (self.seen * 0.8 + k as f32 * 0.5).sin() + size * 0.7 * wave);
                let grow = 1.0 + 0.07 * wave + (camera.zoom - 1.0) * (1.0 + 0.3 * k as f32);
                let mut draws = Vec::new();
                for word in block.words.iter().filter(|word| word.lit.is_some_and(|lit| self.seen - lit > k as f32 * 0.075)) {
                    let at = (front.0 + shift + word.at.0 * grow, front.1 - row * k as f32 * 0.98 + word.at.1 * grow);
                    let place = Affine::new(at.0, at.1, 0.0, 0.0, grow, grow);
                    if wave > 0.02 {
                        draws.push(put(&word.solid, word.middle(&word.solid), place, highlight, 0.75 * wave * gone));
                    }
                    draws.push(under(&word.edge, word.middle(&word.edge), place, blend(highlight, WHITE, 0.25 + 0.5 * wave), alpha.min(1.0)));
                }
                publish(BACK | ((block.key.0 * 64 + block.key.1) as u64 * 16 + k as u64), &draws, canvas, frame, sink);
            }

            let mut draws = Vec::new();
            for word in &block.words {
                let Some(lit) = word.lit else { continue };
                let age = self.seen - lit;
                let grow = (1.0 + 0.30 * (1.0 - (age / 0.16).min(1.0)).powi(2) - 0.05 * (TAU / 2.0 * ((age - 0.16) / 0.16).clamp(0.0, 1.0)).sin()) * camera.zoom;
                let at = camera.point(front.0 + word.at.0, front.1 + word.at.1);
                // Satu garis luar terlepas dari katanya dan membesar
                let ring = (age / 0.55).min(1.0);
                if ring < 1.0 {
                    let far = grow * (1.0 + 0.5 * (1.0 - (1.0 - ring).powi(2)));
                    draws.push(under(&word.edge, word.middle(&word.edge), Affine::new(at.0, at.1, camera.angle, 0.0, far, far), WHITE, 0.7 * (1.0 - ring) * leave));
                }
                let place = |off: f32| Affine::new(at.0 + off, at.1 + off, camera.angle, 0.0, grow, grow);
                let shade = blend(highlight, INK, 0.85);
                for step in [2.0, 1.0, 0.0] {
                    draws.push(under(&word.edge, word.middle(&word.edge), place(block.size * 0.02 * step), shade, leave));
                }
                let fill = if light(highlight) > 110 { highlight } else { blend(highlight, WHITE, 0.45) };
                draws.push(put(&word.solid, word.middle(&word.solid), place(0.0), blend(fill, WHITE, ease_edge(1.0 - age / 0.3)), leave * ease_edge(age / 0.05)));
            }
            publish(FRONT | (100 + (block.key.0 * 64 + block.key.1) as u64), &draws, canvas, frame, sink);
        }
    }
}

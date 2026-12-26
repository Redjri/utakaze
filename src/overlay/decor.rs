//! Elemen bergerak di sekitar lirik: kelopak, kunang-kunang, hujan, bebek, dan lainnya.
//! Setiap elemen adalah jendela kecil sendiri dan letaknya dihitung langsung dari waktu.
use super::*;
use crate::{art, settings::{Decor, Theme}};
use resvg::tiny_skia::{Path, PathBuilder, Pixmap, Stroke};
use std::f32::consts::TAU;

const KEY: u64 = 600_000;
const RIPPLES: usize = 6;

#[derive(Default)]
struct Art {
    kind: Option<(Decor, u32)>,
    shapes: Vec<Sprite>,
    duck: Option<Pixmap>,
    water: Option<water::Water>,
}

#[derive(Default)]
pub struct DecorView {
    art: Art,
    /// Jam elemen. Berjalan sedikit lebih cepat setiap ada beat.
    clock: f64,
    /// Riak yang sedang melebar: kapan mulai, nomor, dan kekuatannya.
    ripples: Vec<(f64, usize, f32)>,
    count: usize,
    flow: water::Flow,
    /// Garis cahaya di elemen Prisma: letak, lebar, dan seberapa terang.
    light: Option<[f32; 4]>,
    light_goal: [f32; 3],
}

/// "Ikut tema" berarti setiap tema punya elemennya sendiri.
fn resolve(settings: &Settings) -> Decor {
    match (settings.decor, settings.theme) {
        (Decor::Theme, Theme::Santai) => Decor::Bubbles,
        (Decor::Theme, Theme::Bebek) => Decor::Ducks,
        (Decor::Theme, Theme::Kucing) => Decor::Rain,
        (Decor::Theme, Theme::Bulan) => Decor::Petals,
        (other, _) => other,
    }
}

fn path(build: impl FnOnce(&mut PathBuilder)) -> Option<Path> {
    let mut path = PathBuilder::new();
    build(&mut path);
    path.finish()
}

fn ring(radius: f32, width: f32) -> Option<Path> {
    PathBuilder::from_circle(0.0, 0.0, radius)?.stroke(&Stroke { width, ..Default::default() }, 1.0)
}

/// Bentuk dasar setiap elemen, `s` = ukuran dasarnya dalam piksel.
fn shapes(kind: Decor, s: f32) -> Vec<Option<Path>> {
    let circle = |r: f32| PathBuilder::from_circle(0.0, 0.0, r);
    match kind {
        Decor::Petals => vec![path(|p| {
            p.move_to(0.0, s * 0.5);
            p.cubic_to(-s * 0.55, s * 0.1, -s * 0.36, -s * 0.5, -s * 0.1, -s * 0.5);
            p.line_to(0.0, -s * 0.36); // Lekuk kecil di ujung kelopak sakura
            p.line_to(s * 0.1, -s * 0.5);
            p.cubic_to(s * 0.36, -s * 0.5, s * 0.55, s * 0.1, 0.0, s * 0.5);
            p.close();
        })],
        Decor::Snow => vec![circle(s * 0.2)],
        Decor::Fireflies => vec![circle(s * 0.13), circle(s * 0.42)],
        Decor::Rain => vec![path(|p| {
            p.move_to(0.0, -s * 0.9);
            p.cubic_to(s * 0.02, 0.0, s * 0.07, s * 0.55, 0.0, s * 0.62);
            p.cubic_to(-s * 0.07, s * 0.55, -s * 0.02, 0.0, 0.0, -s * 0.9);
            p.close();
        })],
        Decor::Bubbles => vec![ring(s * 0.42, (s * 0.05).max(1.2)), path(|p| {
            // Kilau melengkung di kiri atas gelembung
            p.move_to(-s * 0.27, -s * 0.06);
            p.quad_to(-s * 0.25, -s * 0.25, -s * 0.06, -s * 0.28);
            p.quad_to(-s * 0.19, -s * 0.18, -s * 0.27, -s * 0.06);
            p.close();
        })],
        Decor::Stars => vec![path(|p| {
            p.move_to(0.0, -s * 0.55);
            for (cx, cy, x, y) in [(0.07, -0.07, 0.55, 0.0), (0.07, 0.07, 0.0, 0.55), (-0.07, 0.07, -0.55, 0.0), (-0.07, -0.07, 0.0, -0.55)] {
                p.quad_to(s * cx, s * cy, s * x, s * y);
            }
            p.close();
        })],
        Decor::Notes => {
            let head = |p: &mut PathBuilder, x: f32| {
                p.move_to(x - s * 0.17, s * 0.36);
                p.cubic_to(x - s * 0.17, s * 0.2, x + s * 0.15, s * 0.14, x + s * 0.15, s * 0.3);
                p.cubic_to(x + s * 0.15, s * 0.46, x - s * 0.17, s * 0.52, x - s * 0.17, s * 0.36);
                p.close();
            };
            let bar = |p: &mut PathBuilder, points: [(f32, f32); 4]| {
                p.move_to(points[0].0 * s, points[0].1 * s);
                points[1..].iter().for_each(|(x, y)| p.line_to(x * s, y * s));
                p.close();
            };
            vec![
                path(|p| {
                    head(p, -s * 0.08);
                    bar(p, [(0.0, 0.32), (0.0, -0.5), (0.075, -0.5), (0.075, 0.32)]);
                    p.move_to(s * 0.05, -s * 0.5);
                    p.cubic_to(s * 0.1, -s * 0.28, s * 0.36, -s * 0.24, s * 0.24, s * 0.06);
                    p.cubic_to(s * 0.27, -s * 0.12, s * 0.14, -s * 0.18, s * 0.05, -s * 0.2);
                    p.close();
                }),
                path(|p| {
                    head(p, -s * 0.3);
                    head(p, s * 0.26);
                    bar(p, [(-0.225, 0.32), (-0.225, -0.4), (-0.15, -0.4), (-0.15, 0.32)]);
                    bar(p, [(0.335, 0.32), (0.335, -0.48), (0.41, -0.48), (0.41, 0.32)]);
                    bar(p, [(-0.225, -0.42), (0.41, -0.52), (0.41, -0.33), (-0.225, -0.23)]);
                }),
            ]
        }
        Decor::Hearts => vec![path(|p| {
            p.move_to(0.0, s * 0.45);
            p.cubic_to(-s * 0.75, -s * 0.08, -s * 0.38, -s * 0.62, 0.0, -s * 0.2);
            p.cubic_to(s * 0.38, -s * 0.62, s * 0.75, -s * 0.08, 0.0, s * 0.45);
            p.close();
        })],
        Decor::Butterflies => vec![
            // Sayap kanan: sayap atas yang besar dan sayap bawah yang kecil
            path(|p| {
                p.move_to(0.0, 0.0);
                p.cubic_to(s * 0.1, -s * 0.5, s * 0.55, -s * 0.72, s * 0.68, -s * 0.46);
                p.cubic_to(s * 0.76, -s * 0.2, s * 0.4, s * 0.02, 0.0, s * 0.05);
                p.close();
                p.move_to(0.0, s * 0.02);
                p.cubic_to(s * 0.3, s * 0.02, s * 0.56, s * 0.18, s * 0.46, s * 0.4);
                p.cubic_to(s * 0.34, s * 0.58, s * 0.08, s * 0.34, 0.0, s * 0.12);
                p.close();
            }),
            path(|p| {
                p.move_to(0.0, -s * 0.2);
                p.quad_to(s * 0.055, s * 0.05, 0.0, s * 0.32);
                p.quad_to(-s * 0.055, s * 0.05, 0.0, -s * 0.2);
                p.close();
            }),
        ],
        Decor::Lanterns => vec![
            path(|p| {
                p.move_to(-s * 0.2, -s * 0.5);
                p.line_to(s * 0.2, -s * 0.5);
                p.cubic_to(s * 0.56, -s * 0.32, s * 0.56, s * 0.32, s * 0.2, s * 0.5);
                p.line_to(-s * 0.2, s * 0.5);
                p.cubic_to(-s * 0.56, s * 0.32, -s * 0.56, -s * 0.32, -s * 0.2, -s * 0.5);
                p.close();
            }),
            path(|p| {
                for (x, y, w, h) in [(-0.22, -0.6, 0.44, 0.1), (-0.22, 0.5, 0.44, 0.1), (-0.025, 0.6, 0.05, 0.42)] {
                    p.move_to(x * s, y * s);
                    [(x + w, y), (x + w, y + h), (x, y + h)].iter().for_each(|(x, y)| p.line_to(x * s, y * s));
                    p.close();
                }
            }),
            path(|p| {
                p.move_to(0.0, -s * 0.36);
                p.cubic_to(s * 0.24, -s * 0.2, s * 0.24, s * 0.24, 0.0, s * 0.4);
                p.cubic_to(-s * 0.24, s * 0.24, -s * 0.24, -s * 0.2, 0.0, -s * 0.36);
                p.close();
            }),
        ],
        Decor::Meteors => vec![
            path(|p| {
                // Ekor yang meruncing, kepalanya di (0, 0)
                p.move_to(0.0, -s * 0.07);
                p.quad_to(s * 0.09, 0.0, 0.0, s * 0.07);
                p.line_to(-s * 4.2, 0.0);
                p.close();
            }),
            circle(s * 0.13),
        ],
        Decor::Prism => {
            let gem = |points: &[(f32, f32)], line: bool| {
                let shape = path(|p| {
                    p.move_to(points[0].0 * s, points[0].1 * s);
                    points[1..].iter().for_each(|(x, y)| p.line_to(x * s, y * s));
                    p.close();
                });
                if line { shape.and_then(|shape| shape.stroke(&Stroke { width: (s * 0.045).max(1.1), ..Default::default() }, 1.0)) } else { shape }
            };
            let tall = [(0.0, -0.95), (0.3, -0.3), (0.22, 0.5), (0.0, 0.85), (-0.26, 0.4), (-0.24, -0.35)];
            let wide = [(-0.1, -0.7), (0.52, 0.38), (-0.5, 0.46)];
            let facet = [(0.0, -0.95), (0.06, -0.2), (0.0, 0.85), (-0.24, -0.35)];
            let side = [(-0.1, -0.7), (0.06, 0.24), (-0.5, 0.46)];
            vec![
                gem(&tall, false), gem(&tall, true), gem(&facet, false),
                gem(&wide, false), gem(&wide, true), gem(&side, false),
                // Garis cahaya di bawah kata yang dinyanyikan
                path(|p| {
                    p.move_to(-s * 3.0, 0.0);
                    p.quad_to(0.0, -s * 0.13, s * 3.0, 0.0);
                    p.quad_to(0.0, s * 0.13, -s * 3.0, 0.0);
                    p.close();
                }),
            ]
        }
        Decor::Ripples => vec![ring(s * 1.6, (s * 0.09).max(2.0))],
        Decor::Off | Decor::Theme | Decor::Ducks | Decor::Splash => Vec::new(),
    }
}

struct Piece {
    shape: usize,
    x: f32,
    y: f32,
    angle: f32,
    scale: (f32, f32),
    alpha: f32,
    blur: f32,
    shine: bool,
    /// Warna khusus, misalnya pecahan cahaya di tepi kaca.
    tint: Option<Color>,
}

impl DecorView {
    pub fn hit(&mut self, strength: f32) {
        self.ripples.push((self.clock, self.count, strength));
        self.count += 1;
        if self.ripples.len() > RIPPLES {
            self.ripples.remove(0);
        }
    }

    /// Melepas gambar dari memori. Jamnya tetap jalan supaya elemennya tidak melompat.
    pub fn clear(&mut self) {
        self.art = Art::default();
    }

    pub fn draw(&mut self, frame: &Frame, pulse: f32, canvas: &mut Canvas, sink: &mut Sink) {
        let settings = frame.settings;
        let kind = resolve(settings);
        self.clock += frame.delta as f64 * (1.0 + pulse as f64 * 1.6);
        if kind == Decor::Off {
            return self.clear();
        }
        let size = 26.0 * frame.scale * settings.decor_size / 100.0;
        if self.art.kind != Some((kind, size as u32)) {
            self.art = Art {
                kind: Some((kind, size as u32)),
                shapes: shapes(kind, size).into_iter().map(|path| if matches!(kind, Decor::Prism | Decor::Meteors) { Sprite::light(path, size) } else { Sprite::shape(path, size) }).collect(),
                duck: (kind == Decor::Ducks).then(|| art::duck((size * 6.6) as u32)),
                water: (kind == Decor::Splash).then(|| water::Water::new(size)),
            };
        }
        let time = self.clock;
        let amount = settings.decor_amount as usize;
        if kind == Decor::Ducks {
            return self.ducks(frame, size, amount, canvas, sink);
        }
        let touches = std::mem::take(&mut *frame.touches.borrow_mut());
        if let Some(water) = &self.art.water {
            self.flow.touch(touches, frame.now);
            return self.flow.draw(water, frame, time, amount, pulse, KEY, canvas, sink);
        }
        if kind == Decor::Ripples && !settings.beat {
            // Tanpa beat, riak tetap muncul dengan tenang
            if self.ripples.last().is_none_or(|ripple| time - ripple.0 > 1.4) {
                self.hit(0.6);
            }
        }
        if kind == Decor::Prism {
            self.light(touches, frame, pulse, canvas, sink);
        }
        let bounce = 1.0 + pulse * if kind == Decor::Prism { 0.12 } else { 0.35 };
        let (width, height) = frame.screen;
        let total = if kind == Decor::Ripples { self.ripples.len() } else { amount };
        for i in 0..total {
            let key = KEY + if kind == Decor::Ripples { self.ripples[i].1 % (RIPPLES * 2) } else { i } as u64;
            // Bintang jatuh terlalu cepat untuk diperbarui bergantian
            if frame.rests(i) && !matches!(kind, Decor::Meteors | Decor::Rain) {
                keep(key, sink);
                continue;
            }
            let mut pieces = pieces(kind, i, time, (width, height), size, pulse, &self.ripples);
            for piece in &mut pieces {
                piece.scale.0 *= bounce;
                piece.scale.1 *= bounce;
            }
            let tint = 0.35 + 0.65 * random(i, 77);
            let color = blend(settings.text_color, settings.highlight_color, tint);
            let last = pieces.len().saturating_sub(1);
            let draws: Vec<Draw> = pieces.iter().enumerate().map(|(n, piece)| {
                let sprite = &self.art.shapes[piece.shape];
                Draw {
                    sprite,
                    place: Affine::new(piece.x, piece.y, piece.angle, 0.0, piece.scale.0, piece.scale.1),
                    center: sprite.origin,
                    color: if let Some(tint) = piece.tint { blend(color, tint, 0.85) } else if piece.shine { blend(color, Color::hex(0xffffff), 0.7) } else { color },
                    glow: matches!(kind, Decor::Stars | Decor::Fireflies | Decor::Lanterns | Decor::Meteors).then_some(0.5).or((kind == Decor::Prism && n == last).then_some(0.35)).map(|glow| (settings.highlight_color, glow)),
                    alpha: piece.alpha,
                    blur: piece.blur,
                    ghost: 0.0,
                }
            }).collect();
            publish(key, &draws, canvas, frame, sink);
        }
    }

    /// Garis cahaya yang meluncur ke bawah kata yang sedang dinyanyikan.
    fn light(&mut self, touches: Vec<Touch>, frame: &Frame, pulse: f32, canvas: &mut Canvas, sink: &mut Sink) {
        let fresh = !touches.is_empty();
        if let Some(touch) = touches.last() {
            self.light_goal = [touch.x, touch.y + touch.size * 0.72, touch.width.max(touch.size)];
        }
        if !fresh && self.light.is_none() {
            return;
        }
        let goal = self.light_goal;
        let light = self.light.get_or_insert([goal[0], goal[1], goal[2] * 0.2, 0.0]);
        let ease = 1.0 - (-frame.delta / 0.16).exp();
        for i in 0..3 {
            light[i] += (goal[i] - light[i]) * ease;
        }
        light[3] = if fresh { 1.0 } else { light[3] * (-frame.delta / 1.6).exp() };
        let [x, y, width, shine] = *light;
        if shine < 0.02 {
            self.light = None;
            return;
        }
        let sprite = &self.art.shapes[6];
        let size = 26.0 * frame.scale * frame.settings.decor_size / 100.0;
        let alpha = (0.5 * shine + 0.4 * pulse).min(0.9);
        let line = |shift: f32, tall: f32, color: Color, alpha: f32, blur: f32| Draw {
            sprite,
            place: Affine::new(x + shift, y, 0.0, 0.0, width * (1.35 + 0.5 * pulse) / (size * 6.0), tall),
            center: sprite.origin,
            color, glow: None, alpha, blur, ghost: 0.0,
        };
        let split = size * (0.12 + 0.35 * pulse);
        let highlight = frame.settings.highlight_color;
        let draws = [
            line(-split, 1.6, blend(highlight, Color::hex(0xff9fd2), 0.6), alpha * 0.5, 0.5),
            line(split, 1.6, blend(highlight, Color::hex(0x86e0ff), 0.6), alpha * 0.5, 0.5),
            line(0.0, 0.9, blend(highlight, Color::hex(0xffffff), 0.75), alpha, 0.0),
        ];
        publish(KEY + 200, &draws, canvas, frame, sink);
    }

    /// Induk bebek dan anak-anaknya berenang di tepi bawah layar.
    fn ducks(&self, frame: &Frame, size: f32, amount: usize, canvas: &mut Canvas, sink: &mut Sink) {
        let Some(image) = &self.art.duck else { return };
        let (w, h) = (image.width() as f32, image.height() as f32);
        let families = (amount / 8 + 1).min(4);
        for i in 0..families {
            if frame.rests(i) {
                keep(KEY + 100 + i as u64, sink);
                continue;
            }
            let cross = 46.0 + 14.0 * random(i, 90) as f64;
            let part = ((self.clock / cross + i as f64 / families as f64 + 0.15).fract()) as f32;
            let x = motion::mix(-w, frame.screen.0 + w * 0.1, part);
            let bob = (self.clock as f32 * 2.3 + i as f32 * 1.7).sin();
            let y = frame.screen.1 - h * 0.92 - i as f32 * size * 0.5 + bob * size * 0.07;
            canvas.reset(x as i32 - 1, y as i32 - 1, w as usize + 3, h as usize + 3);
            canvas.image(image, x, y, 1.0, 1.0, 1.0);
            canvas.fade(frame.opacity);
            sink(KEY + 100 + i as u64, canvas);
        }
    }
}

fn pieces(kind: Decor, i: usize, time: f64, (width, height): (f32, f32), s: f32, pulse: f32, ripples: &[(f64, usize, f32)]) -> Vec<Piece> {
    // Setiap elemen punya lamanya sendiri. Setelah selesai, ia mulai lagi di tempat lain.
    let turn = |shortest: f64, longest: f64| {
        let length = shortest + (longest - shortest) * random(i, 80) as f64;
        let at = time / length + random(i, 81) as f64;
        ((at.fract()) as f32, i * 131 + at as usize * 17, (at.fract() * length) as f32)
    };
    let edge = |part: f32| (part / 0.12).min((1.0 - part) / 0.12).clamp(0.0, 1.0);
    let one = |x, y, angle, scale, alpha| Piece { shape: 0, x, y, angle, scale, alpha, blur: 0.0, shine: false, tint: None };
    let vary = 0.6 + 0.7 * random(i, 82);
    match kind {
        Decor::Petals => {
            let (part, seed, age) = turn(9.0, 16.0);
            let sway = (age * 0.9 + i as f32).sin();
            let x = random(seed, 1) * width * 1.1 - part * width * 0.12 + sway * s * 2.2;
            // Berputar di udara: lebarnya menyempit saat menyamping
            let spin = (age * (1.1 + random(seed, 2)) + i as f32).cos();
            vec![one(x, motion::mix(-s, height + s, part), age * 0.7 + sway * 0.6, (vary * (0.25 + 0.75 * spin.abs()), vary), 0.85 * edge(part))]
        }
        Decor::Snow => {
            let (part, seed, age) = turn(11.0, 20.0);
            let x = random(seed, 1) * width + (age * 0.7 + i as f32).sin() * s * 1.6;
            vec![one(x, motion::mix(-s, height + s, part), 0.0, (vary, vary), 0.8 * edge(part))]
        }
        Decor::Rain => {
            let (part, seed, _) = turn(0.9, 1.5);
            let y = motion::mix(-s * 2.0, height + s * 2.0, part);
            vec![one(random(seed, 1) * width * 1.1 - y * 0.08, y, 0.08, (vary, vary * 1.3), 0.5)]
        }
        Decor::Bubbles => {
            let (part, seed, age) = turn(8.0, 15.0);
            let x = random(seed, 1) * width + (age * 1.2 + i as f32).sin() * s * 0.9;
            let end = 0.35 + 0.6 * random(seed, 2);
            let y = height + s - part * height * end;
            // Pecah di ujung: melebar cepat sambil hilang
            let pop = ((part - 0.96) / 0.04).clamp(0.0, 1.0);
            let wobble = 0.05 * (age * 4.0).sin();
            let scale = vary * (1.0 + 0.5 * pop);
            let alpha = 0.8 * (part / 0.08).min(1.0) * (1.0 - pop);
            let body = one(x, y, 0.0, (scale * (1.0 + wobble), scale * (1.0 - wobble)), alpha);
            vec![Piece { shape: 1, shine: true, ..one(x, y, 0.0, (scale, scale), alpha) }, body]
        }
        Decor::Fireflies => {
            let (part, seed, age) = turn(10.0, 18.0);
            let home = (random(seed, 1) * width, height * (0.25 + 0.7 * random(seed, 2)));
            let x = home.0 + ((age * 0.5 + i as f32).sin() + 0.5 * (age * 1.1).cos()) * s * 3.0;
            let y = home.1 + ((age * 0.43).cos() + 0.4 * (age * 1.3 + i as f32).sin()) * s * 2.0;
            let shine = (0.55 + 0.45 * (age * 2.1 + i as f32 * 2.0).sin()) * edge(part);
            vec![Piece { shape: 1, blur: 1.0, ..one(x, y, 0.0, (vary, vary), 0.45 * shine) }, Piece { shine: true, ..one(x, y, 0.0, (vary, vary), shine) }]
        }
        Decor::Stars => {
            let (part, seed, age) = turn(2.6, 5.5);
            let grow = (part * TAU / 2.0).sin().max(0.0);
            let scale = vary * (0.15 + 0.85 * grow);
            vec![one(random(seed, 1) * width, random(seed, 2) * height * 0.9, age * 0.25, (scale, scale), grow)]
        }
        Decor::Notes | Decor::Hearts => {
            let (part, seed, age) = turn(7.0, 13.0);
            let sway = (age * 1.3 + i as f32 * 1.3).sin();
            let x = random(seed, 1) * width + sway * s * 1.4;
            let y = height * 1.02 - part * height * (0.45 + 0.5 * random(seed, 2));
            let grow = vary * (0.5 + 0.5 * (part / 0.15).min(1.0));
            let shape = if kind == Decor::Notes { seed % 2 } else { 0 };
            vec![Piece { shape, ..one(x, y, sway * 0.28, (grow, grow), 0.9 * edge(part)) }]
        }
        Decor::Butterflies => {
            let time = time as f32;
            let (here, before) = (water::stroll(i, time * 1.15, (width, height)), water::stroll(i, time * 1.15 - 0.03, (width, height)));
            // Kepakannya kadang cepat, kadang melayang
            let beat = time * 7.5 + 2.2 * (time * 0.8 + i as f32).sin() + i as f32;
            let flap = 0.62 + 0.38 * beat.sin();
            let angle = ((here.0 - before.0) * 0.12).clamp(-0.5, 0.5) + 0.06 * (time * 1.3 + i as f32).sin();
            let y = here.1 - beat.sin() * s * 0.1;
            let wing = |side: f32| Piece { ..one(here.0, y, angle, (side * flap * vary, vary), 0.88) };
            vec![wing(1.0), wing(-1.0), Piece { shape: 1, shine: true, ..one(here.0, y, angle, (vary, vary), 0.9) }]
        }
        Decor::Lanterns => {
            let (part, seed, age) = turn(24.0, 38.0);
            let sway = (age * 0.55 + i as f32).sin();
            let x = random(seed, 1) * width + sway * s * 1.5;
            let y = height + s * 1.6 - part * (height + s * 3.2);
            let scale = vary * 1.05;
            // Nyala lilin di dalamnya sedikit bergoyang
            let flame = 0.72 + 0.1 * (age * 5.0).sin() + 0.08 * (age * 8.3 + 1.0).sin();
            let alpha = edge(part);
            let part = |shape, shine, alpha| Piece { shape, shine, ..one(x, y, sway * 0.09, (scale, scale), alpha) };
            vec![part(0, false, 0.8 * alpha), part(1, false, 0.95 * alpha), Piece { blur: 0.6, ..part(2, true, flame * alpha) }]
        }
        Decor::Meteors => {
            let (_, seed, age) = turn(5.0, 12.0);
            let part = age / (1.1 + 0.6 * random(seed, 3));
            if part >= 1.0 {
                return Vec::new();
            }
            // Jatuh miring ke kiri bawah, memudar di kedua ujungnya
            let angle = 2.55 + 0.2 * random(seed, 4);
            let far = width * (0.3 + 0.2 * random(seed, 5)) * part;
            let start = (width * (0.25 + 0.85 * random(seed, 1)), height * 0.45 * random(seed, 2));
            let (x, y) = (start.0 + angle.cos() * far, start.1 + angle.sin() * far);
            let alpha = (part * TAU / 2.0).sin().max(0.0);
            let grow = vary * (0.5 + 0.5 * (part * 3.0).min(1.0));
            vec![Piece { ..one(x, y, angle, (grow * (0.5 + 0.7 * alpha), grow), 0.7 * alpha) }, Piece { shape: 1, shine: true, ..one(x, y, 0.0, (grow, grow), alpha) }]
        }
        Decor::Prism => {
            let (part, seed, age) = turn(16.0, 28.0);
            let x = random(seed, 1) * width + (age * 0.35 + i as f32).sin() * s * 2.0;
            let y = height + s * 1.4 - part * (height + s * 2.8);
            // Berputar pelan di udara. Saat menyamping, tepinya menangkap cahaya.
            let face = (age * 0.5 + i as f32 * 1.3).cos();
            let wide = 0.3 + 0.7 * face.abs();
            let angle = age * 0.12 * if seed % 2 == 0 { 1.0 } else { -1.0 } + i as f32;
            let scale = (vary * 1.15 * wide, vary * 1.15);
            let glint = (1.0 - face.abs()).powi(3);
            let shape = seed % 2 * 3;
            let alpha = edge(part);
            // Tepi kaca terurai menjadi dua warna, makin lebar saat beat
            let split = s * (0.075 + 0.08 * glint + 0.16 * pulse);
            let edge_piece = |shift: f32, tint, alpha| Piece { shape: shape + 1, tint, ..one(x + shift, y, angle, scale, alpha) };
            vec![
                Piece { shape, ..one(x, y, angle, scale, 0.22 * alpha) },
                Piece { shape: shape + 2, shine: true, ..one(x, y, angle, scale, (0.2 + 0.5 * glint) * alpha) },
                edge_piece(-split, Some(Color::hex(0xff8cc8)), 0.75 * alpha),
                edge_piece(split, Some(Color::hex(0x6fdcff)), 0.75 * alpha),
                Piece { shine: true, ..edge_piece(0.0, None, (0.6 + 0.4 * glint) * alpha) },
            ]
        }
        Decor::Ripples => {
            let (start, number, strength) = ripples[i];
            let part = ((time - start) as f32 / 1.8).clamp(0.0, 1.0);
            let grow = 1.0 - (1.0 - part).powi(3);
            let scale = 0.15 + grow * (1.3 + 1.6 * strength);
            let place = (width * (0.08 + 0.84 * random(number, 5)), height * (0.1 + 0.8 * random(number, 6)));
            vec![one(place.0, place.1, 0.0, (scale, scale), 0.75 * (1.0 - part).powf(1.4))]
        }
        Decor::Off | Decor::Theme | Decor::Ducks | Decor::Splash => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elements_move_without_jumping_while_visible() {
        for kind in Decor::ALL {
            for i in 0..12 {
                let mut last: Option<Piece> = None;
                for step in 0..1800 {
                    let ripples = [(0.0, 0, 0.8); 12];
                    let Some(now) = pieces(*kind, i, step as f64 / 60.0, (1920.0, 1080.0), 26.0, 0.0, &ripples).pop() else { continue };
                    if let Some(before) = &last {
                        let moved = (now.x - before.x).hypot(now.y - before.y);
                        let seen = now.alpha.min(before.alpha);
                        let outside = now.y > 1080.0 || now.y < 0.0 || before.y > 1080.0;
                        assert!(moved < 40.0 || seen < 0.1 || outside, "{kind:?} melompat {moved} px");
                    }
                    last = Some(now);
                }
            }
        }
    }
}

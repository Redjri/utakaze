//! Elemen "Tetesan air": tetesan bergelombang yang berjalan-jalan di layar. Satu di antaranya
//! mengikuti lirik, dan setiap kata yang dinyanyikan memercikkan air.
use super::*;
use resvg::tiny_skia::{Path, PathBuilder, Stroke};
use std::f32::consts::TAU;

/// Banyaknya gambar untuk satu putaran gelombang di tepi tetesan.
const WAVES: usize = 32;
const RINGS: usize = 16;
/// Jari-jari gambar cincin dibanding ukuran tetesan.
const RING: f32 = 1.8;
const BURSTS: usize = 6;
const BURST_TIME: f32 = 1.5;
/// Jarak waktu paling pendek antara dua percikan, supaya tidak ramai di lagu cepat.
const BURST_REST: f64 = 1.1;

/// Tempat sebuah kata baru saja dinyanyikan: pusat, lebar, dan ukuran hurufnya di layar.
#[derive(Clone, Copy, Debug)]
pub struct Touch {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub size: f32,
}

struct Burst {
    touch: Touch,
    since: f64,
    number: usize,
}

pub(crate) struct Water {
    size: f32,
    body: Vec<Sprite>,
    rim: Vec<Sprite>,
    /// Cincin percikan. Lebih besar dari tetesan supaya tetap tajam saat melebar.
    ring: Vec<Sprite>,
    bead: Sprite,
    shine: Sprite,
}

#[derive(Default)]
pub(crate) struct Flow {
    bursts: Vec<Burst>,
    count: usize,
    /// Letak dan kecepatan tetesan yang mengikuti lirik.
    follower: Option<((f32, f32), (f32, f32))>,
    goal: Option<(f32, f32)>,
}

/// Lingkaran dengan tepi berombak. Setelah satu putaran penuh bentuknya kembali sama.
fn wavy(radius: f32, phase: f32) -> Option<Path> {
    const POINTS: usize = 40;
    let mut path = PathBuilder::new();
    for i in 0..=POINTS {
        let angle = i as f32 / POINTS as f32 * TAU;
        let r = radius * (1.0 + 0.06 * (angle * 3.0 + phase).sin() + 0.03 * (angle * 2.0 - phase).sin() + 0.012 * (angle * 5.0 + phase * 2.0).sin());
        let (x, y) = (angle.cos() * r, angle.sin() * r);
        if i == 0 { path.move_to(x, y) } else { path.line_to(x, y) }
    }
    path.close();
    path.finish()
}

impl Water {
    pub fn new(size: f32) -> Water {
        let radius = size * 0.62;
        let waves = || (0..WAVES).map(|i| wavy(radius, i as f32 / WAVES as f32 * TAU));
        let line = Stroke { width: (size * 0.075).max(1.4), ..Default::default() };
        let mut shine = PathBuilder::new();
        shine.move_to(-radius * 0.62, -radius * 0.1);
        shine.quad_to(-radius * 0.6, -radius * 0.6, -radius * 0.12, -radius * 0.66);
        shine.quad_to(-radius * 0.42, -radius * 0.42, -radius * 0.62, -radius * 0.1);
        shine.close();
        Water {
            size,
            body: waves().map(|path| Sprite::shape(path, size * 0.7)).collect(),
            rim: waves().map(|path| Sprite::shape(path.and_then(|path| path.stroke(&line, 1.0)), size * 0.4)).collect(),
            ring: (0..RINGS).map(|i| Sprite::shape(wavy(size * RING, i as f32 / RINGS as f32 * TAU).and_then(|path| path.stroke(&Stroke { width: (size * 0.07).max(1.4), ..Default::default() }, 1.0)), size * 0.3)).collect(),
            bead: Sprite::shape(PathBuilder::from_circle(0.0, 0.0, size * 0.17), size * 0.6),
            shine: Sprite::shape(shine.finish(), size * 0.3),
        }
    }

    /// Satu tetesan: isi bening, tepi terang, dan kilau di kiri atas.
    #[allow(clippy::too_many_arguments)]
    fn drop<'a>(&'a self, out: &mut Vec<Draw<'a>>, (x, y): (f32, f32), scale: f32, (angle, stretch): (f32, f32), wave: f32, color: Color, alpha: f32) {
        let i = (wave.rem_euclid(1.0) * WAVES as f32) as usize % WAVES;
        let place = Affine::new(x, y, angle, 0.0, scale * stretch, scale / stretch.sqrt());
        let mut put = |sprite: &'a Sprite, place, color, alpha| out.push(Draw { sprite, place, center: sprite.origin, color, glow: None, alpha, blur: 0.0, ghost: 0.0 });
        put(&self.body[i], place, color, alpha * 0.42);
        put(&self.rim[i], place, blend(color, Color::hex(0xffffff), 0.25), alpha * 0.9);
        put(&self.shine, Affine::new(x, y, 0.0, 0.0, scale, scale), Color::hex(0xffffff), alpha * 0.85);
    }

    fn bead<'a>(&'a self, (x, y): (f32, f32), scale: f32, color: Color, alpha: f32) -> Draw<'a> {
        Draw { sprite: &self.bead, place: Affine::new(x, y, 0.0, 0.0, scale, scale), center: self.bead.origin, color, glow: None, alpha, blur: 0.0, ghost: 0.0 }
    }
}

/// Jalur jalan-jalan: gabungan beberapa ayunan lambat, jadi tidak pernah berbelok tajam.
pub(super) fn stroll(i: usize, time: f32, (width, height): (f32, f32)) -> (f32, f32) {
    let pace = 0.75 + 0.5 * random(i, 60);
    let part = |salt: usize, speed: f32| (time * speed * pace + random(i, salt) * TAU).sin();
    (width * (0.5 + 0.34 * part(61, 0.21) + 0.14 * part(62, 0.47)), height * (0.52 + 0.3 * part(63, 0.26) + 0.13 * part(64, 0.55)))
}

/// Arah dan regangan dari kecepatan: makin cepat, makin lonjong.
pub(super) fn lean((vx, vy): (f32, f32), size: f32) -> (f32, f32) {
    let speed = vx.hypot(vy) / size;
    if speed < 0.05 { (0.0, 1.0) } else { (vy.atan2(vx), 1.0 + (speed * 0.018).min(0.18)) }
}

impl Flow {
    pub fn touch(&mut self, touches: Vec<Touch>, now: f64) {
        for touch in touches {
            self.goal = Some((touch.x + touch.width * 0.5, touch.y - touch.size * 0.9));
            if self.bursts.last().is_none_or(|last| now - last.since > BURST_REST) {
                self.count += 1;
                self.bursts.push(Burst { touch, since: now, number: self.count });
            }
        }
        let extra = self.bursts.len().saturating_sub(BURSTS);
        self.bursts.drain(..extra);
        self.bursts.retain(|burst| now - burst.since < BURST_TIME as f64);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, water: &Water, frame: &Frame, clock: f64, amount: usize, pulse: f32, key: u64, canvas: &mut Canvas, sink: &mut Sink) {
        let (settings, size, time) = (frame.settings, water.size, clock as f32);
        let color = |i: usize| blend(settings.text_color, settings.highlight_color, 0.55 + 0.45 * random(i, 65));
        let bounce = 1.0 + pulse * 0.1;

        for i in 0..(amount / 4).clamp(1, 7) {
            if frame.rests(i) {
                keep(key + i as u64, sink);
                continue;
            }
            let at = |t: f32| stroll(i, t, frame.screen);
            let (here, before) = (at(time), at(time - 0.02));
            let speed = ((here.0 - before.0) / 0.02, (here.1 - before.1) / 0.02);
            let hover = (time * 1.1 + i as f32 * 1.9).sin();
            let scale = (0.6 + 0.75 * random(i, 66)) * bounce;
            let mut draws = Vec::new();
            water.drop(&mut draws, (here.0, here.1 + hover * size * 0.12), scale, lean(speed, size), time * 0.28 + i as f32 * 0.3, color(i), 0.75);
            publish(key + i as u64, &draws, canvas, frame, sink);
        }

        // Tetesan yang mengikuti kata terakhir, ditarik seperti pegas
        if let Some(goal) = self.goal {
            let (mut place, mut speed) = self.follower.unwrap_or((goal, (0.0, 0.0)));
            let steps = (frame.delta / 0.008).ceil().max(1.0);
            let dt = frame.delta / steps;
            for _ in 0..steps as usize {
                for (p, v, g) in [(&mut place.0, &mut speed.0, goal.0), (&mut place.1, &mut speed.1, goal.1)] {
                    *v += ((g - *p) * 11.0 - *v * 6.8) * dt;
                    *p += *v * dt;
                }
            }
            self.follower = Some((place, speed));
            let hover = (time * 1.3).sin() * size * 0.1;
            let (angle, stretch) = lean(speed, size);
            let mut draws = Vec::new();
            water.drop(&mut draws, (place.0, place.1 + hover), 0.9 * bounce, (angle, stretch), time * 0.4, settings.highlight_color, 0.85);
            publish(key + 20, &draws, canvas, frame, sink);
        }

        for burst in &self.bursts {
            let t = (frame.now - burst.since) as f32;
            let (touch, part) = (burst.touch, (t / BURST_TIME).clamp(0.0, 1.0));
            let fade = 1.0 - motion::ease_in_out(part);
            let unit = touch.size.clamp(size * 0.7, size * 2.4);
            let mut draws = Vec::new();
            // Cincin air yang melebar, tepinya berombak
            let grow = 1.0 - (1.0 - part).powi(3);
            let wave = (time * 0.9 + burst.number as f32 * 0.37).rem_euclid(1.0);
            let ring = &water.ring[(wave * RINGS as f32) as usize % RINGS];
            for (delay, strength) in [(0.0, 0.42)] {
                let grow = ((grow - delay) / (1.0 - delay)).max(0.0);
                let radius = size * RING;
                let (rx, ry) = ((touch.width * 0.5 + unit * 0.9 * grow) / radius * (0.35 + 0.75 * grow), unit * (0.3 + 1.0 * grow) / radius);
                draws.push(Draw { sprite: ring, place: Affine::new(touch.x, touch.y, 0.0, 0.0, rx, ry), center: ring.origin, color: settings.highlight_color, glow: None, alpha: strength * fade * (grow * 8.0).min(1.0), blur: 0.0, ghost: 0.0 });
            }
            // Beberapa butiran kecil terangkat pelan lalu turun
            let count = 5;
            for i in 0..count {
                let seed = burst.number * 31 + i;
                let angle = (i as f32 + random(seed, 67)) / count as f32 * TAU;
                let (cos, sin) = (angle.cos(), angle.sin());
                let force = unit * (0.7 + 0.6 * random(seed, 68));
                let x = touch.x + cos * (touch.width * 0.45 + force * t * 0.9);
                let y = touch.y + sin * unit * 0.4 + (sin * force * 0.5 - unit * 0.95) * t + unit * 1.15 * t * t;
                let scale = (0.3 + 0.4 * random(seed, 69)) * unit / size * (0.6 + 0.4 * fade);
                draws.push(water.bead((x, y), scale.min(2.0), color(seed), 0.6 * fade * (t / 0.2).min(1.0)));
            }
            publish(key + 24 + (burst.number % (BURSTS * 2)) as u64, &draws, canvas, frame, sink);
        }
    }
}

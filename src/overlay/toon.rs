//! Gambar pelengkap untuk animasi kartun: awan di balik kata, ledakan komik, dan kepulan debu.
use super::*;
use crate::text::Sprite;
use resvg::tiny_skia::{Path, PathBuilder};
use std::f32::consts::TAU;

pub(super) const INK: Color = Color(28, 26, 44);
pub(super) const WHITE: Color = Color(255, 255, 255);

/// Terang atau gelapnya sebuah warna (0-255).
pub(super) fn light(color: Color) -> u32 {
    (color.0 as u32 * 77 + color.1 as u32 * 150 + color.2 as u32 * 29) >> 8
}

/// Warna awan: (terang, bayangan bawahnya). Tetap sedikit bernuansa warna sorotan.
pub(crate) fn cloud_colors(settings: &Settings) -> (Color, Color) {
    (blend(settings.highlight_color, WHITE, 0.88), blend(settings.highlight_color, Color(214, 220, 236), 0.62))
}

/// Warna tulisan di atas awan. `heat` = sedang dinyanyikan (0-1).
pub(crate) fn cloud_ink(settings: &Settings, heat: f32) -> Color {
    blend(blend(settings.highlight_color, INK, 0.88), blend(settings.highlight_color, INK, 0.5), heat)
}

/// Bulatan ke-`i` dari awan berbentuk lonjong: (x, y, jari-jari) dibanding setengah lebar,
/// setengah tinggi, dan setengah tinggi. Bawahnya lebih rata, seperti awan di buku gambar.
pub(crate) fn lump(i: usize, count: usize, seed: usize) -> (f32, f32, f32) {
    let angle = (i as f32 + 0.35 * random(seed + i, 41)) / count as f32 * TAU;
    let (sin, cos) = angle.sin_cos();
    let radius = 0.42 + 0.2 * random(seed + i, 42);
    (cos * 0.86, if sin > 0.0 { sin * 0.5 } else { sin * 0.72 }, if sin > 0.0 { radius * 0.85 } else { radius })
}

/// Banyak bulatan supaya tepinya rapat, juga untuk kata yang panjang.
pub(crate) fn lumps(width: f32, height: f32) -> usize {
    (6.0 + width / height.max(1.0) * 2.6).clamp(7.0, 22.0) as usize
}

enum Kind {
    Cloud,
    /// Ledakan bergerigi, beserta garis tepinya.
    Burst(Sprite),
    /// Debu di belakang kata yang mengerem.
    Skid,
    /// Debu ke kiri dan kanan saat kata mendarat.
    Land,
}

pub(crate) struct Prop {
    kind: Kind,
    dot: Sprite,
    seed: usize,
    /// Kapan katanya pertama kali digambar.
    born: Cell<Option<f64>>,
}

/// Sprite yang digambar di lapis paling bawah, jadi tidak pernah menutupi kata di sebelahnya.
pub(super) fn flat(path: Option<Path>, size: f32) -> Sprite {
    let sprite = Sprite::shape(path, size);
    Sprite { soft: sprite.fill, fill: Vec::new(), shade: Vec::new(), ..sprite }
}

fn burst(width: f32, size: f32, seed: usize) -> Option<Path> {
    // Bentuk dasarnya kotak yang membulat, dan durinya sama panjang di semua sisi
    let (a, b) = (width / 2.0 + size * 0.42, size * 0.66);
    let edge = |angle: f32| {
        let (sin, cos) = angle.sin_cos();
        (a * cos.signum() * cos.abs().powf(0.7), b * sin.signum() * sin.abs().powf(0.7))
    };
    let around: Vec<(f32, f32)> = (0..=240).map(|i| edge(i as f32 / 240.0 * TAU)).collect();
    let mut far = vec![0.0f32];
    for pair in around.windows(2) {
        far.push(far.last().unwrap() + (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1));
    }
    let total = *far.last().unwrap();
    let spikes = (total / (size * 0.5)).clamp(9.0, 40.0) as usize;
    let mut path = PathBuilder::new();
    for i in 0..spikes * 2 {
        let at = (i as f32 + 0.6 * (random(seed + i, 43) - 0.5)) / (spikes * 2) as f32 * total;
        let (x, y) = around[far.partition_point(|v| *v < at).min(240)];
        // Arah keluar dari tepinya
        let (nx, ny) = (x / (a * a), y / (b * b));
        let length = nx.hypot(ny).max(1e-6);
        let spike = if i % 2 == 0 { size * (0.36 + 0.3 * random(seed + i, 51)) } else { 0.0 };
        let (x, y) = (x + nx / length * spike, y + ny / length * spike);
        if i == 0 { path.move_to(x, y) } else { path.line_to(x, y) }
    }
    path.close();
    path.finish()
}

impl Prop {
    pub fn new(style: Animation, text: &str, width: f32, size: f32) -> Option<Prop> {
        let seed = text.bytes().fold(3usize, |sum, b| (sum * 31 + b as usize) % 9973);
        let kind = match style {
            Animation::Cloud => Kind::Cloud,
            Animation::Comic => Kind::Burst(flat(burst(width, size, seed), size)),
            Animation::Dash => Kind::Skid,
            Animation::Pancake => Kind::Land,
            _ => return None,
        };
        Some(Prop { kind, dot: flat(PathBuilder::from_circle(0.0, 0.0, size * 0.5), size), seed, born: Cell::new(None) })
    }

    /// Katanya memakai warna tinta, jadi tidak perlu garis luar gelap.
    pub fn is_page(&self) -> bool {
        matches!(self.kind, Kind::Cloud | Kind::Burst(_))
    }

    pub fn ink(&self, settings: &Settings, heat: f32) -> Option<Color> {
        match self.kind {
            Kind::Cloud => Some(cloud_ink(settings, heat)),
            Kind::Burst(_) => Some(if light(settings.highlight_color) > 125 { INK } else { WHITE }),
            _ => None,
        }
    }

    /// `pose` = gerakan katanya, supaya gambarnya ikut masuk dan pergi bersama kata itu.
    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(&'a self, out: &mut Vec<Draw<'a>>, width: f32, size: f32, grow: f32, shift: f32, pose: &Pose, alpha: f32, place: &impl Fn(f32, f32) -> Spot, frame: &Frame) {
        let age = (frame.now - self.born.get().unwrap_or(frame.now)) as f32;
        if self.born.get().is_none() {
            self.born.set(Some(frame.now));
        }
        let shape = |sprite: &'a Sprite, x: f32, y: f32, (sx, sy): (f32, f32), turn: f32, color: Color, alpha: f32| {
            let spot = place(x * grow + shift, y * grow);
            Draw {
                sprite,
                place: Affine::new(spot.x, spot.y, spot.angle + turn, 0.0, spot.scale_x * sx * grow, spot.scale_y * sy * grow),
                center: sprite.origin,
                color, glow: Some((color, 1.0)), alpha, blur: 0.0, ghost: 0.0,
            }
        };
        let (mut below, mut above) = (Vec::new(), Vec::new());
        match &self.kind {
            Kind::Cloud => {
                let (pale, dim) = cloud_colors(frame.settings);
                let half = (width / 2.0 + size * 0.62, size * 0.92);
                let count = lumps(half.0, half.1);
                let shown = pose.alpha;
                // Badan awannya, lalu bulatan yang mengembang satu per satu di tepinya
                let body = motion::ease_in_out((shown * 1.5).min(1.0));
                let steps = ((half.0 / half.1) * 1.6).ceil().max(1.0) as usize;
                let mut lumps: Vec<(f32, f32, f32)> = (0..=steps).map(|i| ((i as f32 / steps as f32 * 2.0 - 1.0) * 0.72, 0.0, 0.62 * body)).collect();
                for i in 0..count {
                    let (x, y, radius) = lump(i, count, self.seed);
                    let late = motion::ease_in_out((shown * 1.9 - 0.9 * random(self.seed + i, 44)).clamp(0.0, 1.0));
                    let breath = 1.0 + 0.07 * (frame.now * 1.7 + i as f64 * 1.9).sin() as f32;
                    // Saat pergi, bulatannya terlepas dan menjauh
                    let apart = 1.0 + 0.35 * (1.0 - shown);
                    lumps.push((x * apart, y * apart, radius * late * breath));
                }
                for (x, y, radius) in lumps.into_iter().filter(|lump| lump.2 > 0.03) {
                    let (x, y, scale) = (x * half.0 + pose.x * size, y * half.1 + pose.y * size, radius * half.1 / (size * 0.5));
                    let alpha = alpha * (shown * 2.2).min(1.0);
                    below.push(shape(&self.dot, x, y + size * 0.09, (scale, scale), 0.0, dim, alpha));
                    above.push(shape(&self.dot, x, y, (scale, scale), 0.0, pale, alpha));
                }
            }
            Kind::Burst(star) => {
                // Bergoyang patah-patah sedikit, seperti gambar yang dibuat ulang setiap kali
                let step = (frame.now * 7.0) as usize;
                let shake = 0.05 * (random(self.seed + step, 45) - 0.5);
                let pulse = 1.0 + 0.03 * (random(self.seed + step, 46) - 0.5);
                let (sx, sy) = (pose.scale_x * pulse, pose.scale_y * pulse);
                let (x, y, turn) = (pose.x * size, pose.y * size, pose.turn + shake);
                below.push(shape(star, x, y, (sx * (1.0 + 0.09 * size / (width / 2.0 + size)), sy * 1.08), turn, INK, alpha * pose.alpha));
                above.push(shape(star, x, y, (sx, sy), turn, frame.settings.highlight_color, alpha * pose.alpha));
            }
            Kind::Skid | Kind::Land => {
                let skid = matches!(self.kind, Kind::Skid);
                let duration = frame.settings.duration / 1000.0;
                let color = blend(frame.settings.text_color, frame.settings.highlight_color, 0.35);
                for i in 0..9 {
                    let start = duration * if skid { 0.12 + 0.05 * i as f32 } else { 0.32 };
                    let t = (age - start) / (0.45 + 0.25 * random(self.seed + i, 47));
                    if !(0.0..1.0).contains(&t) {
                        continue;
                    }
                    let out = 1.0 - (1.0 - t) * (1.0 - t);
                    let (x, y) = if skid {
                        // Tertinggal di jalur yang baru dilewati
                        (-width / 2.0 + size * (-2.6 + 0.34 * i as f32 - 0.7 * out), size * (0.36 - 0.3 * out * random(self.seed + i, 48)))
                    } else {
                        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                        (side * (width * 0.45 + size * out * (0.35 + 1.1 * random(self.seed + i, 49))), size * (0.4 - 0.35 * out * random(self.seed + i, 48)))
                    };
                    let scale = (0.22 + 0.3 * random(self.seed + i, 50)) * (0.4 + 0.9 * out);
                    above.push(shape(&self.dot, x, y, (scale, scale), 0.0, color, alpha * 0.6 * (1.0 - t)));
                }
            }
        }
        // Bayangan semua kata lebih dulu, supaya awan yang berdekatan menyatu menjadi satu
        out.splice(0..0, below);
        out.extend(above);
    }
}

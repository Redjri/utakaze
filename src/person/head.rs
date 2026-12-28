//! Mengikuti kepala dalam 3D: letak, ukuran, dan arah hadapnya, dari 468 titik di wajah.
use super::{face::{Face, Finder}, net::Net, Body};
use std::sync::OnceLock;

pub type V3 = [f32; 3];
pub const POINTS: usize = 468;
const SIZE: usize = 192;
const MOST: usize = 3;
/// Setelah sebanyak ini gambar tanpa wajah, aksesorinya sudah selesai memudar.
const PATIENCE: u32 = 10;

pub fn add(a: V3, b: V3) -> V3 { [a[0] + b[0], a[1] + b[1], a[2] + b[2]] }
pub fn sub(a: V3, b: V3) -> V3 { [a[0] - b[0], a[1] - b[1], a[2] - b[2]] }
pub fn times(a: V3, k: f32) -> V3 { [a[0] * k, a[1] * k, a[2] * k] }
pub fn dot(a: V3, b: V3) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
pub fn cross(a: V3, b: V3) -> V3 { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }
pub fn unit(a: V3) -> V3 { times(a, 1.0 / dot(a, a).sqrt().max(1e-9)) }

/// Wajah rata-rata dari MediaPipe, dalam sentimeter: x ke kanan, y ke atas, z ke arah kamera.
pub struct Model {
    pub points: Vec<V3>,
    /// Seberapa penting setiap titik untuk menentukan arah kepala.
    weights: Vec<f32>,
    pub triangles: Vec<[u16; 3]>,
}

pub fn model() -> &'static Model {
    static MODEL: OnceLock<Model> = OnceLock::new();
    MODEL.get_or_init(|| {
        let file = include_bytes!("../../assets/models/head.bin");
        let number = |i: usize| i16::from_le_bytes([file[i * 2], file[i * 2 + 1]]);
        Model {
            points: (0..POINTS).map(|i| [0, 1, 2].map(|k| number(i * 4 + k) as f32 / 1000.0)).collect(),
            weights: (0..POINTS).map(|i| number(i * 4 + 3) as f32 / 10000.0).collect(),
            triangles: (0..(file.len() / 2 - POINTS * 4) / 3).map(|i| [0, 1, 2].map(|k| number(POINTS * 4 + i * 3 + k) as u16)).collect(),
        }
    })
}

/// Letak kepala di gambar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Head {
    /// Titik (0, 0, 0) model, dalam piksel.
    pub center: (f32, f32),
    /// Piksel untuk setiap sentimeter.
    pub scale: f32,
    /// Arah hadap: (w, x, y, z).
    pub turn: [f32; 4],
    /// Seberapa terlihat (0-1), supaya aksesorinya muncul dan hilang dengan halus.
    pub shown: f32,
}

/// Jarak kamera ke kepala dalam sentimeter, untuk kesan perspektif.
pub const AWAY: f32 = 62.0;

impl Head {
    pub fn matrix(&self) -> [V3; 3] {
        let [w, x, y, z] = self.turn;
        [
            [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
            [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
            [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
        ]
    }

    /// Mencari letak yang paling cocok untuk titik-titik wajah di gambar (piksel, y ke bawah).
    fn fit(points: &[V3]) -> Head {
        let model = model();
        let total: f32 = model.weights.iter().sum();
        let up = |p: V3| [p[0], -p[1], -p[2]];
        let (mut a, mut b) = ([0.0; 3], [0.0; 3]);
        for ((p, q), w) in model.points.iter().zip(points).zip(&model.weights) {
            (a, b) = (add(a, times(*p, w / total)), add(b, times(up(*q), w / total)));
        }
        // Cara Horn (1987): arah terbaik adalah vektor eigen terbesar dari matriks 4x4 ini
        let (mut s, mut size_a, mut size_b) = ([[0.0f32; 3]; 3], 0.0, 0.0);
        for ((p, q), w) in model.points.iter().zip(points).zip(&model.weights).filter(|(_, w)| **w > 0.0) {
            let (p, q) = (sub(*p, a), sub(up(*q), b));
            (size_a, size_b) = (size_a + w * dot(p, p), size_b + w * dot(q, q));
            for i in 0..3 {
                for k in 0..3 {
                    s[i][k] += w * p[i] * q[k];
                }
            }
        }
        let n = [
            [s[0][0] + s[1][1] + s[2][2], s[1][2] - s[2][1], s[2][0] - s[0][2], s[0][1] - s[1][0]],
            [s[1][2] - s[2][1], s[0][0] - s[1][1] - s[2][2], s[0][1] + s[1][0], s[2][0] + s[0][2]],
            [s[2][0] - s[0][2], s[0][1] + s[1][0], s[1][1] - s[0][0] - s[2][2], s[1][2] + s[2][1]],
            [s[0][1] - s[1][0], s[2][0] + s[0][2], s[1][2] + s[2][1], s[2][2] - s[0][0] - s[1][1]],
        ];
        let shift = n.iter().map(|row| row.iter().map(|v| v.abs()).sum::<f32>()).fold(1e-9, f32::max);
        let mut turn = [1.0, 0.05, 0.05, 0.05];
        for _ in 0..60 {
            let next: [f32; 4] = std::array::from_fn(|i| (0..4).map(|k| (n[i][k] + if i == k { shift } else { 0.0 }) * turn[k]).sum());
            let length = next.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-20);
            turn = next.map(|v| v / length);
        }
        let mut head = Head { center: (0.0, 0.0), scale: (size_b / size_a.max(1e-9)).sqrt(), turn, shown: 1.0 };
        let m = head.matrix();
        head.center = (b[0] - head.scale * dot(m[0], a), -(b[1] - head.scale * dot(m[1], a)));
        head
    }

    /// Mendekati `fresh`. Kepala yang diam tidak bergetar, dan yang bergerak cepat langsung diikuti.
    fn follow(&mut self, fresh: &Head) {
        let moved = (fresh.center.0 - self.center.0).hypot(fresh.center.1 - self.center.1) / fresh.scale.max(0.01);
        let share = (0.24 + moved * 0.85).min(1.0);
        self.center.0 += (fresh.center.0 - self.center.0) * share;
        self.center.1 += (fresh.center.1 - self.center.1) * share;
        let grown = (fresh.scale / self.scale.max(0.01)).ln().abs();
        self.scale += (fresh.scale - self.scale) * (0.16 + grown * 7.0).min(1.0);
        let same: f32 = self.turn.iter().zip(fresh.turn).map(|(a, b)| a * b).sum();
        let turned = 2.0 * same.abs().min(1.0).acos();
        let share = (0.16 + turned * 4.5).min(1.0) * same.signum();
        let keep = 1.0 - share.abs();
        let mut turn: [f32; 4] = std::array::from_fn(|i| self.turn[i] * keep + fresh.turn[i] * share);
        let length = turn.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
        turn.iter_mut().for_each(|v| *v /= length);
        self.turn = turn;
    }
}

/// Kotak miring di gambar yang diperiksa, dalam piksel.
#[derive(Clone, Copy)]
struct Area {
    center: (f32, f32),
    side: f32,
    tilt: f32,
}

struct Known {
    head: Head,
    area: Area,
    missing: u32,
}

pub struct Heads {
    net: Net,
    input: Vec<f32>,
    finder: Finder,
    known: Vec<Known>,
    size: (usize, usize),
    count: u32,
}

impl Default for Heads {
    fn default() -> Self {
        Heads { net: Net::new(include_bytes!("../../assets/models/mesh.bin")), input: vec![0.0; SIZE * SIZE * 3], finder: Finder::default(), known: Vec::new(), size: (0, 0), count: 0 }
    }
}

impl Heads {
    pub fn look(&mut self, pixels: &[u32], width: usize, height: usize, body: Option<&Body>) -> Vec<Head> {
        if self.size != (width, height) {
            (self.size, self.known) = ((width, height), Vec::new());
        }
        self.count = self.count.wrapping_add(1);
        for i in 0..self.known.len() {
            let found = self.measure(pixels, self.known[i].area);
            let known = &mut self.known[i];
            match found {
                Some((fresh, area)) => {
                    if known.missing > 2 { known.head = Head { shown: known.head.shown, ..fresh } } else { known.head.follow(&fresh) }
                    known.head.shown = (known.head.shown + 0.2).min(1.0);
                    (known.area, known.missing) = (area, 0);
                }
                None => {
                    known.missing += 1;
                    known.head.shown = (known.head.shown - 1.0 / PATIENCE as f32).max(0.0);
                }
            }
        }
        // Mencari wajah baru lebih berat, jadi hanya sesekali kalau sudah ada yang diikuti
        let lost = self.known.iter().any(|known| known.missing > 0);
        if self.known.is_empty() || lost || (self.known.len() < MOST && self.count % 12 == 0) {
            for face in self.finder.look(pixels, width, height, body) {
                let area = Area::of(&face, width as f32);
                let near = |known: &&mut Known| (known.head.center.0 - area.center.0).hypot(known.head.center.1 - area.center.1) < area.side * 0.45;
                let room = self.known.len() < MOST;
                match self.known.iter_mut().find(near) {
                    Some(known) if known.missing > 0 => known.area = area,
                    Some(_) => {}
                    None if room => {
                        if let Some((head, area)) = self.measure(pixels, area) {
                            self.known.push(Known { head: Head { shown: 0.2, ..head }, area, missing: 0 });
                        }
                    }
                    None => {}
                }
            }
        }
        self.known.retain(|known| known.missing < PATIENCE);
        self.known.iter().map(|known| known.head).collect()
    }

    /// Mengukur 468 titik di satu kotak. `None` = ternyata bukan wajah.
    fn measure(&mut self, pixels: &[u32], area: Area) -> Option<(Head, Area)> {
        let (width, height) = self.size;
        let step = area.side / SIZE as f32;
        let (sin, cos) = area.tilt.sin_cos();
        let place = |x: f32, y: f32| {
            let (dx, dy) = ((x - SIZE as f32 / 2.0) * step, (y - SIZE as f32 / 2.0) * step);
            (area.center.0 + dx * cos - dy * sin, area.center.1 + dx * sin + dy * cos)
        };
        let samples = (step.round() as usize).clamp(1, 3);
        for (i, color) in self.input.chunks_exact_mut(3).enumerate() {
            let mut sum = [0u32; 3];
            for s in 0..samples * samples {
                let at = |i: usize, s: usize| i as f32 + (s as f32 + 0.5) / samples as f32;
                let (x, y) = place(at(i % SIZE, s % samples), at(i / SIZE, s / samples));
                if x >= 0.0 && y >= 0.0 && (x as usize) < width && (y as usize) < height {
                    let pixel = pixels[y as usize * width + x as usize];
                    for (sum, shift) in sum.iter_mut().zip([16, 8, 0]) {
                        *sum += pixel >> shift & 255;
                    }
                }
            }
            for (value, sum) in color.iter_mut().zip(sum) {
                *value = sum as f32 / (samples * samples) as f32 / 255.0;
            }
        }
        self.net.run(&self.input);
        let sure = self.net.output(1)[0];
        if !(sure > 0.0) {
            return None;
        }
        let points: Vec<V3> = self.net.output(0).chunks_exact(3).map(|p| {
            let (x, y) = place(p[0], p[1]);
            [x, y, p[2] * step]
        }).collect();
        if points.iter().flatten().any(|v| !v.is_finite()) {
            return None;
        }
        let head = Head::fit(&points);
        // Kotak berikutnya mengikuti titik-titik ini, jadi pencari wajah tidak diperlukan lagi
        let tilt = (points[263][1] - points[33][1]).atan2(points[263][0] - points[33][0]);
        let (sin, cos) = tilt.sin_cos();
        let mut edges = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in &points {
            let (x, y) = (p[0] * cos + p[1] * sin, p[1] * cos - p[0] * sin);
            edges = (edges.0.min(x), edges.1.min(y), edges.2.max(x), edges.3.max(y));
        }
        let (x, y) = ((edges.0 + edges.2) / 2.0, (edges.1 + edges.3) / 2.0);
        let side = (edges.2 - edges.0).max(edges.3 - edges.1) * 1.5;
        let good = side > 24.0 && side < (width + height) as f32 * 3.0 && head.scale > 0.05;
        good.then_some((head, Area { center: (x * cos - y * sin, x * sin + y * cos), side, tilt }))
    }
}

impl Area {
    fn of(face: &Face, width: f32) -> Area {
        let (x, y) = face.middle();
        // Tengah wajah ada sedikit di bawah mata
        let (sin, cos) = face.tilt().sin_cos();
        let down = face.unit() * 0.45;
        Area { center: ((x - sin * down) * width, (y + cos * down) * width), side: (face.width.max(face.unit() * 2.1) * 1.5 * width).max(24.0), tilt: face.tilt() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pictured(head: &Head) -> Vec<V3> {
        let m = head.matrix();
        model().points.iter().map(|p| [head.center.0 + head.scale * dot(m[0], *p), head.center.1 - head.scale * dot(m[1], *p), -head.scale * dot(m[2], *p)]).collect()
    }

    #[test]
    fn finds_the_direction_of_a_head() {
        for (yaw, tilt) in [(0.0f32, 0.0f32), (0.7, 0.2), (-0.9, -0.5), (0.2, 1.2)] {
            let (a, b) = ((yaw / 2.0).sin_cos(), (tilt / 2.0).sin_cos());
            // Menoleh lalu miring
            let head = Head { center: (400.0, 300.0), scale: 14.0, turn: [a.1 * b.1, a.0 * b.0 * -1.0, a.0 * b.1, a.1 * b.0], shown: 1.0 };
            let found = Head::fit(&pictured(&head));
            let same: f32 = found.turn.iter().zip(head.turn).map(|(a, b)| a * b).sum();
            assert!(same.abs() > 0.9999, "{found:?} {head:?}");
            assert!((found.scale - 14.0).abs() < 0.05 && (found.center.0 - 400.0).abs() < 0.5 && (found.center.1 - 300.0).abs() < 0.5);
        }
    }

    #[test]
    fn a_still_head_does_not_shake() {
        let still = Head { center: (400.0, 300.0), scale: 14.0, turn: [1.0, 0.0, 0.0, 0.0], shown: 1.0 };
        let (mut head, mut low, mut high) = (still, f32::MAX, f32::MIN);
        for i in 0..200 {
            let noise = if i % 2 == 0 { 1.0 } else { -1.0 };
            head.follow(&Head { center: (400.0 + noise, 300.0), ..still });
            if i > 50 {
                (low, high) = (low.min(head.center.0), high.max(head.center.0));
            }
        }
        assert!(high - low < 0.75, "bergetar {}", high - low);
        head.follow(&Head { center: (500.0, 300.0), ..still });
        assert!(head.center.0 > 495.0, "tertinggal di {}", head.center.0);
    }

    #[test]
    fn strange_pictures_do_not_crash() {
        let mut heads = Heads::default();
        for (width, height) in [(640, 360), (360, 640), (64, 64)] {
            let noise: Vec<u32> = (0..width * height).map(|i| (i as u32).wrapping_mul(2654435761)).collect();
            for _ in 0..4 {
                heads.look(&noise, width, height, None);
            }
        }
    }
}

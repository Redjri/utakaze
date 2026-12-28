//! Alat untuk membentuk benda 3D. Ukurannya sentimeter, mengikuti kepala di `person/head.rs`.
use crate::person::head::{add, cross, dot, sub, times, unit, V3};
use std::f32::consts::TAU;

/// Bahan sebuah permukaan.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stuff {
    pub color: V3,
    /// 0 = kain, 1 = kaca.
    pub gloss: f32,
    /// 1 = memantulkan sekitarnya seperti logam.
    pub metal: f32,
    pub alpha: f32,
}

pub fn stuff(hex: u32, gloss: f32) -> Stuff {
    Stuff { color: [16, 8, 0].map(|shift| (hex >> shift & 255) as f32 / 255.0), gloss, metal: 0.0, alpha: 1.0 }
}

impl Stuff {
    pub fn metal(self, metal: f32) -> Stuff { Stuff { metal, ..self } }
    pub fn alpha(self, alpha: f32) -> Stuff { Stuff { alpha, ..self } }
    /// Dibuat lebih terang (>1) atau lebih gelap (<1).
    pub fn lit(self, k: f32) -> Stuff { Stuff { color: self.color.map(|v| (v * k).min(1.0)), ..self } }
}

#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub at: V3,
    pub normal: V3,
    pub stuff: Stuff,
}

#[derive(Clone, Default)]
pub struct Shape {
    pub vertices: Vec<Vertex>,
    pub triangles: Vec<[u32; 3]>,
}

impl Shape {
    /// Lembaran dari titik `f(u, v)`, dengan u dan v dari 0 sampai 1. `around` = u menyambung melingkar.
    pub fn sheet(&mut self, (nu, nv): (usize, usize), around: bool, f: impl Fn(f32, f32) -> V3, paint: impl Fn(f32, f32) -> Stuff) {
        let first = self.vertices.len() as u32;
        let across = if around { nu } else { nu + 1 };
        for j in 0..=nv {
            for i in 0..across {
                let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
                self.vertices.push(Vertex { at: f(u, v), normal: [0.0; 3], stuff: paint(u, v) });
            }
        }
        let at = |i: usize, j: usize| first + (j * across + i % across) as u32;
        let from = self.triangles.len();
        for j in 0..nv {
            for i in 0..nu {
                let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i, j + 1), at(i + 1, j + 1));
                self.triangles.extend([[a, b, c], [b, d, c]]);
            }
        }
        self.smooth(from);
    }

    /// Arah permukaan = rata-rata segitiga di sekitarnya, supaya terlihat halus.
    fn smooth(&mut self, from: usize) {
        for t in &self.triangles[from..] {
            let [a, b, c] = t.map(|i| self.vertices[i as usize].at);
            let n = cross(sub(b, a), sub(c, a));
            for i in t {
                let normal = &mut self.vertices[*i as usize].normal;
                *normal = add(*normal, n);
            }
        }
        let start = self.triangles[from..].iter().flatten().min().map_or(0, |i| *i as usize);
        self.vertices[start..].iter_mut().for_each(|v| v.normal = unit(v.normal));
    }

    /// Benda yang diputar mengelilingi sumbu tegak. `line(v)` = (jari-jari, tinggi).
    pub fn turned(&mut self, n: (usize, usize), middle: V3, squash: f32, line: impl Fn(f32) -> (f32, f32), paint: impl Fn(f32, f32) -> Stuff) {
        self.sheet(n, true, |u, v| {
            let ((sin, cos), (r, y)) = ((u * TAU).sin_cos(), line(v));
            add(middle, [r * sin, y, r * cos * squash])
        }, paint);
    }

    pub fn ball(&mut self, middle: V3, size: V3, stuff: Stuff) {
        // Bola kecil tidak perlu banyak sisi
        let n = if size[0].max(size[1]) > 0.9 { (24, 14) } else { (12, 7) };
        self.sheet(n, true, |u, v| {
            let ((s, c), (vs, vc)) = ((u * TAU).sin_cos(), (v * TAU / 2.0).sin_cos());
            add(middle, [size[0] * vs * s, size[1] * vc, size[2] * vs * c])
        }, |_, _| stuff);
    }

    /// Pipa mengikuti garis `path(t)`, dengan jari-jari `thick(t)`.
    pub fn tube(&mut self, n: (usize, usize), closed: bool, path: impl Fn(f32) -> V3, thick: impl Fn(f32) -> f32, stuff: Stuff) {
        let turn = |t: f32| if closed { t.rem_euclid(1.0) } else { t };
        // Satu arah acuan untuk seluruh pipa, supaya tidak terpuntir di tengah jalan
        let mut bends = [0.0f32; 3];
        for i in 0..24 {
            let t = i as f32 / 24.0;
            let way = unit(sub(path(turn(t + 0.01)), path(turn(t))));
            bends = [0, 1, 2].map(|k| bends[k] + way[k].abs() + if k == 1 { 0.0 } else { 0.01 });
        }
        let flat = (0..3).min_by(|a, b| bends[*a].total_cmp(&bends[*b])).unwrap();
        let mut side = [0.0; 3];
        side[flat] = 1.0;
        self.sheet((n.1, n.0), true, |u, v| {
            let (a, b) = (path(turn(v - 0.004)), path(turn(v + 0.004)));
            let way = unit(sub(b, a));
            let x = unit(cross(side, way));
            let y = cross(way, x);
            let (sin, cos) = (u * TAU).sin_cos();
            add(path(turn(v)), times(add(times(x, cos), times(y, sin)), thick(v)))
        }, |_, _| stuff);
    }

    /// Bentuk datar yang menggembung seperti bantal. `edge(t)` = garis tepinya, `place` = dari bentuk ke 3D.
    pub fn puffy(&mut self, around: usize, edge: impl Fn(f32) -> (f32, f32), thick: f32, place: impl Fn(V3) -> V3, stuff: Stuff) {
        for side in [1.0, -1.0] {
            self.sheet((around, 6), true, |u, v| {
                let (x, y) = edge(u);
                let (rise, inner) = (v * TAU / 4.0).sin_cos();
                // Di tengah datar, di tepi membulat
                let k = 1.0 - 0.999 * (1.0 - inner);
                place([x * k, y * k, side * thick * rise.powf(0.8)])
            }, |_, _| stuff);
        }
    }

    /// Batang bersudut lembut dari satu titik ke titik seberangnya.
    pub fn block(&mut self, middle: V3, half: V3, place: impl Fn(V3) -> V3, stuff: Stuff) {
        for (a, b, c) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
            for side in [-1.0, 1.0] {
                self.sheet((2, 2), false, |u, v| {
                    let mut p = middle;
                    p[a] += (u * 2.0 - 1.0) * half[a];
                    p[b] += (v * 2.0 - 1.0) * half[b];
                    p[c] += side * half[c];
                    place(p)
                }, |_, _| stuff);
            }
        }
    }
}

/// Garis hati, kira-kira selebar 2.
pub fn heart(t: f32) -> (f32, f32) {
    let a = t * TAU;
    (a.sin().powi(3) * 1.02, (13.0 * a.cos() - 5.0 * (2.0 * a).cos() - 2.0 * (3.0 * a).cos() - (4.0 * a).cos()) / 16.0 + 0.12)
}

/// Garis bintang bersudut lima yang ujungnya membulat.
pub fn star(t: f32) -> (f32, f32) {
    let a = t * TAU;
    let wave = (a * 5.0 / 2.0).cos().abs();
    let r = 0.52 + 0.56 * wave.powf(2.2);
    (a.sin() * r, a.cos() * r)
}

/// Putaran sebuah titik mengelilingi sumbu z lalu x lalu y.
pub fn turn(p: V3, x: f32, y: f32, z: f32) -> V3 {
    let ((sz, cz), (sx, cx), (sy, cy)) = (z.sin_cos(), x.sin_cos(), y.sin_cos());
    let p = [p[0] * cz - p[1] * sz, p[0] * sz + p[1] * cz, p[2]];
    let p = [p[0], p[1] * cx - p[2] * sx, p[1] * sx + p[2] * cx];
    [p[0] * cy + p[2] * sy, p[1], p[2] * cy - p[0] * sy]
}

/// Permukaan wajah di (x, y): seberapa maju, dari model kepala.
pub fn surface(x: f32, y: f32) -> f32 {
    let model = crate::person::head::model();
    let mut best = f32::MIN;
    for t in &model.triangles {
        let [a, b, c] = t.map(|i| model.points[i as usize]);
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if area.abs() < 1e-6 {
            continue;
        }
        let u = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / area;
        let v = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / area;
        if u >= -0.001 && v >= -0.001 && u + v <= 1.001 {
            best = best.max(a[2] + (b[2] - a[2]) * u + (c[2] - a[2]) * v);
        }
    }
    if best > f32::MIN { best } else { 2.0 }
}

/// Warna satu titik permukaan. `n` = arahnya, z menuju kamera. Hasilnya warna yang sudah diterangi.
/// Rumus yang sama dipakai kartu grafis di versi Android (`android/web/draw.js`).
#[inline(always)]
pub fn shade(stuff: &Stuff, normal: V3) -> V3 {
    let n = if normal[2] < 0.0 { times(normal, -1.0) } else { normal };
    // Cahaya utama dari kiri atas, dan cahaya lembut dari segala arah
    let key = (dot(n, [-0.36, 0.66, 0.66]) * 0.8 + 0.2).max(0.0);
    let sky = 0.44 + 0.16 * n[1];
    let light = sky + 0.66 * key;
    let half = dot(n, [-0.197, 0.361, 0.911]).max(0.0);
    let sharp = { let h2 = half * half; let h4 = h2 * h2; let h8 = h4 * h4; let h16 = h8 * h8; h16 * h8 * (1.0 - stuff.gloss) + h16 * h16 * h16 * h8 * stuff.gloss };
    let rim = { let r = 1.0 - n[2]; r * r * r };
    let shine = stuff.gloss * (0.75 * sharp + 0.28 * rim) + (1.0 - stuff.gloss) * 0.10 * rim;
    // Logam: pantulan langit terang di atas, garis gelap di tengah, lantai hangat di bawah
    let up = n[1] * n[2] * 2.0;
    let band = if up > 0.0 { 0.80 + 0.60 * up } else { 0.62 + 0.40 * -up } + 0.20 * (n[0] * 6.5 + 0.8).sin();
    [0, 1, 2].map(|i| {
        let plain = stuff.color[i] * light + shine;
        let metal = stuff.color[i] * (band * 0.95 + 0.25 * key) + sharp * 0.8;
        plain + (metal - plain) * stuff.metal
    })
}

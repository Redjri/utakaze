//! Aksesori 3D: topi, kacamata, dan hiasan wajah yang ikut menoleh bersama kepala.
mod models;
pub mod shape;
use crate::{person::head::{Head, AWAY}, settings::{Extra, Glasses, Hat}, stage::put};
use shape::{shade, Shape, Stuff};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outfit {
    pub hat: Hat,
    pub glasses: Glasses,
    pub extra: Extra,
}

impl Outfit {
    pub fn is_empty(&self) -> bool {
        *self == Outfit::default()
    }

    /// Semua bentuknya: (kepala yang hanya menutupi, benda padat, benda tembus pandang).
    pub fn build(&self) -> [Shape; 3] {
        let mut parts = [models::blocker(), Shape::default(), Shape::default()];
        for shape in [models::extra(self.extra), models::glasses(self.glasses), models::hat(self.hat)] {
            let firsts = [parts[1].vertices.len() as u32, parts[2].vertices.len() as u32];
            for part in &mut parts[1..] {
                part.vertices.extend_from_slice(&shape.vertices);
            }
            for t in shape.triangles {
                // Bagian yang bening sama sekali tidak perlu digambar
                if t.iter().all(|i| shape.vertices[*i as usize].stuff.alpha < 0.004) {
                    continue;
                }
                let clear = t.iter().any(|i| shape.vertices[*i as usize].stuff.alpha < 1.0) as usize;
                parts[1 + clear].triangles.push(t.map(|i| i + firsts[clear]));
            }
        }
        parts.iter_mut().for_each(tidy);
        parts
    }
}

/// Membuang titik yang tidak dipakai segitiga mana pun.
fn tidy(shape: &mut Shape) {
    let mut place = vec![u32::MAX; shape.vertices.len()];
    let mut kept = Vec::new();
    for i in shape.triangles.iter_mut().flatten() {
        let new = &mut place[*i as usize];
        if *new == u32::MAX {
            *new = kept.len() as u32;
            kept.push(shape.vertices[*i as usize]);
        }
        *i = *new;
    }
    shape.vertices = kept;
}

/// Gambar terbesar sebelum dihaluskan. Wajah yang sangat dekat digambar tanpa penghalusan tepi.
const MOST: usize = 2_600_000;

/// Menyimpan bentuk yang sedang dipakai dan memori gambarnya.
#[derive(Default)]
pub struct Wardrobe {
    outfit: Outfit,
    parts: [Shape; 3],
    depth: Vec<f32>,
    paint: Vec<u32>,
    /// Terang ruangan, mengikuti wajahnya perlahan.
    light: Option<f32>,
}

#[derive(Clone, Copy)]
struct Seen {
    x: f32,
    y: f32,
    z: f32,
    normal: [f32; 3],
}

impl Wardrobe {
    /// Memasang aksesori di setiap kepala. `cover` ikut ditandai, supaya lirik di belakang
    /// orang juga lewat di belakang topinya.
    pub fn dress(&mut self, outfit: Outfit, heads: &[Head], pixels: &mut [u32], cover: &mut [u8], size: (usize, usize)) {
        if outfit.is_empty() || heads.is_empty() {
            return;
        }
        if self.outfit != outfit {
            (self.outfit, self.parts) = (outfit, outfit.build());
        }
        let light = heads.iter().map(|head| face_light(head, pixels, size)).sum::<f32>() / heads.len() as f32;
        let light = self.light.map_or(light, |old| old + (light - old) * 0.12);
        self.light = Some(light);
        for head in heads {
            self.draw(head, light, pixels, cover, size);
        }
    }

    fn draw(&mut self, head: &Head, light: f32, pixels: &mut [u32], cover: &mut [u8], (width, height): (usize, usize)) {
        let m = head.matrix();
        let see = |shape: &Shape| -> Vec<Seen> {
            shape.vertices.iter().map(|v| {
                let turn = |p: [f32; 3]| [0, 1, 2].map(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2]);
                let p = turn(v.at);
                let k = head.scale * AWAY / (AWAY - p[2]).max(10.0);
                Seen { x: head.center.0 + p[0] * k, y: head.center.1 - p[1] * k, z: p[2], normal: turn(v.normal) }
            }).collect()
        };
        let seen = self.parts.each_ref().map(see);
        let (mut left, mut top, mut right, mut bottom) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for v in seen[1..].iter().flatten() {
            (left, top, right, bottom) = (left.min(v.x), top.min(v.y), right.max(v.x), bottom.max(v.y));
        }
        let limit = |v: f32, most: usize| v.clamp(0.0, most as f32) as usize;
        let (left, top) = (limit(left.floor() - 1.0, width), limit(top.floor() - 1.0, height));
        let (right, bottom) = (limit(right.ceil() + 1.0, width), limit(bottom.ceil() + 1.0, height));
        if right <= left || bottom <= top {
            return;
        }
        let (w, h) = (right - left, bottom - top);
        // Digambar dua kali lebih besar lalu dikecilkan, supaya tepinya halus
        let fine = if w * h * 4 <= MOST { 2 } else { 1 };
        let (fw, fh) = (w * fine, h * fine);
        self.depth.clear();
        self.depth.resize(fw * fh, f32::MIN);
        self.paint.clear();
        self.paint.resize(fw * fh, 0);
        let mut canvas = Canvas { width: fw, height: fh, depth: &mut self.depth, paint: &mut self.paint, light };
        let place = |v: &Seen| Seen { x: (v.x - left as f32) * fine as f32, y: (v.y - top as f32) * fine as f32, ..*v };
        let seen = seen.map(|part| part.iter().map(place).collect::<Vec<_>>());
        let [hidden, solid, clear] = &self.parts;
        for t in &hidden.triangles {
            canvas.cover(t.map(|i| &seen[0][i as usize]), |canvas, i, z, _, _| canvas.depth[i] = z);
        }
        // Cari dulu segitiga mana yang terlihat, baru warnanya dihitung satu kali untuk setiap piksel
        for (number, t) in solid.triangles.iter().enumerate() {
            canvas.cover(t.map(|i| &seen[1][i as usize]), |canvas, i, z, _, _| (canvas.depth[i], canvas.paint[i]) = (z, number as u32 + 1));
        }
        for y in 0..fh {
            for i in y * fw..(y + 1) * fw {
                let number = canvas.paint[i];
                if number == 0 {
                    continue;
                }
                let [a, b, c] = solid.triangles[number as usize - 1].map(|i| (&seen[1][i as usize], &solid.vertices[i as usize].stuff));
                let area = (b.0.x - a.0.x) * (c.0.y - a.0.y) - (c.0.x - a.0.x) * (b.0.y - a.0.y);
                let (dx, dy) = ((i - y * fw) as f32 + 0.5 - a.0.x, y as f32 + 0.5 - a.0.y);
                let wb = (dx * (c.0.y - a.0.y) - (c.0.x - a.0.x) * dy) / area;
                let wc = ((b.0.x - a.0.x) * dy - dx * (b.0.y - a.0.y)) / area;
                canvas.paint[i] = canvas.color([a, b, c], wb, wc) | 0xff000000;
            }
        }
        for t in &clear.triangles {
            let corners = t.map(|i| (&seen[2][i as usize], &clear.vertices[i as usize].stuff));
            canvas.cover(corners.map(|c| c.0), |canvas, i, _, wb, wc| {
                let color = canvas.color(corners, wb, wc);
                over(&mut canvas.paint[i], color);
            });
        }
        let shown = (head.shown * 256.0) as u32;
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0u32; 4];
                for i in 0..fine * fine {
                    let p = self.paint[(y * fine + i / fine) * fw + x * fine + i % fine];
                    if p != 0 {
                        for (sum, shift) in sum.iter_mut().zip([24, 16, 8, 0]) {
                            *sum += p >> shift & 255;
                        }
                    }
                }
                if sum[0] == 0 {
                    continue;
                }
                let count = (fine * fine * 256) as u32;
                let [a, r, g, b] = sum.map(|v| v * shown / count);
                let at = (top + y) * width + left + x;
                put(&mut pixels[at], a << 24 | r << 16 | g << 8 | b);
                if let Some(cover) = cover.get_mut(at) {
                    *cover = (*cover).max(a as u8);
                }
            }
        }
    }
}

/// Terang wajah di gambar, supaya aksesorinya tidak menyala di ruangan gelap.
pub fn face_light(head: &Head, pixels: &[u32], (width, height): (usize, usize)) -> f32 {
    let (mut sum, mut count) = (0.0, 0.0);
    for i in 0..49 {
        let (x, y) = (head.center.0 + (i % 7 - 3) as f32 * 1.6 * head.scale, head.center.1 + (i / 7 - 3) as f32 * 1.9 * head.scale);
        if x >= 0.0 && y >= 0.0 && (x as usize) < width && (y as usize) < height {
            let p = pixels[y as usize * width + x as usize];
            sum += ((p >> 16 & 255) * 77 + (p >> 8 & 255) * 150 + (p & 255) * 29) as f32 / 65280.0;
            count += 1.0;
        }
    }
    (0.42 + sum / f32::max(count, 1.0) * 1.05).clamp(0.45, 1.12)
}

/// Menimpa dengan warna yang mungkin tembus pandang. Dasarnya juga boleh masih kosong.
#[inline(always)]
fn over(base: &mut u32, color: u32) {
    let keep = 256 - (color >> 24) - (color >> 31);
    let odd = ((*base >> 8 & 0xff00ff) * keep) & 0xff00ff00;
    let even = ((*base & 0xff00ff) * keep) >> 8 & 0xff00ff;
    *base = color + (odd | even);
}

struct Canvas<'a> {
    width: usize,
    height: usize,
    depth: &'a mut [f32],
    paint: &'a mut [u32],
    light: f32,
}

type Corner<'a> = (&'a Seen, &'a Stuff);

impl Canvas<'_> {
    /// Mengunjungi setiap piksel di dalam segitiga: nomor piksel, kedalaman, dan bagian titik b dan c.
    #[inline(always)]
    fn cover(&mut self, [a, b, c]: [&Seen; 3], mut visit: impl FnMut(&mut Self, usize, f32, f32, f32)) {
        let area = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
        let low = |f: fn(&Seen) -> f32| (f(a).min(f(b)).min(f(c)) - 0.5).ceil().max(0.0) as usize;
        let high = |f: fn(&Seen) -> f32, most: usize| ((f(a).max(f(b)).max(f(c)) + 0.5).floor().max(0.0) as usize).min(most);
        let (left, right) = (low(|v| v.x), high(|v| v.x, self.width));
        let (top, bottom) = (low(|v| v.y), high(|v| v.y, self.height));
        if area.abs() < 1e-6 || !area.is_finite() || right <= left || bottom <= top {
            return;
        }
        let k = 1.0 / area;
        let (step_b, step_c) = ((c.y - a.y) * k, -(b.y - a.y) * k);
        for y in top..bottom {
            let (dx, dy) = (left as f32 + 0.5 - a.x, y as f32 + 0.5 - a.y);
            let mut wb = (dx * (c.y - a.y) - (c.x - a.x) * dy) * k;
            let mut wc = ((b.x - a.x) * dy - dx * (b.y - a.y)) * k;
            for i in y * self.width + left..y * self.width + right {
                if wb >= 0.0 && wc >= 0.0 && wb + wc <= 1.0 {
                    let z = a.z + (b.z - a.z) * wb + (c.z - a.z) * wc;
                    if z > self.depth[i] {
                        visit(self, i, z, wb, wc);
                    }
                }
                (wb, wc) = (wb + step_b, wc + step_c);
            }
        }
    }

    #[inline(always)]
    fn color(&self, [a, b, c]: [Corner; 3], pb: f32, pc: f32) -> u32 {
        let pa = 1.0 - pb - pc;
        let mix = |f: fn(&Stuff) -> f32| f(a.1) * pa + f(b.1) * pb + f(c.1) * pc;
        let n: [f32; 3] = std::array::from_fn(|i| a.0.normal[i] * pa + b.0.normal[i] * pb + c.0.normal[i] * pc);
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
        let here = Stuff { color: [mix(|s| s.color[0]), mix(|s| s.color[1]), mix(|s| s.color[2])], gloss: mix(|s| s.gloss), metal: mix(|s| s.metal), alpha: mix(|s| s.alpha).clamp(0.0, 1.0) };
        let color = shade(&here, n.map(|v| v / length));
        let part = |v: f32| ((v * self.light).clamp(0.0, 1.0) * here.alpha * 255.0) as u32;
        ((here.alpha * 255.0) as u32) << 24 | part(color[0]) << 16 | part(color[1]) << 8 | part(color[2])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_accessory_is_well_made() {
        for outfit in Hat::ALL.iter().map(|hat| Outfit { hat: *hat, ..Default::default() })
            .chain(Glasses::ALL.iter().map(|glasses| Outfit { glasses: *glasses, ..Default::default() }))
            .chain(Extra::ALL.iter().map(|extra| Outfit { extra: *extra, ..Default::default() })) {
            let parts = outfit.build();
            let count: usize = parts[1..].iter().map(|part| part.triangles.len()).sum();
            assert_eq!(count == 0, outfit.is_empty(), "{outfit:?}");
            assert!(count < 60_000, "{outfit:?} terlalu berat: {count}");
            for v in parts.iter().flat_map(|part| &part.vertices) {
                assert!(v.at.iter().chain(&v.normal).all(|v| v.is_finite()) && v.at.iter().all(|v| v.abs() < 40.0), "{outfit:?} {v:?}");
            }
        }
    }

    #[test]
    fn heads_anywhere_do_not_crash() {
        let mut wardrobe = Wardrobe::default();
        let outfit = Outfit { hat: Hat::Straw, glasses: Glasses::Round, extra: Extra::Blush };
        for size in [(64, 64), (320, 180)] {
            for center in [(-500.0, 0.0), (160.0, 90.0), (320.0, 180.0), (1e7, 1e7)] {
                for scale in [0.1, 4.0, 90.0] {
                    for turn in [[1.0, 0.0, 0.0, 0.0], [0.7, 0.0, 0.7, 0.1], [0.0, 1.0, 0.0, 0.0]] {
                        let (mut pixels, mut cover) = (vec![0xff808080; size.0 * size.1], vec![0; size.0 * size.1]);
                        wardrobe.dress(outfit, &[Head { center, scale, turn, shown: 0.5 }], &mut pixels, &mut cover, size);
                        assert!(pixels.iter().all(|p| p >> 24 == 255));
                    }
                }
            }
        }
    }
}

//! Mencari wajah beserta mata, hidung, mulut, dan telinganya, untuk menempatkan aksesori.
use super::{net::Net, Body};

const SIZE: usize = 128;
/// Wajah yang kurang meyakinkan diabaikan.
const SURE: f32 = 0.55;
const MOST: usize = 4;
/// Wajah yang hilang sebentar, misalnya tertutup tangan, tetap diingat sebanyak gambar ini.
const PATIENCE: u32 = 8;

pub type Point = (f32, f32);

/// Satu wajah. Semua letak dibanding lebar gambar, juga untuk arah atas-bawah.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    /// Mata, dari kiri ke kanan gambar.
    pub eyes: [Point; 2],
    pub nose: Point,
    pub mouth: Point,
    pub width: f32,
    score: f32,
}

impl Face {
    fn points(&mut self) -> [&mut Point; 4] {
        let [left, right] = &mut self.eyes;
        [left, right, &mut self.nose, &mut self.mouth]
    }

    pub fn middle(&self) -> Point {
        ((self.eyes[0].0 + self.eyes[1].0) / 2.0, (self.eyes[0].1 + self.eyes[1].1) / 2.0)
    }

    /// Jarak antarmata yang tidak menyusut saat wajahnya menoleh.
    pub fn unit(&self) -> f32 {
        let ((x, y), eyes) = (self.middle(), self.eyes);
        let across = (eyes[1].0 - eyes[0].0).hypot(eyes[1].1 - eyes[0].1);
        let down = (self.mouth.0 - x).hypot(self.mouth.1 - y);
        across.max(down * 0.86)
    }

    /// Kemiringan kepala.
    pub fn tilt(&self) -> f32 {
        let [left, right] = self.eyes;
        (right.1 - left.1).atan2(right.0 - left.0)
    }

    /// Bukan wajah yang sama.
    fn is_apart(&self, other: &Face) -> bool {
        self.distance(other) > self.width.max(other.width) * 0.6
    }

    fn distance(&self, other: &Face) -> f32 {
        let (a, b) = (self.middle(), other.middle());
        (a.0 - b.0).hypot(a.1 - b.1)
    }
}

struct Known {
    face: Face,
    missing: u32,
}

pub struct Finder {
    net: Net,
    input: Vec<f32>,
    known: Vec<Known>,
    count: u32,
}

impl Default for Finder {
    fn default() -> Self {
        Finder { net: Net::new(include_bytes!("../../assets/models/face.bin")), input: vec![0.0; SIZE * SIZE * 3], known: Vec::new(), count: 0 }
    }
}

impl Finder {
    /// `body` = letak orang kalau sudah dikenali, supaya wajah yang jauh pun langsung ketemu.
    pub fn look(&mut self, pixels: &[u32], width: usize, height: usize, body: Option<&Body>) -> Vec<Face> {
        self.count = self.count.wrapping_add(1);
        let tall = height as f32 / width as f32;
        // Setelah wajahnya ketemu, lihat lebih dekat di sekitarnya saja supaya letaknya lebih tepat
        let close = self.around_known();
        let mut found = close.map(|area| self.search(pixels, width, height, area)).unwrap_or_default();
        if found.is_empty() || self.count % 10 == 0 {
            // Wajah yang jauh terlalu kecil di gambar utuh, jadi bagian-bagiannya diperiksa bergantian
            let short = tall.min(1.0);
            let slide = |part: f32| Area { x: (1.0 - short) * part, y: (tall - short) * part, side: short };
            let area = match (self.count / if found.is_empty() { 1 } else { 10 } % 5, body) {
                (0, _) => Area { x: 0.5 - tall.max(1.0) / 2.0, y: (tall - tall.max(1.0)) / 2.0, side: tall.max(1.0) },
                (1 | 3, Some(body)) => {
                    let side = (body.head_width * 2.6).max(0.1);
                    Area { x: body.head.0 - side / 2.0, y: body.head.1 * tall - side / 2.0, side }
                }
                (n, _) => slide([0.5, 0.0, 0.5, 1.0][n as usize - 1]),
            };
            for face in self.search(pixels, width, height, area) {
                if found.iter().all(|other| other.is_apart(&face)) && self.known.iter().all(|known| known.missing > 0 || known.face.is_apart(&face)) {
                    found.push(face);
                }
            }
        }
        self.remember(found);
        self.known.iter().map(|known| known.face).collect()
    }

    fn around_known(&self) -> Option<Area> {
        let mut edges = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for Known { face, .. } in &self.known {
            let (x, y) = face.middle();
            edges = (edges.0.min(x - face.width), edges.1.min(y - face.width), edges.2.max(x + face.width), edges.3.max(y + face.width));
        }
        let side = (edges.2 - edges.0).max(edges.3 - edges.1) * 1.35;
        (!self.known.is_empty()).then(|| Area { x: (edges.0 + edges.2 - side) / 2.0, y: (edges.1 + edges.3 - side) / 2.0, side })
    }

    fn search(&mut self, pixels: &[u32], width: usize, height: usize, area: Area) -> Vec<Face> {
        let step = area.side * width as f32 / SIZE as f32;
        // Rata-rata beberapa piksel kalau gambarnya dikecilkan
        let samples = (step.ceil() as usize).clamp(1, 3);
        for (i, color) in self.input.chunks_exact_mut(3).enumerate() {
            let mut sum = [0.0f32; 3];
            for s in 0..samples * samples {
                let place = |i: usize, s: usize| (i as f32 + (s as f32 + 0.5) / samples as f32) * step;
                let (x, y) = (area.x * width as f32 + place(i % SIZE, s % samples), area.y * width as f32 + place(i / SIZE, s / samples));
                if x >= 0.0 && y >= 0.0 && (x as usize) < width && (y as usize) < height {
                    let pixel = pixels[y as usize * width + x as usize];
                    for (sum, shift) in sum.iter_mut().zip([16, 8, 0]) {
                        *sum += (pixel >> shift & 255) as f32;
                    }
                }
            }
            for (value, sum) in color.iter_mut().zip(sum) {
                *value = sum / (samples * samples) as f32 / 127.5 - 1.0;
            }
        }
        self.net.run(&self.input);
        let mut found: Vec<Face> = Vec::new();
        // Dua ukuran kisi: 16x16 dengan 2 tebakan per kotak, dan 8x8 dengan 6 tebakan
        for (scores, boxes, cells, guesses) in [(0, 2, 16, 2), (1, 3, 8, 6)] {
            for (i, score) in self.net.output(scores).iter().enumerate() {
                let score = 1.0 / (1.0 + (-score.clamp(-50.0, 50.0)).exp());
                if score < SURE {
                    continue;
                }
                let raw = &self.net.output(boxes)[i * 16..][..16];
                let cell = i / guesses;
                let center = ((cell % cells) as f32 + 0.5, (cell / cells) as f32 + 0.5);
                let point = |k: usize| {
                    let place = |raw: f32, center: f32| (raw / SIZE as f32 + center / cells as f32) * area.side;
                    (area.x + place(raw[k], center.0), area.y + place(raw[k + 1], center.1))
                };
                let mut eyes = [point(4), point(6)];
                if eyes[0].0 > eyes[1].0 {
                    eyes.swap(0, 1);
                }
                let face = Face { eyes, nose: point(8), mouth: point(10), width: raw[2].abs() / SIZE as f32 * area.side, score };
                if face.width > 0.01 && face.unit() > 0.004 {
                    found.push(face);
                }
            }
        }
        found.sort_by(|a, b| b.score.total_cmp(&a.score));
        // Tebakan lain untuk wajah yang sama dibuang
        let mut best: Vec<Face> = Vec::new();
        for face in found {
            if best.len() < MOST && best.iter().all(|other| other.is_apart(&face)) {
                best.push(face);
            }
        }
        best
    }

    /// Mencocokkan dengan wajah sebelumnya dan menghaluskan gerakannya.
    fn remember(&mut self, mut found: Vec<Face>) {
        for known in &mut self.known {
            let near = found.iter().position(|face| face.distance(&known.face) < known.face.width.max(face.width) * 0.8);
            let Some(near) = near else {
                known.missing += 1;
                continue;
            };
            let mut fresh = found.swap_remove(near);
            known.missing = 0;
            // Diam: dihaluskan supaya tidak bergetar. Bergerak cepat: langsung diikuti.
            let moved = fresh.distance(&known.face) / fresh.width;
            let share = (0.3 + moved * 7.0).min(1.0);
            for (old, new) in known.face.points().into_iter().zip(fresh.points()) {
                old.0 += (new.0 - old.0) * share;
                old.1 += (new.1 - old.1) * share;
            }
            known.face.width += (fresh.width - known.face.width) * share.min(0.5);
        }
        self.known.retain(|known| known.missing <= PATIENCE);
        let room = MOST.saturating_sub(self.known.len());
        self.known.extend(found.into_iter().take(room).map(|face| Known { face, missing: 0 }));
    }
}

/// Kotak di gambar yang diperiksa, dibanding lebar gambar.
#[derive(Clone, Copy)]
struct Area {
    x: f32,
    y: f32,
    side: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strange_pictures_do_not_crash() {
        for (width, height) in [(640, 360), (360, 640), (64, 64)] {
            let mut finder = Finder::default();
            let noise: Vec<u32> = (0..width * height).map(|i| (i as u32).wrapping_mul(2654435761)).collect();
            for head in [(0.5, 0.4), (-1.0, 2.0), (1.0, 1.0)] {
                for _ in 0..6 {
                    finder.look(&noise, width, height, Some(&Body { head, head_width: 0.9, ..Default::default() }));
                    assert!(finder.look(&vec![0; width * height], width, height, None).is_empty() || !finder.known.is_empty());
                }
            }
        }
    }
}

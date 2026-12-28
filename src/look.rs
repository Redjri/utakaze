//! Filter warna, latar kabur, dan penggelapan latar untuk gambar kamera.
use crate::{settings::{Backdrop, Filter, Settings}, stage::{mix, scale}};

/// Resep satu filter. Semua warna berurutan merah, hijau, biru.
#[derive(Clone, Copy)]
struct Recipe {
    contrast: f32,
    bright: f32,
    /// Hitam yang memudar, seperti foto lama.
    fade: f32,
    color: f32,
    gain: [f32; 3],
    shadows: [f32; 3],
    lights: [f32; 3],
    /// Pinggir yang menggelap, dan bintik film.
    edge: f32,
    grain: f32,
}

const PLAIN: Recipe = Recipe { contrast: 1.0, bright: 0.0, fade: 0.0, color: 1.0, gain: [1.0; 3], shadows: [0.0; 3], lights: [0.0; 3], edge: 0.0, grain: 0.0 };

fn recipe(filter: Filter) -> Recipe {
    match filter {
        Filter::Off => PLAIN,
        Filter::Vivid => Recipe { contrast: 1.12, bright: 0.02, color: 1.35, ..PLAIN },
        Filter::Warm => Recipe { contrast: 1.05, bright: 0.02, color: 1.1, gain: [1.07, 1.01, 0.9], lights: [0.02, 0.01, -0.02], ..PLAIN },
        Filter::Cool => Recipe { contrast: 1.06, color: 0.95, gain: [0.93, 1.0, 1.08], shadows: [-0.01, 0.0, 0.03], ..PLAIN },
        Filter::Sunset => Recipe { contrast: 1.04, bright: 0.02, color: 1.15, gain: [1.08, 0.97, 0.92], shadows: [0.05, -0.01, 0.06], lights: [0.05, 0.0, -0.06], edge: 0.18, ..PLAIN },
        Filter::Pastel => Recipe { contrast: 0.82, bright: 0.07, fade: 0.06, color: 0.8, gain: [1.02, 1.0, 1.02], shadows: [0.03, 0.02, 0.05], ..PLAIN },
        Filter::Faded => Recipe { contrast: 0.86, bright: 0.02, fade: 0.12, color: 0.7, shadows: [0.0, 0.02, 0.03], lights: [0.02, 0.0, -0.03], ..PLAIN },
        Filter::Film => Recipe { contrast: 1.08, fade: 0.05, color: 0.92, shadows: [-0.02, 0.02, 0.03], lights: [0.04, 0.02, -0.04], edge: 0.22, grain: 0.05, ..PLAIN },
        Filter::Retro => Recipe { contrast: 0.95, bright: 0.02, fade: 0.08, color: 0.85, gain: [1.08, 1.0, 0.82], shadows: [0.04, 0.01, 0.0], edge: 0.28, grain: 0.035, ..PLAIN },
        Filter::Coffee => Recipe { contrast: 1.02, fade: 0.04, color: 0.18, gain: [1.1, 0.97, 0.8], shadows: [0.03, 0.01, -0.01], edge: 0.2, ..PLAIN },
        Filter::Mono => Recipe { contrast: 1.05, color: 0.0, ..PLAIN },
        Filter::Noir => Recipe { contrast: 1.4, bright: -0.03, color: 0.0, edge: 0.4, grain: 0.05, ..PLAIN },
        Filter::Neon => Recipe { contrast: 1.12, bright: -0.01, color: 1.2, gain: [1.0, 0.93, 1.08], shadows: [-0.03, 0.03, 0.12], lights: [0.08, -0.05, 0.06], edge: 0.25, ..PLAIN },
        Filter::Drama => Recipe { contrast: 1.28, bright: -0.02, color: 0.78, shadows: [-0.01, 0.01, 0.02], edge: 0.32, ..PLAIN },
    }
}

/// Pengaturan cahaya dan color grading dari pengguna. Angka 1 = paling kuat.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grade {
    pub exposure: f32,
    pub contrast: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub warmth: f32,
    pub tint: f32,
    pub saturation: f32,
    pub vignette: f32,
    /// (derajat warna, kekuatan) untuk bagian gelap, tengah, dan terang.
    pub wheels: [(f32, f32); 3],
}

impl Grade {
    pub fn of(s: &Settings) -> Grade {
        Grade {
            exposure: s.exposure / 100.0,
            contrast: s.contrast / 100.0,
            highlights: s.highlights / 100.0,
            shadows: s.shadows / 100.0,
            warmth: s.warmth / 100.0,
            tint: s.tint / 100.0,
            saturation: s.saturation / 100.0,
            vignette: s.vignette / 100.0,
            // Tanpa kekuatan, warnanya tidak berpengaruh
            wheels: [(s.shadow_hue, s.shadow_color), (s.middle_hue, s.middle_color), (s.light_hue, s.light_color)].map(|(hue, power)| if power > 0.0 { (hue, power / 100.0) } else { (0.0, 0.0) }),
        }
    }

    /// Cahaya: sebelum filter. `channel` 0 = merah, 1 = hijau, 2 = biru.
    fn light(&self, x: f32, channel: usize) -> f32 {
        // Menerangkan tidak boleh membuat bagian yang sudah putih menjadi rusak, jadi ujungnya melandai
        let y = if self.exposure > 0.0 { 1.0 - (1.0 - x).powf(1.0 + 1.3 * self.exposure) } else { x * 2f32.powf(self.exposure * 0.9) };
        let soft = y * y * (3.0 - 2.0 * y);
        let y = if self.contrast >= 0.0 { y + (soft - y) * self.contrast * 0.95 } else { y + (0.5 - y) * -self.contrast * 0.45 };
        let y = y + self.shadows * 0.95 * y * (1.0 - y).max(0.0).powi(3);
        let y = y + self.highlights * 0.95 * y.max(0.0).powi(3) * (1.0 - y);
        let gain = [1.0 + 0.16 * self.warmth + 0.05 * self.tint, 1.0 + 0.02 * self.warmth - 0.10 * self.tint, 1.0 - 0.20 * self.warmth + 0.05 * self.tint];
        y * gain[channel]
    }

    /// Color grading: sesudah filter.
    fn wheel(&self, x: f32, channel: usize) -> f32 {
        let weights = [(1.0 - x).powi(2), 4.0 * x * (1.0 - x) * 0.7, x * x];
        self.wheels.iter().zip(weights).fold(x, |sum, ((hue, power), weight)| {
            let turn = (hue / 60.0 + [0.0, 4.0, 2.0][channel]).rem_euclid(6.0);
            let color = ((turn - 3.0).abs() - 1.0).clamp(0.0, 1.0);
            let light = {
                let part = |shift: f32| (((hue / 60.0 + shift).rem_euclid(6.0) - 3.0).abs() - 1.0).clamp(0.0, 1.0);
                0.3 * part(0.0) + 0.59 * part(4.0) + 0.11 * part(2.0)
            };
            sum + (color - light) * power * 0.30 * weight
        })
    }
}

/// Filter yang sudah dihitung menjadi tabel, jadi setiap piksel cukup dilihat hasilnya.
pub struct Look {
    chosen: (Filter, f32, Grade),
    /// Hasil setiap warna untuk merah, hijau, dan biru.
    pub curves: [[u8; 256]; 3],
    /// Kepekatan warna (256 = tetap).
    pub color: i32,
    pub edge: f32,
    pub grain: f32,
    noise: Vec<i8>,
    turn: usize,
}

impl Default for Look {
    fn default() -> Self {
        let mut look = Look { chosen: (Filter::Off, 1.0, Grade::default()), curves: [[0; 256]; 3], color: 256, edge: 0.0, grain: 0.0, noise: Vec::new(), turn: 0 };
        look.fill();
        look
    }
}

/// Yang diterapkan ke satu gambar kamera.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Style {
    pub filter: Filter,
    /// 0-1.
    pub amount: f32,
    pub grade: Grade,
    pub backdrop: Backdrop,
    /// Kekuatan latar kabur (0-1).
    pub blur: f32,
    /// Seberapa gelap latarnya (0-1).
    pub dim: f32,
    /// Warna pengganti latar: atas dan bawah.
    pub wall: (u32, u32),
}

/// Memisahkan orang atau avatar dari layar hijau. `clean` = sisa hijau di tepinya dibersihkan.
pub fn cut_green(pixels: &mut [u32], cover: &mut Vec<u8>, clean: bool) {
    cover.clear();
    cover.extend(pixels.iter_mut().map(|pixel| {
        let (r, g, b) = ((*pixel >> 16 & 255) as i32, (*pixel >> 8 & 255) as i32, (*pixel & 255) as i32);
        let green = g - r.max(b);
        let person = 255 - ((green - 24) * 255 / 56).clamp(0, 255);
        if clean && green > 0 && person > 0 {
            *pixel = *pixel & 0xffff00ff | ((r.max(b) + green.min(6)) as u32) << 8;
        }
        person as u8
    }));
}

impl Look {
    /// Menyiapkan tabelnya. Dipakai juga oleh versi Android, yang mewarnai dengan kartu grafis.
    pub fn choose(&mut self, filter: Filter, amount: f32, grade: Grade) {
        if self.chosen != (filter, amount, grade) {
            self.chosen = (filter, amount, grade);
            self.fill();
        }
    }

    fn fill(&mut self) {
        let (filter, amount, grade) = self.chosen;
        let r = recipe(filter);
        for (channel, curve) in self.curves.iter_mut().enumerate() {
            for (i, out) in curve.iter_mut().enumerate() {
                let x = grade.light(i as f32 / 255.0, channel).clamp(0.0, 1.0);
                let y = ((x - 0.5) * r.contrast + 0.5 + r.bright).clamp(0.0, 1.0) * r.gain[channel];
                let y = y + r.shadows[channel] * (1.0 - x) * (1.0 - x) * 1.4 + r.lights[channel] * x * x;
                let y = r.fade + y.clamp(0.0, 1.0) * (1.0 - r.fade);
                let y = grade.wheel((x + (y - x) * amount).clamp(0.0, 1.0), channel);
                *out = (y.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            }
        }
        let saturation = if grade.saturation > 0.0 { 1.0 + grade.saturation * 0.9 } else { 1.0 + grade.saturation };
        self.color = ((1.0 + (r.color - 1.0) * amount) * saturation * 256.0) as i32;
        (self.edge, self.grain) = ((r.edge * amount + grade.vignette * 0.75).min(0.95), r.grain * amount);
        self.noise = Vec::new();
        if self.grain > 0.0 {
            let mut seed = 2_463_534_242u32;
            self.noise = (0..1 << 16).map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                // Dua angka dijumlah, supaya bintik yang kuat lebih jarang
                let value = (seed & 255) as f32 + (seed >> 8 & 255) as f32 - 255.0;
                (value / 255.0 * self.grain * 255.0) as i8
            }).collect();
        }
    }

    /// `cover` = tutupan orang setiap piksel (0-255), atau kosong kalau tidak ada orang.
    pub fn apply(&mut self, style: Style, pixels: &mut [u32], cover: &[u8], (width, height): (usize, usize)) {
        self.choose(style.filter, style.amount, style.grade);
        self.turn = self.turn.wrapping_add(7919);
        if style.backdrop == Backdrop::Blur && !cover.is_empty() {
            blur_background(pixels, cover, width, height, style.blur);
        }
        if style.backdrop == Backdrop::Theme && !cover.is_empty() {
            for (y, (row, cover)) in pixels.chunks_exact_mut(width).zip(cover.chunks_exact(width)).enumerate() {
                let wall = mix(style.wall.0, style.wall.1, (y * 256 / height) as u32);
                for (pixel, person) in row.iter_mut().zip(cover) {
                    *pixel = mix(wall, *pixel, *person as u32 + (*person >> 7) as u32) | 0xff000000;
                }
            }
        }
        let colored = (style.filter != Filter::Off && style.amount > 0.0) || style.grade != Grade::default();
        let gray = style.backdrop == Backdrop::Gray && !cover.is_empty();
        if !colored && !gray && style.dim <= 0.0 {
            return;
        }
        let dark = (style.dim.clamp(0.0, 1.0) * 256.0) as u32;
        let (middle_x, middle_y) = (width as f32 / 2.0, height as f32 / 2.0);
        let across: Vec<f32> = (0..width).map(|x| ((x as f32 - middle_x) / middle_x).powi(2)).collect();
        for y in 0..height {
            let range = y * width..(y + 1) * width;
            let row = &mut pixels[range.clone()];
            let cover = cover.get(range);
            let down = ((y as f32 - middle_y) / middle_y).powi(2);
            let noise = (self.turn + y * 337) % (1 << 15);
            for (x, pixel) in row.iter_mut().enumerate() {
                let person = cover.map_or(0, |cover| cover[x] as u32 + (cover[x] >> 7) as u32);
                let mut c = [(*pixel >> 16 & 255) as i32, (*pixel >> 8 & 255) as i32, (*pixel & 255) as i32];
                let light = (c[0] * 77 + c[1] * 150 + c[2] * 29) >> 8;
                let mut color = self.color;
                if gray {
                    color = color * person as i32 >> 8; // Hanya orangnya yang tetap berwarna
                }
                if color != 256 {
                    c = c.map(|v| light + ((v - light) * color >> 8));
                }
                if !self.noise.is_empty() {
                    let speck = self.noise[noise + x] as i32;
                    c = c.map(|v| v + speck);
                }
                let c = [0, 1, 2].map(|i| self.curves[i][c[i].clamp(0, 255) as usize] as u32);
                let mut shine = 256 - (dark * (256 - person) >> 8);
                if self.edge > 0.0 {
                    let far = ((across[x] + down) * 0.5).min(1.0);
                    shine = (shine as f32 * (1.0 - self.edge * far * far * 1.6).max(0.0)) as u32;
                }
                let plain = 0xff000000 | c[0] << 16 | c[1] << 8 | c[2];
                *pixel = if shine < 256 { scale(plain, shine) | 0xff000000 } else { plain };
            }
        }
    }
}

/// Mengaburkan latar seperti lensa kamera besar. Warna orangnya tidak ikut melebar ke latar.
fn blur_background(pixels: &mut [u32], cover: &[u8], width: usize, height: usize, strength: f32) {
    const STEP: usize = 4;
    let (w, h) = (width.div_ceil(STEP), height.div_ceil(STEP));
    // Merah, hijau, biru, dan banyaknya latar di setiap titik
    let mut small = vec![[0.0f32; 4]; w * h];
    for (i, sum) in small.iter_mut().enumerate() {
        for (dy, dx) in [(1, 1), (1, 3), (3, 1), (3, 3)] {
            let at = (i / w * STEP + dy).min(height - 1) * width + (i % w * STEP + dx).min(width - 1);
            let share = 255.0 - cover[at] as f32 + 0.5;
            for (sum, shift) in sum.iter_mut().zip([16, 8, 0]) {
                *sum += (pixels[at] >> shift & 255) as f32 * share;
            }
            sum[3] += share;
        }
    }
    // 0% masih sedikit kabur, 100% hanya menyisakan warna
    let reach = ((height / STEP) as f32 * (0.008 + 0.055 * strength.clamp(0.0, 1.0))).round().max(1.0) as usize;
    for _ in 0..2 {
        small = smooth(&small, w, h, reach);
    }
    let soft: Vec<u32> = small.iter().map(|sum| {
        let part = |v: f32| (v / sum[3].max(0.001)).clamp(0.0, 255.0) as u32;
        0xff000000 | part(sum[0]) << 16 | part(sum[1]) << 8 | part(sum[2])
    }).collect();
    let place = |i: usize, count: usize| {
        let at = (((i as f32 + 0.5) / STEP as f32 - 0.5).max(0.0) * 256.0) as usize;
        let first = (at >> 8).min(count - 1);
        (first, (first + 1).min(count - 1), (at & 255) as u32)
    };
    let columns: Vec<(usize, usize, u32)> = (0..width).map(|x| place(x, w)).collect();
    for y in 0..height {
        let (top, bottom, down) = place(y, h);
        for (x, &(a, b, across)) in columns.iter().enumerate() {
            let person = cover[y * width + x] as u32;
            if person == 255 {
                continue;
            }
            let back = mix(mix(soft[top * w + a], soft[top * w + b], across), mix(soft[bottom * w + a], soft[bottom * w + b], across), down);
            let pixel = &mut pixels[y * width + x];
            *pixel = mix(back, *pixel, person + (person >> 7)) | 0xff000000;
        }
    }
}

/// Rata-rata bergerak ke samping lalu ke bawah.
fn smooth(values: &[[f32; 4]], w: usize, h: usize, reach: usize) -> Vec<[f32; 4]> {
    let pass = |values: &[[f32; 4]], lines: usize, length: usize, at: &dyn Fn(usize, usize) -> usize| {
        let mut out = vec![[0.0; 4]; values.len()];
        for line in 0..lines {
            let mut sum = [0.0f32; 4];
            let add = |i: usize, sign: f32, sum: &mut [f32; 4]| for (sum, v) in sum.iter_mut().zip(values[at(line, i)]) { *sum += v * sign };
            (0..reach.min(length)).for_each(|i| add(i, 1.0, &mut sum));
            for i in 0..length {
                if i + reach < length { add(i + reach, 1.0, &mut sum); }
                if i > reach { add(i - reach - 1, -1.0, &mut sum); }
                out[at(line, i)] = sum;
            }
        }
        out
    };
    let across = pass(values, h, w, &|line, i| line * w + i);
    pass(&across, w, h, &|line, i| i * w + line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_change_colors_but_not_the_size() {
        let source: Vec<u32> = (0..64 * 48).map(|i| 0xff000000 | (i * 2654435 % 0xffffff) as u32).collect();
        let cover: Vec<u8> = (0..64 * 48).map(|i| if i % 64 < 32 { 255 } else { 0 }).collect();
        let mut look = Look::default();
        for filter in Filter::ALL {
            for backdrop in Backdrop::ALL {
                let mut pixels = source.clone();
                look.apply(Style { filter: *filter, amount: 1.0, backdrop: *backdrop, dim: 0.0, ..Default::default() }, &mut pixels, &cover, (64, 48));
                assert!(pixels.len() == source.len() && pixels.iter().all(|p| p >> 24 == 255));
                let person_changed = (0..48).any(|y| pixels[y * 64..y * 64 + 32] != source[y * 64..y * 64 + 32]);
                assert_eq!(person_changed, *filter != Filter::Off, "{filter:?} {backdrop:?}");
                let background_changed = (0..48).any(|y| pixels[y * 64 + 34..(y + 1) * 64] != source[y * 64 + 34..(y + 1) * 64]);
                assert_eq!(background_changed, *filter != Filter::Off || *backdrop != Backdrop::Plain);
            }
        }
        // Kekuatan nol berarti gambar aslinya
        let mut pixels = source.clone();
        look.apply(Style { filter: Filter::Noir, amount: 0.0, backdrop: Backdrop::Plain, dim: 0.0, ..Default::default() }, &mut pixels, &cover, (64, 48));
        assert_eq!(pixels, source);
    }

    #[test]
    fn green_screen_is_cut_out() {
        // Kiri hijau, kanan warna kulit, tengahnya campuran
        let mut pixels: Vec<u32> = (0..64 * 64).map(|i| match i % 64 { 0..=30 => 0xff00ff00, 31 => 0xff66dd55, _ => 0xffe0b090 }).collect();
        let mut cover = Vec::new();
        cut_green(&mut pixels, &mut cover, true);
        assert!(cover[5] == 0 && cover[40] == 255 && cover[31] < 255);
        assert_eq!(pixels[40], 0xffe0b090);
        let style = Style { backdrop: Backdrop::Theme, wall: (0xff101020, 0xff303050), ..Default::default() };
        Look::default().apply(style, &mut pixels, &cover, (64, 64));
        assert!(pixels[5] >> 8 & 255 < 0x40 && pixels[40] == 0xffe0b090);
    }

    #[test]
    fn grading_starts_from_nothing_and_goes_the_right_way() {
        let mut look = Look::default();
        for (i, v) in look.curves[1].iter().enumerate() {
            assert!((*v as i32 - i as i32).abs() <= 1, "tanpa pengaturan pun berubah: {i} {v}");
        }
        let mut with = |grade: Grade| { look.choose(Filter::Off, 1.0, grade); look.curves };
        let plain = Grade::default();
        assert!(with(Grade { exposure: 0.5, ..plain })[0][100] > 115 && with(Grade { exposure: -0.5, ..plain })[0][100] < 90);
        assert!(with(Grade { shadows: 1.0, ..plain })[0][60] > 80 && with(Grade { shadows: 1.0, ..plain })[0][230] < 236);
        assert!(with(Grade { highlights: -1.0, ..plain })[0][210] < 200);
        let warm = with(Grade { warmth: 1.0, ..plain });
        assert!(warm[0][128] > 140 && warm[2][128] < 110);
        // Biru di bagian gelap, oranye di bagian terang
        let film = with(Grade { wheels: [(210.0, 1.0), (0.0, 0.0), (35.0, 1.0)], ..plain });
        assert!(film[2][40] > film[0][40] + 20 && film[0][215] > film[2][215] + 20);
        // Tidak boleh ada warna yang berbalik, karena akan terlihat seperti foto rusak
        for grade in [Grade { exposure: 1.0, contrast: 1.0, highlights: 1.0, shadows: 1.0, ..plain }, Grade { exposure: -1.0, contrast: -1.0, highlights: -1.0, shadows: -1.0, ..plain }] {
            for curve in with(grade) {
                assert!(curve.windows(2).all(|pair| pair[1] as i32 + 1 >= pair[0] as i32), "{grade:?}");
            }
        }
    }

    #[test]
    fn mono_has_no_color() {
        let mut pixels = vec![0xffc04020; 64 * 64];
        Look::default().apply(Style { filter: Filter::Mono, amount: 1.0, ..Default::default() }, &mut pixels, &[], (64, 64));
        let p = pixels[0];
        assert!(p >> 16 & 255 == p & 255 && p >> 8 & 255 == p & 255);
    }
}

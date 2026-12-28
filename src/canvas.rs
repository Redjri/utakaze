//! Kanvas kecil tempat sprite digambar. Warnanya sudah dikalikan transparansi (premultiplied).
use crate::{settings::Color, text::{Area, Sprite}};
use resvg::tiny_skia::Pixmap;

/// Matriks 2D: x' = a*x + c*y + e, y' = b*x + d*y + f.
#[derive(Clone, Copy, Debug)]
pub struct Affine {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub e: f32,
    pub f: f32,
}

impl Affine {
    pub fn new(x: f32, y: f32, angle: f32, skew: f32, scale_x: f32, scale_y: f32) -> Affine {
        let (sin, cos) = angle.sin_cos();
        // putar * miring * skala
        Affine {
            a: cos * scale_x,
            b: sin * scale_x,
            c: (cos * skew - sin) * scale_y,
            d: (sin * skew + cos) * scale_y,
            e: x,
            f: y,
        }
    }

    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        (self.a * x + self.c * y + self.e, self.b * x + self.d * y + self.f)
    }

    fn invert(&self) -> Option<Affine> {
        let det = self.a * self.d - self.b * self.c;
        if det.abs() < 1e-5 {
            return None;
        }
        let (a, b, c, d) = (self.d / det, -self.b / det, -self.c / det, self.a / det);
        Some(Affine { a, b, c, d, e: -(a * self.e + c * self.f), f: -(b * self.e + d * self.f) })
    }
}

/// Satu sprite yang siap digambar.
pub struct Draw<'a> {
    pub sprite: &'a Sprite,
    /// Memindahkan titik gambar (pusat sprite di (0, 0)) ke layar.
    pub place: Affine,
    pub center: (f32, f32),
    pub color: Color,
    pub glow: Option<(Color, f32)>,
    pub alpha: f32,
    /// 0 = tajam, 1 = sangat kabur.
    pub blur: f32,
    /// Bayangan pink dan biru untuk gaya Glitch, dalam piksel.
    pub ghost: f32,
}

impl Draw<'_> {
    /// Kotak (kiri, atas, kanan, bawah) yang ditempati sebagian sprite di layar.
    fn bounds_of(&self, area: Area) -> (f32, f32, f32, f32) {
        let mut out = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for (x, y) in [(area.0, area.1), (area.2, area.1), (area.0, area.3), (area.2, area.3)] {
            let (x, y) = self.place.apply(x as f32 - self.center.0, y as f32 - self.center.1);
            out = (out.0.min(x), out.1.min(y), out.2.max(x), out.3.max(y));
        }
        out
    }

    /// Kotak yang ditempati seluruhnya, termasuk bayangan dan cahayanya.
    pub fn bounds(&self) -> (f32, f32, f32, f32) {
        let plain = self.sprite.shade.is_empty() && self.glow.is_none_or(|glow| glow.1 <= 0.02) && self.blur * self.alpha < 0.008;
        let out = self.bounds_of(if plain { self.sprite.inside } else { self.sprite.whole() });
        let extra = self.ghost.abs();
        (out.0 - extra, out.1, out.2 + extra, out.3)
    }
}

#[derive(Default)]
pub struct Canvas {
    pub x: i32,
    pub y: i32,
    pub width: usize,
    pub height: usize,
    /// 0xAARRGGBB, bentuk yang langsung dipakai Windows.
    pub pixels: Vec<u32>,
}

const SHADE: Color = Color(15, 15, 18);

/// Mengambil nilai halus di antara empat piksel. Koordinat memakai 16 bit pecahan,
/// karena hitungan bilangan bulat jauh lebih cepat.
#[inline(always)]
fn sample(mask: &[u8], width: usize, u: i32, v: i32) -> u32 {
    let i = (v >> 16) as usize * width + (u >> 16) as usize;
    let (Some(top), Some(bottom)) = (mask.get(i..i + 2), mask.get(i + width..i + width + 2)) else { return 0 };
    if top[0] | top[1] | bottom[0] | bottom[1] == 0 {
        return 0;
    }
    let (fx, fy) = ((u >> 8 & 255) as u32, (v >> 8 & 255) as u32);
    let upper = top[0] as u32 * (256 - fx) + top[1] as u32 * fx;
    let lower = bottom[0] as u32 * (256 - fx) + bottom[1] as u32 * fx;
    (upper * (256 - fy) + lower * fy) >> 16
}

/// Menumpuk warna di atas piksel. `a` bernilai 0-256.
#[inline(always)]
fn stack(under: u32, color: u32, a: u32) -> u32 {
    let keep = 256 - a;
    let even = ((color & 0x00ff00ff) * a + (under & 0x00ff00ff) * keep) >> 8 & 0x00ff00ff;
    let odd = ((color >> 8 & 0x00ff00ff) * a + (under >> 8 & 0x00ff00ff) * keep) & 0xff00ff00;
    even | odd
}

const fn solid(color: Color) -> u32 {
    0xff000000 | (color.0 as u32) << 16 | (color.1 as u32) << 8 | color.2 as u32
}

pub fn over(under: u32, color: Color, alpha: f32) -> u32 {
    let a = (alpha.clamp(0.0, 1.0) * 256.0) as u32;
    if a == 0 { under } else { stack(under, solid(color), a) }
}

/// Langkah pertama dan terakhir saat `start + step * i` masih di antara `low` dan `high`.
fn span(start: i32, step: i32, low: i32, high: i32, count: i32) -> (i32, i32) {
    let (start, step, low, high) = (start as i64, step as i64, low as i64, high as i64);
    if step == 0 {
        return if start >= low && start < high { (0, count) } else { (0, 0) };
    }
    // Bulatkan ke atas, juga untuk bilangan negatif
    let up = |a: i64, b: i64| -((-a).div_euclid(b));
    let (first, last) = if step > 0 { (up(low - start, step), up(high - start, step)) } else { (up(start - high + 1, -step), up(start - low + 1, -step)) };
    (first.clamp(0, count as i64) as i32, last.clamp(0, count as i64) as i32)
}

impl Canvas {
    pub fn reset(&mut self, x: i32, y: i32, width: usize, height: usize) {
        (self.x, self.y, self.width, self.height) = (x, y, width, height);
        self.pixels.clear();
        self.pixels.resize(width * height, 0);
    }

    /// Menjalankan `cover` untuk setiap piksel sprite di dalam `area`. Hasilnya 0-256.
    #[inline(always)]
    fn paint(&mut self, draw: &Draw, shift: f32, color: Color, area: Area, cover: impl Fn(i32, i32) -> u32) {
        let Some(inverse) = draw.place.invert() else { return };
        let (left, top, right, bottom) = draw.bounds_of(area);
        let from_x = ((left + shift).floor() as i32 - self.x).max(0);
        let to_x = ((right + shift).ceil() as i32 - self.x).min(self.width as i32);
        let from_y = (top.floor() as i32 - self.y).max(0);
        let to_y = (bottom.ceil() as i32 - self.y).min(self.height as i32);
        if from_x >= to_x {
            return;
        }
        let color = solid(color);
        let fixed = |value: f32| (value * 65536.0) as i32;
        // Batas di dalam sprite. Satu piksel terakhir dipakai untuk menghaluskan.
        let low = ((area.0 as i32) << 16, (area.1 as i32) << 16);
        let high = ((area.2.min(draw.sprite.width - 1) as i32) << 16, (area.3.min(draw.sprite.height - 1) as i32) << 16);
        let step = (fixed(inverse.a), fixed(inverse.b));
        for y in from_y..to_y {
            let (u, v) = inverse.apply((from_x + self.x) as f32 + 0.5 - shift, (y + self.y) as f32 + 0.5);
            let (u, v) = (fixed(u + draw.center.0 - 0.5), fixed(v + draw.center.1 - 0.5));
            // Hitung dulu bagian baris yang mengenai sprite, jadi tidak perlu diperiksa per piksel
            let count = to_x - from_x;
            let across = span(u, step.0, low.0, high.0, count);
            let down = span(v, step.1, low.1, high.1, count);
            let (first, last) = (across.0.max(down.0), across.1.min(down.1));
            if first >= last {
                continue;
            }
            let (mut u, mut v) = (u + step.0 * first, v + step.1 * first);
            let row = y as usize * self.width + from_x as usize;
            for pixel in &mut self.pixels[row + first as usize..row + last as usize] {
                let a = cover(u, v);
                if a > 0 {
                    *pixel = stack(*pixel, color, a.min(256));
                }
                u += step.0;
                v += step.1;
            }
        }
    }

    /// Semua garis luar digambar lebih dulu, supaya tidak menutupi huruf di sebelahnya.
    pub fn draw_all(&mut self, draws: &[Draw]) {
        let amount = |alpha: f32| (alpha.clamp(0.0, 1.0) * 257.0) as u32;
        for draw in draws.iter().filter(|d| d.alpha > 0.004 && d.sprite.width > 0) {
            let s = draw.sprite;
            let strength = amount(draw.alpha * (1.0 - draw.blur * 0.6));
            if !s.shade.is_empty() {
                self.paint(draw, 0.0, SHADE, s.whole(), |u, v| sample(&s.shade, s.width, u, v) * strength >> 8);
            }
            if let Some((color, glow)) = draw.glow.filter(|glow| glow.1 > 0.02) {
                let strength = amount(glow * draw.alpha);
                self.paint(draw, 0.0, color, s.whole(), |u, v| sample(&s.soft, s.width, u, v) * strength >> 8);
            }
        }
        for draw in draws.iter().filter(|d| d.alpha > 0.004 && d.sprite.width > 0) {
            let s = draw.sprite;
            let strength = amount(draw.alpha);
            if draw.ghost != 0.0 {
                for (color, shift) in [(Color::hex(0xff4f9a), -draw.ghost), (Color::hex(0x4fd8ff), draw.ghost)] {
                    self.paint(draw, shift, color, s.inside, |u, v| sample(&s.fill, s.width, u, v) * strength >> 8);
                }
            }
            let (sharp, soft) = (amount(draw.alpha * (1.0 - draw.blur)), amount(draw.alpha * draw.blur));
            if soft < 3 {
                self.paint(draw, 0.0, draw.color, s.inside, |u, v| sample(&s.fill, s.width, u, v) * strength >> 8);
            } else if sharp < 3 {
                self.paint(draw, 0.0, draw.color, s.whole(), |u, v| sample(&s.soft, s.width, u, v) * strength >> 8);
            } else {
                self.paint(draw, 0.0, draw.color, s.whole(), |u, v| (sample(&s.fill, s.width, u, v) * sharp + sample(&s.soft, s.width, u, v) * soft) >> 8);
            }
        }
    }

    /// Sama, tetapi hurufnya tanpa garis luar gelap. Untuk tulisan di atas warna polos.
    pub fn draw_plain(&mut self, draws: &[Draw]) {
        for draw in draws.iter().filter(|d| d.alpha > 0.004 && d.sprite.width > 0) {
            let (s, strength) = (draw.sprite, (draw.alpha.clamp(0.0, 1.0) * 257.0) as u32);
            let mask = if s.fill.is_empty() { &s.soft } else { &s.fill };
            self.paint(draw, 0.0, draw.color, s.inside, |u, v| sample(mask, s.width, u, v) * strength >> 8);
        }
    }

    /// Kotak dengan sudut membulat.
    pub fn rounded(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color, alpha: f32) {
        let within = |from: f32, to: f32, start: i32, length: usize| {
            let place = |v: f32| (v as i32 - start).clamp(0, length as i32) as usize;
            place(from.floor() - 1.0)..place(to.ceil() + 1.0)
        };
        for py in within(y, y + h, self.y, self.height) {
            for px in within(x, x + w, self.x, self.width) {
                let (dx, dy) = ((px as i32 + self.x) as f32 + 0.5 - x - w / 2.0, (py as i32 + self.y) as f32 + 0.5 - y - h / 2.0);
                let (qx, qy) = (dx.abs() - w / 2.0 + radius, dy.abs() - h / 2.0 + radius);
                let distance = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius;
                if distance < 0.5 {
                    let pixel = &mut self.pixels[py * self.width + px];
                    *pixel = over(*pixel, color, alpha * (0.5 - distance).min(1.0));
                }
            }
        }
    }

    /// Menempelkan gambar. Bagian di atas `reveal` (0-1 dari bawah) digambar samar.
    pub fn image(&mut self, image: &Pixmap, x: f32, y: f32, scale: f32, alpha: f32, reveal: f32) {
        let (w, h) = (image.width() as f32 * scale, image.height() as f32 * scale);
        let edge = y + h * (1.0 - reveal);
        let source = image.pixels();
        for py in ((y.floor() as i32 - self.y).max(0))..((y + h).ceil() as i32 - self.y).min(self.height as i32) {
            for px in ((x.floor() as i32 - self.x).max(0))..((x + w).ceil() as i32 - self.x).min(self.width as i32) {
                let (sx, sy) = ((px + self.x) as f32 + 0.5 - x, (py + self.y) as f32 + 0.5 - y);
                // Rata-rata empat piksel terdekat, supaya tepinya halus saat bergerak
                let (u, v) = (sx / scale - 0.5, sy / scale - 0.5);
                let (left, top) = (u.floor(), v.floor());
                let (fx, fy) = (u - left, v - top);
                let mut sum = [0.0f32; 4];
                for (dx, dy, share) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
                    let (u, v) = (left as i32 + dx, top as i32 + dy);
                    if u >= 0 && v >= 0 && u < image.width() as i32 && v < image.height() as i32 {
                        let p = source[(v as u32 * image.width() + u as u32) as usize];
                        for (total, value) in sum.iter_mut().zip([p.red(), p.green(), p.blue(), p.alpha()]) {
                            *total += value as f32 * share;
                        }
                    }
                }
                if sum[3] < 0.5 {
                    continue;
                }
                // Batas bagian yang sudah penuh juga dibuat halus
                let full = ((py + self.y) as f32 + 0.5 - edge).clamp(0.0, 1.0);
                let shown = alpha * (0.3 + 0.7 * full);
                let color = |value: f32| (value / sum[3] * 255.0).round().min(255.0) as u8;
                let pixel = &mut self.pixels[py as usize * self.width + px as usize];
                *pixel = over(*pixel, Color(color(sum[0]), color(sum[1]), color(sum[2])), shown * sum[3] / 255.0);
            }
        }
    }

    pub fn fade(&mut self, alpha: f32) {
        if alpha >= 0.999 {
            return;
        }
        let a = (alpha.max(0.0) * 256.0) as u32;
        for pixel in &mut self.pixels {
            let (even, odd) = (*pixel & 0x00ff00ff, (*pixel >> 8) & 0x00ff00ff);
            *pixel = ((even * a >> 8) & 0x00ff00ff) | ((odd * a) & 0xff00ff00);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::span;

    #[test]
    fn span_matches_checking_every_pixel() {
        for start in [-900, -7, 0, 3, 250, 900] {
            for step in [-113, -10, -1, 0, 1, 7, 64] {
                for (low, high) in [(0, 300), (40, 41), (-20, 500)] {
                    let inside: Vec<i32> = (0..50).filter(|i| (low..high).contains(&(start + step * i))).collect();
                    let (first, last) = span(start, step, low, high, 50);
                    assert_eq!((first..last).collect::<Vec<_>>(), inside, "{start} {step} {low} {high}");
                }
            }
        }
    }
}

//! Tetesan untuk gaya Splash: aliran kental memanjang dari bawah huruf, lepas menjadi
//! tetesan, jatuh, lalu memercik. Semua bentuknya dihitung dari waktu, tanpa simulasi.
use super::*;
use resvg::tiny_skia::{Path, PathBuilder};

/// Panjang gambar leher aliran sebelum ditarik, dalam em.
const NECK: f32 = 0.3;
/// Bagian putaran yang dipakai untuk memanjang. Sisanya untuk jatuh dan memercik.
const GROW: f32 = 0.6;
/// Percepatan jatuh, dalam em per detik kuadrat.
const GRAVITY: f32 = 11.0;
const FALL: f32 = 0.46;
const SPLASH: f32 = 0.42;

struct Drip {
    /// Huruf tempatnya menempel, dan letaknya dari pusat huruf itu dalam piksel.
    part: usize,
    x: f32,
    y: f32,
    length: f32,
    period: f32,
    delay: f32,
    thick: f32,
}

pub(crate) struct Liquid {
    neck: Sprite,
    bead: Sprite,
    drips: Vec<Drip>,
    seed: usize,
}

/// Leher aliran: melebar di atas supaya menyatu dengan huruf, ramping di bawah.
fn neck(size: f32, half: f32) -> Option<Path> {
    let length = NECK * size;
    let mut path = PathBuilder::new();
    path.move_to(-half * 1.9, 0.0);
    path.cubic_to(-half * 1.1, length * 0.06, -half, length * 0.22, -half, length * 0.5);
    path.line_to(-half, length);
    path.line_to(half, length);
    path.line_to(half, length * 0.5);
    path.cubic_to(half, length * 0.22, half * 1.1, length * 0.06, half * 1.9, 0.0);
    path.close();
    path.finish()
}

/// Titik terendah di beberapa kolom huruf. Hanya kaki huruf yang boleh menetes.
fn feet(sprite: &Sprite, half: f32) -> Vec<(f32, f32)> {
    let lowest = |x: usize| (0..sprite.height).rev().find(|y| sprite.fill[y * sprite.width + x] > 128);
    let columns: Vec<(usize, usize)> = (0..sprite.width).filter_map(|x| lowest(x).map(|y| (x, y))).collect();
    let Some(bottom) = columns.iter().map(|c| c.1).max() else { return Vec::new() };
    let near = (sprite.height / 14).max(1);
    let feet: Vec<(usize, usize)> = columns.into_iter().filter(|c| c.1 + near >= bottom).collect();
    // Utamakan tengah kaki, supaya pangkal alirannya tidak menonjol di tepi huruf
    let room = (half * 1.9).ceil() as usize;
    let has = |x: usize| feet.iter().any(|foot| foot.0 == x);
    let inner: Vec<_> = feet.iter().copied().filter(|(x, _)| has(x + room) && has(x.saturating_sub(room))).collect();
    let chosen = if inner.is_empty() { vec![feet[feet.len() / 2]] } else { inner };
    chosen.into_iter().map(|(x, y)| (x as f32 + 0.5, y as f32)).collect()
}

impl Liquid {
    pub fn new(parts: &[(Sprite, f32)], text: &str, size: f32) -> Liquid {
        let seed = text.bytes().fold(7usize, |sum, b| (sum * 31 + b as usize) % 9973);
        let half = (size * 0.034).max(1.0);
        let mut drips = Vec::new();
        for (part, (sprite, _)) in parts.iter().enumerate() {
            // Kira-kira dua dari tiga huruf menetes, dan setiap kata punya setidaknya satu
            if part > 0 && random(seed + part, 1) > 0.62 {
                continue;
            }
            let feet = feet(sprite, half);
            if feet.is_empty() {
                continue;
            }
            let (x, y) = feet[(random(seed + part, 2) * (feet.len() - 1) as f32) as usize];
            drips.push(Drip {
                part,
                x: x - sprite.origin.0 - sprite.advance / 2.0,
                y: y - sprite.origin.1 + size * MIDDLE - size * 0.05,
                length: size * (0.24 + 0.42 * random(seed + part, 3)),
                period: 1.7 + 1.1 * random(seed + part, 4),
                delay: 0.08 + 0.5 * random(seed + part, 5),
                thick: 0.8 + 0.45 * random(seed + part, 6),
            });
        }
        Liquid { neck: Sprite::shape(neck(size, half), size), bead: Sprite::shape(PathBuilder::from_circle(0.0, 0.0, half * 2.1), size), drips, seed }
    }

    /// `time` = detik sejak kata dinyanyikan, `wet` = seberapa basah (0-1).
    #[allow(clippy::too_many_arguments)]
    pub fn draw<'a>(&'a self, out: &mut Vec<Draw<'a>>, parts: &[(Sprite, f32)], width: f32, size: f32, time: f32, wet: f32, grow: f32, shift: f32, color: Color, alpha: f32, place: &impl Fn(f32, f32) -> Spot, pose: &impl Fn(usize) -> Pose) {
        let mut put = |sprite: &'a Sprite, x: f32, y: f32, (sx, sy): (f32, f32), color: Color, alpha: f32| {
            if alpha > 0.01 && sx > 0.02 && sy > 0.02 {
                let spot = place(x * grow + shift, y * grow);
                out.push(Draw {
                    sprite,
                    place: Affine::new(spot.x, spot.y, spot.angle, 0.0, spot.scale_x * sx * grow, spot.scale_y * sy * grow),
                    center: sprite.origin,
                    color, glow: None, alpha, blur: 0.0, ghost: 0.0,
                });
            }
        };
        let shine = blend(color, Color::hex(0xffffff), 0.85);

        // Percikan saat kata mendarat
        let count = 6 + (parts.len() / 2).min(5);
        if time < 0.75 {
            let fade = 1.0 - motion::ease_in_out((time / 0.75).clamp(0.0, 1.0));
            for i in 0..count {
                let side = (i as f32 + 0.5) / count as f32 - 0.5;
                let speed = (side * 3.4 + random(self.seed + i, 21) - 0.5, -2.6 - 1.9 * random(self.seed + i, 22));
                let x = side * width * 0.9 + speed.0 * time * size;
                let y = (speed.1 * time + GRAVITY * 0.42 * time * time) * size;
                let scale = (0.45 + 0.55 * random(self.seed + i, 23)) * (0.5 + 0.5 * fade);
                put(&self.bead, x, y, (scale, scale), color, alpha * fade * wet * (time / 0.1).min(1.0));
            }
        }

        for (i, drip) in self.drips.iter().enumerate() {
            let clock = time - drip.delay;
            if clock <= 0.0 {
                continue;
            }
            let pose = pose(drip.part);
            let alpha = alpha * pose.alpha * wet;
            let x = parts[drip.part].1 - width / 2.0 + pose.x * size + drip.x * pose.scale_x;
            let top = pose.y * size + drip.y * pose.scale_y;
            let turn = (clock / drip.period) as usize;
            let phase = clock / drip.period - turn as f32;
            let full = drip.length;
            // Sisa aliran yang tertinggal sesudah tetesannya lepas
            let rest = if turn == 0 { 0.0 } else { full * 0.3 };
            let grown = (phase / GROW).min(1.0);
            // Pelan di awal, makin cepat karena makin berat
            let growing = rest + (full - rest) * grown.powf(2.2);
            let fallen = (phase - GROW).max(0.0) * drip.period;
            let length = if fallen > 0.0 {
                // Lehernya tertarik kembali seperti karet
                full * 0.3 + full * 0.7 * (-fallen * 9.0).exp() * (fallen * 14.0).cos()
            } else {
                growing
            };
            let slim = drip.thick * (1.0 - 0.25 * grown * (fallen <= 0.0) as u8 as f32);
            put(&self.neck, x, top, (slim, length.max(0.0) / (NECK * size)), color, alpha);
            // Bulatan di ujung aliran, mengembang selama memanjang
            let ready = if fallen > 0.0 { 0.5 + 0.1 * (fallen * 2.0).min(1.0) } else { 0.6 + 0.4 * grown };
            let ready = if turn == 0 && fallen <= 0.0 { ready * (clock / 0.25).min(1.0) } else { ready };
            let tip = top + length.max(0.0);
            put(&self.bead, x, tip, (ready * drip.thick, ready * drip.thick * 1.08), color, alpha);
            if fallen <= 0.0 {
                put(&self.bead, x - size * 0.02, tip - size * 0.02, (0.24 * ready, 0.24 * ready), shine, alpha * 0.8 * grown);
                continue;
            }
            let drop = |time: f32| top + full + GRAVITY * 0.5 * time * time * size;
            if fallen < FALL {
                let stretch = 1.0 + fallen * 0.9;
                put(&self.bead, x, drop(fallen), (drip.thick / stretch.sqrt(), drip.thick * stretch), color, alpha);
                put(&self.bead, x - size * 0.02, drop(fallen) - size * 0.02, (0.24, 0.24), shine, alpha * 0.8);
            } else if fallen < FALL + SPLASH {
                // Pecah menjadi butiran kecil
                let (t, fade) = (fallen - FALL, 1.0 - motion::ease_in_out((fallen - FALL) / SPLASH));
                for j in 0..5 {
                    let side = j as f32 / 2.0 - 1.0;
                    let lift = 1.5 + 0.9 * random(self.seed + i * 5 + j, 31) - side.abs() * 0.5;
                    let dx = side * (1.6 + 0.7 * random(self.seed + i * 5 + j, 32)) * t * size;
                    let dy = (-lift * t + GRAVITY * 0.4 * t * t) * size;
                    put(&self.bead, x + dx, drop(FALL) + dy, (0.55 * drip.thick, 0.55 * drip.thick), color, alpha * fade);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_word_drips_from_its_own_letters() {
        let mut fonts = Fonts::default();
        let settings = Settings { mode: Mode::Single, ..Default::default() };
        for text in ["satu", "i", "Tinggallah", "月", "♪"] {
            let word = WordView::new(&mut fonts, text, 0.0, Animation::Splash, &settings, 40.0);
            let liquid = word.liquid.as_ref().unwrap();
            for drip in &liquid.drips {
                let sprite = &word.parts[drip.part].0;
                assert!(drip.x.abs() < sprite.width as f32 && drip.y.abs() < 60.0, "{text}");
            }
            assert!(!liquid.drips.is_empty() || word.parts[0].0.width == 0, "{text}");
        }
    }
}

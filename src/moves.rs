//! Gerakan kamera: seluruh gambar, termasuk liriknya, ikut bergerak mengikuti beat dan pergantian baris.
//! `Moves` menghitung gerakannya, dan `film` menggambarnya di Windows. Di HP, rumus `film` dikerjakan
//! kartu grafis (MOTION di android/web/draw.js).
use crate::{lyrics::Line, settings::Move, stage::mix};
use std::f32::consts::TAU;

/// Letak kamera pada satu saat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Take {
    /// Titik gambar asli yang berada di tengah layar, 0 sampai 1. Di luar itu gambarnya dicerminkan.
    pub center: (f32, f32),
    pub zoom: f32,
    /// Kemiringan dalam radian.
    pub turn: f32,
}

const STILL: Take = Take { center: (0.5, 0.5), zoom: 1.0, turn: 0.0 };

impl Take {
    /// Memperbesar tanpa menggeser titik `focus` dari tempatnya, misalnya wajah.
    fn toward(focus: (f32, f32), zoom: f32) -> Take {
        let at = |focus: f32| focus + (0.5 - focus) / zoom;
        Take { center: (at(focus.0), at(focus.1)), zoom, turn: 0.0 }
    }

    fn between(self, other: Take, part: f32) -> Take {
        let mix = |a: f32, b: f32| a + (b - a) * part;
        Take { center: (mix(self.center.0, other.center.0), mix(self.center.1, other.center.1)), zoom: mix(self.zoom, other.zoom), turn: mix(self.turn, other.turn) }
    }
}

/// Satu gambar kamera yang bergerak.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    /// Kamera saat bukaannya mulai dan selesai. Kalau berbeda, gambarnya kabur karena gerakan.
    pub from: Take,
    pub to: Take,
    /// Jarak warna merah dan biru, dibanding lebar gambar.
    pub split: f32,
    /// Salinan yang lebih besar di atasnya: perbesaran dan kepekatannya.
    pub ghost: (f32, f32),
    /// Sejauh apa potongan mendatarnya bergeser, dan acakannya.
    pub slice: f32,
    pub seed: u32,
}

impl Shot {
    fn plain(take: Take) -> Shot {
        Shot { from: take, to: take, split: 0.0, ghost: (1.0, 0.0), slice: 0.0, seed: 0 }
    }

    fn is_still(&self) -> bool {
        let same = |take: Take| (take.zoom - 1.0).abs() < 0.0015 && take.turn.abs() < 0.0006 && (take.center.0 - 0.5).abs() + (take.center.1 - 0.5).abs() < 0.0008;
        same(self.from) && same(self.to) && self.split < 0.0004 && self.ghost.1 < 0.01 && self.slice < 0.001
    }
}

/// Lagu yang sedang diputar. `position` sudah termasuk geseran waktu.
pub struct Score<'a> {
    pub position: f64,
    pub playing: bool,
    pub lines: &'a [Line],
}

/// Setelah sekian detik tanpa beat dari suara, awal setiap kata yang dipakai.
const DEAF: f64 = 2.5;
/// Lama putaran dan sapuan kilat. Puncaknya tepat saat baris baru mulai.
const CUT: f64 = 0.52;

/// Sedekat apa Dorong pelan di akhir baris.
const PUSH: f32 = 0.40;

/// Bagian lebar gambar yang aman untuk lirik, supaya ujungnya tidak terpotong saat kameranya mendekat.
pub fn room(kind: Move, power: f32) -> f32 {
    if kind == Move::Push { 1.0 / (1.0 + PUSH * power) } else { 1.0 }
}

#[derive(Default)]
pub struct Moves {
    heard: Option<f64>,
    count: u32,
    hit_at: f64,
    /// Tenaga hentakan terakhir, dan nilai halusnya yang dipakai.
    force: f32,
    pulse: f32,
    /// Kemiringan dan kecepatannya untuk Goyang.
    tilt: (f32, f32),
    push: f32,
    lean: f32,
    focus: Option<(f32, f32)>,
    before: Option<f64>,
}

impl Moves {
    /// Beat dari suara lagunya, 0 sampai 1.
    pub fn hit(&mut self, strength: f32, now: f64) {
        self.heard = Some(now);
        self.strike(strength, now);
    }

    fn strike(&mut self, strength: f32, now: f64) {
        self.count = self.count.wrapping_add(1);
        self.hit_at = now;
        self.force = strength.clamp(0.0, 1.0);
    }

    /// Kamera untuk gambar berikutnya. None = diam. `power` 0 sampai 1, `focus` = letak wajah.
    pub fn step(&mut self, now: f64, delta: f32, score: &Score, kind: Move, power: f32, focus: Option<(f32, f32)>) -> Option<Shot> {
        if kind == Move::Off {
            *self = Moves::default();
            return None;
        }
        let last = self.before.replace(score.position).unwrap_or(score.position);
        if score.playing && self.heard.is_none_or(|heard| now - heard > DEAF) && now - self.hit_at > 0.28 && (0.0..0.3).contains(&(score.position - last)) {
            let begins = |time: f64| time > last && time <= score.position;
            let near = score.lines.partition_point(|line| line.time <= score.position).saturating_sub(1);
            if let Some(line) = score.lines.get(near).filter(|line| !line.text.trim().is_empty()) {
                if begins(line.time) {
                    self.strike(0.9, now);
                } else if line.words.iter().any(|word| begins(word.time)) {
                    self.strike(0.6, now);
                }
            }
        }
        let ease = |time: f32| 1.0 - (-delta / time).exp();
        // Wajah yang bergerak tidak boleh membuat kameranya tersentak
        let aim = focus.map_or((0.5, 0.42), |(x, y)| (x.clamp(0.25, 0.75), y.clamp(0.25, 0.70)));
        let focus = self.focus.get_or_insert(aim);
        focus.0 += (aim.0 - focus.0) * ease(0.35);
        focus.1 += (aim.1 - focus.1) * ease(0.35);
        let focus = *focus;
        self.force *= (-delta / 0.17).exp();
        self.pulse += (self.force - self.pulse) * ease(0.028);
        let (pulse, age) = (self.pulse, (now - self.hit_at) as f32);
        let time = now as f32;
        let side = if self.count % 2 == 0 { 1.0 } else { -1.0 };
        let shot = match kind {
            Move::Off => return None,
            Move::Punch => Shot::plain(Take { turn: 0.02 * power * pulse * side, ..Take::toward(focus, 1.0 + 0.58 * power * pulse) }),
            Move::Shake => {
                let wave = |a: f32, b: f32| (time * a).sin() * 0.6 + (time * b + 1.3).sin() * 0.4;
                let size = power * (pulse + if score.playing { 0.05 } else { 0.0 });
                let take = Take { center: (0.5 + 0.085 * size * wave(61.0, 87.0), 0.5 + 0.09 * size * wave(73.0, 53.0)), zoom: 1.0 + 0.18 * size, turn: 0.085 * size * wave(47.0, 69.0) };
                Shot { split: 0.006 * size, ..Shot::plain(take) }
            }
            Move::Swing => {
                let goal = if score.playing && age < 2.0 { 0.115 * power * side } else { 0.0 };
                // Pegas dihitung dengan langkah kecil supaya tetap stabil saat gambarnya tersendat
                let steps = (delta / 0.008).ceil().clamp(1.0, 30.0);
                for _ in 0..steps as u32 {
                    let step = (delta / steps).min(0.01);
                    self.tilt.1 += ((goal - self.tilt.0) * 190.0 - self.tilt.1 * 13.0) * step;
                    self.tilt.0 += self.tilt.1 * step;
                }
                let tilt = self.tilt.0;
                Shot::plain(Take { center: (0.5 + tilt * 0.22, 0.5), zoom: 1.0 + tilt.abs() * 0.75 + 0.10 * power * pulse, turn: tilt })
            }
            Move::Push => {
                let at = score.lines.partition_point(|line| line.time <= score.position);
                let (part, turn) = match at.checked_sub(1).and_then(|i| score.lines.get(i)) {
                    Some(line) if score.playing => {
                        let end = score.lines.get(at).map_or(line.time + 5.0, |next| next.time);
                        (((score.position - line.time) / (end - line.time).clamp(1.5, 9.0)).min(1.0) as f32, if at % 2 == 0 { 1.0 } else { -1.0 })
                    }
                    // Tanpa lirik, kameranya bernapas pelan
                    _ if score.playing => (0.5 - 0.5 * (time * 0.55).cos(), (time * 0.27).sin()),
                    _ => (0.0, 0.0),
                };
                self.push += (part - self.push) * ease(0.09);
                self.lean += (turn * part - self.lean) * ease(0.12);
                Shot::plain(Take { turn: 0.05 * power * self.lean, ..Take::toward(focus, 1.0 + PUSH * power * self.push) })
            }
            Move::Spin | Move::Whip => {
                let (part, side) = self.cut(now, score, power).unwrap_or((0.0, 1.0));
                let place = |part: f32| {
                    let part = part.clamp(0.0, 1.0);
                    // Pelan, cepat, lalu pelan lagi
                    let way = if part < 0.5 { 8.0 * part.powi(4) } else { 1.0 - 8.0 * (1.0 - part).powi(4) };
                    let bump = (part * TAU / 2.0).sin();
                    if kind == Move::Spin {
                        Take { zoom: 1.0 + 0.45 * bump, turn: way * TAU * side, ..STILL }
                    } else {
                        // Dua lebar gambar: sekali dicerminkan, lalu tepat kembali ke semula
                        Take { center: (0.5 + way * 2.0 * side, 0.5), zoom: 1.0 + 0.12 * bump, turn: 0.05 * bump * side }
                    }
                };
                let bounce = Take::toward(focus, 1.0 + 0.07 * power * pulse);
                if part <= 0.0 || part >= 1.0 { Shot::plain(bounce) } else { Shot { from: place(part - 0.035), to: place(part), ..Shot::plain(STILL) } }
            }
            Move::Glitch => {
                let size = power * pulse;
                let take = Take { center: (0.5 + 0.02 * size * side, 0.5), zoom: 1.0 + 0.09 * size, turn: 0.0 };
                Shot { split: 0.032 * size, slice: if size > 0.12 { 0.22 * size } else { 0.0 }, seed: (now * 17.0) as u32, ..Shot::plain(take) }
            }
            Move::Trail => {
                let part = (age / 0.5).clamp(0.0, 1.0);
                let ghost = if self.count == 0 { 0.0 } else { (0.35 + 0.35 * power) * (1.0 - part).powi(2) };
                Shot { ghost: (1.0 + (0.15 + 0.55 * power) * (1.0 - (1.0 - part).powi(2)), ghost), ..Shot::plain(Take::toward(focus, 1.0 + 0.12 * power * pulse)) }
            }
        };
        (!shot.is_still()).then_some(shot)
    }

    /// Putaran atau sapuan yang sedang berjalan: sampai di mana (0 sampai 1), dan arahnya.
    fn cut(&self, now: f64, score: &Score, power: f32) -> Option<(f32, f32)> {
        if !score.playing {
            return None;
        }
        // Kekuatan menentukan seberapa sering, karena putarannya sendiri selalu penuh
        let every = if power > 0.66 { 1 } else if power > 0.33 { 2 } else { 4 };
        let direction = |i: usize| if i / every % 2 == 0 { 1.0 } else { -1.0 };
        let next = score.lines.partition_point(|line| line.time <= score.position);
        for i in [next.wrapping_sub(1), next] {
            let Some(line) = score.lines.get(i) else { continue };
            let part = (score.position - line.time) / CUT + 0.5;
            let crowded = i > 0 && line.time - score.lines[i - 1].time < 1.4;
            if (0.0..1.0).contains(&part) && i % every == 0 && !crowded && !line.text.trim().is_empty() {
                return Some((part as f32, direction(i)));
            }
        }
        // Di bagian tanpa lirik, setiap delapan beat
        let quiet = [next.wrapping_sub(1), next].iter().filter_map(|i| score.lines.get(*i)).all(|line| (line.time - score.position).abs() > 6.0);
        let part = (now - self.hit_at) / CUT;
        let turn = 8 * every as u32;
        (quiet && self.count > 0 && self.count % turn == 0 && part < 1.0).then(|| (part as f32, if self.count / turn % 2 == 0 { 1.0 } else { -1.0 }))
    }
}

/// Letak piksel sumber untuk satu baris, dalam 1/65536 piksel: titik awal dan langkahnya.
#[derive(Clone, Copy)]
struct Path {
    at: (i64, i64),
    step: (i64, i64),
}

fn path(take: Take, y: f32, (width, height): (f32, f32), size: (usize, usize)) -> Path {
    let (sin, cos) = take.turn.sin_cos();
    // `size` = ukuran hasilnya, yang bisa lebih kecil dari sumbernya
    let (dx, dy) = ((0.5 - size.0 as f32 / 2.0) / size.0 as f32 * width / take.zoom, ((y + 0.5) / size.1 as f32 - 0.5) * height / take.zoom);
    let step = width / size.0 as f32 / take.zoom;
    let fixed = |v: f32| (v as f64 * 65536.0) as i64;
    Path {
        at: (fixed(take.center.0 * width + dx * cos + dy * sin - 0.5), fixed(take.center.1 * height - dx * sin + dy * cos - 0.5)),
        step: (fixed(step * cos), fixed(-step * sin)),
    }
}

/// Di luar pinggirnya, gambarnya dicerminkan, jadi tidak pernah ada bagian hitam.
#[inline(always)]
fn fold(at: i64, length: usize) -> usize {
    if (at as u64) < length as u64 {
        return at as usize;
    }
    let at = at.rem_euclid(2 * length as i64) as usize;
    if at < length { at } else { 2 * length - 1 - at }
}

struct Source<'a> {
    pixels: &'a [u32],
    width: usize,
    height: usize,
}

impl Source<'_> {
    #[inline(always)]
    fn near(&self, x: i64, y: i64) -> u32 {
        self.pixels[fold((y + 32768) >> 16, self.height) * self.width + fold((x + 32768) >> 16, self.width)]
    }

    #[inline(always)]
    fn smooth(&self, x: i64, y: i64) -> u32 {
        let (px, py, fx, fy) = (x >> 16, y >> 16, (x >> 8 & 255) as u32, (y >> 8 & 255) as u32);
        let (left, right) = (fold(px, self.width), fold(px + 1, self.width));
        let (upper, lower) = (fold(py, self.height) * self.width, fold(py + 1, self.height) * self.width);
        mix(mix(self.pixels[upper + left], self.pixels[upper + right], fx), mix(self.pixels[lower + left], self.pixels[lower + right], fx), fy)
    }
}

/// Membagi baris-baris gambarnya ke beberapa inti prosesor.
fn share(out: &mut [u32], width: usize, work: impl Fn(usize, &mut [u32]) + Sync) {
    let rows = out.len() / width;
    let hands = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    if hands == 1 || rows < 200 {
        return out.chunks_exact_mut(width).enumerate().for_each(|(y, row)| work(y, row));
    }
    let part = rows.div_ceil(hands);
    std::thread::scope(|scope| {
        for (i, part_rows) in out.chunks_mut(part * width).enumerate() {
            let work = &work;
            scope.spawn(move || part_rows.chunks_exact_mut(width).enumerate().for_each(|(y, row)| work(i * part + y, row)));
        }
    });
}

/// Acakan sederhana, 0 sampai 1.
fn noise(a: u32, b: u32) -> f32 {
    let mut v = a.wrapping_mul(0x9e3779b1) ^ b.wrapping_mul(0x85ebca77);
    v = (v ^ v >> 15).wrapping_mul(0x2c1b3c6d);
    (v ^ v >> 13) as u16 as f32 / 65536.0
}

/// Memori untuk menggambar, yang dipakai ulang di setiap gambar.
#[derive(Default)]
pub struct Reel {
    out: Vec<u32>,
    small: Vec<u32>,
}

impl Reel {
    /// Mengganti `pixels` dengan gambar yang dilihat kamera bergerak.
    pub fn film(&mut self, shot: &Shot, pixels: &mut Vec<u32>, width: usize, height: usize) {
        if width == 0 || pixels.len() != width * height {
            return;
        }
        let real = (width as f32, height as f32);
        self.out.resize(width * height, 0);
        let source = Source { pixels, width, height };
        if shot.from != shot.to {
            // Hasilnya kabur, jadi cukup dihitung di setengah ukuran lalu dibesarkan
            const SAMPLES: usize = 8;
            let size = (width.div_ceil(2), height.div_ceil(2));
            self.small.resize(size.0 * size.1, 0);
            share(&mut self.small, size.0, |y, row| {
                // Titik yang bersebelahan memakai saat yang berbeda, supaya kaburnya tidak berundak
                let mut sets: [[Path; SAMPLES]; 2] = std::array::from_fn(|side| std::array::from_fn(|i| {
                    let late = ((side + y) % 2) as f32 * 0.5;
                    let mut path = path(shot.from.between(shot.to, (i as f32 + late) / SAMPLES as f32), y as f32, real, size);
                    path.at = (path.at.0 + path.step.0 * side as i64, path.at.1 + path.step.1 * side as i64);
                    path.step = (path.step.0 * 2, path.step.1 * 2);
                    path
                }));
                for (x, out) in row.iter_mut().enumerate() {
                    let (mut even, mut odd) = (0, 0);
                    for path in &mut sets[x % 2] {
                        let pixel = source.near(path.at.0, path.at.1);
                        even += pixel & 0xff00ff;
                        odd += pixel >> 8 & 0xff;
                        path.at.0 += path.step.0;
                        path.at.1 += path.step.1;
                    }
                    *out = 0xff000000 | even / SAMPLES as u32 & 0xff00ff | (odd / SAMPLES as u32) << 8;
                }
            });
            let small = Source { pixels: &self.small, width: size.0, height: size.1 };
            let grow = |i: usize| ((i as i64) << 15) - 16384;
            share(&mut self.out, width, |y, row| row.iter_mut().enumerate().for_each(|(x, out)| *out = small.smooth(grow(x), grow(y)) | 0xff000000));
        } else {
            let split = (shot.split * real.0 * 65536.0) as i64;
            let ghost = (shot.ghost.1 * 256.0) as u32;
            let far = Take { zoom: shot.to.zoom * shot.ghost.0, ..shot.to };
            let band = (height / 22).max(1);
            share(&mut self.out, width, |y, row| {
                let mut one = path(shot.to, y as f32, real, (width, height));
                if shot.slice > 0.0 {
                    let place = (y / band) as u32;
                    if noise(place, shot.seed) > 0.62 {
                        one.at.0 += ((noise(place, shot.seed ^ 77) - 0.5) * shot.slice * real.0 * 65536.0) as i64;
                    }
                }
                let mut two = path(far, y as f32, real, (width, height));
                for out in row {
                    let mut pixel = source.smooth(one.at.0, one.at.1);
                    if split > 0 {
                        pixel = pixel & 0xff00 | source.near(one.at.0 + split, one.at.1) & 0xff0000 | source.near(one.at.0 - split, one.at.1) & 0xff;
                    }
                    if ghost > 0 {
                        pixel = mix(pixel, source.near(two.at.0, two.at.1), ghost);
                        two.at.0 += two.step.0;
                        two.at.1 += two.step.1;
                    }
                    *out = pixel | 0xff000000;
                    one.at.0 += one.step.0;
                    one.at.1 += one.step.1;
                }
            });
        }
        std::mem::swap(pixels, &mut self.out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::demo;

    fn play(kind: Move, power: f32, beats: bool, seconds: f64) -> Vec<Option<Shot>> {
        let (mut moves, lines) = (Moves::default(), demo::lines());
        (0..(seconds * 60.0) as usize).map(|i| {
            let now = i as f64 / 60.0;
            if beats && i % 30 == 0 {
                moves.hit(0.9, now);
            }
            moves.step(now, 1.0 / 60.0, &Score { position: now, playing: true, lines: &lines }, kind, power, Some((0.5, 0.4)))
        }).collect()
    }

    #[test]
    fn every_move_moves_smoothly_with_beats_and_without_them() {
        for kind in &Move::ALL[1..] {
            for beats in [true, false] {
                let shots = play(*kind, 1.0, beats, 20.0);
                assert!(shots.iter().flatten().count() > 20, "{kind:?} {beats} diam saja");
                let takes: Vec<Take> = shots.iter().map(|shot| shot.map_or(STILL, |shot| shot.to)).collect();
                for pair in takes.windows(2) {
                    assert!((pair[0].zoom - pair[1].zoom).abs() < 0.25, "{kind:?} melompat");
                    assert!(pair[1].zoom >= 1.0 && pair[1].zoom < 1.8 && pair[1].center.0.is_finite() && pair[1].turn.is_finite());
                }
            }
        }
    }

    /// cargo test --release --lib -- moves::tests::speed --ignored --nocapture
    #[test]
    #[ignore]
    fn speed() {
        for (width, height) in [(1280, 720), (1920, 1080)] {
            let (mut reel, mut pixels) = (Reel::default(), vec![0xff808080u32; width * height]);
            for kind in &Move::ALL[1..] {
                let shots: Vec<Shot> = play(*kind, 1.0, true, 10.0).into_iter().flatten().collect();
                let started = std::time::Instant::now();
                shots.iter().for_each(|shot| reel.film(shot, &mut pixels, width, height));
                println!("{width}x{height} {kind:?}: {:.1} ms", started.elapsed().as_secs_f64() * 1000.0 / shots.len() as f64);
            }
        }
    }

    #[test]
    fn it_rests_when_the_song_stops_or_it_is_off() {
        let lines = demo::lines();
        assert!(play(Move::Off, 1.0, true, 5.0).iter().all(Option::is_none));
        for kind in &Move::ALL[1..] {
            let mut moves = Moves::default();
            moves.hit(1.0, 0.0);
            let score = Score { position: 9.0, playing: false, lines: &lines };
            let last = (0..240).map(|i| moves.step(i as f64 / 60.0, 1.0 / 60.0, &score, *kind, 1.0, None)).last().unwrap();
            assert_eq!(last, None, "{kind:?}");
        }
    }

    #[test]
    fn the_picture_never_has_holes_and_a_full_turn_comes_back() {
        let (width, height) = (320, 240);
        let picture: Vec<u32> = (0..width * height).map(|i| 0xff000000 | ((i % width) as u32 * 255 / 319) << 16 | (i / width) as u32 + 10).collect();
        let mut reel = Reel::default();
        for take in [STILL, Take { turn: TAU, ..STILL }, Take { center: (2.5, 0.5), ..STILL }] {
            let mut pixels = picture.clone();
            reel.film(&Shot::plain(take), &mut pixels, width, height);
            let far = pixels.iter().zip(&picture).map(|(a, b)| (a >> 16 & 255).abs_diff(b >> 16 & 255)).max().unwrap();
            assert!(far <= 2, "{take:?} {far}");
        }
        for shot in play(Move::Spin, 1.0, false, 12.0).into_iter().flatten() {
            let mut pixels = picture.clone();
            reel.film(&shot, &mut pixels, width, height);
            assert!(pixels.len() == width * height && pixels.iter().all(|p| p >> 24 == 255 && p & 255 >= 9));
        }
    }
}

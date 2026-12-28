//! Mengenali letak orang di gambar kamera, dan mencari tempat kosong untuk lirik.
//! Semuanya dihitung di komputer ini. Gambarnya tidak disimpan atau dikirim.
pub mod face;
pub mod head;
mod net;

use crate::{motion::ease_in_out, settings::{self, Mode, Place, Settings}};
use net::Net;

/// Ukuran gambar kecil tempat orang dikenali, untuk gambar mendatar.
const WIDTH: usize = 256;
const HEIGHT: usize = 144;
/// Gambar tegak dari HP memakai model persegi, dengan pinggir kosong di kiri dan kanannya.
const TALL: usize = 256;

/// Kisi kasar untuk menata lirik.
pub const COLUMNS: usize = 32;
pub const ROWS: usize = 18;
pub type Grid = [f32; COLUMNS * ROWS];

/// Letak kepala dan badan. Semuanya dibanding lebar atau tinggi gambar (0-1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    /// Tengah kepala.
    pub head: (f32, f32),
    pub head_width: f32,
    /// Lebar badan di bagian bahu.
    pub width: f32,
}

impl Default for Body {
    /// Dipakai selama belum ada orang: seolah-olah duduk di tengah.
    fn default() -> Self {
        Body { head: (0.5, 0.36), head_width: 0.15, width: 0.4 }
    }
}

/// Mencari badan yang paling besar: potongan yang saling bersambung dari atas ke bawah.
fn find_body(mask: &[f32], (width, height): (usize, usize)) -> Option<Body> {
    let mut chains: Vec<Vec<(usize, usize, usize)>> = Vec::new(); // (baris, kiri, kanan)
    for (y, row) in mask.chunks_exact(width).enumerate() {
        let mut x = 0;
        while x < width {
            let Some(left) = row[x..].iter().position(|v| *v > 0.5).map(|i| x + i) else { break };
            let right = row[left..].iter().position(|v| *v <= 0.5).map_or(width, |i| left + i);
            x = right;
            if right - left < 4 {
                continue;
            }
            let joined = chains.iter_mut().filter(|c| c.last().is_some_and(|l| l.0 + 1 == y && l.1 < right && left < l.2)).max_by_key(|c| c.len());
            match joined {
                Some(chain) => chain.push((y, left, right)),
                None => chains.push(vec![(y, left, right)]),
            }
        }
    }
    let area = |chain: &[(usize, usize, usize)]| chain.iter().map(|(_, l, r)| r - l).sum::<usize>();
    let chain = chains.into_iter().max_by_key(|c| area(c)).filter(|c| c.len() > height / 10)?;
    // Kepala kira-kira setinggi lebarnya sendiri ditambah sedikit
    let (mut head, mut rows, mut middle) = (0usize, 0usize, 0.0);
    for (_, left, right) in &chain {
        if rows as f32 > head as f32 * 0.9 && rows > 3 {
            break;
        }
        (head, rows) = (head.max(right - left), rows + 1);
        middle += (left + right) as f32 / 2.0;
    }
    let below = chain.iter().skip(rows).take(head * 2).map(|(_, l, r)| r - l).max().unwrap_or(head);
    Some(Body {
        head: (middle / rows as f32 / width as f32, ((chain[0].0 as f32 + head as f32 * 0.62) / height as f32).min(1.0)),
        head_width: (head as f32 / width as f32).min(0.45),
        width: below.max(head) as f32 / width as f32,
    })
}

/// Mengikuti badan dengan halus, supaya liriknya tidak ikut bergetar.
#[derive(Default)]
pub struct Follow(Option<Body>);

impl Follow {
    pub fn step(&mut self, person: Option<&Person>, delta: f32) -> Body {
        let goal = person.and_then(|person| person.body).unwrap_or_default();
        let body = self.0.get_or_insert(goal);
        let move_to = |value: &mut f32, goal: f32, time: f32| *value += (goal - *value) * (1.0 - (-delta / time).exp());
        move_to(&mut body.head.0, goal.head.0, 0.14);
        move_to(&mut body.head.1, goal.head.1, 0.18);
        move_to(&mut body.head_width, goal.head_width, 0.4);
        move_to(&mut body.width, goal.width, 0.4);
        *body
    }
}

/// Letak orang di satu gambar kamera.
pub struct Person {
    /// Tepi halus: tutupan = a * terang + b. Mengikuti tepi rambut dan bahu di gambar aslinya.
    a: Vec<f32>,
    b: Vec<f32>,
    /// Seberapa penuh setiap kotak kisi ditempati orang (0-1).
    /// Ukuran peta `a` dan `b`.
    map: (usize, usize),
    pub grid: Grid,
    pub found: bool,
    pub body: Option<Body>,
}

pub struct Detector {
    net: Net,
    tall: bool,
    /// Bagian masukan yang berisi gambar kamera.
    size: (usize, usize),
    input: Vec<f32>,
    /// Hasil sebelumnya, supaya tepinya tidak bergetar.
    past: Vec<f32>,
}

/// Terang satu piksel 0xAARRGGBB, bernilai 0-1.
#[inline(always)]
fn light(pixel: u32) -> f32 {
    ((pixel >> 16 & 255) * 77 + (pixel >> 8 & 255) * 150 + (pixel & 255) * 29) as f32 / 65280.0
}

impl Default for Detector {
    fn default() -> Self {
        Detector::new(false)
    }
}

impl Detector {
    fn new(tall: bool) -> Detector {
        let net = if tall { Net::new(include_bytes!("../../assets/models/person-tall.bin")) } else { Net::new(include_bytes!("../../assets/models/person.bin")) };
        Detector { net, tall, size: (0, 0), input: Vec::new(), past: Vec::new() }
    }

    pub fn look(&mut self, pixels: &[u32], width: usize, height: usize) -> Person {
        let tall = height > width;
        if self.tall != tall {
            *self = Detector::new(tall);
        }
        let (line, lines) = if tall { (TALL, TALL) } else { (WIDTH, HEIGHT) };
        let size = if tall { ((TALL * width / height).max(COLUMNS), TALL) } else { (WIDTH, HEIGHT) };
        if self.size != size {
            (self.size, self.past) = (size, Vec::new());
            self.input = vec![0.0; line * lines * 3];
        }
        let left = (line - size.0) / 2;
        // Setiap titik adalah rata-rata beberapa piksel, supaya bintik kamera tidak mengganggu
        let mut lights = vec![0.0; size.0 * size.1];
        for y in 0..size.1 {
            for x in 0..size.0 {
                let mut sum = [0u32; 3];
                for (dy, dx) in [(1, 1), (1, 3), (3, 1), (3, 3)] {
                    let pixel = pixels[((y * 4 + dy) * height / (size.1 * 4)) * width + (x * 4 + dx) * width / (size.0 * 4)];
                    for (sum, shift) in sum.iter_mut().zip([16, 8, 0]) {
                        *sum += pixel >> shift & 255;
                    }
                }
                let color = sum.map(|v| v as f32 / 1020.0);
                let i = y * line + left + x;
                self.input[i * 3..i * 3 + 3].copy_from_slice(&color);
                lights[y * size.0 + x] = (color[0] * 77.0 + color[1] * 150.0 + color[2] * 29.0) / 256.0;
            }
        }
        self.net.run(&self.input);
        let fresh = self.net.output(0).chunks_exact(line).flat_map(|row| &row[left..left + size.0]);
        if self.past.is_empty() {
            self.past = fresh.copied().collect();
        } else {
            for (past, now) in self.past.iter_mut().zip(fresh) {
                // Yang sudah pasti langsung dipakai, yang ragu-ragu berubah pelan
                let sure = (now - 0.5).abs() * 2.0;
                *past += (now - *past) * (0.35 + 0.65 * sure);
            }
        }
        Person::new(&self.past, &lights, size)
    }
}

/// Rata-rata di sekitar setiap titik.
fn blur(values: &[f32], (width, height): (usize, usize)) -> Vec<f32> {
    const REACH: usize = 3;
    let pass = |values: &[f32], length: usize, count: usize, at: &dyn Fn(usize, usize) -> usize| {
        let mut out = vec![0.0; values.len()];
        for line in 0..count {
            let mut sum: f32 = (0..REACH).map(|i| values[at(line, i)]).sum();
            for i in 0..length {
                if i + REACH < length {
                    sum += values[at(line, i + REACH)];
                }
                if i > REACH {
                    sum -= values[at(line, i - REACH - 1)];
                }
                out[at(line, i)] = sum / ((i + REACH).min(length - 1) + 1 - i.saturating_sub(REACH)) as f32;
            }
        }
        out
    };
    let across = pass(values, width, height, &|line, i| line * width + i);
    pass(&across, height, width, &|line, i| i * width + line)
}

/// Kisi kasar, apakah ada orang, dan letak badannya.
fn measure(mask: &[f32], (width, height): (usize, usize)) -> (Grid, bool, Option<Body>) {
    let mut grid = [0.0; COLUMNS * ROWS];
    let part = (COLUMNS * ROWS) as f32 / (width * height) as f32;
    for (i, v) in mask.iter().enumerate() {
        grid[i / width * ROWS / height * COLUMNS + i % width * COLUMNS / width] += v * part;
    }
    let found = grid.iter().filter(|v| **v > 0.5).count() >= COLUMNS * ROWS / 60;
    (grid, found, find_body(mask, (width, height)).filter(|_| found))
}

impl Person {
    /// Penyaring terpandu (He dkk.): mencari hubungan antara terang gambar dan letak orang.
    fn new(mask: &[f32], lights: &[f32], map: (usize, usize)) -> Person {
        let blur = |values: &[f32]| blur(values, map);
        // Titik ragu-ragu dipertegas, supaya benda di belakang tidak ikut samar-samar terbaca
        let mask: Vec<f32> = mask.iter().map(|v| ease_in_out((v - 0.25) / 0.55)).collect();
        let product = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| a * b).collect::<Vec<f32>>();
        let (mean_light, mean_mask) = (blur(lights), blur(&mask));
        let (both, square) = (blur(&product(lights, &mask)), blur(&product(lights, lights)));
        let mut a = vec![0.0; mask.len()];
        let mut b = vec![0.0; mask.len()];
        for i in 0..mask.len() {
            let spread = square[i] - mean_light[i] * mean_light[i];
            a[i] = (both[i] - mean_light[i] * mean_mask[i]) / (spread + 0.002);
            b[i] = mean_mask[i] - a[i] * mean_light[i];
        }
        let (grid, found, body) = measure(&mask, map);
        Person { a: blur(&a), b: blur(&b), map, grid, found, body }
    }

    /// Letak orang dari tutupan yang sudah jadi (0-255 untuk setiap piksel).
    pub fn from_cover(cover: &[u8], (width, height): (usize, usize)) -> Person {
        let mask: Vec<f32> = (0..WIDTH * HEIGHT).map(|i| {
            let sum: usize = [(1, 1), (1, 3), (3, 1), (3, 3)].iter().map(|(dy, dx)| {
                cover[((i / WIDTH * 4 + dy) * height / (HEIGHT * 4)) * width + (i % WIDTH * 4 + dx) * width / (WIDTH * 4)] as usize
            }).sum();
            sum as f32 / 1020.0
        }).collect();
        let (grid, found, body) = measure(&mask, (WIDTH, HEIGHT));
        Person::known(grid, found, body)
    }

    /// Orang yang letaknya sudah diukur di tempat lain.
    pub fn known(grid: Grid, found: bool, body: Option<Body>) -> Person {
        Person { a: Vec::new(), b: Vec::new(), map: (0, 0), grid, found, body }
    }

    /// Peta tepi halusnya: ukuran, `a`, dan `b`. Dipakai kartu grafis di versi Android.
    pub fn edges(&self) -> ((usize, usize), &[f32], &[f32]) {
        (self.map, &self.a, &self.b)
    }

    /// Seberapa tertutup orang setiap piksel gambar (0-255). Peta kasarnya dilepas sesudahnya.
    pub fn take_cover(&mut self, pixels: &[u32], size: (usize, usize), out: &mut Vec<u8>) {
        out.clear();
        let mut line = Vec::new();
        for (y, row) in pixels.chunks_exact(size.0).enumerate() {
            self.cover(row, 0, y, size, &mut line);
            out.extend(line.iter().map(|v| (*v).min(255) as u8));
        }
        (self.a, self.b) = (Vec::new(), Vec::new());
    }

    /// Satu baris (0-256). `pixels` = potongan baris gambar kamera, mulai dari kolom `x`.
    fn cover(&self, pixels: &[u32], x: usize, y: usize, size: (usize, usize), out: &mut Vec<u16>) {
        #[cfg(target_arch = "x86_64")]
        if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
            // Aman: kemampuan prosesornya baru saja diperiksa
            return unsafe { self.cover_fast(pixels, x, y, size, out) };
        }
        self.cover_any(pixels, x, y, size, out);
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn cover_fast(&self, pixels: &[u32], x: usize, y: usize, size: (usize, usize), out: &mut Vec<u16>) {
        self.cover_any(pixels, x, y, size, out);
    }

    #[inline(always)]
    fn cover_any(&self, pixels: &[u32], x: usize, y: usize, size: (usize, usize), out: &mut Vec<u16>) {
        let (width, height) = self.map;
        let at = ((y as f32 + 0.5) * height as f32 / size.1 as f32 - 0.5).clamp(0.0, height as f32 - 1.001);
        let (row, fy) = (at as usize * width, at.fract());
        // Peta untuk baris ini saja
        let mix = |map: &[f32]| -> [f32; WIDTH] { std::array::from_fn(|i| if i < width { map[row + i] + (map[row + width + i] - map[row + i]) * fy } else { 0.0 }) };
        let (a, b) = (mix(&self.a), mix(&self.b));
        let step = width as f32 / size.0 as f32;
        let start = (x as f32 + 0.5) * step - 0.5;
        out.clear();
        out.resize(pixels.len(), 0);
        let mut i = 0;
        while i < pixels.len() {
            // Semua piksel di antara dua titik peta dihitung sekaligus
            let column = (start + i as f32 * step).max(0.0) as usize;
            let next = ((((column + 1) as f32 - start) / step).ceil() as usize).clamp(i + 1, pixels.len());
            let column = column.min(width - 2);
            let (a0, b0, da, db) = (a[column], b[column], a[column + 1] - a[column], b[column + 1] - b[column]);
            // Jauh dari orang: hasilnya pasti nol
            if a0.abs() + da.abs() + b0.max(b0 + db) < 0.08 {
                i = next;
                continue;
            }
            for (k, (out, pixel)) in out[i..next].iter_mut().zip(&pixels[i..next]).enumerate() {
                let part = (start + (i + k) as f32 * step - column as f32).clamp(0.0, 1.0);
                let value = (a0 + da * part) * light(*pixel) + b0 + db * part;
                *out = ((value - 0.08) * 1.19 * 256.0).clamp(0.0, 256.0) as u16;
            }
            i = next;
        }
    }
}

/// Kotak di gambar. Letak dan ukurannya 0-1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Room {
    fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// Nilai kotak ini untuk menaruh lirik. Lebar lebih penting daripada tinggi.
    fn score(&self) -> f32 {
        let (x, y) = self.center();
        let far = (x - 0.5).abs() * 0.12 + (y - 0.5).abs() * 0.2;
        self.w.min(0.62) * (self.h.min(0.5) / 0.5).sqrt() - far * 0.2
    }

    /// Bagian kotak yang ditempati orang.
    fn taken(&self, grid: &Grid) -> f32 {
        covered(grid, self.x, self.y, self.w, self.h)
    }
}

/// Rata-rata isi kisi di dalam sebuah kotak (0-1).
pub fn covered(grid: &Grid, x: f32, y: f32, w: f32, h: f32) -> f32 {
    let range = |start: f32, length: f32, count: usize| {
        let first = (start * count as f32).floor().clamp(0.0, count as f32 - 1.0) as usize;
        let last = ((start + length) * count as f32).ceil().clamp(0.0, count as f32) as usize;
        first..last.max(first + 1)
    };
    let (rows, columns) = (range(y, h, ROWS), range(x, w, COLUMNS));
    let count = rows.len() * columns.len();
    rows.map(|r| grid[r * COLUMNS + columns.start..r * COLUMNS + columns.end].iter().sum::<f32>()).sum::<f32>() / count as f32
}

/// Kotak kosong terbaik di sekitar orang.
fn best_room(grid: &Grid) -> Option<Room> {
    let mut best: Option<(f32, Room)> = None;
    // Tinggi ruang kosong di atas setiap kolom, dihitung baris demi baris
    let mut free = [0usize; COLUMNS];
    for row in 0..ROWS {
        for (column, free) in free.iter_mut().enumerate() {
            *free = if grid[row * COLUMNS + column] < 0.12 { *free + 1 } else { 0 };
        }
        for left in 0..COLUMNS {
            let mut height = ROWS;
            for right in left..COLUMNS {
                height = height.min(free[right]);
                if height == 0 {
                    break;
                }
                if right - left < 5 || height < 3 {
                    continue;
                }
                let room = Room {
                    x: left as f32 / COLUMNS as f32,
                    y: (row + 1 - height) as f32 / ROWS as f32,
                    w: (right + 1 - left) as f32 / COLUMNS as f32,
                    h: height as f32 / ROWS as f32,
                };
                let score = room.score();
                if best.is_none_or(|(old, _)| score > old) {
                    best = Some((score, room));
                }
            }
        }
    }
    best.map(|(_, room)| room)
}

/// Tempat untuk lirik yang mengintip dari belakang orang: setinggi kepala, karena di sana
/// badannya paling ramping. Mode satu kata digeser ke samping supaya tidak tertutup semua.
fn behind_room(grid: &Grid, single: bool) -> Option<Room> {
    let row = |r: usize| {
        let row = &grid[r * COLUMNS..(r + 1) * COLUMNS];
        let first = row.iter().position(|v| *v > 0.5)?;
        Some((first, row.iter().rposition(|v| *v > 0.5).unwrap() + 1))
    };
    let top = (0..ROWS).find(|r| row(*r).is_some())?;
    let head = (top + 2).clamp(3, ROWS - 5);
    let (left, right) = row(head)?;
    let mut x = 0.5;
    if single {
        let (left, right) = (left as f32 / COLUMNS as f32, right as f32 / COLUMNS as f32);
        x = if 1.0 - right >= left { (right + 0.1).min(0.85) } else { (left - 0.1).max(0.15) };
    }
    Some(Room { x: x - 0.45, y: (head as f32 + 0.5) / ROWS as f32 - 0.15, w: 0.9, h: 0.3 })
}

/// Menjaga tempat lirik tetap tenang: pindah hanya jika memang perlu, dan dengan halus.
#[derive(Default)]
pub struct Seat {
    room: Option<Room>,
    /// Sejak kapan tempat yang sekarang terasa kurang cocok.
    unhappy: Option<f64>,
    behind: bool,
    /// Letak tengah lirik sekarang.
    center: Option<(f32, f32)>,
}

/// Harus kurang cocok selama ini dulu sebelum lirik berpindah.
const PATIENCE: f64 = 0.7;

impl Seat {
    /// Mengubah letak dan lebar lirik menurut pilihan pengguna dan letak orangnya.
    /// Mode Menyebar menata sendiri setiap potongannya, jadi tidak diubah di sini.
    pub fn arrange(&mut self, person: Option<&Person>, now: f64, delta: f32, settings: &mut Settings, screen: (f32, f32), scale: f32) {
        let behind = settings.person == settings::Person::Behind;
        let person = person.filter(|person| person.found && settings.effect == settings::Effect::Off && settings.mode != Mode::Scatter && settings.person != settings::Person::Front);
        let wanted = person.and_then(|person| if behind { behind_room(&person.grid, settings.mode == Mode::Single) } else { best_room(&person.grid) });
        if std::mem::replace(&mut self.behind, behind) != behind {
            (self.room, self.unhappy) = (wanted, None); // Pilihannya baru diganti
        }
        let content = match (self.room, wanted) {
            (Some(room), Some(best)) if behind => (room.x - best.x).abs() < 0.07 && (room.y - best.y).abs() < 0.08,
            (None, None) => true,
            (Some(room), Some(best)) => person.is_some_and(|p| room.taken(&p.grid) < 0.1) && best.score() < room.score() * 1.35 + 0.05,
            _ => false,
        };
        if content {
            self.unhappy = None;
        } else if now - *self.unhappy.get_or_insert(now) > PATIENCE {
            (self.room, self.unhappy) = (wanted, None);
        }
        let Some(room) = self.room else {
            self.center = None;
            return;
        };
        let goal = room.center();
        let center = self.center.get_or_insert(goal);
        let step = 1.0 - (-delta / 0.25).exp();
        center.0 += (goal.0 - center.0) * step;
        center.1 += (goal.1 - center.1) * step;
        settings.position = Place::Center;
        // Kelipatan 5, karena mengubah lebar berarti menyusun ulang barisnya
        settings.width = (room.w * 18.0).floor().max(4.0) * 5.0;
        settings.offset_x = (center.0 - 0.5) * screen.0 / scale;
        settings.offset_y = (center.1 - 0.5) * screen.1 / scale;
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Orang yang menempati kolom dan baris tertentu.
    pub fn someone(columns: std::ops::Range<usize>, top: usize) -> Person {
        let mut mask = vec![0.0; WIDTH * HEIGHT];
        for (i, v) in mask.iter_mut().enumerate() {
            let (x, y) = (i % WIDTH / (WIDTH / COLUMNS), i / WIDTH / (HEIGHT / ROWS));
            *v = if columns.contains(&x) && y >= top { 1.0 } else { 0.0 };
        }
        Person::new(&mask, &vec![0.5; WIDTH * HEIGHT], (WIDTH, HEIGHT))
    }

    #[test]
    fn lyrics_go_to_the_emptier_side() {
        let left = best_room(&someone(4..14, 3).grid).unwrap();
        assert!(left.x >= 13.0 / 32.0, "{left:?}");
        let right = best_room(&someone(18..28, 3).grid).unwrap();
        assert!(right.x + right.w <= 19.0 / 32.0, "{right:?}");
        assert!(best_room(&someone(0..32, 0).grid).is_none());
        // Kepala rendah: ruang lebar di atasnya lebih baik daripada sisi yang sempit
        let above = best_room(&someone(6..26, 9).grid).unwrap();
        assert!(above.y + above.h <= 9.5 / 18.0 && above.w > 0.6, "{above:?}");
    }

    #[test]
    fn seat_ignores_a_short_move_and_then_glides() {
        let (mut seat, screen) = (Seat::default(), (1280.0, 720.0));
        let mut place = |person: &Person, from: f64, seconds: f64| {
            let mut settings = Settings { mode: Mode::Single, ..Default::default() };
            let mut last: Option<f32> = None;
            for i in 0..(seconds * 60.0) as i32 {
                settings = Settings { mode: Mode::Single, ..Default::default() };
                seat.arrange(Some(person), from + i as f64 / 60.0, 1.0 / 60.0, &mut settings, screen, 1.0);
                if let Some(last) = last.filter(|last| *last != 0.0) {
                    assert!((settings.offset_x - last).abs() < 60.0, "melompat dari {last} ke {}", settings.offset_x);
                }
                last = Some(settings.offset_x);
            }
            settings.offset_x
        };
        let (left, right) = (someone(2..12, 2), someone(20..30, 2));
        assert!(place(&left, 0.0, 2.0) > 100.0);
        assert!(place(&right, 2.0, 0.4) > 100.0); // Hanya lewat sebentar
        assert!(place(&left, 2.4, 0.4) > 100.0);
        assert!(place(&right, 2.8, 3.0) < -100.0);
    }

    #[test]
    fn body_is_found_and_followed_smoothly() {
        // Kepala selebar 4 kotak di atas badan selebar 12 kotak, dan orang lain yang lebih kecil
        let mut mask = vec![0.0; WIDTH * HEIGHT];
        for (i, v) in mask.iter_mut().enumerate() {
            let (x, y) = (i % WIDTH / 8, i / WIDTH / 8);
            *v = (((8..12).contains(&x) && (4..8).contains(&y)) || ((4..16).contains(&x) && y >= 8) || ((24..27).contains(&x) && y >= 6)) as u8 as f32;
        }
        let person = Person::new(&mask, &vec![0.5; WIDTH * HEIGHT], (WIDTH, HEIGHT));
        let body = person.body.unwrap();
        assert!((body.head.0 - 10.0 / 32.0).abs() < 0.01 && (body.head_width - 4.0 / 32.0).abs() < 0.02 && (body.width - 12.0 / 32.0).abs() < 0.02, "{body:?}");
        let mut follow = Follow::default();
        let mut last = follow.step(None, 0.016).head.0;
        for _ in 0..120 {
            let now = follow.step(Some(&person), 0.016).head.0;
            assert!((now - last).abs() < 0.03);
            last = now;
        }
        assert!((last - body.head.0).abs() < 0.01);
    }

    #[test]
    fn cover_follows_the_person() {
        let person = someone(8..16, 0);
        let (row, mut out) = (vec![0xff808080; 1280], Vec::new());
        person.cover(&row, 0, 360, (1280, 720), &mut out);
        assert!(out[480] > 240 && out[100] < 10 && out[1000] < 10);
        assert!(person.found && !someone(0..1, 17).found);
    }

    /// Bentuk acak dan ukuran jendela yang aneh tidak boleh menghentikan aplikasi.
    #[test]
    fn nothing_breaks_with_strange_shapes() {
        let mut seed = 7u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1 << 24) as f32
        };
        for round in 0..60 {
            let mut mask = vec![if round == 0 { 1.0 } else { 0.0 }; WIDTH * HEIGHT];
            for _ in 0..round % 7 {
                let (x, y, w, h) = (next() * 256.0, next() * 144.0, next() * 200.0, next() * 140.0);
                for (i, v) in mask.iter_mut().enumerate() {
                    let (px, py) = ((i % WIDTH) as f32, (i / WIDTH) as f32);
                    if px >= x && px < x + w && py >= y && py < y + h { *v = 1.0; }
                }
            }
            let person = Person::new(&mask, &vec![next(); WIDTH * HEIGHT], (WIDTH, HEIGHT));
            for size in [(64, 64), (101, 57), (257, 145), (533, 300), (1920, 1080)] {
                let mut out = Vec::new();
                for y in [0, size.1 / 2, size.1 - 1] {
                    for x in [0, size.0 / 3, size.0 - 1] {
                        let row = vec![0xff123456; size.0 - x];
                        person.cover(&row, x, y, size, &mut out);
                        assert_eq!(out.len(), row.len());
                    }
                }
            }
            for mode in Mode::ALL {
                for place in settings::Person::ALL {
                    let (mut seat, mut follow) = (Seat::default(), Follow::default());
                    for i in 0..80 {
                        let mut settings = Settings { mode: *mode, person: *place, ..Default::default() };
                        seat.arrange(Some(&person), i as f64 * 0.05, 0.05, &mut settings, (533.0, 300.0), 0.375);
                        assert!(settings.width >= 20.0 && settings.offset_x.is_finite());
                        let body = follow.step(Some(&person), 0.05);
                        assert!(body.head.0.is_finite() && body.head_width > 0.0);
                    }
                }
            }
        }
    }
}

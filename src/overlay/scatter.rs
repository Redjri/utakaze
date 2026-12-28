//! Mode Menyebar: potongan lirik kecil melayang di sekitar tengah layar dengan kedalaman 3D.
use super::*;
use crate::person::covered;

const PERSPECTIVE: f32 = 900.0;
const DRIFT: f32 = 70.0;
const CANDIDATES: usize = 40;
/// Lama fade out dibanding durasi animasi masuk.
const LEAVE_FACTOR: f64 = 1.9;

struct Part {
    words: std::ops::Range<usize>,
    line: usize,
    start: f64,
    end: f64,
}

struct Chunk {
    words: Vec<WordView>,
    style: Animation,
    size: f32,
    width: f32,
    height: f32,
    x: f32,
    y: f32,
    depth: f32,
    turn: f32,
    tilt: f32,
    sideways: f32,
    upward: f32,
    sway: f64,
    born: f64,
    life: f64,
    leaving: Option<f64>,
}

#[derive(Default)]
pub struct Scatter {
    parts: Option<Vec<Part>>,
    visible: Vec<(usize, Chunk)>,
    last: Option<(f32, f32)>,
}

fn split(lines: &[Line], settings: &Settings, lead: f64) -> Vec<Part> {
    let mut parts = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let total = line.words.len();
        // Dibagi rata supaya tidak ada satu kata yang tercecer di akhir baris
        let count = if total == 0 { 0 } else { (total as f32 / settings.words_per_group).round().max(1.0) as usize };
        let cut = |i: usize| (i * total + count / 2) / count;
        for i in 0..count {
            let words = cut(i)..cut(i + 1);
            if words.is_empty() {
                continue;
            }
            let next = line.words.get(words.end).map(|w| w.time).or(lines.get(index + 1).map(|l| l.time)).unwrap_or(f64::MAX);
            let sung = next.min(line.words[words.end - 1].time + 1.2);
            parts.push(Part { start: line.words[words.start].time - lead, end: sung + settings.hold as f64, words, line: index });
        }
    }
    parts
}

impl Scatter {
    pub fn draw(&mut self, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let duration = frame.settings.duration as f64 / 1000.0;
        let lead = motion::enter_lead(duration);
        let parts = self.parts.take().unwrap_or_else(|| split(&song.lines, frame.settings, lead));

        for (index, part) in parts.iter().enumerate() {
            let active = (part.start..part.end).contains(&frame.position);
            let known = self.visible.iter_mut().find(|(i, chunk)| *i == index && chunk.leaving.is_none());
            match (active, known) {
                (true, None) => {
                    let chunk = self.create(index, part, song, frame, duration, fonts);
                    self.visible.push((index, chunk));
                }
                (false, Some((_, chunk))) => chunk.leaving = Some(frame.now),
                _ => {}
            }
        }
        self.parts = Some(parts);

        let leave = duration * LEAVE_FACTOR;
        self.visible.retain(|(_, c)| c.leaving.is_none_or(|start| frame.now - start < leave * (0.75 + 0.08 * c.words.len() as f64)));

        // Hanya kata terakhir yang sudah dinyanyikan yang menyala
        let current = self
            .visible
            .iter()
            .filter(|(_, c)| c.leaving.is_none())
            .flat_map(|(_, c)| c.words.iter().map(|w| w.time))
            .filter(|time| frame.position >= time - motion::HIGHLIGHT_LEAD)
            .fold(f64::MIN, f64::max);

        for (index, chunk) in &mut self.visible {
            for word in &mut chunk.words {
                if chunk.leaving.is_none() {
                    let shown = frame.position >= word.time - lead;
                    word.shown = if shown { word.shown.or(Some(frame.now)) } else { None };
                }
                word.strike(frame, true);
                let lit = chunk.leaving.is_none() && word.time == current;
                word.heat = motion::heat(word.heat, lit, frame.delta);
            }
            let mut draws = Vec::new();
            chunk.draw(&mut draws, frame, camera, duration, leave);
            let key = *index as u64 * 2 + chunk.leaving.is_some() as u64;
            publish(1000 + key, &draws, canvas, frame, sink);
        }
    }

    fn create(&mut self, index: usize, part: &Part, song: &Song, frame: &Frame, duration: f64, fonts: &mut Fonts) -> Chunk {
        let settings = frame.settings;
        // Gaya Acak: setiap potongan memilih animasinya sendiri
        let style = match settings.animation {
            Animation::Random => motion::RANDOM[(random(index, 4) * motion::RANDOM.len() as f32) as usize],
            other => other,
        };
        let size = settings.font_size * frame.scale * (1.0 + random(index, 1) * 0.45);
        let mut words: Vec<WordView> = song.lines[part.line].words[part.words.clone()]
            .iter()
            .map(|w| WordView::new(fonts, &w.text, w.time, style, settings, size))
            .collect();
        if part.words.end == song.lines[part.line].words.len() {
            words.last_mut().unwrap().last = true;
        }
        let width = words.iter().map(|w| w.width).sum::<f32>() + size * 0.28 * (words.len() - 1) as f32;
        let height = size * 1.2;
        let (x, y) = self.find_place(index, width, height, frame);
        self.last = Some((x, y));
        let sideways = (x / frame.screen.0 - 0.5) * 2.0; // -1 kiri, 1 kanan
        let upward = (y / frame.screen.1 - 0.5) * 2.0;
        Chunk {
            words, style, size, width, height, x, y, sideways, upward,
            depth: -110.0 + random(index, 2) * 200.0,
            turn: (sideways * -38.0).to_radians(), // Menghadap ke tengah, mengelilingi pengguna
            tilt: ((random(index, 3) - 0.5) * 8.0).to_radians(),
            sway: random(index, 5) as f64 * 11.0,
            born: frame.now,
            life: part.end - part.start + duration * LEAVE_FACTOR,
            leaving: None,
        }
    }

    /// Mencoba banyak titik, lalu memilih yang tidak bertabrakan dan tidak terlalu jauh
    /// dari potongan sebelumnya supaya lirik tetap mudah diikuti mata.
    fn find_place(&self, index: usize, width: f32, height: f32, frame: &Frame) -> (f32, f32) {
        // Di sekitar orang, ruang kosongnya ada di pinggir gambar
        let spread = if frame.avoid.is_some() { frame.settings.spread.max(94.0) } else { frame.settings.spread } / 100.0;
        let area = (frame.screen.0 * spread, frame.screen.1 * spread);
        let padding = (height * 0.6).max(14.0 * frame.scale);
        let mut best = (f32::MAX, 0.0, 0.0);
        for i in 0..CANDIDATES {
            let angle = random(index, 10 + i * 2) * std::f32::consts::TAU;
            let radius = 0.25 + 0.75 * random(index, 11 + i * 2).sqrt();
            let x = frame.screen.0 / 2.0 + angle.cos() * radius * ((area.0 - width) / 2.0).max(0.0);
            let y = frame.screen.1 / 2.0 + angle.sin() * radius * ((area.1 - height) / 2.0).max(0.0);
            let mut penalty = 0.0;
            for (_, other) in &self.visible {
                let overlap_x = (width + other.width) / 2.0 + padding - (x - other.x).abs();
                let overlap_y = (height + other.height) / 2.0 + padding - (y - other.y).abs();
                if overlap_x > 0.0 && overlap_y > 0.0 {
                    penalty += 1000.0 + overlap_x * overlap_y;
                }
            }
            if let Some(grid) = frame.avoid {
                let (w, h) = (width * 1.3 / frame.screen.0, height * 1.3 / frame.screen.1);
                penalty += 6000.0 * covered(grid, x / frame.screen.0 - w / 2.0, y / frame.screen.1 - h / 2.0, w, h);
            }
            if let Some(last) = self.last {
                penalty += ((x - last.0).hypot(y - last.1) - area.1 * 0.4).abs();
            }
            if penalty < best.0 {
                best = (penalty, x, y);
            }
        }
        (best.1, best.2)
    }
}

impl Chunk {
    fn draw<'a>(&'a self, out: &mut Vec<Draw<'a>>, frame: &Frame, camera: &Camera, duration: f64, leave: f64) {
        let age = frame.now - self.born;
        // "Drift" bergerak lurus selama hidupnya, "sway" mengayun pelan. Jadi saat animasi
        // masuk selesai, gerakannya tidak pernah berhenti mendadak.
        let life = progress_unclamped(age, self.life);
        let length = self.sideways.hypot(self.upward).max(0.001);
        let drift = (life - 0.4) * DRIFT * frame.scale;
        let sway = ((frame.now + self.sway) * std::f64::consts::PI / 5.5).cos() as f32;
        let gone = self.leaving.map_or(0.0, |start| motion::bezier(0.45, 0.0, 0.75, 0.6, motion::progress(frame.now - start, leave)));
        let center_x = self.x + self.sideways / length * drift + self.sideways * 90.0 * frame.scale * gone;
        let center_y = self.y + self.upward / length * drift * 0.6 + self.upward * 60.0 * frame.scale * gone + sway * 5.0 * frame.scale;
        let grow = 0.97 + 0.1 * life;
        let angle = self.tilt + sway * 0.9_f32.to_radians();
        let depth = self.depth + 90.0 * gone;
        let (sin_turn, cos_turn) = self.turn.sin_cos();
        let (sin, cos) = angle.sin_cos();
        let focal = PERSPECTIVE * frame.scale;
        let middle = (frame.screen.0 / 2.0, frame.screen.1 / 2.0);

        let mut left = -self.width / 2.0;
        for (i, word) in self.words.iter().enumerate() {
            let offset = left + word.width / 2.0;
            left += word.width + self.size * 0.28;
            let Some(shown) = word.shown else { continue };
            let place = |dx: f32, dy: f32| {
                let (dx, dy) = ((offset + dx) * grow, dy * grow);
                let (x, y) = (dx * cos - dy * sin, dx * sin + dy * cos);
                // Putar mengelilingi sumbu tegak, lalu proyeksikan seperti kamera
                let z = depth * frame.scale - x * sin_turn;
                let near = focal / (focal - z);
                let (x, y) = camera.point(middle.0 + (center_x + x * cos_turn - middle.0) * near, middle.1 + (center_y + y - middle.1) * near);
                let scale = near * grow * camera.zoom;
                Spot { x, y, scale_x: scale * cos_turn, scale_y: scale, angle: angle + camera.angle }
            };
            let pose = |letter: usize| {
                let mut pose = motion::enter(self.style, frame.now - shown, duration, letter);
                if let Some(start) = self.leaving {
                    let go = motion::leaving(self.style);
                    go(&mut pose, frame.now - start - i as f64 * leave * 0.08, leave * 0.75);
                }
                pose
            };
            word.draw(out, self.size, place, pose, frame, 1.0);
        }
    }
}

fn progress_unclamped(time: f64, duration: f64) -> f32 {
    (time / duration.max(0.001)).clamp(0.0, 1.5) as f32
}

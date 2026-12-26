//! Mode Per kata: satu kata di tengah layar, berganti tepat saat kata berikutnya dinyanyikan.
use super::*;

/// Kata yang lebih singkat dari ini digabung dengan kata sesudahnya, supaya sempat terbaca.
const SHORTEST: f64 = 0.17;
/// Kata tidak bertahan lebih lama dari ini kalau sesudahnya ada jeda panjang.
const LONGEST: f64 = 2.5;

#[derive(Debug, PartialEq)]
struct Part {
    text: String,
    time: f64,
    /// Mulai muncul, sedikit sebelum dinyanyikan.
    start: f64,
    end: f64,
    /// Kata terakhir di barisnya.
    last: bool,
}

struct Shown {
    key: u64,
    index: usize,
    word: WordView,
    style: Animation,
    size: f32,
    born: f64,
    /// Lama animasi masuk. Lebih cepat untuk kata yang cepat berganti.
    enter: f64,
    /// Mulai pergi, dan lamanya.
    leaving: Option<(f64, f64)>,
}

#[derive(Default)]
pub struct Single {
    parts: Option<Vec<Part>>,
    shown: Vec<Shown>,
    count: u64,
}

fn enter_time(settings: &Settings, room: f64) -> f64 {
    (settings.duration as f64 / 1000.0 * 0.5).min(room * 0.8).max(0.14)
}

fn split(lines: &[Line], settings: &Settings) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    for line in lines {
        let mut fresh = true; // Kata tidak pernah digabung dengan baris sebelumnya
        for word in line.words.iter().filter(|w| !w.text.trim().is_empty()) {
            match parts.last_mut().filter(|part| !fresh && word.time - part.time < SHORTEST) {
                Some(part) => {
                    part.text.push(' ');
                    part.text.push_str(word.text.trim());
                }
                None => parts.push(Part { text: word.text.trim().into(), time: word.time, start: word.time, end: 0.0, last: false }),
            }
            fresh = false;
        }
        if let Some(part) = parts.last_mut().filter(|_| !fresh) {
            part.last = true;
        }
    }
    for i in 0..parts.len() {
        let next = parts.get(i + 1).map_or(f64::MAX, |p| p.time);
        let before = if i > 0 { parts[i].time - parts[i - 1].time } else { f64::MAX };
        let lead = (enter_time(settings, next - parts[i].time) * 0.5).min(0.2).min(before.max(0.0) * 0.35);
        parts[i].start = parts[i].time - lead;
        parts[i].end = parts[i].time + LONGEST;
    }
    for i in 1..parts.len() {
        parts[i - 1].end = parts[i - 1].end.min(parts[i].start);
    }
    parts
}

impl Single {
    pub fn draw(&mut self, frame: &Frame, song: &Song, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let settings = frame.settings;
        let parts = self.parts.get_or_insert_with(|| split(&song.lines, settings));
        let after = parts.partition_point(|part| part.start <= frame.position);
        let current = after.checked_sub(1).filter(|i| frame.position < parts[*i].end);
        let (x, y, width, height) = lines::layout_box(frame);

        let known = self.shown.iter().find(|s| s.leaving.is_none()).map(|s| s.index);
        if known != current {
            // Kata lama pergi secepat kata baru datang, supaya keduanya tidak lama bertumpuk
            let slow = settings.duration as f64 / 1000.0 * 0.5;
            let leave = current.map_or(slow, |i| enter_time(settings, parts[i].end - parts[i].start) * 0.5);
            for shown in self.shown.iter_mut().filter(|s| s.leaving.is_none()) {
                shown.leaving = Some((frame.now, leave));
            }
            if let Some(index) = current {
                let part = &parts[index];
                let style = match settings.animation {
                    Animation::Random => motion::RANDOM[(random(index, 4) * motion::RANDOM.len() as f32) as usize],
                    other => other,
                };
                let mut size = lines::font_size(frame);
                let mut word = WordView::new(fonts, &part.text, part.time, style, settings, size);
                if word.width > width {
                    size *= width / word.width; // Kata yang sangat panjang dikecilkan supaya muat
                    word = WordView::new(fonts, &part.text, part.time, style, settings, size);
                }
                word.last = part.last;
                self.count += 1;
                self.shown.push(Shown { key: self.count, index, word, style, size, born: frame.now, enter: enter_time(settings, part.end - part.start), leaving: None });
            }
        }
        self.shown.retain(|s| s.leaving.is_none_or(|(start, length)| frame.now - start < length));

        let center = (x + width / 2.0, y + height / 2.0);
        for shown in &mut self.shown {
            shown.word.strike(frame, true);
            // Menyala saat dinyanyikan, lalu perlahan kembali ke warna teks
            let lit = shown.leaving.is_none() && (shown.word.time - motion::HIGHLIGHT_LEAD..shown.word.time + 0.3).contains(&frame.position);
            shown.word.heat = motion::heat(shown.word.heat, lit, frame.delta);
            // Terus membesar pelan, supaya kata yang panjang tidak terlihat berhenti
            let age = (frame.now - shown.born) as f32;
            let grow = 0.98 + 0.07 * (1.0 - (-age / 1.6).exp());
            let place = |dx: f32, dy: f32| {
                let (x, y) = camera.point(center.0 + dx * grow, center.1 + dy * grow);
                let scale = grow * camera.zoom;
                Spot { x, y, scale_x: scale, scale_y: scale, angle: camera.angle }
            };
            let pose = |letter: usize| {
                let mut pose = motion::enter(shown.style, frame.now - shown.born, shown.enter, letter);
                if shown.style == Animation::Slide {
                    // Datang dari bawah, karena kata lama pergi ke atas
                    (pose.x, pose.y) = (0.0, -pose.y);
                }
                if let Some((start, length)) = shown.leaving {
                    let leave = if shown.style == Animation::Splash { motion::melt } else { motion::leave };
                    leave(&mut pose, frame.now - start, length);
                }
                pose
            };
            let mut draws = Vec::new();
            shown.word.draw(&mut draws, shown.size, place, pose, frame, 1.0);
            publish(500_000 + shown.key, &draws, canvas, frame, sink);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::demo;

    #[test]
    fn one_word_at_a_time_and_never_late() {
        let parts = split(&demo::lines(), &Settings::default());
        assert!(parts.len() > 20);
        for pair in parts.windows(2) {
            assert!(pair[0].end <= pair[1].start && pair[0].start < pair[0].end, "{pair:?}");
        }
        assert!(parts.iter().all(|p| p.start <= p.time && p.time - p.start < 0.201));
    }

    #[test]
    fn very_fast_words_are_joined() {
        let mut lines = demo::lines();
        lines.truncate(1);
        for (i, word) in lines[0].words.iter_mut().enumerate() {
            word.time = 5.0 + i as f64 * 0.1;
        }
        let total = lines[0].words.len();
        let parts = split(&lines, &Settings::default());
        assert_eq!(parts.len(), total.div_ceil(2));
    }
}

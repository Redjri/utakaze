//! Mode Floating, Cinematic, dan Compact: baris lirik penuh di satu tempat.
use super::*;
use crate::{art::Emblem, settings::{Align, Place}};

struct LineView {
    index: usize,
    words: Vec<(WordView, f32, f32)>, // kata, x pusat dari tengah, y pusat dari atas
    style: Animation,
    size: f32,
    height: f32,
    /// Skala, y pusat, dan transparansi: (awal, tujuan).
    from: [f32; 3],
    to: [f32; 3],
    /// Kecepatan saat tujuannya berubah, supaya baris tidak tersentak di tengah jalan.
    speed: [f32; 3],
    moved: f64,
    active_since: Option<f64>,
}

#[derive(Default)]
pub struct LinesView {
    views: Vec<LineView>,
    active: Option<Option<usize>>,
    switched: f64,
    emblem: Option<Emblem>,
    visible: f32,
    /// Tempat kosong di bawah baris aktif untuk cara bacanya.
    pub room: f32,
}

pub fn font_size(frame: &Frame) -> f32 {
    frame.scale * match frame.settings.mode {
        Mode::Cinematic => frame.settings.font_size * 1.65,
        Mode::Single => frame.settings.font_size * 2.2,
        Mode::Compact => (frame.settings.font_size * 0.7).max(15.0),
        _ => frame.settings.font_size,
    }
}

pub fn layout_box(frame: &Frame) -> (f32, f32, f32, f32) {
    let s = frame.settings;
    let size = font_size(frame);
    let margin = 24.0 * frame.scale;
    let mut width = (frame.screen.0 - margin * 2.0) * s.width / 100.0;
    let mut height = size * 5.0;
    if s.mode == Mode::Compact {
        width = width.min(size * 25.0);
        height = size * if s.show_next { 3.6 } else { 2.5 };
    }
    if s.mode == Mode::Single {
        height = size * 1.8;
    }
    let height = height.min(frame.screen.1 - margin * 2.0);
    let x = (frame.screen.0 - width) / 2.0 + s.offset_x * frame.scale;
    let y = s.offset_y * frame.scale + match s.position {
        Place::Start => margin,
        Place::Center => (frame.screen.1 - height) / 2.0,
        Place::End => frame.screen.1 - margin - height,
    };
    (x.clamp(0.0, (frame.screen.0 - width).max(0.0)), y.clamp(0.0, (frame.screen.1 - height).max(0.0)), width, height)
}

impl LinesView {
    pub fn clear(&mut self) {
        self.views.clear();
        self.active = None;
        self.emblem = None;
    }

    /// Tepi bawah baris aktif, dihitung dari atas kotaknya.
    pub fn bottom(&self, frame: &Frame) -> f32 {
        let active = self.active.flatten().and_then(|active| self.views.iter().find(|view| view.index == active));
        active.map_or(layout_box(frame).3 / 2.0, |view| {
            let state = view.state(frame.now, frame.settings.duration as f64 / 1000.0 * 1.2);
            state[1] + view.height * state[0] / 2.0
        })
    }

    fn style_for(settings: &Settings, index: usize) -> Animation {
        match settings.animation {
            Animation::Random => motion::RANDOM[index * 3 % motion::RANDOM.len()],
            other => other,
        }
    }

    fn create(&self, index: usize, song: &Song, frame: &Frame, width: f32, fonts: &mut Fonts) -> LineView {
        let settings = frame.settings;
        let style = Self::style_for(settings, index);
        let size = font_size(frame);
        let line = &song.lines[index];
        let mut words: Vec<WordView> = line.words.iter().map(|w| WordView::new(fonts, &w.text, w.time, style, settings, size)).collect();
        if let Some(word) = words.last_mut() {
            word.last = true;
        }
        if words.is_empty() {
            words.push(WordView::new(fonts, "♪", line.time, style, settings, size));
        }
        let gap = size * 0.28;
        let wrap = |limit: f32| {
            let mut rows: Vec<Vec<usize>> = vec![Vec::new()];
            let mut used = 0.0;
            for (i, word) in words.iter().enumerate() {
                if !rows.last().unwrap().is_empty() && used + gap + word.width > limit {
                    rows.push(Vec::new());
                    used = 0.0;
                }
                used += if rows.last().unwrap().is_empty() { word.width } else { gap + word.width };
                rows.last_mut().unwrap().push(i);
            }
            rows
        };
        let compact = settings.mode == Mode::Compact;
        let mut rows = wrap(if compact { f32::MAX } else { width });
        if rows.len() > 1 {
            // Seimbangkan panjang baris: cari lebar tersempit dengan jumlah baris yang sama
            let (mut low, mut high) = (width * 0.3, width);
            for _ in 0..10 {
                let middle = (low + high) / 2.0;
                if wrap(middle).len() == rows.len() { high = middle } else { low = middle }
            }
            rows = wrap(high);
        }
        let row_height = size * if settings.mode == Mode::Cinematic { 1.12 } else { 1.25 };
        let mut places = vec![(0.0, 0.0); words.len()];
        for (r, row) in rows.iter().enumerate() {
            let total = row.iter().map(|i| words[*i].width).sum::<f32>() + gap * (row.len() - 1) as f32;
            let mut x = match settings.align {
                Align::Left => -width / 2.0,
                Align::Center => -total / 2.0,
                Align::Right => width / 2.0 - total,
            };
            // Baris Compact yang terlalu panjang dimulai dari kiri, supaya awalnya terbaca
            if compact && total > width {
                x = -width / 2.0;
            }
            for i in row {
                places[*i] = (x + words[*i].width / 2.0, (r as f32 + 0.5) * row_height);
                x += words[*i].width + gap;
            }
        }
        LineView {
            index, style, size,
            height: rows.len() as f32 * row_height,
            words: words.into_iter().zip(places).map(|(word, (x, y))| (word, x, y)).collect(),
            from: [1.0, 0.0, 0.0],
            to: [f32::NAN; 3],
            speed: [0.0; 3],
            moved: f64::MIN,
            active_since: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw(&mut self, frame: &Frame, song: &Song, intro: bool, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let settings = frame.settings;
        if song.lines.is_empty() {
            return;
        }
        let target = if intro { 0.0 } else { 1.0 };
        self.visible += (target - self.visible) * (1.0 - (-frame.delta / 0.25).exp());

        let compact = settings.mode == Mode::Compact;
        let duration = settings.duration as f64 / 1000.0;
        let lead = motion::enter_lead(duration);
        let (box_x, box_y, box_width, box_height) = layout_box(frame);
        let size = font_size(frame);
        let text_width = if compact { box_width - size * 4.2 } else { box_width };

        let active = song.lines.iter().enumerate().rposition(|(i, line)| {
            // Jangan berganti sebelum kata terakhir baris sebelumnya mulai dinyanyikan
            let previous = i.checked_sub(1).and_then(|p| song.lines[p].words.last()).map_or(f64::MIN, |w| w.time);
            frame.position >= (line.time - lead).max(previous + 0.2).min(line.time)
        });
        let changed = self.active != Some(active);
        let first = self.active.is_none();
        if changed {
            self.active = Some(active);
            self.switched = if first { f64::MIN } else { frame.now };
        }

        // Baris yang perlu terlihat: sebelumnya, aktif, dan berikutnya
        let center = active.unwrap_or(0);
        let mut wanted = vec![(center, 0)];
        if settings.show_previous && !compact && active.is_some() && center > 0 {
            wanted.push((center - 1, -1));
        }
        if settings.show_next && active.is_some() && center + 1 < song.lines.len() {
            wanted.push((center + 1, 1));
        }
        if changed {
            for (index, _) in &wanted {
                if !self.views.iter().any(|v| v.index == *index) {
                    let view = self.create(*index, song, frame, text_width, fonts);
                    self.views.push(view);
                }
            }
            self.arrange(&wanted, active.is_some(), frame, box_height, first);
        }

        let move_time = duration * 1.2;
        self.views.retain(|v| v.to[2] > 0.0 || frame.now - v.moved < move_time);

        if compact {
            self.draw_panel(frame, song, (box_x, box_y, box_width, box_height), size, active, move_time, canvas, sink);
            return;
        }
        let float = ((frame.now * std::f64::consts::PI / 5.0).cos() as f32) * 4.0 * frame.scale;
        let origin = (box_x + box_width / 2.0, box_y + float);
        for view in &mut self.views {
            view.sing(frame, Some(view.index) == active);
        }
        for view in &self.views {
            let mut draws = Vec::new();
            view.draw(&mut draws, frame, origin, camera, duration, move_time, self.switched, self.visible);
            publish(200_000 + view.index as u64, &draws, canvas, frame, sink);
        }
    }

    /// Menentukan tujuan setiap baris, lalu setiap baris bergerak halus ke sana.
    fn arrange(&mut self, wanted: &[(usize, i32)], singing: bool, frame: &Frame, box_height: f32, instant: bool) {
        let compact = frame.settings.mode == Mode::Compact;
        let size = font_size(frame);
        let small = match frame.settings.mode {
            Mode::Cinematic => 0.42,
            Mode::Compact => 0.8,
            _ => 0.6,
        };
        // Lirik sebelum dan sesudah tidak dikecilkan sampai di bawah 14px
        let small = f32::min(1.0, f32::max(small, 14.0 * frame.scale / size));
        let gap = size * 0.4;
        let height = |views: &[LineView], offset: i32| {
            wanted.iter().find(|w| w.1 == offset).and_then(|w| views.iter().find(|v| v.index == w.0)).map_or(0.0, |v| v.height)
        };
        let main = height(&self.views, 0);
        let middle = if compact && frame.settings.show_next { box_height * 0.36 } else { box_height / 2.0 };
        let (above, below) = (height(&self.views, -1), height(&self.views, 1));
        let gap = if compact { 0.0 } else { gap };
        let duration = frame.settings.duration as f64 / 1000.0 * 1.2;
        for view in &mut self.views {
            let offset = wanted.iter().find(|w| w.0 == view.index).map(|w| w.1);
            let target = match offset {
                Some(0) => [1.0, middle, if singing { 1.0 } else { 0.7 }],
                Some(-1) => [small, middle - main / 2.0 - gap - above * small / 2.0, 0.75],
                Some(1) => [small, middle + main / 2.0 + gap + if compact { 0.0 } else { self.room } + below * small / 2.0, 0.75],
                // Keluar: naik melewati posisi sebelumnya, atau turun jika lagu dimundurkan
                _ => {
                    let direction = if view.index < wanted[0].0 { -1.0 } else { 1.0 };
                    [small, middle + direction * (main / 2.0 + gap * 2.0 + view.height * small * 1.5), 0.0]
                }
            };
            let start = if view.to[0].is_nan() {
                let direction = if view.index < wanted[0].0 { -1.0 } else { 1.0 };
                [target[0] * 0.9, target[1] + direction * size * 0.8, 0.0]
            } else {
                view.state(frame.now, duration)
            };
            view.speed = [0.0; 3];
            if !view.to[0].is_nan() && !instant {
                let before = view.state(frame.now - 0.01, duration);
                for i in 0..3 {
                    view.speed[i] = (start[i] - before[i]) / 0.01;
                }
            }
            view.from = if instant { [target[0], target[1], 0.0] } else { start };
            view.to = target;
            view.moved = frame.now;
            view.active_since = if offset == Some(0) && singing { view.active_since.or(Some(frame.now)) } else { None };
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_panel(&mut self, frame: &Frame, song: &Song, area: (f32, f32, f32, f32), size: f32, active: Option<usize>, move_time: f64, canvas: &mut Canvas, sink: &mut Sink) {
        let (x, y, w, h) = area;
        canvas.reset(x as i32, y as i32, w.ceil() as usize, h.ceil() as usize);
        canvas.rounded(x, y, w, h, size * 0.3, crate::presets::panel(frame.settings.theme), 0.9);

        let emblem_size = size * 2.0;
        let emblem = self.emblem.get_or_insert_with(|| Emblem::new(frame.settings.theme, emblem_size as u32));
        let progress = if song.duration > 0.0 { (frame.position / song.duration) as f32 } else { 0.0 };
        let (image, reveal) = emblem.image(progress);
        canvas.image(image, x + size * 0.8, y + (h - emblem_size) / 2.0, 1.0, 1.0, reveal);

        for view in &mut self.views {
            view.sing(frame, Some(view.index) == active);
        }
        let origin = (x + size * 3.2 + (w - size * 4.2) / 2.0, y);
        let still = Camera { center: (0.0, 0.0), zoom: 1.0, shift: (0.0, 0.0), angle: 0.0 };
        let duration = frame.settings.duration as f64 / 1000.0;
        for view in &self.views {
            let mut draws = Vec::new();
            view.draw(&mut draws, frame, origin, &still, duration, move_time, self.switched, 1.0);
            canvas.draw_all(&draws);
        }
        canvas.fade(frame.opacity);
        sink(300_000, canvas);
    }
}

impl LineView {
    fn state(&self, now: f64, duration: f64) -> [f32; 3] {
        let p = motion::progress(now - self.moved, duration);
        let eased = motion::bezier(0.45, 0.05, 0.2, 1.0, p);
        let carry = duration as f32 * p * (1.0 - p).powi(3);
        [
            motion::mix(self.from[0], self.to[0], eased) + self.speed[0] * carry,
            motion::mix(self.from[1], self.to[1], eased) + self.speed[1] * carry,
            (motion::mix(self.from[2], self.to[2], motion::ease_in_out(p)) + self.speed[2] * carry).clamp(0.0, 1.0),
        ]
    }

    /// Kata menyala saat dinyanyikan, dan tetap menyala sampai barisnya selesai.
    fn sing(&mut self, frame: &Frame, active: bool) {
        for (word, ..) in &mut self.words {
            let lit = active && frame.position >= word.time - motion::HIGHLIGHT_LEAD;
            word.heat = motion::heat(word.heat, lit, frame.delta);
            word.strike(frame, active);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw<'a>(&'a self, out: &mut Vec<Draw<'a>>, frame: &Frame, origin: (f32, f32), camera: &Camera, duration: f64, move_time: f64, switched: f64, visible: f32) {
        let mut state = self.state(frame.now, move_time);
        // Pudar dan Kabut: lirik lama menghilang, posisinya berpindah, lalu lirik baru muncul
        let mut blur = 0.0;
        if matches!(self.style, Animation::Fade | Animation::Mist) && frame.settings.mode != Mode::Cinematic {
            let time = frame.now - switched;
            let out_time = duration * 0.55;
            let shown = if time < out_time {
                state = self.from;
                1.0 - motion::ease_in_out(motion::progress(time, out_time))
            } else {
                state = self.to;
                motion::ease_in_out(motion::progress(time - out_time, duration * 0.9))
            };
            state[2] *= shown;
            blur = if self.style == Animation::Mist { 1.0 - shown } else { 0.0 };
        }
        let [scale, y, alpha] = state;
        for (i, (word, word_x, word_y)) in self.words.iter().enumerate() {
            let place = |dx: f32, dy: f32| {
                // Baris yang dikecilkan tetap rata sesuai pengaturan
                let anchor = match frame.settings.align {
                    Align::Left => -1.0,
                    Align::Center => 0.0,
                    Align::Right => 1.0,
                } * self.anchor_width(frame) / 2.0;
                let x = anchor + (word_x + dx - anchor) * scale;
                let (x, y) = camera.point(origin.0 + x, origin.1 + y + (word_y - self.height / 2.0 + dy) * scale);
                Spot { x, y, scale_x: scale * camera.zoom, scale_y: scale * camera.zoom, angle: camera.angle }
            };
            let pose = |letter: usize| self.pose(i, letter, frame, duration, blur);
            word.draw(out, self.size, place, pose, frame, alpha * visible);
        }
    }

    fn anchor_width(&self, frame: &Frame) -> f32 {
        let width = layout_box(frame).2;
        if frame.settings.mode == Mode::Compact { width - self.size * 4.2 } else { width }
    }

    /// Animasi kata di baris aktif, masuk bergantian dari kiri ke kanan.
    fn pose(&self, word: usize, letter: usize, frame: &Frame, duration: f64, blur: f32) -> Pose {
        let still = Pose { blur, ..Pose::default() };
        let Some(since) = self.active_since.map(|start| frame.now - start) else { return still };
        match self.style {
            Animation::Slide | Animation::Fade | Animation::Mist | Animation::Random => {
                if frame.settings.mode != Mode::Cinematic {
                    return still;
                }
                // Cinematic: cahaya menyapu kata demi kata
                let p = motion::settle(motion::progress(since - word as f64 * duration * 0.28, duration * 1.6));
                Pose { alpha: motion::mix(0.25, 1.0, p), blur: 0.7 * (1.0 - p), ..Pose::default() }
            }
            Animation::Typewriter => motion::enter(self.style, since - word as f64 * duration * 0.2, duration, letter),
            Animation::Wave => Pose { alpha: 1.0, ..motion::enter(self.style, since, duration, letter + word * 5) },
            _ => motion::enter(self.style, since - word as f64 * duration * 0.13, duration, letter),
        }
    }
}

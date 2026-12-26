//! Intro: judul dan artis tampil di awal lagu. Emblem tema terisi perlahan dan penuh
//! tepat saat lirik pertama dinyanyikan.
use super::*;
use crate::{art::Emblem, settings::{Font, Theme, Weight}};

const LONGEST_TITLE: f64 = 6.5;
const SHORTEST_TITLE: f64 = 2.6;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Phase {
    Hidden,
    Title,
    Wait,
}

struct Art {
    key: (Theme, u32),
    title: Vec<(Sprite, f32, f32)>, // huruf, x dan y pusat
    title_height: f32,
    title_size: f32,
    artist: Sprite,
    artist_size: f32,
    emblem: Emblem,
}

pub struct Intro {
    title: String,
    artist: String,
    first: Option<f64>,
    phase: Phase,
    /// Kapan judul mulai muncul, mulai pergi, dan kapan seluruh intro berakhir.
    entered: f64,
    title_left: f64,
    ended: f64,
    art: Option<Art>,
}

impl Default for Intro {
    fn default() -> Self {
        Intro { title: String::new(), artist: String::new(), first: None, phase: Phase::Hidden, entered: 0.0, title_left: f64::MAX, ended: f64::MIN, art: None }
    }
}

impl Intro {
    pub fn set_song(&mut self, song: &Song) {
        // Lagu yang sama dikirim lagi saat liriknya datang. Judulnya tidak perlu diulang.
        if song.title != self.title || song.artist != self.artist {
            *self = Intro { title: song.title.clone(), artist: song.artist.clone(), ..Intro::default() };
        }
        self.first = song.lines.iter().find(|line| !line.text.is_empty()).map(|line| line.time);
    }

    fn choose(&self, frame: &Frame) -> Phase {
        if !frame.playing || self.title.is_empty() {
            return Phase::Hidden;
        }
        let title_end = self.first.map_or(6.0, |first| (first - 1.4).clamp(SHORTEST_TITLE, LONGEST_TITLE));
        match self.first {
            _ if frame.position < title_end => Phase::Title,
            Some(first) if first - title_end > 2.0 && frame.position < first - 0.3 => Phase::Wait,
            _ => Phase::Hidden,
        }
    }

    /// Mengembalikan true selama intro terlihat.
    pub fn draw(&mut self, frame: &Frame, enabled: bool, camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) -> bool {
        let phase = if enabled { self.choose(frame) } else { Phase::Hidden };
        if phase != self.phase {
            if phase == Phase::Title {
                (self.entered, self.title_left, self.ended) = (frame.now, f64::MAX, f64::MAX);
            } else if self.phase == Phase::Title {
                self.title_left = frame.now;
            }
            if self.phase == Phase::Hidden && phase == Phase::Wait {
                (self.entered, self.title_left, self.ended) = (frame.now, f64::MIN, f64::MAX);
            }
            if phase == Phase::Hidden {
                self.ended = frame.now;
            }
            self.phase = phase;
        }
        if phase == Phase::Hidden && frame.now - self.ended > 2.6 {
            self.art = None; // Sudah selesai memudar, lepas gambarnya
            return false;
        }
        let key = (frame.settings.theme, (frame.scale * 100.0) as u32);
        if self.art.as_ref().is_none_or(|art| art.key != key) {
            self.art = Some(Art::new(&self.title, &self.artist, key, frame, fonts));
        }
        let art = self.art.as_mut().unwrap();
        let unit = frame.scale;
        let has_emblem = self.first.is_some_and(|first| first > 4.0);
        // Kalau lirik langsung mulai, judul naik ke atas supaya tidak bertabrakan
        let on_top = self.first.is_some_and(|first| first <= 4.0);
        let emblem_size = 92.0 * unit;
        let block = art.title_height + art.artist_size * 2.0 + if on_top { 0.0 } else { emblem_size + 22.0 * unit };
        let top = if on_top { frame.screen.1 * 0.04 } else { (frame.screen.1 - block) / 2.0 };
        let title_top = if on_top { top } else { top + emblem_size + 22.0 * unit };
        let middle = frame.screen.0 / 2.0;
        let breathe = 1.015 - 0.035 * ((frame.now * std::f64::consts::PI / 9.0).cos() as f32);

        if frame.now - self.title_left < 3.0 {
            let since = frame.now - self.entered;
            let count = art.title.len().max(1);
            let step = (0.055_f64).min(1.1 / count as f64);
            let center_y = title_top + art.title_height / 2.0;
            let mut draws: Vec<Draw> = Vec::new();
            for (i, (sprite, x, y)) in art.title.iter().enumerate() {
                let enter = motion::ease_in_out(motion::progress(since - 0.2 - i as f64 * step, 0.9));
                let leave = motion::ease_in_out(motion::progress(frame.now - self.title_left - i as f64 * step * 0.6, 0.9));
                let shown = enter * (1.0 - leave);
                let (px, py) = camera.point(middle + x * breathe, center_y + (y - 0.25 * art.title_size * (1.0 - shown)) * breathe);
                let scale = breathe * camera.zoom;
                draws.push(Draw {
                    sprite,
                    place: Affine::new(px, py, camera.angle, 0.0, scale, scale),
                    center: (sprite.origin.0 + sprite.advance / 2.0, sprite.origin.1 - art.title_size * MIDDLE),
                    color: frame.settings.text_color,
                    glow: Some((frame.settings.highlight_color, 0.55)),
                    alpha: shown,
                    blur: 1.0 - shown,
                    ghost: 0.0,
                });
            }
            publish(400_001, &draws, canvas, frame, sink);

            let enter = motion::ease_in_out(motion::progress(since - 0.9, 1.0));
            let shown = enter * (1.0 - motion::ease_in_out(motion::progress(frame.now - self.title_left, 1.0)));
            let (px, py) = camera.point(middle, title_top + art.title_height + art.artist_size * 1.1 + 12.0 * unit * (1.0 - shown));
            let draw = Draw {
                sprite: &art.artist,
                place: Affine::new(px, py, 0.0, 0.0, camera.zoom, camera.zoom),
                center: (art.artist.origin.0 + art.artist.advance / 2.0, art.artist.origin.1 - art.artist_size * MIDDLE),
                color: frame.settings.text_color,
                glow: None,
                alpha: shown,
                blur: 0.0,
                ghost: 0.0,
            };
            publish(400_002, &[draw], canvas, frame, sink);
        }

        if has_emblem {
            // Judul pergi, emblem turun ke tengah. Saat lirik mulai, ia membesar dan larut.
            let enter = motion::ease_in_out(motion::progress(frame.now - self.entered, 1.4));
            let gone = motion::ease_in_out(motion::progress(frame.now - self.ended, 1.6));
            let lowered = motion::ease_in_out(motion::progress(frame.now - self.title_left, 1.8));
            let scale = motion::mix(0.7, 1.0, enter) * (1.0 + 0.7 * gone) * camera.zoom;
            let size = emblem_size * scale;
            let (x, y) = camera.point(middle, top + emblem_size / 2.0 + 60.0 * unit * lowered);
            let alpha = enter * (1.0 - gone);
            if alpha > 0.01 {
                let (image, reveal) = art.emblem.image((frame.position / self.first.unwrap_or(1.0)) as f32);
                canvas.reset((x - size / 2.0) as i32 - 1, (y - size / 2.0) as i32 - 1, size as usize + 3, size as usize + 3);
                canvas.image(image, x - size / 2.0, y - size / 2.0, size / image.width() as f32, alpha, reveal);
                canvas.fade(frame.opacity);
                sink(400_003, canvas);
            }
        }
        phase != Phase::Hidden
    }
}

impl Art {
    fn new(title: &str, artist: &str, key: (Theme, u32), frame: &Frame, fonts: &mut Fonts) -> Art {
        let font = if key.0 == Theme::Bulan { Font::Mincho } else { Font::Maru };
        let size = (frame.screen.0 / frame.scale * 0.036).clamp(34.0, 64.0) * frame.scale;
        let limit = (frame.screen.0 * 0.8).min(size * 22.0);
        let space = size * 0.28;

        // Susun judul per huruf, turun baris jika terlalu panjang
        let mut rows: Vec<(Vec<(Sprite, f32)>, f32)> = vec![(Vec::new(), 0.0)];
        for word in title.split_whitespace() {
            let letters: Vec<Sprite> = split_letters(word).into_iter().map(|l| fonts.sprite(l, font, Weight::Bold, size)).collect();
            let width: f32 = letters.iter().map(|l| l.advance).sum();
            if rows.last().unwrap().1 > 0.0 && rows.last().unwrap().1 + space + width > limit {
                rows.push((Vec::new(), 0.0));
            }
            let row = rows.last_mut().unwrap();
            if row.1 > 0.0 {
                row.1 += space;
            }
            for letter in letters {
                let center = row.1 + letter.advance / 2.0;
                row.1 += letter.advance;
                row.0.push((letter, center));
            }
        }
        rows.truncate(3);
        let row_height = size * 1.2;
        let height = rows.len() as f32 * row_height;
        let mut letters = Vec::new();
        for (r, (row, width)) in rows.into_iter().enumerate() {
            let y = (r as f32 + 0.5) * row_height - height / 2.0;
            letters.extend(row.into_iter().map(|(sprite, x)| (sprite, x - width / 2.0, y)));
        }
        let artist_size = (frame.screen.0 / frame.scale * 0.013).clamp(17.0, 24.0) * frame.scale;
        Art {
            key,
            title: letters,
            title_height: height,
            title_size: size,
            artist: fonts.sprite(artist, Font::Maru, Weight::Normal, artist_size),
            artist_size,
            emblem: Emblem::new(key.0, (92.0 * frame.scale * 1.3) as u32),
        }
    }
}

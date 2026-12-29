//! Cara baca lirik Jepang, tampil kecil di bawah baris yang sedang dinyanyikan.
use super::{playful::current_line, *};
use crate::{romaji, settings::Weight, text::Sprite};
use std::sync::RwLock;

/// Kamusnya. Di Windows ada di dalam .exe dan hanya dibaca saat diperlukan. Di HP diunduh terpisah.
static BOOK: RwLock<Option<&'static [u8]>> = RwLock::new(if cfg!(target_arch = "wasm32") { None } else { Some(embedded()) });

#[cfg(not(target_arch = "wasm32"))]
const fn embedded() -> &'static [u8] {
    include_bytes!("../../assets/reading/reading.bin")
}
#[cfg(target_arch = "wasm32")]
const fn embedded() -> &'static [u8] {
    &[]
}

/// Menyerahkan kamus dari HP. Dipakai sampai aplikasinya ditutup.
pub fn give_book(data: Vec<u8>) {
    *BOOK.write().unwrap() = Some(Vec::leak(data));
}

pub fn has_book() -> bool {
    BOOK.read().unwrap().is_some()
}

#[derive(Default)]
pub struct Caption {
    /// Cara baca setiap baris. None = belum dihitung.
    lines: Option<Vec<Vec<romaji::Reading>>>,
    shown: Vec<Shown>,
}

struct Shown {
    line: usize,
    words: Vec<(Sprite, f32, f64)>,
    size: f32,
    alpha: f32,
}

impl Caption {
    pub fn clear(&mut self) {
        self.shown.clear();
    }

    pub fn size(frame: &Frame) -> f32 {
        (frame.settings.font_size * 0.56).max(17.0) * frame.scale
    }

    /// Apakah lagu ini punya cara baca. Dihitung sekali untuk setiap lagu.
    pub fn is_ready(&mut self, frame: &Frame, song: &Song) -> bool {
        if !frame.settings.romaji {
            self.lines = None;
            return false;
        }
        if self.lines.is_none() {
            if !romaji::is_japanese(&song.lines) {
                self.lines = Some(Vec::new());
            } else if let Some(book) = *BOOK.read().unwrap() {
                self.lines = Some(romaji::read(book, &song.lines).unwrap_or_default());
            }
        }
        self.lines.as_ref().is_some_and(|lines| !lines.is_empty())
    }

    /// `at` = titik tengah tulisannya.
    pub fn draw(&mut self, frame: &Frame, song: &Song, (x, y): (f32, f32), camera: &Camera, fonts: &mut Fonts, canvas: &mut Canvas, sink: &mut Sink) {
        let settings = frame.settings;
        let lines = self.lines.as_deref().unwrap_or_default();
        let current = current_line(frame, song).filter(|line| lines.get(*line).is_some_and(|words| !words.is_empty()));
        if let Some(line) = current.filter(|line| self.shown.last().is_none_or(|shown| shown.line != *line)) {
            let gap = 0.32;
            let widths: f32 = lines[line].iter().map(|word| fonts.width(&word.text, settings.font, Weight::Medium, 1.0) + gap).sum();
            let size = Caption::size(frame).min(frame.screen.0 * 0.92 / widths.max(0.1));
            let mut at = -(widths - gap) * size / 2.0;
            let words = lines[line].iter().map(|word| {
                let sprite = fonts.sprite(&word.text, settings.font, Weight::Medium, size);
                let place = at;
                at += sprite.advance + gap * size;
                (sprite, place, word.time)
            }).collect();
            self.shown.push(Shown { line, words, size, alpha: 0.0 });
        }
        for shown in &mut self.shown {
            let on = current == Some(shown.line);
            shown.alpha = (shown.alpha + if on { frame.delta / 0.25 } else { -frame.delta / 0.15 }).clamp(0.0, 1.0);
        }
        self.shown.retain(|shown| shown.alpha > 0.0 || current == Some(shown.line));
        for shown in &self.shown {
            let draws: Vec<Draw> = shown.words.iter().map(|(sprite, place, time)| {
                let since = frame.position - time + motion::HIGHLIGHT_LEAD;
                let heat = (since / 0.12).clamp(0.0, 1.0) as f32;
                let at = camera.point(x + place, y);
                Draw {
                    sprite,
                    place: Affine::new(at.0, at.1, camera.angle, 0.0, camera.zoom, camera.zoom),
                    center: (sprite.origin.0, sprite.origin.1 - shown.size * MIDDLE),
                    color: blend(settings.text_color, settings.highlight_color, heat),
                    glow: None,
                    alpha: motion::ease_in_out(shown.alpha) * (0.72 + 0.28 * heat),
                    blur: 0.0,
                    ghost: 0.0,
                }
            }).collect();
            publish(FRONT | (900_000 + shown.line as u64), &draws, canvas, frame, sink);
        }
    }
}

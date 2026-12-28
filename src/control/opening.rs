//! Layar pembuka: emblem tema terisi perlahan, lalu nama Utakaze datang seperti tertiup angin.
use super::{paint::{palette, Painter}, t, Pixmap};
use crate::{art::Emblem, motion::ease_in_out, settings::{Color, Font, Theme, Weight}, text::Fonts};

/// Lama layar pembuka dalam detik.
pub const LENGTH: f32 = 2.0;
const EMBLEM: f32 = 104.0;
const NAME: f32 = 40.0;

pub struct Opening {
    pub time: f32,
    emblem: Option<(Theme, Emblem)>,
}

impl Opening {
    pub fn new() -> Opening {
        Opening { time: 0.0, emblem: None }
    }

    pub fn draw(&mut self, image: &mut Pixmap, fonts: &mut Fonts, scale: f32, theme: Theme, camera: bool) {
        let colors = palette(theme);
        let (width, height) = (image.width() as f32 / scale, image.height() as f32 / scale);
        let size = (EMBLEM * scale) as u32;
        if self.emblem.as_ref().is_none_or(|(old, _)| *old != theme) {
            self.emblem = Some((theme, Emblem::new(theme, size)));
        }
        // 0 sampai 1, mulai pada `start` dan berlangsung selama `length` detik
        let time = self.time;
        let part = |start: f32, length: f32| ease_in_out((time - start) / length);
        let fade = |to: Color, amount: f32| {
            let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * amount) as u8;
            Color(mix(colors.panel.0, to.0), mix(colors.panel.1, to.1), mix(colors.panel.2, to.2))
        };

        image.fill(resvg::tiny_skia::Color::from_rgba8(colors.panel.0, colors.panel.1, colors.panel.2, 255));
        let mut p = Painter::new(image, fonts, scale);
        let top = height / 2.0 - 112.0;
        let (picture, filled) = self.emblem.as_mut().unwrap().1.image(part(0.1, 1.5));
        p.emblem(picture, (width - EMBLEM) / 2.0, top, filled, part(0.0, 0.5));

        let name = if camera { "Utakaze Camera" } else { "Utakaze" };
        let mut x = (width - p.fonts_width(name, Font::Mincho, Weight::Medium, NAME)) / 2.0;
        for (i, letter) in name.char_indices() {
            let arrived = part(0.35 + i as f32 * 0.07, 0.8);
            let away = 1.0 - arrived;
            let lift = -14.0 * away * (1.0 + 0.6 * (i as f32 * 1.3).sin());
            p.text(&name[i..i + letter.len_utf8()], x + 34.0 * away, top + EMBLEM + 26.0 + lift, NAME, Font::Mincho, Weight::Medium, fade(colors.ink, arrived));
            x += p.fonts_width(&name[i..i + letter.len_utf8()], Font::Mincho, Weight::Medium, NAME);
        }
        let label = if camera { "Menyiapkan kamera dan lirik..." } else { "Menyiapkan lirik Anda..." };
        let x = (width - p.width(label, 13.0)) / 2.0;
        p.text(t(label), x, top + EMBLEM + 92.0, 13.0, Font::Kaku, Weight::Normal, fade(colors.soft, part(0.8, 0.6)));
    }
}

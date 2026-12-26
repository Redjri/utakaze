//! Alat gambar untuk jendela kontrol, dan warna setiap tema.
use crate::{language::t, settings::{Color, Font, Theme, Weight}, text::{Fonts, MIDDLE}};
use resvg::tiny_skia::{FillRule, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Transform};

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub panel: Color,
    pub ink: Color,
    pub soft: Color,
    pub accent: Color,
    pub line: Color,
}

/// Untuk membuat tema baru: tambahkan warnanya di sini, gambarnya di art.rs,
/// dan namanya di settings.rs serta presets.rs.
pub fn palette(theme: Theme) -> Palette {
    let make = |ink, soft, accent, line| Palette {
        panel: crate::presets::panel(theme), ink: Color::hex(ink), soft: Color::hex(soft), accent: Color::hex(accent), line: Color::hex(line),
    };
    match theme {
        Theme::Santai => make(0xdfe3e0, 0x8f9da0, 0xe0a071, 0x3a474d),
        Theme::Bebek => make(0xe0e2d6, 0x95a094, 0xd3ad4b, 0x3b4640),
        Theme::Kucing => make(0xe6deda, 0xa3979a, 0xcf986f, 0x463b3f),
        Theme::Bulan => make(0xe2dfe8, 0x9c96ad, 0xb9a9d6, 0x3d384f),
    }
}

pub struct Painter<'a> {
    image: &'a mut Pixmap,
    fonts: &'a mut Fonts,
    scale: f32,
}

fn paint(color: Color, alpha: f32) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(color.0, color.1, color.2, (alpha.clamp(0.0, 1.0) * 255.0) as u8);
    paint
}

impl<'a> Painter<'a> {
    pub fn new(image: &'a mut Pixmap, fonts: &'a mut Fonts, scale: f32) -> Painter<'a> {
        Painter { image, fonts, scale }
    }

    fn hidden(&self, y: f32, h: f32) -> bool {
        (y + h) * self.scale < 0.0 || y * self.scale > self.image.height() as f32
    }

    fn round(&self, area: Rect, radius: f32) -> Option<Path> {
        let (x, y, w, h) = (area.x, area.y, area.w, area.h);
        let r = radius.min(w / 2.0).min(h / 2.0);
        let k = r * 0.4477;
        let mut path = PathBuilder::new();
        path.move_to(x + r, y);
        path.line_to(x + w - r, y);
        path.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
        path.line_to(x + w, y + h - r);
        path.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
        path.line_to(x + r, y + h);
        path.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
        path.line_to(x, y + r);
        path.cubic_to(x, y + k, x + k, y, x + r, y);
        path.close();
        path.finish()
    }

    pub fn fill(&mut self, area: Rect, radius: f32, color: Color, alpha: f32) {
        if self.hidden(area.y, area.h) {
            return;
        }
        if let Some(path) = self.round(area, radius) {
            self.image.fill_path(&path, &paint(color, alpha), FillRule::Winding, Transform::from_scale(self.scale, self.scale), None);
        }
    }

    pub fn image(&mut self, image: &Pixmap, x: f32, y: f32) {
        if !self.hidden(y, image.height() as f32 / self.scale) {
            let place = ((x * self.scale).round() as i32, (y * self.scale).round() as i32);
            self.image.draw_pixmap(place.0, place.1, image.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
    }

    /// Emblem tema: samar seluruhnya, dan penuh dari bawah setinggi `filled`.
    pub fn emblem(&mut self, image: &Pixmap, x: f32, y: f32, filled: f32, alpha: f32) {
        let (x, y) = ((x * self.scale).round() as i32, (y * self.scale).round() as i32);
        let mut draw = |image: &Pixmap, y: i32, opacity: f32| {
            self.image.draw_pixmap(x, y, image.as_ref(), &PixmapPaint { opacity, ..Default::default() }, Transform::identity(), None);
        };
        draw(image, y, 0.22 * alpha);
        let hidden = ((1.0 - filled) * image.height() as f32) as u32;
        if let Some(mut lower) = Pixmap::new(image.width(), image.height() - hidden.min(image.height())) {
            let skip = (hidden * image.width() * 4) as usize;
            lower.data_mut().copy_from_slice(&image.data()[skip..]);
            draw(&lower, y + hidden as i32, alpha);
        }
    }

    /// Menulis teks. `y` adalah tepi atas baris.
    #[allow(clippy::too_many_arguments)]
    pub fn text(&mut self, text: &str, x: f32, y: f32, size: f32, font: Font, weight: Weight, color: Color) {
        if self.hidden(y, size * 1.4) || text.is_empty() {
            return;
        }
        let pixels = size * self.scale;
        if let (Some(path), _) = self.fonts.outline(text, font, weight, pixels) {
            let baseline = ((y + size * (0.62 + MIDDLE)) * self.scale).round();
            let place = Transform::from_translate((x * self.scale).round(), baseline);
            self.image.fill_path(&path, &paint(color, 1.0), FillRule::Winding, place, None);
        }
    }

    /// Teks yang dipotong dengan "..." jika terlalu panjang.
    #[allow(clippy::too_many_arguments)]
    pub fn text_in(&mut self, text: &str, x: f32, y: f32, limit: f32, size: f32, font: Font, weight: Weight, color: Color) {
        let mut shown = text.to_string();
        while self.fonts.width(&shown, font, weight, size) > limit && shown.chars().count() > 4 {
            let keep = shown.trim_end_matches("...").chars().count() - 1;
            shown = format!("{}...", shown.chars().take(keep).collect::<String>().trim_end());
        }
        self.text(&shown, x, y, size, font, weight, color);
    }

    pub fn fonts_width(&mut self, text: &str, font: Font, weight: Weight, size: f32) -> f32 {
        self.fonts.width(text, font, weight, size)
    }

    pub fn width(&mut self, text: &str, size: f32) -> f32 {
        self.fonts.width(t(text), Font::Kaku, Weight::Normal, size)
    }

    /// Teks biasa di seluruh jendela kontrol.
    pub fn label(&mut self, text: &str, x: f32, y: f32, size: f32, color: Color) {
        #[cfg(test)]
        super::tests::SEEN.with_borrow_mut(|seen| seen.push(t(text).to_string()));
        self.text(t(text), x, y, size, Font::Kaku, Weight::Normal, color);
    }

    /// Memecah teks menjadi baris yang muat, lalu mengembalikan tinggi seluruhnya.
    pub fn paragraph(&mut self, text: &str, x: f32, y: f32, limit: f32, size: f32, color: Color) -> f32 {
        let text = t(text).to_string();
        let (mut line, mut top) = (String::new(), y);
        for word in text.split(' ') {
            let longer = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && self.width(&longer, size) > limit {
                self.label(&line, x, top, size, color);
                top += size * 1.55;
                line = word.to_string();
            } else {
                line = longer;
            }
        }
        self.label(&line, x, top, size, color);
        top + size * 1.55 - y
    }

    /// Garis tipis dengan penanda tegak di nilainya.
    pub fn track(&mut self, area: Rect, value: f32, enabled: bool, c: &Palette) {
        let middle = area.y + area.h / 2.0;
        let (start, length) = (area.x + 8.0, area.w - 16.0);
        let filled = length * value.clamp(0.0, 1.0);
        self.fill(Rect::new(start, middle - 1.0, length, 2.0), 0.0, c.line, 1.0);
        self.fill(Rect::new(start, middle - 1.0, filled.max(0.1), 2.0), 0.0, c.accent, 1.0);
        if enabled {
            self.fill(Rect::new(start + filled - 1.5, middle - 7.0, 3.0, 14.0), 0.0, c.accent, 1.0);
        }
    }

    /// Contoh preset: warna teks di kiri, warna sorotan di kanan.
    pub fn swatch(&mut self, x: f32, y: f32, text: Color, highlight: Color) {
        self.fill(Rect::new(x, y, 7.0, 14.0), 0.0, text, 1.0);
        self.fill(Rect::new(x + 7.0, y, 7.0, 14.0), 0.0, highlight, 1.0);
    }
}

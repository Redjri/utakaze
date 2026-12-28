//! Tombol dan keterangan di jendela kamera. Hanya tampil di layar, tidak ikut di foto atau video.
use crate::{canvas::{Affine, Canvas, Draw}, settings::{Color, Font, Weight}, stage::{mix, Stage}, text::{Fonts, MIDDLE}};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Previous,
    Next,
    Photo,
    Record,
    Timer,
    Menu,
    /// Memperbesar dan memperkecil gambarnya. Lewat roda mouse atau keyboard, jadi tidak digambar.
    Closer,
    Farther,
}

/// Letak tombol: tengahnya dan jari-jarinya, dalam piksel jendela.
type Place = (Button, f32, f32, f32);

const WHITE: Color = Color(255, 255, 255);
const RED: Color = Color(236, 64, 72);
const DARK: Color = Color(16, 17, 22);
/// Panjang tempat nama filter.
const NAME: f32 = 116.0;

fn unit(size: (usize, usize), scale: f32) -> f32 {
    // Di jendela kecil tombolnya ikut mengecil
    scale.min(size.0 as f32 / 560.0).max(0.3)
}

pub fn places(size: (usize, usize), scale: f32) -> [Place; 6] {
    let u = unit(size, scale);
    let (x, y) = (size.0 as f32 / 2.0, size.1 as f32 - 52.0 * u);
    [
        (Button::Photo, x, y, 30.0 * u),
        (Button::Record, x + 74.0 * u, y, 22.0 * u),
        (Button::Timer, x + 130.0 * u, y, 20.0 * u),
        (Button::Menu, x + 182.0 * u, y, 20.0 * u),
        (Button::Next, x - 62.0 * u, y, 18.0 * u),
        (Button::Previous, x - (62.0 + NAME + 36.0) * u, y, 18.0 * u),
    ]
}

pub fn hit(size: (usize, usize), scale: f32, x: f32, y: f32) -> Option<Button> {
    places(size, scale).into_iter().find(|(_, cx, cy, r)| (x - cx).hypot(y - cy) <= r * 1.15).map(|place| place.0)
}

/// Yang sedang terjadi, untuk ditampilkan.
#[derive(Default)]
pub struct Now<'a> {
    /// Seberapa terlihat tombolnya (0-1).
    pub shown: f32,
    pub hover: Option<Button>,
    pub filter: &'a str,
    /// Hitung mundur yang dipilih, dalam detik.
    pub timer: u32,
    /// Sudah merekam berapa detik.
    pub recording: Option<f64>,
    /// Sisa hitung mundur, dalam detik.
    pub countdown: Option<f64>,
    /// Kilatan putih saat foto diambil (0-1).
    pub flash: f32,
    /// Kabar singkat dan seberapa terlihat.
    pub news: Option<(&'a str, f32)>,
}

#[derive(Default)]
pub struct Shutter {
    fonts: Fonts,
    canvas: Canvas,
}

impl Shutter {
    pub fn draw(&mut self, stage: &mut Stage, scale: f32, now: &Now) {
        let size = (stage.width, stage.height);
        let u = unit(size, scale);
        if now.flash > 0.0 {
            let part = (now.flash.min(1.0) * 200.0) as u32;
            stage.pixels.iter_mut().for_each(|p| *p = mix(*p, 0xffffffff, part) | 0xff000000);
        }
        if let Some(left) = now.countdown {
            // Angkanya mengecil perlahan setiap detik
            let part = left.fract() as f32;
            let height = size.1 as f32 * (0.3 + 0.06 * part);
            self.start(size.0 as f32 / 2.0 - height, size.1 as f32 / 2.0 - height, height * 2.0, height * 2.0);
            self.write(&format!("{}", left.ceil()), size.0 as f32 / 2.0, size.1 as f32 / 2.0, height, WHITE, (part * 5.0).min(1.0));
            stage.add(&self.canvas, None, false);
        }
        if let Some(time) = now.recording {
            let time = time as u32;
            let (x, y, h) = (18.0 * u, 16.0 * u, 32.0 * u);
            self.start(x, y, 100.0 * u, h);
            self.canvas.rounded(x, y, 96.0 * u, h, h / 2.0, DARK, 0.62);
            let beat = if time % 2 == 0 { 1.0 } else { 0.45 };
            self.canvas.rounded(x + 12.0 * u, y + 11.0 * u, 10.0 * u, 10.0 * u, 5.0 * u, RED, beat);
            self.write(&format!("{:02}:{:02}", time / 60, time % 60), x + 58.0 * u, y + h / 2.0, 15.0 * u, WHITE, 1.0);
            stage.add(&self.canvas, None, false);
        }
        if let Some((text, shown)) = now.news.filter(|news| news.1 > 0.0) {
            let (letters, h) = (15.0 * u, 36.0 * u);
            let width = (self.fonts.width(text, Font::Kaku, Weight::Bold, letters) + 36.0 * u).min(size.0 as f32);
            let (x, y) = ((size.0 as f32 - width) / 2.0, 16.0 * u);
            self.start(x, y, width + 1.0, h + 1.0);
            self.canvas.rounded(x, y, width, h, h / 2.0, DARK, 0.75);
            self.write(text, size.0 as f32 / 2.0, y + h / 2.0, letters, WHITE, 1.0);
            self.canvas.fade(shown.min(1.0));
            stage.add(&self.canvas, None, false);
        }
        if now.shown > 0.0 {
            self.buttons(size, scale, u, now);
            stage.add(&self.canvas, None, false);
        }
    }

    fn buttons(&mut self, size: (usize, usize), scale: f32, u: f32, now: &Now) {
        let places = places(size, scale);
        let (_, middle, y, _) = places[0];
        self.start(middle - 260.0 * u, y - 44.0 * u, 520.0 * u, 88.0 * u);
        let filter = middle - (62.0 + 18.0 + NAME / 2.0) * u;
        self.canvas.rounded(filter - (NAME / 2.0 + 36.0) * u, y - 20.0 * u, (NAME + 72.0) * u, 40.0 * u, 20.0 * u, DARK, 0.55);
        let width = self.fonts.width(now.filter, Font::Kaku, Weight::Bold, 15.0 * u);
        self.write(now.filter, filter, y, 15.0 * u * (NAME * u / width).min(1.0), WHITE, 1.0);
        for (button, x, y, r) in places {
            let hover = now.hover == Some(button);
            let dot = |canvas: &mut Canvas, r: f32, color: Color, alpha: f32| canvas.rounded(x - r, y - r, r * 2.0, r * 2.0, r, color, alpha);
            let canvas = &mut self.canvas;
            match button {
                Button::Photo => {
                    dot(canvas, r, WHITE, if hover { 1.0 } else { 0.92 });
                    dot(canvas, r - 3.0 * u, DARK, 0.85);
                    dot(canvas, r - if hover { 5.0 } else { 6.0 } * u, WHITE, 1.0);
                }
                Button::Record => {
                    dot(canvas, r, WHITE, if hover { 0.95 } else { 0.85 });
                    dot(canvas, r - 2.5 * u, DARK, 0.9);
                    let (half, round) = if now.recording.is_some() { (8.0 * u, 3.0 * u) } else { (13.0 * u, 13.0 * u) };
                    canvas.rounded(x - half, y - half, half * 2.0, half * 2.0, round, RED, 1.0);
                }
                Button::Timer | Button::Menu => {
                    dot(canvas, r, DARK, if hover { 0.85 } else { 0.55 });
                    if button == Button::Menu {
                        for line in [-1.0, 0.0, 1.0] {
                            canvas.rounded(x - 8.0 * u, y + line * 5.5 * u - 1.0 * u, 16.0 * u, 2.0 * u, 1.0 * u, WHITE, 1.0);
                        }
                    } else {
                        self.write(&format!("{}s", now.timer), x, y, 14.0 * u, WHITE, if now.timer > 0 { 1.0 } else { 0.6 });
                    }
                }
                Button::Previous | Button::Next => {
                    if hover {
                        dot(canvas, r, WHITE, 0.16);
                    }
                    // Panah dari dua garis bulat
                    let way = if button == Button::Next { 1.0 } else { -1.0 };
                    for i in -6..=6 {
                        let (dx, dy) = ((3.0 - i32::abs(i) as f32) * 0.9 * way * u, i as f32 * 0.95 * u);
                        canvas.rounded(x + dx - 1.1 * u, y + dy - 1.1 * u, 2.2 * u, 2.2 * u, 1.1 * u, WHITE, 1.0);
                    }
                }
                Button::Closer | Button::Farther => {}
            }
        }
        self.canvas.fade(now.shown.min(1.0));
    }

    fn start(&mut self, x: f32, y: f32, width: f32, height: f32) {
        self.canvas.reset(x.floor() as i32, y.floor() as i32, width.ceil() as usize + 1, height.ceil() as usize + 1);
    }

    fn write(&mut self, text: &str, x: f32, y: f32, size: f32, color: Color, alpha: f32) {
        let sprite = self.fonts.sprite(text, Font::Kaku, Weight::Bold, size);
        self.canvas.draw_all(&[Draw {
            place: Affine::new(x, y, 0.0, 0.0, 1.0, 1.0),
            center: (sprite.origin.0 + sprite.advance / 2.0, sprite.origin.1 - size * MIDDLE),
            sprite: &sprite, color, glow: None, alpha, blur: 0.0, ghost: 0.0,
        }]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_fit_in_every_window() {
        let mut shutter = Shutter::default();
        for size in [(64, 64), (200, 120), (480, 270), (960, 540), (1920, 1080)] {
            for scale in [1.0, 1.5, 2.0] {
                let places = places(size, scale);
                for (i, (button, x, y, r)) in places.iter().enumerate() {
                    assert_eq!(hit(size, scale, *x, *y), Some(*button));
                    assert!(places[..i].iter().all(|other| (other.1 - x).hypot(other.2 - y) > r + other.3));
                    if size.0 >= 480 {
                        assert!(x - r > 0.0 && x + r < size.0 as f32 && y - r > 0.0 && y + r < size.1 as f32, "{size:?}");
                    }
                }
                let mut stage = Stage { width: size.0, height: size.1, pixels: vec![0xff405060; size.0 * size.1] };
                shutter.draw(&mut stage, scale, &Now { shown: 0.7, hover: Some(Button::Photo), filter: "Hitam putih", timer: 10, recording: Some(75.0), countdown: Some(2.4), flash: 0.3, news: Some(("Foto tersimpan", 1.0)) });
                assert!(stage.pixels.iter().all(|p| p >> 24 == 255));
            }
        }
    }
}

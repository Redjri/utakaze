//! Mengolah satu gambar kamera dari awal sampai siap dipakai: ukuran, orang, wajah,
//! aksesori, lalu warnanya.
use crate::{look::{cut_green, Look, Style}, person::{head::Heads, Detector, Person}, settings::{Backdrop, Shape}, stage::{crop, develop, Photo}, wear::{Outfit, Wardrobe}};

/// Yang diminta pengguna untuk setiap gambar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Order {
    pub size: (usize, usize),
    pub mirror: bool,
    /// Perbesaran gambar kamera. 1 atau kurang = apa adanya.
    pub zoom: f32,
    /// Titik yang diperbesar, 0 sampai 1 dari kiri dan atas gambar aslinya.
    pub aim: (f32, f32),
    pub detect: bool,
    pub shape: Shape,
    /// Latarnya layar hijau, misalnya dari aplikasi avatar.
    pub green: bool,
    pub outfit: Outfit,
    pub style: Style,
}

/// Semua alatnya. Yang tidak dipakai dilepas dari memori.
#[derive(Default)]
pub struct Darkroom {
    detector: Option<Detector>,
    heads: Option<Heads>,
    wardrobe: Wardrobe,
    look: Look,
    /// Perbesaran saat ini, yang bergerak halus menuju pilihan pengguna.
    zoom: f32,
    /// Memori gambar lama yang siap dipakai lagi.
    spare: Option<(Vec<u32>, Vec<u8>)>,
}

impl Darkroom {
    pub fn process<'a>(&mut self, row: impl Fn(usize) -> &'a [u32], source: (usize, usize), order: &Order) -> Photo {
        let (width, height) = order.size;
        let wanted = order.zoom.max(1.0);
        let now = self.zoom.max(1.0);
        self.zoom = if (wanted - now).abs() < 0.01 { wanted } else { now + (wanted - now) * 0.3 };
        let (whole, source) = (source, crop(source, order.shape));
        // Memperbesar berarti hanya memakai sebagian gambarnya
        let part = |length: usize| ((length as f32 / self.zoom).round() as usize).clamp(1, length);
        let cut = (part(source.0), part(source.1));
        let start = |aim: f32, length: usize, part: usize| ((aim * length as f32 - part as f32 / 2.0).max(0.0) as usize).min(length - part);
        let (left, top) = (start(if self.zoom > 1.0 || whole.0 > source.0 { order.aim.0 } else { 0.5 }, whole.0, cut.0), start(order.aim.1, whole.1, cut.1));
        let (row, source) = (|y: usize| &row(y + top)[left..left + cut.0], cut);
        let (mut pixels, mut cover) = self.spare.take().unwrap_or_default();
        develop(row, source, order.size, order.mirror, &mut pixels);
        pixels.shrink_to(width * height);
        cover.clear();
        cover.shrink_to(width * height);
        let person = if order.green {
            self.detector = None;
            cut_green(&mut pixels, &mut cover, order.style.backdrop != Backdrop::Plain);
            Some(Person::from_cover(&cover, order.size))
        } else if order.detect {
            let mut person = self.detector.get_or_insert_with(Detector::default).look(&pixels, width, height);
            person.take_cover(&pixels, order.size, &mut cover);
            Some(person)
        } else {
            self.detector = None;
            None
        };
        if order.outfit.is_empty() {
            (self.heads, self.wardrobe) = (None, Wardrobe::default());
        } else {
            let heads = self.heads.get_or_insert_with(Heads::default).look(&pixels, width, height, person.as_ref().and_then(|person| person.body.as_ref()));
            self.wardrobe.dress(order.outfit, &heads, &mut pixels, &mut cover, order.size);
        }
        self.look.apply(order.style, &mut pixels, &cover, order.size);
        Photo { width, height, pixels, person, cover }
    }

    pub fn recycle(&mut self, photo: Photo) {
        self.spare = Some((photo.pixels, photo.cover));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tall_pictures_come_from_the_middle() {
        let rows: Vec<Vec<u32>> = (0..90).map(|_| (0..160).map(|x| if (55..105).contains(&x) { 0xffffffff } else { 0xff000000 }).collect()).collect();
        for (camera, short) in [((1280, 720), 720), ((1920, 1080), 1080)] {
            for shape in [Shape::Tall, Shape::Square] {
                let wanted = crate::stage::shaped(short, shape);
                assert_eq!(crate::stage::fit(crop(camera, shape), wanted), wanted);
            }
        }
        let order = Order { size: (50, 88), aim: (0.5, 0.36), shape: Shape::Tall, ..Default::default() };
        let photo = Darkroom::default().process(|y| &rows[y], (160, 90), &order);
        assert!(photo.pixels.iter().all(|p| *p == 0xffffffff) && photo.width == 50);
    }

    #[test]
    fn zoom_glides_to_the_middle_of_the_picture() {
        let rows: Vec<Vec<u32>> = (0..80).map(|y| (0..80).map(|x| if (20..60).contains(&x) && (20..60).contains(&y) { 0xffffffff } else { 0xff000000 }).collect()).collect();
        let mut room = Darkroom::default();
        let mut order = Order { size: (80, 80), aim: (0.5, 0.5), ..Default::default() };
        assert_eq!(room.process(|y| &rows[y], (80, 80), &order).pixels[0], 0xff000000);
        order.zoom = 2.0;
        assert_eq!(room.process(|y| &rows[y], (80, 80), &order).pixels[0], 0xff000000);
        for _ in 0..30 {
            room.process(|y| &rows[y], (80, 80), &order);
        }
        assert!(room.process(|y| &rows[y], (80, 80), &order).pixels.iter().all(|p| *p == 0xffffffff));
        // Diarahkan ke pojok, gambarnya tidak keluar dari pinggirnya
        order.aim = (0.0, 1.0);
        assert_eq!(room.process(|y| &rows[y], (80, 80), &order).pixels[79 * 80], 0xff000000);
    }
}

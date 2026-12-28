//! Mengolah satu gambar kamera dari awal sampai siap dipakai: ukuran, orang, wajah,
//! aksesori, lalu warnanya.
use crate::{look::{cut_green, Look, Style}, person::{head::Heads, Detector, Person}, settings::Backdrop, stage::{develop, Photo}, wear::{Outfit, Wardrobe}};

/// Yang diminta pengguna untuk setiap gambar.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Order {
    pub size: (usize, usize),
    pub mirror: bool,
    pub detect: bool,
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
    /// Memori gambar lama yang siap dipakai lagi.
    spare: Option<(Vec<u32>, Vec<u8>)>,
}

impl Darkroom {
    pub fn process<'a>(&mut self, row: impl Fn(usize) -> &'a [u32], source: (usize, usize), order: &Order) -> Photo {
        let (width, height) = order.size;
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

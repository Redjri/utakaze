//! Mengubah teks menjadi gambar kecil (sprite) yang bisa digerakkan dengan cepat.
use crate::settings::{Font, Weight};
use memmap2::Mmap;
use resvg::tiny_skia::{FillRule, Mask, Path, PathBuilder, Stroke, Transform};
use rustybuzz::{ttf_parser::{GlyphId, OutlineBuilder}, Face, UnicodeBuffer};
use std::{collections::HashMap, fs::File, hash::{Hash, Hasher}, path::{Path as FilePath, PathBuf}, sync::RwLock};
use unicode_segmentation::UnicodeSegmentation;

macro_rules! embedded {
    ($name:literal) => { Source::Embedded(include_bytes!(concat!("../assets/fonts/", $name, ".ttf"))) };
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Source {
    Embedded(&'static [u8]),
    /// File di folder font Windows. Dibaca langsung dari disk, jadi hampir tidak memakai RAM.
    System(&'static str),
    /// Font milik pengguna. Angkanya berbeda untuk setiap file.
    Own(u64),
}

/// File font sendiri yang sedang dipilih. Dibaca dari thread jendela dan thread lirik.
static OWN_FONT: RwLock<Option<PathBuf>> = RwLock::new(None);

pub fn use_own_font(file: Option<PathBuf>) {
    *OWN_FONT.write().unwrap() = file;
}

fn own_source() -> Source {
    let mut hasher = std::hash::DefaultHasher::new();
    OWN_FONT.read().unwrap().hash(&mut hasher);
    Source::Own(hasher.finish())
}

/// Apakah file ini benar-benar font yang bisa dipakai.
pub fn is_font(data: &[u8]) -> bool {
    Face::from_slice(data, 0).is_some_and(|face| face.glyph_index('a').is_some() || face.number_of_glyphs() > 20)
}

/// Font cadangan untuk huruf yang tidak ada di font utama.
#[cfg(not(target_arch = "wasm32"))]
const FALLBACK: &[Source] = &[
    Source::System("segoeuib.ttf"),  // Kiril, Yunani, Vietnam, Arab, Ibrani
    Source::System("YuGothB.ttc"),   // Jepang
    Source::System("malgunbd.ttf"),  // Korea
    Source::System("msyhbd.ttc"),    // Mandarin
    Source::System("LeelaUIb.ttf"),  // Thai
    Source::System("NirmalaB.ttf"),  // India
    Source::System("Nirmala.ttc"),
    Source::System("seguisym.ttf"),  // Simbol
];

/// Di Android fontnya dititipkan oleh aplikasinya lewat `give_font`, hanya saat diperlukan.
#[cfg(target_arch = "wasm32")]
const FALLBACK: &[Source] = &[Source::System("latin"), Source::System("cjk"), Source::System("other")];

/// Font titipan, dan huruf terakhir yang belum ada fontnya.
static GIVEN: RwLock<Vec<(&'static str, &'static [u8])>> = RwLock::new(Vec::new());
static MISSING: RwLock<Option<char>> = RwLock::new(None);

/// Font ini dipakai terus sampai aplikasi ditutup, jadi memorinya sengaja tidak dilepas.
pub fn give_font(name: &'static str, data: Vec<u8>) {
    let mut given = GIVEN.write().unwrap();
    given.retain(|font| font.0 != name);
    given.push((name, Box::leak(data.into_boxed_slice())));
}

pub fn take_missing() -> Option<char> {
    MISSING.write().unwrap().take()
}

fn primary(font: Font, weight: Weight) -> Source {
    match (font, weight) {
        (Font::Maru, Weight::Normal) => embedded!("zen-maru-gothic-400"),
        (Font::Maru, _) => embedded!("zen-maru-gothic-700"),
        (Font::Kaku, Weight::Normal) => embedded!("zen-kaku-gothic-new-400"),
        (Font::Kaku, _) => embedded!("zen-kaku-gothic-new-700"),
        (Font::Mincho, Weight::Normal) => embedded!("shippori-mincho-400"),
        (Font::Mincho, Weight::Medium) => embedded!("shippori-mincho-600"),
        (Font::Mincho, Weight::Bold) => embedded!("shippori-mincho-800"),
        (Font::Segoe, Weight::Normal) => Source::System("segoeui.ttf"),
        (Font::Segoe, Weight::Medium) => Source::System("seguisb.ttf"),
        (Font::Segoe, Weight::Bold) => Source::System("segoeuib.ttf"),
        (Font::Georgia, Weight::Normal) => Source::System("georgia.ttf"),
        (Font::Georgia, _) => Source::System("georgiab.ttf"),
        (Font::Fredoka, Weight::Normal) => embedded!("fredoka-500"),
        (Font::Fredoka, _) => embedded!("fredoka-700"),
        (Font::Playfair, Weight::Normal) => embedded!("playfair-display-500"),
        (Font::Playfair, _) => embedded!("playfair-display-800"),
        // Font berikut hanya punya satu ketebalan
        (Font::Anton, _) => embedded!("anton-400"),
        (Font::Bebas, _) => embedded!("bebas-neue-400"),
        (Font::Bangers, _) => embedded!("bangers-400"),
        (Font::Dela, _) => embedded!("dela-gothic-one-400"),
        (Font::Caveat, _) => embedded!("caveat-700"),
        (Font::Pacifico, _) => embedded!("pacifico-400"),
        (Font::Marker, _) => embedded!("permanent-marker-400"),
        (Font::Pixel, _) => embedded!("press-start-2p-400"),
        (Font::Own, _) => own_source(),
    }
}

fn system_folder() -> PathBuf {
    PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts")
}

/// Membuka font langsung dari disk, tanpa menyalinnya ke RAM.
fn map(file: &FilePath) -> Option<Face<'static>> {
    let file = File::open(file).ok()?;
    // Aman: file font tidak diubah selama aplikasi berjalan.
    // Sengaja tidak dilepas, karena font dipakai sampai aplikasi ditutup.
    let data: &'static Mmap = Box::leak(Box::new(unsafe { Mmap::map(&file) }.ok()?));
    Face::from_slice(data, 0)
}

struct Outline<'a> {
    path: &'a mut PathBuilder,
    scale: f32,
    x: f32,
    y: f32,
}

impl Outline<'_> {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.scale, self.y - y * self.scale)
    }
}

impl OutlineBuilder for Outline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.path.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.path.line_to(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let ((x1, y1), (x, y)) = (self.at(x1, y1), self.at(x, y));
        self.path.quad_to(x1, y1, x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let ((x1, y1), (x2, y2), (x, y)) = (self.at(x1, y1), self.at(x2, y2), self.at(x, y));
        self.path.cubic_to(x1, y1, x2, y2, x, y);
    }
    fn close(&mut self) {
        self.path.close();
    }
}

#[derive(Default)]
pub struct Fonts {
    loaded: HashMap<Source, Option<Face<'static>>>,
}

impl Fonts {
    fn face(&mut self, source: Source) -> Option<&Face<'static>> {
        self.loaded
            .entry(source)
            .or_insert_with(|| match source {
                Source::Embedded(data) => Face::from_slice(data, 0),
                Source::System(name) => match GIVEN.read().unwrap().iter().find(|font| font.0 == name) {
                    Some(font) => Face::from_slice(font.1, 0),
                    None if cfg!(target_arch = "wasm32") => None,
                    None => map(&system_folder().join(name)),
                },
                Source::Own(_) => OWN_FONT.read().unwrap().as_deref().and_then(map),
            })
            .as_ref()
    }

    /// Mencari font pertama yang memiliki huruf ini.
    fn source_for(&mut self, c: char, main: Source) -> Source {
        for source in std::iter::once(main).chain(FALLBACK.iter().copied()) {
            if self.face(source).is_some_and(|face| face.glyph_index(c).is_some()) {
                return source;
            }
        }
        if !c.is_control() {
            *MISSING.write().unwrap() = Some(c);
        }
        main
    }

    /// Menyusun teks menjadi garis bentuk huruf. Titik awalnya di garis dasar kiri.
    pub fn outline(&mut self, text: &str, font: Font, weight: Weight, size: f32) -> (Option<Path>, f32) {
        let mut main = primary(font, weight);
        if self.face(main).is_none() {
            main = primary(Font::Maru, weight);
        }
        let mut runs: Vec<(Source, String)> = Vec::new();
        for c in text.chars() {
            let source = match runs.last() {
                Some((source, _)) if c.is_whitespace() => *source,
                _ => self.source_for(c, main),
            };
            match runs.last_mut() {
                Some((last, run)) if *last == source => run.push(c),
                _ => runs.push((source, c.to_string())),
            }
        }
        let mut path = PathBuilder::new();
        let mut x = 0.0;
        for (source, run) in runs {
            let Some(face) = self.face(source) else { continue };
            let scale = size / face.units_per_em() as f32;
            let mut buffer = UnicodeBuffer::new();
            buffer.push_str(&run);
            let shaped = rustybuzz::shape(face, &[], buffer);
            for (info, place) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
                let mut outline = Outline { path: &mut path, scale, x: x + place.x_offset as f32 * scale, y: -place.y_offset as f32 * scale };
                face.outline_glyph(GlyphId(info.glyph_id as u16), &mut outline);
                x += place.x_advance as f32 * scale;
            }
        }
        (path.finish(), x)
    }

    pub fn width(&mut self, text: &str, font: Font, weight: Weight, size: f32) -> f32 {
        self.outline(text, font, weight, size).1
    }

    pub fn sprite(&mut self, text: &str, font: Font, weight: Weight, size: f32) -> Sprite {
        let (path, advance) = self.outline(text, font, weight, size);
        Sprite::new(path, advance, size, 0.0)
    }

    /// Huruf gemuk dan membulat, seperti cairan kental.
    pub fn thick_sprite(&mut self, text: &str, font: Font, weight: Weight, size: f32) -> Sprite {
        let (path, advance) = self.outline(text, font, weight, size);
        Sprite::new(path, advance + size * 0.045, size, size * 0.075)
    }
}

/// Bagian sprite: (kiri, atas, kanan, bawah) dalam piksel.
pub type Area = (usize, usize, usize, usize);

/// Gambar satu kata atau huruf dalam tiga lapis: isi, garis luar gelap, dan cahaya lembut.
pub struct Sprite {
    pub width: usize,
    pub height: usize,
    /// Letak garis dasar kiri di dalam gambar.
    pub origin: (f32, f32),
    pub advance: f32,
    pub fill: Vec<u8>,
    pub shade: Vec<u8>,
    pub soft: Vec<u8>,
    /// Bagian yang berisi huruf, tanpa ruang untuk bayangan. Mempercepat penggambaran.
    pub inside: Area,
}

/// Tengah huruf kira-kira sepertiga ukuran font di atas garis dasar.
pub const MIDDLE: f32 = 0.34;

fn blur(pixels: &mut [u8], width: usize, height: usize, radius: usize) {
    let window = (radius * 2 + 1) as u32;
    let mut line = Vec::with_capacity(width.max(height));
    let mut pass = |start: usize, step: usize, count: usize| {
        line.clear();
        line.extend((0..count).map(|i| pixels[start + i * step]));
        let mut sum: u32 = line.iter().take(radius + 1).map(|v| *v as u32).sum();
        for i in 0..count {
            pixels[start + i * step] = (sum / window) as u8;
            sum += line.get(i + radius + 1).map_or(0, |v| *v as u32);
            sum -= if i >= radius { line[i - radius] as u32 } else { 0 };
        }
    };
    for _ in 0..2 {
        (0..height).for_each(|y| pass(y * width, 1, width));
        (0..width).for_each(|x| pass(x, width, height));
    }
}

impl Sprite {
    /// Bentuk bebas. Titik (0, 0) di garisnya ada di `origin`.
    pub fn shape(path: Option<Path>, size: f32) -> Sprite {
        Sprite::new(path, 0.0, size, 0.0)
    }

    /// Bentuk dari cahaya: tanpa bayangan gelap di sekelilingnya.
    pub fn light(path: Option<Path>, size: f32) -> Sprite {
        Sprite { shade: Vec::new(), ..Sprite::shape(path, size) }
    }

    /// `thicken` = tebal tambahan di sekeliling huruf, dalam piksel.
    fn new(path: Option<Path>, advance: f32, size: f32, thicken: f32) -> Sprite {
        let radius = (size * 0.13).max(1.5) as usize;
        let edge = (size * 0.12).clamp(2.0, 5.0);
        let pad = radius * 2 + (edge + thicken) as usize + 2;
        let bounds = path.as_ref().map(|p| p.bounds());
        let Some((path, bounds)) = path.as_ref().zip(bounds) else {
            return Sprite { width: 0, height: 0, origin: (0.0, 0.0), advance, fill: vec![], shade: vec![], soft: vec![], inside: (0, 0, 0, 0) };
        };
        let origin = (pad as f32 - bounds.left().floor(), pad as f32 - bounds.top().floor());
        let width = bounds.width().ceil() as usize + pad * 2 + 2;
        let height = bounds.height().ceil() as usize + pad * 2 + 2;
        let place = Transform::from_translate(origin.0, origin.1);

        let mut mask = Mask::new(width as u32, height as u32).expect("ukuran sprite lebih dari nol");
        mask.fill_path(path, FillRule::Winding, true, place);
        let line = |width: f32| Stroke { width, line_cap: resvg::tiny_skia::LineCap::Round, line_join: resvg::tiny_skia::LineJoin::Round, ..Default::default() };
        if let Some(border) = path.stroke(&line(thicken), 1.0).filter(|_| thicken > 0.0) {
            mask.fill_path(&border, FillRule::Winding, true, place);
        }
        let fill = mask.data().to_vec();

        let stroke = line(edge + thicken);
        if let Some(border) = path.stroke(&stroke, 1.0) {
            mask.fill_path(&border, FillRule::Winding, true, place);
        }
        let mut soft = fill.clone();
        blur(&mut soft, width, height, radius);
        let mut shadow = mask.data().to_vec();
        blur(&mut shadow, width, height, radius);
        let shade = mask.data().iter().zip(&shadow).map(|(edge, shadow)| {
            let (edge, shadow) = (*edge as f32 * 0.5 / 255.0, *shadow as f32 * 0.62 / 255.0);
            ((edge + shadow * (1.0 - edge)) * 255.0) as u8
        }).collect();
        let edge = (thicken / 2.0).ceil() as usize + 2;
        let inside = (pad - edge.min(pad), pad - edge.min(pad), (width - pad + edge).min(width), (height - pad + edge).min(height));
        Sprite { width, height, origin, advance, fill, shade, soft, inside }
    }

    pub fn whole(&self) -> Area {
        (0, 0, self.width, self.height)
    }

    /// Memori yang dipakai, dalam byte.
    pub fn bytes(&self) -> usize {
        self.fill.len() * 3
    }
}

/// Huruf Arab, Ibrani, dan aksara India saling menyambung, jadi tidak boleh dipisah.
pub fn split_letters(text: &str) -> Vec<&str> {
    if text.chars().any(|c| matches!(c, '\u{590}'..='\u{8ff}' | '\u{900}'..='\u{dff}')) {
        return vec![text];
    }
    text.graphemes(true).collect()
}

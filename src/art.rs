//! Gambar setiap tema: pemandangan di jendela kontrol dan emblem kecil di overlay.
use crate::settings::Theme;
use resvg::{tiny_skia::{Pixmap, Transform}, usvg::{Options, Tree}};

macro_rules! scene {
    ($name:literal) => { include_str!(concat!("../assets/scenes/", $name, ".svg")) };
}

fn render(svg: &str, width: u32, height: u32) -> Pixmap {
    let mut image = Pixmap::new(width.max(1), height.max(1)).expect("ukuran gambar sah");
    match Tree::from_str(svg, &Options::default()) {
        Ok(tree) => {
            // Penuhi seluruh bidang. Yang berlebih dipotong dari atas dan samping.
            let scale = (width as f32 / tree.size().width()).max(height as f32 / tree.size().height());
            let x = (width as f32 - tree.size().width() * scale) / 2.0;
            let y = height as f32 - tree.size().height() * scale;
            resvg::render(&tree, Transform::from_row(scale, 0.0, 0.0, scale, x, y), &mut image.as_mut());
        }
        Err(error) => eprintln!("Gambar tema tidak terbaca: {error}"),
    }
    image
}

/// Bentuk bulan: 0 = bulan baru, 1 = purnama.
fn moon(progress: f32) -> String {
    let width = 46.0 * (1.0 - 2.0 * progress).abs();
    let sweep = (progress >= 0.5) as u8;
    format!("<path fill=\"#e9dfc8\" d=\"M0 -46A46 46 0 0 1 0 46A{width:.2} 46 0 0 {sweep} 0 -46Z\"/>")
}

fn emblem_svg(theme: Theme, progress: f32) -> String {
    match theme {
        Theme::Santai => scene!("santai-emblem").into(),
        Theme::Bebek => scene!("bebek-emblem").into(),
        Theme::Kucing => scene!("kucing-emblem").into(),
        Theme::Bulan => format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-50 -50 100 100\"><circle r=\"46\" fill=\"#4a4366\" opacity=\".6\"/>{}</svg>", moon(progress)),
    }
}

/// Bebek dan anak-anaknya untuk elemen bergerak.
pub fn duck(width: u32) -> Pixmap {
    let svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"-136 -48 200 92\">{}</svg>", scene!("bebek-mover"));
    render(&svg, width, width * 92 / 200)
}

/// Gambar kecil yang terisi perlahan, dari samar menjadi penuh.
pub struct Emblem {
    theme: Theme,
    size: u32,
    step: i32,
    image: Pixmap,
}

impl Emblem {
    pub fn new(theme: Theme, size: u32) -> Emblem {
        Emblem { theme, size, step: 200, image: render(&emblem_svg(theme, 1.0), size, size) }
    }

    /// Mengembalikan gambar dan seberapa tinggi bagian yang sudah penuh (0-1).
    pub fn image(&mut self, progress: f32) -> (&Pixmap, f32) {
        let progress = progress.clamp(0.0, 1.0);
        if self.theme != Theme::Bulan {
            return (&self.image, progress);
        }
        let step = (progress * 200.0).round() as i32;
        if step != self.step {
            self.step = step;
            self.image = render(&emblem_svg(self.theme, step as f32 / 200.0), self.size, self.size);
        }
        (&self.image, 1.0)
    }
}

/// Pemandangan di jendela kontrol. Bagian yang bergerak ada di antara belakang dan depan.
pub struct Scene {
    theme: Theme,
    back: Pixmap,
    front: Pixmap,
    image: Pixmap,
    step: i32,
}

impl Scene {
    pub fn new(theme: Theme, width: u32, height: u32) -> Scene {
        let (back, front) = match theme {
            Theme::Santai => (scene!("santai-back"), scene!("santai-front")),
            Theme::Bebek => (scene!("bebek-back"), scene!("bebek-front")),
            Theme::Kucing => (scene!("kucing-back"), scene!("kucing-front")),
            Theme::Bulan => (scene!("bulan-back"), scene!("bulan-front")),
        };
        Scene { theme, back: render(back, width, height), front: render(front, width, height), image: Pixmap::new(width.max(1), height.max(1)).unwrap(), step: -1 }
    }

    pub fn matches(&self, theme: Theme, width: u32, height: u32) -> bool {
        self.theme == theme && self.back.width() == width && self.back.height() == height
    }

    /// Menggambar pemandangan pada posisi lagu tertentu (0-1).
    pub fn at(&mut self, progress: f32) -> &Pixmap {
        let step = (progress.clamp(0.0, 1.0) * 400.0).round() as i32;
        if step != self.step {
            self.step = step;
            let p = step as f32 / 400.0;
            let mix = |from: f32, to: f32, p: f32| from + (to - from) * p;
            let (transform, art) = match self.theme {
                // Matahari turun ke laut
                Theme::Santai => (format!("translate({} {})", mix(152.0, 162.0, p), mix(92.0, 232.0, p.powf(1.2))), scene!("santai-mover").to_string()),
                // Bebek berenang menyeberangi kolam
                Theme::Bebek => (format!("translate({} {}) rotate({})", mix(74.0, 248.0, p), 252.0 + (p * 60.0).sin() * 1.2, (p * 60.0).sin() * 1.2), scene!("bebek-mover").to_string()),
                // Bulan melintas di balik jendela, di belakang kucing
                Theme::Kucing => (format!("translate({} {})", mix(62.0, 238.0, p), 84.0 - (p * 3.14).sin() * 18.0), scene!("kucing-mover").to_string()),
                Theme::Bulan => ("translate(190 118) scale(1.12)".into(), format!("<circle r=\"46\" fill=\"#3d3756\"/>{}", moon(p))),
            };
            let mover = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 300 360\"><g transform=\"{transform}\">{art}</g></svg>");
            self.image.data_mut().copy_from_slice(self.back.data());
            let layer = render(&mover, self.back.width(), self.back.height());
            for layer in [&layer, &self.front] {
                self.image.draw_pixmap(0, 0, layer.as_ref(), &Default::default(), Transform::identity(), None);
            }
            add_grain(&mut self.image);
        }
        &self.image
    }
}

/// Butiran halus seperti kertas, supaya gradasinya tidak terlihat licin.
fn add_grain(image: &mut Pixmap) {
    let mut seed = 0x9e3779b9u32;
    for pixel in image.data_mut().chunks_exact_mut(4) {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        let noise = (seed >> 24) as i32 % 11 - 5;
        for value in &mut pixel[..3] {
            *value = (*value as i32 + noise).clamp(0, 255) as u8;
        }
    }
}

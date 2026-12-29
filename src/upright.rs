//! Letak lirik di gambar tegak, misalnya layar HP atau video 9:16.
use crate::{
    person::{Body, Person as Seen, COLUMNS, ROWS},
    settings::{Person, Place, Settings},
};

/// Lebar gambar tegak jauh lebih kecil, jadi ukuran hurufnya mengikuti lebarnya.
pub fn scale(width: f32, height: f32) -> f32 {
    (height / 800.0).min(width / 520.0)
}

/// Wajah yang dekat akan mendorong efeknya ke luar gambar tegak.
pub fn narrow(body: Body) -> Body {
    Body { head_width: body.head_width.min(0.30), width: body.width.min(0.62), ..body }
}

#[derive(Default)]
pub struct Upright {
    /// Di bawah wajah (benar), atau di atasnya.
    below: bool,
    line: f32,
}

impl Upright {
    /// Selfie memenuhi gambarnya, jadi hampir tidak ada tempat kosong. Liriknya boleh lewat di
    /// depan badan, asalkan tidak menutupi wajah. Mengembalikan kisi tempat yang harus dihindari.
    pub fn arrange(&mut self, person: Option<&Seen>, body: &Body, delta: f32, settings: &mut Settings, (width, height): (f32, f32), scale: f32) -> [f32; COLUMNS * ROWS] {
        let face = person.is_some() && settings.person == Person::Around;
        self.below = !face || body.head.1 < if self.below { 0.62 } else { 0.48 };
        let radius = (body.head_width * 0.62, body.head_width * 0.8 * width / height);
        let edge = if self.below { (body.head.1 + radius.1 + 0.16).clamp(0.62, 0.80) } else { (body.head.1 - radius.1 - 0.14).clamp(0.20, 0.36) };
        self.line += (edge - self.line) * if self.line == 0.0 { 1.0 } else { 1.0 - (-delta / 0.5).exp() };
        (settings.position, settings.width, settings.offset_x) = (Place::Center, 88.0, 0.0);
        settings.offset_y = (self.line - 0.5) * height / scale;
        let mut grid = person.map_or([0.0; COLUMNS * ROWS], |person| person.grid);
        for (i, v) in grid.iter_mut().enumerate() {
            let (x, y) = ((i % COLUMNS) as f32 / COLUMNS as f32 + 0.016, (i / COLUMNS) as f32 / ROWS as f32 + 0.028);
            let on_face = face && ((x - body.head.0) / radius.0).powi(2) + ((y - body.head.1) / radius.1).powi(2) < 1.0;
            // Pinggir atas sering tertutup tombol aplikasi
            *v = if on_face || y < 0.10 { 1.0 } else { *v * 0.15 };
        }
        grid
    }
}

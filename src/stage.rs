//! Panggung: memadukan gambar kamera dengan lirik, bisa di belakang orangnya.
use crate::{canvas::Canvas, person::Person, settings::{Color, Shape}};

/// Satu gambar kamera yang siap dipakai.
pub struct Photo {
    pub width: usize,
    pub height: usize,
    /// 0xAARRGGBB
    pub pixels: Vec<u32>,
    pub person: Option<Person>,
    /// Tutupan orang dan aksesorinya di setiap piksel (0-255). Kosong kalau tidak dikenali.
    pub cover: Vec<u8>,
}

/// Di atas ini lirik sudah cukup tajam, dan komputernya tidak perlu bekerja lebih keras.
const MOST_HEIGHT: usize = 1080;

/// Bagian tengah gambar kamera dengan bentuk pilihan pengguna.
pub fn crop((width, height): (usize, usize), shape: Shape) -> (usize, usize) {
    match shape {
        Shape::Wide => (width, height),
        Shape::Square => (width.min(height), width.min(height)),
        Shape::Tall => { let width = width.min(height * 9 / 16); (width, (width * 16 / 9).min(height)) }
    }
}

/// Ukuran foto dan video untuk setiap bentuk. `short` = sisi pendeknya.
pub fn shaped(short: usize, shape: Shape) -> (usize, usize) {
    match shape {
        Shape::Wide => (short * 16 / 9, short),
        Shape::Tall => (short, short * 16 / 9),
        Shape::Square => (short, short),
    }
}

/// Ukuran terbesar yang muat di jendela tanpa mengubah bentuk gambarnya.
pub fn fit(source: (usize, usize), area: (usize, usize)) -> (usize, usize) {
    let most = if source.1 > source.0 { MOST_HEIGHT * 16 / 9 } else { MOST_HEIGHT };
    let zoom = (area.0 as f32 / source.0 as f32).min(area.1.min(most) as f32 / source.1 as f32);
    // Video hanya bisa memakai ukuran genap
    let size = |length: usize| ((length as f32 * zoom / 2.0).round() as usize * 2).max(64);
    (size(source.0), size(source.1))
}

/// Menyalin gambar kamera ke ukuran `size`, dan dicerminkan jika perlu.
/// `row` memberi satu baris gambar aslinya, jadi tidak perlu salinan utuh di memori.
pub fn develop<'a>(row: impl Fn(usize) -> &'a [u32], source: (usize, usize), size: (usize, usize), mirror: bool, out: &mut Vec<u32>) {
    out.clear();
    if source == size {
        for y in 0..source.1 {
            if mirror { out.extend(row(y).iter().rev().map(|p| p | 0xff000000)) } else { out.extend(row(y).iter().map(|p| p | 0xff000000)) }
        }
        return;
    }
    let place = |i: usize, new: usize, old: usize| {
        let at = (((i as f32 + 0.5) * old as f32 / new as f32 - 0.5).max(0.0) * 256.0) as usize;
        ((at >> 8).min(old - 1), (at & 255) as u32)
    };
    let columns: Vec<(usize, usize, u32)> = (0..size.0).map(|x| {
        let (first, part) = place(if mirror { size.0 - 1 - x } else { x }, size.0, source.0);
        (first, (first + 1).min(source.0 - 1), part)
    }).collect();
    for y in 0..size.1 {
        let (first, part) = place(y, size.1, source.1);
        let (upper, lower) = (row(first), row((first + 1).min(source.1 - 1)));
        out.extend(columns.iter().map(|&(a, b, across)| mix(mix(upper[a], upper[b], across), mix(lower[a], lower[b], across), part) | 0xff000000));
    }
}

/// Campuran dua piksel: `part` 0 = `a`, 256 = `b`. Dua warna dihitung sekaligus.
#[inline(always)]
pub fn mix(a: u32, b: u32, part: u32) -> u32 {
    let even = ((a & 0xff00ff) * (256 - part) + (b & 0xff00ff) * part) >> 8 & 0xff00ff;
    let odd = ((a >> 8 & 0xff00ff) * (256 - part) + (b >> 8 & 0xff00ff) * part) & 0xff00ff00;
    even | odd
}

/// Mengalikan ketiga warna dengan `amount` (0-256).
#[inline(always)]
pub fn scale(pixel: u32, amount: u32) -> u32 {
    ((pixel & 0xff00ff) * amount >> 8 & 0xff00ff) | ((pixel >> 8 & 0xff00ff) * amount & 0xff00ff00)
}

/// Gambar akhir yang ditampilkan di jendela kamera.
#[derive(Default)]
pub struct Stage {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u32>,
}

impl Stage {
    /// Memulai gambar baru: dari kamera, atau warna polos seukuran `empty` selama belum ada.
    pub fn begin(&mut self, photo: Option<&Photo>, empty: (usize, usize), plain: Color) {
        self.pixels.clear();
        match photo {
            Some(photo) => {
                (self.width, self.height) = (photo.width, photo.height);
                self.pixels.extend_from_slice(&photo.pixels);
            }
            None => {
                (self.width, self.height) = empty;
                self.pixels.resize(empty.0 * empty.1, 0xff000000 | (plain.0 as u32) << 16 | (plain.1 as u32) << 8 | plain.2 as u32);
            }
        }
    }

    /// Menumpuk satu potongan lirik. Dengan `person`, orangnya tetap berada di depan lirik.
    pub fn add(&mut self, canvas: &Canvas, photo: Option<&Photo>, behind: bool) {
        let cover = photo.filter(|photo| behind && photo.cover.len() == photo.pixels.len()).map(|photo| &photo.cover);
        let left = canvas.x.max(0) as usize;
        let right = (canvas.x + canvas.width as i32).clamp(0, self.width as i32) as usize;
        if left >= right {
            return;
        }
        for (i, row) in canvas.pixels.chunks_exact(canvas.width).enumerate() {
            let y = canvas.y + i as i32;
            if y < 0 || y as usize >= self.height {
                continue;
            }
            let y = y as usize;
            let row = &row[(left as i32 - canvas.x) as usize..][..right - left];
            // Bagian kosong di kiri dan kanan dilewati
            let Some(first) = row.iter().position(|p| *p != 0) else { continue };
            let last = row.iter().rposition(|p| *p != 0).unwrap() + 1;
            let (from, row) = (y * self.width + left + first, &row[first..last]);
            let under = &mut self.pixels[from..from + row.len()];
            match cover {
                Some(cover) => {
                    for ((under, pixel), cover) in under.iter_mut().zip(row).zip(&cover[from..from + row.len()]) {
                        if *pixel != 0 && *cover < 255 {
                            put(under, scale(*pixel, 256 - *cover as u32));
                        }
                    }
                }
                None => under.iter_mut().zip(row).filter(|(_, pixel)| **pixel != 0).for_each(|(under, pixel)| put(under, *pixel)),
            }
        }
    }
}

/// `pixel` sudah dikalikan transparansinya (premultiplied).
#[inline(always)]
pub fn put(under: &mut u32, pixel: u32) {
    let keep = 255 - (pixel >> 24);
    let keep = keep + (keep >> 7); // 0-256
    *under = pixel.wrapping_add(scale(*under, keep)) | 0xff000000;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::person::tests::someone;

    #[test]
    fn small_and_mirrored_pictures() {
        let source: Vec<u32> = (0..640 * 480).map(|i| 0xff000000 | if i % 640 < 320 { 0xffffff } else { 0 }).collect();
        let mut out = Vec::new();
        let row = |y: usize| &source[y * 640..][..640];
        assert_eq!(fit((640, 480), (1280, 720)), (960, 720));
        assert_eq!(fit((1280, 720), (3840, 2160)), (1920, 1080));
        for size in [(960, 720), (640, 480), (320, 240)] {
            develop(row, (640, 480), size, false, &mut out);
            assert!(out.len() == size.0 * size.1 && out[10] == 0xffffffff && out[size.0 - 10] == 0xff000000);
            develop(row, (640, 480), size, true, &mut out);
            assert!(out[10] == 0xff000000 && out[size.0 - 10] == 0xffffffff);
        }
    }

    #[test]
    fn the_person_stays_in_front_of_the_lyrics() {
        let pixels = vec![0xff808080; 1280 * 720];
        let (mut person, mut cover) = (someone(8..16, 0), Vec::new());
        person.take_cover(&pixels, (1280, 720), &mut cover);
        let photo = Photo { width: 1280, height: 720, pixels, person: Some(person), cover };
        let mut canvas = Canvas::default();
        canvas.reset(-20, 340, 1400, 20);
        canvas.pixels.fill(0xffff0000);
        let mut stage = Stage::default();
        for behind in [true, false] {
            stage.begin(Some(&photo), (0, 0), Color(0, 0, 0));
            stage.add(&canvas, Some(&photo), behind);
            let at = |x: usize| stage.pixels[350 * 1280 + x] >> 8 & 255;
            assert!(at(60) < 8 && at(1200) < 8);
            assert_eq!(at(480) > 120, behind);
        }
    }
}

//! Menyiapkan gambar sesuai ukuran dan bentuk yang diminta aplikasi.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Nv12,
    Yuy2,
    Rgb24,
}

/// Satu pilihan gambar yang ditawarkan ke aplikasi.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Format {
    pub shape: Shape,
    pub width: usize,
    pub height: usize,
}

const SIZES: [(usize, usize); 5] = [(1280, 720), (1920, 1080), (960, 540), (640, 360), (640, 480)];
const SHAPES: [Shape; 3] = [Shape::Nv12, Shape::Yuy2, Shape::Rgb24];
pub const COUNT: usize = SIZES.len() * SHAPES.len();

impl Format {
    pub fn get(index: usize) -> Option<Format> {
        let (width, height) = *SIZES.get(index / SHAPES.len())?;
        Some(Format { shape: SHAPES[index % SHAPES.len()], width, height })
    }

    pub fn bits(self) -> usize {
        match self.shape {
            Shape::Nv12 => 12,
            Shape::Yuy2 => 16,
            Shape::Rgb24 => 24,
        }
    }

    pub fn bytes(self) -> usize {
        self.width * self.height * self.bits() / 8
    }
}

/// Tulisan "buka aplikasinya dulu": 640 x 120, seberapa terang setiap piksel.
const NOTE: &[u8] = include_bytes!("note.gray");
const NOTE_SIZE: (usize, usize) = (640, 120);

#[derive(Default)]
pub struct Painter {
    ready: Vec<u8>,
}

impl Painter {
    /// `source` = gambar NV12 dan ukurannya, atau kosong kalau Utakaze Camera belum dibuka.
    pub fn paint(&mut self, source: Option<(&[u8], (usize, usize))>, format: Format, out: &mut [u8]) {
        let (width, height) = (format.width, format.height);
        if out.len() < format.bytes() {
            return;
        }
        let direct = matches!(source, Some((_, size)) if size == (width, height));
        if !direct {
            self.ready.resize(width * height * 3 / 2, 0);
            let (light, color) = self.ready.split_at_mut(width * height);
            light.fill(if source.is_some() { 16 } else { 30 });
            color.fill(128);
            match source {
                Some((pixels, (w, h))) => {
                    // Seluruh gambarnya tetap terlihat, sisanya hitam
                    let zoom = (width as f32 / w as f32).min(height as f32 / h as f32);
                    let fit = |length: usize, room: usize| ((length as f32 * zoom / 2.0).round() as usize * 2).clamp(2, room);
                    let (fw, fh) = (fit(w, width), fit(h, height));
                    let (x, y) = ((width - fw) / 4 * 2, (height - fh) / 4 * 2);
                    resize::<1>(&pixels[..w * h], (w, h), &mut light[y * width + x..], width, (fw, fh));
                    resize::<2>(&pixels[w * h..], (w / 2, h / 2), &mut color[y / 2 * width + x..], width, (fw / 2, fh / 2));
                }
                None => {
                    let (nw, nh) = (width.min(NOTE_SIZE.0), NOTE_SIZE.1 * width.min(NOTE_SIZE.0) / NOTE_SIZE.0);
                    let (x, y) = ((width - nw) / 2, (height - nh) / 2);
                    for row in 0..nh {
                        for column in 0..nw {
                            let ink = NOTE[row * NOTE_SIZE.1 / nh * NOTE_SIZE.0 + column * NOTE_SIZE.0 / nw] as usize;
                            light[(y + row) * width + x + column] = (30 + ink * 200 / 255) as u8;
                        }
                    }
                }
            }
        }
        let ready: &[u8] = if direct { source.unwrap().0 } else { &self.ready };
        let (light, color) = ready.split_at(width * height);
        match format.shape {
            Shape::Nv12 => out[..ready.len()].copy_from_slice(ready),
            Shape::Yuy2 => {
                for (y, row) in out.chunks_exact_mut(width * 2).enumerate().take(height) {
                    let (light, color) = (&light[y * width..][..width], &color[y / 2 * width..][..width]);
                    for ((out, light), color) in row.chunks_exact_mut(4).zip(light.chunks_exact(2)).zip(color.chunks_exact(2)) {
                        out.copy_from_slice(&[light[0], color[0], light[1], color[1]]);
                    }
                }
            }
            Shape::Rgb24 => {
                // Windows menyimpan warna biasa dari baris terbawah
                for (y, row) in out.chunks_exact_mut(width * 3).enumerate().take(height) {
                    let y = height - 1 - y;
                    let (light, color) = (&light[y * width..][..width], &color[y / 2 * width..][..width]);
                    for ((out, light), color) in row.chunks_exact_mut(6).zip(light.chunks_exact(2)).zip(color.chunks_exact(2)) {
                        let (u, v) = (color[0] as i32 - 128, color[1] as i32 - 128);
                        for (out, light) in out.chunks_exact_mut(3).zip(light) {
                            let c = 298 * (*light as i32 - 16) + 128;
                            // BT.709, sama seperti saat gambarnya dibuat
                            for (out, value) in out.iter_mut().zip([c + 541 * u, c - 55 * u - 136 * v, c + 459 * v]) {
                                *out = (value >> 8).clamp(0, 255) as u8;
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Mengubah ukuran dengan halus. `N` = banyak angka di setiap titik.
fn resize<const N: usize>(from: &[u8], (w, h): (usize, usize), to: &mut [u8], stride: usize, (width, height): (usize, usize)) {
    let place = |i: usize, from: usize, to: usize| {
        let at = (((i as f32 + 0.5) * from as f32 / to as f32 - 0.5).max(0.0) * 256.0) as usize;
        let first = (at >> 8).min(from - 1);
        (first, (first + 1).min(from - 1), (at & 255) as u32)
    };
    let columns: Vec<_> = (0..width).map(|x| place(x, w, width)).collect();
    for y in 0..height {
        let (top, bottom, down) = place(y, h, height);
        let (top, bottom) = (&from[top * w * N..][..w * N], &from[bottom * w * N..][..w * N]);
        for (out, (a, b, across)) in to[y * stride..][..width * N].chunks_exact_mut(N).zip(&columns) {
            for i in 0..N {
                let mix = |row: &[u8]| row[a * N + i] as u32 * (256 - across) + row[b * N + i] as u32 * across;
                out[i] = ((mix(top) * (256 - down) + mix(bottom) * down) >> 16) as u8;
            }
        }
    }
}

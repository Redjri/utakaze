//! Jendela transparan kecil, satu untuk setiap potongan lirik.
use crate::canvas::Canvas;
use windows::{
    core::w,
    Win32::{
        Foundation::{COLORREF, HWND, POINT, SIZE},
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::*,
    },
};

pub const CLASS: windows::core::PCWSTR = w!("UtakazeLyrics");

/// Jendela yang bisa menampilkan kanvas dengan transparansi per piksel.
pub struct Layer {
    pub window: HWND,
    key: Option<u64>,
    fresh: bool,
    memory: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    size: (usize, usize),
    /// Letak dan ukuran yang terakhir ditampilkan.
    shown: (i32, i32, usize, usize),
}

impl Layer {
    /// `solid` berarti jendela menerima klik mouse. Biasanya klik diteruskan ke belakangnya.
    pub fn new(topmost: bool, solid: bool) -> windows::core::Result<Layer> {
        let mut style = WS_EX_LAYERED | WS_EX_TOOLWINDOW;
        if !solid {
            style |= WS_EX_TRANSPARENT | WS_EX_NOACTIVATE;
        }
        if topmost {
            style |= WS_EX_TOPMOST;
        }
        unsafe {
            let window = CreateWindowExW(style, CLASS, w!("Utakaze Lyrics"), WS_POPUP, 0, 0, 1, 1, None, None, None, None)?;
            Ok(Layer { window, key: None, fresh: true, memory: CreateCompatibleDC(None), bitmap: HBITMAP::default(), old: HGDIOBJ::default(), bits: std::ptr::null_mut(), size: (0, 0), shown: (0, 0, 0, 0) })
        }
    }

    /// Menyiapkan bidang gambar. Ukurannya hanya bertambah jika memang kurang.
    fn reserve(&mut self, width: usize, height: usize) -> bool {
        if width <= self.size.0 && height <= self.size.1 {
            return true;
        }
        let size = (width.max(self.size.0).next_multiple_of(32), height.max(self.size.1).next_multiple_of(16));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.0 as i32,
                biHeight: -(size.1 as i32), // Minus berarti baris pertama ada di atas
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let mut bits = std::ptr::null_mut();
            let Ok(bitmap) = CreateDIBSection(Some(self.memory), &info, DIB_RGB_COLORS, &mut bits, None, 0) else { return false };
            let previous = SelectObject(self.memory, bitmap.into());
            if self.bitmap.is_invalid() {
                self.old = previous;
            } else {
                let _ = DeleteObject(self.bitmap.into());
            }
            (self.bitmap, self.bits, self.size) = (bitmap, bits as *mut u32, size);
        }
        true
    }

    pub fn show(&mut self, canvas: &Canvas, origin: (i32, i32)) {
        if canvas.width == 0 || canvas.height == 0 || !self.reserve(canvas.width, canvas.height) {
            return;
        }
        let shown = (canvas.x + origin.0, canvas.y + origin.1, canvas.width, canvas.height);
        let mut changed = self.fresh || shown != self.shown;
        self.shown = shown;
        for (y, row) in canvas.pixels.chunks_exact(canvas.width).enumerate() {
            // Aman: reserve() menjamin bidangnya cukup untuk setiap baris
            let old = unsafe { std::slice::from_raw_parts_mut(self.bits.add(y * self.size.0), canvas.width) };
            if old != row {
                old.copy_from_slice(row);
                changed = true;
            }
        }
        if !changed {
            return; // Gambarnya sama persis, Windows tidak perlu bekerja
        }
        let place = POINT { x: canvas.x + origin.0, y: canvas.y + origin.1 };
        let size = SIZE { cx: canvas.width as i32, cy: canvas.height as i32 };
        let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8 };
        unsafe {
            let _ = UpdateLayeredWindow(self.window, None, Some(&place), Some(&size), Some(self.memory), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            if std::mem::take(&mut self.fresh) {
                let _ = ShowWindow(self.window, SW_SHOWNOACTIVATE);
            }
        }
    }

    fn hide(&mut self) {
        self.key = None;
        self.fresh = true;
        unsafe { let _ = ShowWindow(self.window, SW_HIDE); }
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.window);
            if !self.bitmap.is_invalid() {
                SelectObject(self.memory, self.old);
                let _ = DeleteObject(self.bitmap.into());
            }
            let _ = DeleteDC(self.memory);
        }
    }
}

/// Jendela cadangan yang disimpan supaya tidak perlu dibuat berulang kali.
const SPARE: usize = 3;

#[derive(Default)]
pub struct Layers {
    all: Vec<Layer>,
    used: Vec<u64>,
    topmost: bool,
}

impl Layers {
    pub fn set_topmost(&mut self, topmost: bool) {
        if topmost != self.topmost {
            self.topmost = topmost;
            self.clear();
        }
    }

    pub fn show(&mut self, key: u64, canvas: &Canvas, origin: (i32, i32)) {
        self.used.push(key);
        if canvas.width == 0 {
            return; // Biarkan seperti gambar sebelumnya
        }
        let found = self.all.iter().position(|l| l.key == Some(key)).or_else(|| self.all.iter().position(|l| l.key.is_none()));
        let index = match found {
            Some(index) => index,
            None => match Layer::new(self.topmost, false) {
                Ok(layer) => {
                    self.all.push(layer);
                    self.all.len() - 1
                }
                Err(_) => return,
            },
        };
        self.all[index].key = Some(key);
        self.all[index].show(canvas, origin);
    }

    /// Menyembunyikan jendela yang tidak dipakai di frame ini.
    pub fn finish(&mut self) {
        let used = std::mem::take(&mut self.used);
        for layer in &mut self.all {
            if layer.key.is_some_and(|key| !used.contains(&key)) {
                layer.hide();
            }
        }
        let mut spare = 0;
        self.all.retain(|layer| {
            spare += layer.key.is_none() as usize;
            layer.key.is_some() || spare <= SPARE
        });
        self.used = used;
        self.used.clear();
    }

    pub fn clear(&mut self) {
        self.all.clear();
        self.used.clear();
    }
}

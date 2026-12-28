//! Memori bersama antara Utakaze Camera dan kamera virtualnya (folder `virtual-camera/`).
//! Kamera virtual dimuat oleh Discord dan aplikasi lain, jadi gambarnya dititipkan lewat sini.
//! Berkas ini dipakai oleh keduanya.
use std::sync::atomic::{AtomicU32, Ordering::*};
use windows::{
    core::{w, GUID, PCWSTR},
    Win32::{
        Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE},
        System::{Memory::*, SystemInformation::GetTickCount},
    },
};

/// Tanda pengenal kamera virtual di Windows.
pub const CAMERA: GUID = GUID::from_u128(0x6e1f7c52_3b0a_4d0e_9c4b_5a7d2e81f0a3);
const NAME: PCWSTR = w!("Local\\UtakazeCameraPicture");
/// Naikkan kalau susunan memorinya berubah.
const MARK: u32 = 0x5554_4b01;
/// Gambar terbesar. Disimpan sebagai NV12, bentuk yang paling umum diminta aplikasi video.
pub const MOST: (usize, usize) = (1920, 1080);
const SLOTS: usize = 3;
const SLOT: usize = MOST.0 * MOST.1 * 3 / 2;
/// Setelah selama ini tanpa kabar, sisi yang lain dianggap sudah pergi (milidetik).
const QUIET: u32 = 1500;

#[repr(C)]
struct Head {
    mark: AtomicU32,
    /// Nomor gambar terbaru. Gambarnya ada di tempat `newest % SLOTS`.
    newest: AtomicU32,
    written: AtomicU32,
    read: AtomicU32,
    /// Lebar << 16 | tinggi.
    sizes: [AtomicU32; SLOTS],
}
const HEAD: usize = 64;

pub struct Bridge {
    handle: HANDLE,
    memory: MEMORY_MAPPED_VIEW_ADDRESS,
}

// Aman: semua angka di kepala memori bersifat atomik, dan gambarnya disalin utuh
unsafe impl Send for Bridge {}

impl Drop for Bridge {
    fn drop(&mut self) {
        unsafe {
            let _ = UnmapViewOfFile(self.memory);
            let _ = CloseHandle(self.handle);
        }
    }
}

impl Bridge {
    /// Dibuat oleh Utakaze Camera.
    #[allow(dead_code)]
    pub fn create() -> Option<Bridge> {
        let size = HEAD + SLOT * SLOTS;
        let bridge = unsafe { Bridge::map(CreateFileMappingW(INVALID_HANDLE_VALUE, None, PAGE_READWRITE, 0, size as u32, NAME).ok()?)? };
        bridge.head().mark.store(MARK, Release);
        Some(bridge)
    }

    /// Dibuka oleh kamera virtual. Kosong selama Utakaze Camera belum berjalan.
    #[allow(dead_code)]
    pub fn open() -> Option<Bridge> {
        let bridge = unsafe { Bridge::map(OpenFileMappingW((FILE_MAP_READ | FILE_MAP_WRITE).0, false, NAME).ok()?)? };
        (bridge.head().mark.load(Acquire) == MARK).then_some(bridge)
    }

    unsafe fn map(handle: HANDLE) -> Option<Bridge> {
        let memory = MapViewOfFile(handle, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, HEAD + SLOT * SLOTS);
        if memory.Value.is_null() {
            let _ = CloseHandle(handle);
            return None;
        }
        Some(Bridge { handle, memory })
    }

    fn head(&self) -> &Head {
        // Aman: memorinya selalu lebih besar dari Head dan sejajar dengan halaman
        unsafe { &*(self.memory.Value as *const Head) }
    }

    fn slot(&self, number: u32) -> *mut u8 {
        unsafe { (self.memory.Value as *mut u8).add(HEAD + SLOT * (number as usize % SLOTS)) }
    }

    /// Apakah ada aplikasi yang sedang memakai kamera virtualnya.
    #[allow(dead_code)]
    pub fn is_read(&self) -> bool {
        let read = self.head().read.load(Relaxed);
        read != 0 && unsafe { GetTickCount() }.wrapping_sub(read) < QUIET
    }

    /// `fill` mengisi gambar NV12 sebesar lebar x tinggi x 3 / 2.
    #[allow(dead_code)]
    pub fn write(&self, (width, height): (usize, usize), fill: impl FnOnce(&mut [u8])) {
        if width > MOST.0 || height > MOST.1 || width % 2 + height % 2 != 0 {
            return;
        }
        let head = self.head();
        let next = head.newest.load(Relaxed).wrapping_add(1);
        // Aman: ukurannya baru diperiksa, dan tempat ini belum diumumkan ke pembacanya
        fill(unsafe { std::slice::from_raw_parts_mut(self.slot(next), width * height * 3 / 2) });
        head.sizes[next as usize % SLOTS].store((width as u32) << 16 | height as u32, Relaxed);
        head.written.store(unsafe { GetTickCount() }.max(1), Relaxed);
        head.newest.store(next, Release);
    }

    /// Menyalin gambar terbaru. `None` = Utakaze Camera sudah ditutup atau berhenti.
    #[allow(dead_code)]
    pub fn read(&self, out: &mut Vec<u8>) -> Option<(usize, usize)> {
        let head = self.head();
        let now = unsafe { GetTickCount() }.max(1);
        head.read.store(now, Relaxed);
        for _ in 0..3 {
            let newest = head.newest.load(Acquire);
            if newest == 0 || now.wrapping_sub(head.written.load(Relaxed)) as i32 > QUIET as i32 {
                return None;
            }
            let size = head.sizes[newest as usize % SLOTS].load(Relaxed);
            let (width, height) = ((size >> 16) as usize, (size & 0xffff) as usize);
            if width == 0 || height == 0 || width > MOST.0 || height > MOST.1 {
                return None;
            }
            out.resize(width * height * 3 / 2, 0);
            unsafe { std::ptr::copy_nonoverlapping(self.slot(newest), out.as_mut_ptr(), out.len()) };
            // Tempatnya baru ditimpa lagi setelah dua gambar berikutnya
            if head.newest.load(Acquire).wrapping_sub(newest) < SLOTS as u32 - 1 {
                return Some((width, height));
            }
        }
        None
    }
}

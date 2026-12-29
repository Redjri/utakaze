//! Semua yang berhubungan langsung dengan Windows.
mod album;
mod bridge;
mod camera;
mod core;
mod crash;
pub mod http;
mod layers;
mod player;
mod recorder;
mod screen;
mod show_camera;
mod songs;
mod ui;
mod update;
mod virtual_camera;

use std::{sync::mpsc::{Receiver, Sender}, time::{SystemTime, UNIX_EPOCH}};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND},
        System::Threading::{CreateEventW, CreateMutexW, SetEvent},
        UI::{HiDpi::*, WindowsAndMessaging::{FindWindowW, PostMessageW}},
    },
};

pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Jam sekarang dalam milidetik Unix.
pub(crate) fn unix_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

/// Kotak surat menuju thread overlay. Setiap kiriman membangunkannya jika sedang tidur.
#[derive(Clone)]
pub(crate) struct Mailbox {
    sender: Sender<core::Message>,
    wake: isize,
}

impl Mailbox {
    fn new() -> (Mailbox, Receiver<core::Message>) {
        let (sender, receiver) = std::sync::mpsc::channel();
        let wake = unsafe { CreateEventW(None, false, false, None) }.expect("event Windows").0 as isize;
        (Mailbox { sender, wake }, receiver)
    }

    pub fn event(&self) -> HANDLE {
        HANDLE(self.wake as _)
    }

    pub fn send(&self, message: core::Message) {
        let _ = self.sender.send(message);
        unsafe { let _ = SetEvent(self.event()); }
    }
}

/// Dua aplikasi dari kode yang sama. Namanya berbeda, jadi keduanya bisa berjalan bersamaan
/// dan pengaturannya tersimpan di folder masing-masing.
#[derive(Clone, Copy)]
pub(crate) struct App {
    pub camera: bool,
    pub parts: Option<Parts>,
    pub name: &'static str,
    /// Nama berkasnya di halaman Releases.
    pub file: &'static str,
    main_class: PCWSTR,
    lock: PCWSTR,
}

/// Bagian yang memakai komponen kamera Windows. Hanya disebut oleh aplikasi kamera,
/// jadi Utakaze biasa tetap bisa dibuka di Windows yang tidak punya komponen itu.
#[derive(Clone, Copy)]
pub(crate) struct Parts {
    pub watch: fn(std::sync::Arc<camera::Shared>, Mailbox) -> std::thread::JoinHandle<()>,
    pub record: fn(recorder::Job, Mailbox) -> std::thread::JoinHandle<()>,
    /// Apakah kamera virtualnya sudah terpasang, dan cara memasang (`true`) atau melepasnya.
    pub is_shared: fn() -> bool,
    pub share: fn(bool, Mailbox),
}

const DESKTOP: App = App { parts: None, camera: false, name: "Utakaze", file: "Utakaze.exe", main_class: w!("UtakazeMain"), lock: w!("UtakazeDesktopLyrics") };
const CAMERA: App = App { parts: Some(Parts { watch: camera::watch, record: recorder::record, is_shared: virtual_camera::is_ready, share: virtual_camera::ask }), camera: true, name: "Utakaze Camera", file: "Utakaze-Camera.exe", main_class: w!("UtakazeCameraMain"), lock: w!("UtakazeCamera") };

/// Titik awal Utakaze: lirik tampil di atas desktop.
pub fn run() {
    start(DESKTOP);
}

/// Titik awal Utakaze Camera: lirik tampil di gambar kamera.
pub fn run_camera() {
    if let Some(done) = virtual_camera::setup_requested() {
        std::process::exit(if done { 0 } else { 1 });
    }
    start(CAMERA);
}

fn start(app: App) {
    unsafe {
        // Cegah dua Utakaze berjalan bersamaan: yang kedua hanya membuka jendela yang pertama
        let take = || {
            let lock = CreateMutexW(None, true, app.lock);
            (GetLastError() == ERROR_ALREADY_EXISTS, lock)
        };
        let (mut taken, mut lock) = take();
        if std::env::args().nth(1).is_some_and(|word| word == update::AFTER) {
            // Baru diperbarui: yang lama sedang menutup dirinya
            for _ in 0..100 {
                if !taken {
                    break;
                }
                if let Ok(lock) = lock {
                    let _ = CloseHandle(lock);
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
                (taken, lock) = take();
            }
        }
        if taken {
            if let Ok(window) = FindWindowW(app.main_class, None) {
                let _ = PostMessageW(Some(window), ui::OPEN, Default::default(), Default::default());
            }
            return;
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        ui::run(app);
        if let Ok(lock) = lock {
            let _ = CloseHandle(lock);
        }
    }
}

/// HWND tidak boleh berpindah thread begitu saja, jadi disimpan sebagai angka.
#[derive(Clone, Copy)]
pub(crate) struct Window(pub isize);

impl Window {
    pub fn handle(self) -> HWND {
        HWND(self.0 as _)
    }
}

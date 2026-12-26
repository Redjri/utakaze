//! Semua yang berhubungan langsung dengan Windows.
mod core;
pub mod http;
mod layers;
mod ui;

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

pub(crate) const MAIN_CLASS: PCWSTR = w!("UtakazeMain");

/// Titik awal aplikasi di Windows.
pub fn run() {
    unsafe {
        // Cegah dua Utakaze berjalan bersamaan: yang kedua hanya membuka jendela yang pertama
        let lock = CreateMutexW(None, true, w!("UtakazeDesktopLyrics"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(window) = FindWindowW(MAIN_CLASS, None) {
                let _ = PostMessageW(Some(window), ui::OPEN, Default::default(), Default::default());
            }
            return;
        }
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        ui::run();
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

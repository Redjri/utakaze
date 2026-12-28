//! Catatan kecil kalau aplikasinya berhenti karena kesalahan. Hanya disimpan di komputer ini.
//! Isinya letak kesalahan di kode, bukan judul lagu atau gambar kamera.
use super::wide;
use std::{io::Write, path::PathBuf, sync::OnceLock};
use windows::{
    core::{w, PCWSTR},
    Win32::{
        System::{Diagnostics::Debug::{SetUnhandledExceptionFilter, EXCEPTION_POINTERS}, LibraryLoader::GetModuleHandleW},
        UI::WindowsAndMessaging::{MessageBoxW, MB_ICONWARNING, MB_SETFOREGROUND},
    },
};

static FILE: OnceLock<PathBuf> = OnceLock::new();

fn note(text: &str) {
    let Some(file) = FILE.get() else { return };
    let _ = file.parent().map(std::fs::create_dir_all);
    // Mulai dari awal kalau catatannya sudah panjang
    let long = std::fs::metadata(file).is_ok_and(|data| data.len() > 64_000);
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).write(true).append(!long).truncate(long).open(file) {
        let _ = writeln!(file, "[{}] versi {}: {text}", super::unix_ms() as u64 / 1000, env!("CARGO_PKG_VERSION"));
    }
}

/// Kesalahan yang datang dari Windows atau driver, misalnya driver kamera.
unsafe extern "system" fn on_exception(info: *const EXCEPTION_POINTERS) -> i32 {
    if let Some(record) = info.as_ref().and_then(|info| info.ExceptionRecord.as_ref()) {
        let base = GetModuleHandleW(None).map_or(0, |module| module.0 as usize);
        note(&format!("kesalahan Windows {:#x} di {:#x} (aplikasi mulai dari {base:#x})", record.ExceptionCode.0, record.ExceptionAddress as usize));
    }
    0 // Lanjutkan ke penanganan biasa Windows
}

pub fn watch(folder: PathBuf) {
    let _ = FILE.set(folder.join("crash.txt"));
    std::panic::set_hook(Box::new(|info| {
        note(&info.to_string().replace('\n', " "));
        let text = format!("{}\n\n{}", crate::language::t("Maaf, terjadi kesalahan dan aplikasinya harus ditutup. Catatannya tersimpan di:"), FILE.get().map(|file| file.display().to_string()).unwrap_or_default());
        let text = wide(&text);
        unsafe { MessageBoxW(None, PCWSTR(text.as_ptr()), w!("Utakaze"), MB_ICONWARNING | MB_SETFOREGROUND); }
    }));
    unsafe { SetUnhandledExceptionFilter(Some(on_exception)); }
}

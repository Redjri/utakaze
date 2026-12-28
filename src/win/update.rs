//! Memasang versi baru dari halaman Releases GitHub.
//!
//! Berkasnya diperiksa dulu dengan sidik jari SHA-256 dari GitHub. Windows tidak mengizinkan
//! aplikasi yang sedang berjalan ditimpa, tetapi boleh diganti namanya. Jadi yang lama menjadi
//! `.old`, yang baru memakai nama aslinya, dan dipakai saat aplikasinya dibuka lagi.
use super::{http, ui, Window};
use crate::update::{find, File, Update, REPO, VERSION};
use std::{path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering}, Mutex}, thread, time::Duration};
use windows::Win32::{Foundation::NTSTATUS, Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE}, UI::WindowsAndMessaging::PostMessageW};

static STATE: Mutex<Update> = Mutex::new(Update::Unknown);
static WANTED: AtomicBool = AtomicBool::new(true);
static BUSY: AtomicBool = AtomicBool::new(false);

/// Diberikan saat dibuka ulang: tunggu sampai aplikasi yang lama benar-benar tertutup.
pub const AFTER: &str = "--after-update";
const FIRST: Duration = Duration::from_secs(8);
const EVERY: Duration = Duration::from_secs(6 * 3600);

pub fn state() -> Update {
    STATE.lock().unwrap().clone()
}

/// Mengikuti pilihan "Pembaruan otomatis" di pengaturan.
pub fn allow(wanted: bool) {
    WANTED.store(wanted, Ordering::Relaxed);
}

/// Memeriksa beberapa detik setelah dibuka, lalu setiap 6 jam. `name` = nama berkas di Releases.
pub fn watch(name: &'static str, window: Window) {
    if let Some(program) = program() {
        let _ = std::fs::remove_file(beside(&program, "old"));
        let _ = std::fs::remove_file(beside(&program, "new"));
    }
    thread::spawn(move || {
        thread::sleep(FIRST);
        loop {
            if WANTED.load(Ordering::Relaxed) {
                run(name, window);
            }
            thread::sleep(EVERY);
        }
    });
}

/// Tombol "Periksa pembaruan".
pub fn check(name: &'static str, window: Window) {
    thread::spawn(move || run(name, window));
}

fn run(name: &str, window: Window) {
    if matches!(state(), Update::Ready(_)) || BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    let tell = |now: Update| {
        *STATE.lock().unwrap() = now;
        // Jendelanya bisa saja sedang ditutup, jadi kegagalannya tidak penting
        unsafe { let _ = PostMessageW(Some(window.handle()), ui::UPDATED, Default::default(), Default::default()); }
    };
    tell(Update::Checking);
    tell(match latest(name) {
        Err(_) => Update::Failed,
        Ok(None) => Update::Latest,
        Ok(Some(file)) => {
            tell(Update::Downloading(file.version.clone()));
            match fetch(&file) {
                Err(_) => Update::Failed,
                Ok(data) => match program().and_then(|program| replace(&program, &data).ok()) {
                    Some(()) => Update::Ready(file.version),
                    None => Update::Blocked(file.version),
                },
            }
        }
    });
    BUSY.store(false, Ordering::Release);
}

/// Alamat server. Hanya bisa diganti di versi untuk pengujian.
fn server(host: &'static str) -> (String, u16, bool) {
    #[cfg(feature = "photo")]
    if let Some(port) = std::env::var("UTAKAZE_UPDATE_PORT").ok().and_then(|port| port.parse().ok()) {
        return ("127.0.0.1".into(), port, false);
    }
    (host.into(), 443, true)
}

fn latest(name: &str) -> Result<Option<File>, String> {
    let (host, port, secure) = server("api.github.com");
    match http::get(&host, port, secure, &format!("/repos/{REPO}/releases/latest"))? {
        (200, body) => find(&body, name, VERSION),
        (404, _) => Ok(None), // Belum ada satu pun yang diterbitkan
        (code, _) => Err(format!("GitHub menjawab {code}")),
    }
}

fn fetch(file: &File) -> Result<Vec<u8>, String> {
    let (host, port, secure) = server("github.com");
    let (code, data) = http::file(&host, port, secure, &file.path)?;
    if code != 200 || data.len() != file.size || !data.starts_with(b"MZ") || sha256(&data)? != file.digest {
        return Err("berkasnya rusak atau tidak lengkap".into());
    }
    Ok(data)
}

pub(super) fn sha256(data: &[u8]) -> Result<[u8; 32], String> {
    let mut out = [0; 32];
    let done: NTSTATUS = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut out) };
    done.ok().map(|_| out).map_err(|e| e.to_string())
}

fn program() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

fn beside(program: &Path, end: &str) -> PathBuf {
    let mut name = program.as_os_str().to_owned();
    name.push(".");
    name.push(end);
    name.into()
}

fn replace(program: &Path, data: &[u8]) -> std::io::Result<()> {
    let (new, old) = (beside(program, "new"), beside(program, "old"));
    std::fs::write(&new, data)?;
    let _ = std::fs::remove_file(&old);
    std::fs::rename(program, &old)?;
    std::fs::rename(&new, program).inspect_err(|_| {
        // Jangan sampai aplikasinya hilang
        let _ = std::fs::rename(&old, program);
    })
}

/// Membuka versi yang baru. Aplikasi ini harus segera ditutup sesudahnya.
pub fn restart() -> bool {
    program().is_some_and(|program| std::process::Command::new(program).arg(AFTER).spawn().is_ok())
}

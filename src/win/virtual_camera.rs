//! Memasang dan melepas kamera virtual. Memasangnya perlu izin administrator, karena Windows
//! hanya mau membagikan kamera ke aplikasi lain kalau terdaftar untuk seluruh komputer.
//! Berkasnya ditaruh di Program Files, tempat yang tidak bisa diubah diam-diam oleh aplikasi lain.
use super::{bridge, core::Message, wide, Mailbox};
use std::path::PathBuf;
use windows::{
    core::{s, w, HRESULT, HSTRING, PCWSTR},
    Win32::{
        Foundation::*,
        Storage::FileSystem::{MoveFileExW, MOVEFILE_DELAY_UNTIL_REBOOT},
        System::{Com::CoTaskMemFree, LibraryLoader::*, Registry::*, Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE}},
        UI::{Shell::*, WindowsAndMessaging::SW_HIDE},
    },
};

/// Hasil bangunan folder `virtual-camera/`. Cara membuatnya ada di README.
const LIBRARY: &[u8] = include_bytes!("../../assets/virtual-camera/utakaze_camera.dll");
/// Ganti nomornya setiap kali DLL-nya berubah, karena yang lama bisa sedang dipakai Discord.
const FILE: &str = "utakaze-camera-1.dll";
const INSTALL: &str = "--install-camera";
const REMOVE: &str = "--remove-camera";

/// Apakah versi yang benar sudah terpasang.
pub fn is_ready() -> bool {
    let key = HSTRING::from(format!("CLSID\\{{{:?}}}\\InprocServer32", bridge::CAMERA));
    let (mut path, mut size) = ([0u16; 1024], 2048u32);
    let found = unsafe { RegGetValueW(HKEY_CLASSES_ROOT, &key, None, RRF_RT_REG_SZ, None, Some(path.as_mut_ptr() as _), Some(&mut size)) }.is_ok();
    let length = path.iter().position(|v| *v == 0).unwrap_or(0);
    let path = PathBuf::from(String::from_utf16_lossy(&path[..length]));
    found && path.file_name().is_some_and(|name| name == FILE) && path.exists()
}

fn folder() -> Option<PathBuf> {
    unsafe {
        let place = SHGetKnownFolderPath(&FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, None).ok()?;
        let text = place.to_string();
        CoTaskMemFree(Some(place.0 as _));
        Some(PathBuf::from(text.ok()?).join("Utakaze Camera"))
    }
}

/// Dipanggil saat dibuka dengan izin administrator. `None` = dibuka seperti biasa.
pub fn setup_requested() -> Option<bool> {
    let install = match std::env::args().nth(1)?.as_str() {
        INSTALL => true,
        REMOVE => false,
        _ => return None,
    };
    Some(change(install).is_some())
}

fn change(install: bool) -> Option<()> {
    let folder = folder()?;
    let file = folder.join(FILE);
    if install {
        std::fs::create_dir_all(&folder).ok()?;
        if std::fs::read(&file).ok().as_deref() != Some(LIBRARY) {
            std::fs::write(&file, LIBRARY).ok()?;
        }
        call(&file, true)?;
    } else {
        call(&file, false)?;
    }
    // Berkas yang sedang dipakai aplikasi lain dihapus saat komputer dinyalakan ulang
    for old in std::fs::read_dir(&folder).ok()?.flatten().map(|entry| entry.path()) {
        if (install && old == file) || old.extension().is_none_or(|kind| kind != "dll") {
            continue;
        }
        if std::fs::remove_file(&old).is_err() {
            let old = wide(&old.to_string_lossy());
            unsafe { let _ = MoveFileExW(PCWSTR(old.as_ptr()), None, MOVEFILE_DELAY_UNTIL_REBOOT); }
        }
    }
    if !install {
        let _ = std::fs::remove_dir(&folder);
    }
    Some(())
}

/// Meminta DLL-nya mendaftarkan atau menghapus dirinya sendiri dari daftar kamera Windows.
fn call(file: &std::path::Path, install: bool) -> Option<()> {
    let path = wide(&file.to_string_lossy());
    unsafe {
        let library = LoadLibraryW(PCWSTR(path.as_ptr())).ok()?;
        let work = GetProcAddress(library, if install { s!("DllRegisterServer") } else { s!("DllUnregisterServer") })?;
        // Aman: DLL ini milik kita sendiri, dan bentuk fungsinya sudah baku
        let work: unsafe extern "system" fn() -> HRESULT = std::mem::transmute(work);
        let done = work();
        let _ = FreeLibrary(library);
        done.is_ok().then_some(())
    }
}

/// Membuka aplikasi ini sekali lagi dengan izin administrator, lalu memberi kabar hasilnya.
pub fn ask(install: bool, mailbox: Mailbox) {
    std::thread::spawn(move || {
        let done = std::env::current_exe().ok().and_then(|program| unsafe {
            let program = wide(&program.to_string_lossy());
            let argument = wide(if install { INSTALL } else { REMOVE });
            let mut info = SHELLEXECUTEINFOW {
                cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
                fMask: SEE_MASK_NOCLOSEPROCESS,
                lpVerb: w!("runas"),
                lpFile: PCWSTR(program.as_ptr()),
                lpParameters: PCWSTR(argument.as_ptr()),
                nShow: SW_HIDE.0,
                ..Default::default()
            };
            ShellExecuteExW(&mut info).ok()?;
            WaitForSingleObject(info.hProcess, INFINITE);
            let mut code = 1;
            let _ = GetExitCodeProcess(info.hProcess, &mut code);
            let _ = CloseHandle(info.hProcess);
            (code == 0).then_some(())
        });
        mailbox.send(Message::Setup { install, done: done.is_some() });
    });
}

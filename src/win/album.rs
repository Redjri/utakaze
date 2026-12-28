//! Folder foto dan video: Gambar\Utakaze Camera.
use resvg::tiny_skia::Pixmap;
use std::path::PathBuf;
use windows::Win32::{System::{Com::CoTaskMemFree, SystemInformation::GetLocalTime}, UI::Shell::{FOLDERID_Pictures, SHGetKnownFolderPath, KF_FLAG_DEFAULT}};

pub fn folder() -> Option<PathBuf> {
    // Ditanyakan ke Windows, karena foldernya bisa berada di OneDrive
    let place = unsafe {
        let place = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None).ok()?;
        let text = place.to_string();
        CoTaskMemFree(Some(place.0 as _));
        text.ok()?
    };
    let folder = PathBuf::from(place).join("Utakaze Camera");
    std::fs::create_dir_all(&folder).ok()?;
    Some(folder)
}

/// Nama berkas baru dari tanggal dan jam. Berkas yang sudah ada tidak pernah ditimpa.
pub fn new_file(kind: &str) -> Option<PathBuf> {
    let folder = folder()?;
    let now = unsafe { GetLocalTime() };
    let name = format!("Utakaze {:04}-{:02}-{:02} {:02}.{:02}.{:02}", now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond);
    (1..100).map(|i| folder.join(if i == 1 { format!("{name}.{kind}") } else { format!("{name} ({i}).{kind}") })).find(|file| !file.exists())
}

pub fn save_photo(pixels: &[u32], width: usize, height: usize) -> Option<()> {
    let mut image = Pixmap::new(width as u32, height as u32)?;
    for (out, pixel) in image.data_mut().chunks_exact_mut(4).zip(pixels) {
        out.copy_from_slice(&[(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8, 255]);
    }
    std::fs::write(new_file("png")?, image.encode_png().ok()?).ok()
}

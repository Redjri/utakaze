//! Mengunduh dari LRCLIB memakai WinHTTP bawaan Windows.
use super::wide;
use std::ffi::c_void;
use windows::{core::{w, PCWSTR}, Win32::Networking::WinHttp::*};

/// Menutup koneksi secara otomatis saat tidak dipakai lagi.
struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Handle, String> {
        if raw.is_null() { Err(windows::core::Error::from_thread().to_string()) } else { Ok(Handle(raw)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { let _ = WinHttpCloseHandle(self.0); }
    }
}

const LIMIT: usize = 8 * 1024 * 1024;
/// Aplikasinya sendiri sekitar 7 MB. Selebihnya tempat untuk tumbuh.
const FILE_LIMIT: usize = 64 * 1024 * 1024;

pub fn fetch(path: &str) -> Result<(u32, Vec<u8>), String> {
    get("lrclib.net", INTERNET_DEFAULT_HTTPS_PORT, true, path)
}

pub fn get(host: &str, port: u16, secure: bool, path: &str) -> Result<(u32, Vec<u8>), String> {
    download(host, port, secure, path, LIMIT)
}

/// Mengunduh berkas yang lebih besar, misalnya versi baru aplikasi ini.
pub fn file(host: &str, port: u16, secure: bool, path: &str) -> Result<(u32, Vec<u8>), String> {
    download(host, port, secure, path, FILE_LIMIT)
}

fn download(host: &str, port: u16, secure: bool, path: &str, limit: usize) -> Result<(u32, Vec<u8>), String> {
    let text = |error: windows::core::Error| error.to_string();
    let agent = wide(concat!("Utakaze v", env!("CARGO_PKG_VERSION")));
    let (host, path) = (wide(host), wide(path));
    let flags = if secure { WINHTTP_FLAG_SECURE } else { Default::default() };
    unsafe {
        let session = Handle::new(WinHttpOpen(PCWSTR(agent.as_ptr()), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, 8000, 8000, 8000, 15000).map_err(text)?;
        let connection = Handle::new(WinHttpConnect(session.0, PCWSTR(host.as_ptr()), port, 0))?;
        let request = Handle::new(WinHttpOpenRequest(connection.0, w!("GET"), PCWSTR(path.as_ptr()), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).map_err(text)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).map_err(text)?;

        let (mut status, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut status as *mut u32 as _), &mut size, std::ptr::null_mut()).map_err(text)?;

        let mut body = Vec::new();
        let mut part = vec![0u8; 16 * 1024];
        loop {
            let mut read = 0;
            WinHttpReadData(request.0, part.as_mut_ptr() as _, part.len() as u32, &mut read).map_err(text)?;
            if read == 0 {
                return Ok((status, body));
            }
            body.extend_from_slice(&part[..read as usize]);
            if body.len() > limit {
                return Err("Jawabannya terlalu besar".into());
            }
        }
    }
}

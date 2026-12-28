//! Mencari versi baru di halaman Releases GitHub. Hanya membaca dan membandingkan,
//! jadi bisa diuji tanpa internet. Mengunduh dan memasangnya ada di `src/win/update.rs`.
use serde::Deserialize;

/// Repositori tempat versi barunya dibagikan.
pub const REPO: &str = "Redjri/utakaze";
/// Utakaze Camera versi browser, langsung di mode edit.
pub const EDITOR: &str = "https://redjri.github.io/utakaze/camera/#edit";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Yang ditampilkan di jendela pengaturan.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Update {
    /// Belum pernah diperiksa.
    #[default]
    Unknown,
    Checking,
    /// Sudah versi terbaru.
    Latest,
    Downloading(String),
    /// Sudah terpasang, dipakai saat aplikasinya dibuka lagi.
    Ready(String),
    /// Ada, tetapi tidak bisa dipasang sendiri, misalnya karena foldernya tidak boleh ditulis.
    Blocked(String),
    /// Tidak bisa diperiksa, biasanya karena internet.
    Failed,
}

/// Satu berkas yang siap diunduh.
#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub version: String,
    /// Alamat setelah `https://github.com`.
    pub path: String,
    pub size: usize,
    /// Sidik jari SHA-256 yang dihitung GitHub saat berkasnya diunggah.
    pub digest: [u8; 32],
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim().trim_start_matches(['v', 'V']).split('.');
    let mut next = || parts.next().map_or(Some(0), |part| part.parse().ok());
    let found = [next()?, next()?, next()?];
    parts.next().is_none().then_some(found)
}

pub fn is_newer(version: &str, current: &str) -> bool {
    matches!((numbers(version), numbers(current)), (Some(new), Some(old)) if new > old)
}

fn digest(text: &str) -> Option<[u8; 32]> {
    let hex = text.strip_prefix("sha256:").filter(|hex| hex.len() == 64 && hex.is_ascii())?;
    let mut bytes = [0; 32];
    for (i, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(bytes)
}

/// Membaca jawaban GitHub. `None` = tidak ada yang lebih baru untuk aplikasi ini.
/// Berkas dari alamat lain atau tanpa sidik jari selalu ditolak.
pub fn find(answer: &[u8], name: &str, current: &str) -> Result<Option<File>, String> {
    #[derive(Deserialize)]
    struct Release {
        tag_name: String,
        #[serde(default)]
        draft: bool,
        #[serde(default)]
        prerelease: bool,
        assets: Vec<Asset>,
    }
    #[derive(Deserialize)]
    struct Asset {
        name: String,
        size: usize,
        browser_download_url: String,
        digest: Option<String>,
    }
    let release: Release = serde_json::from_slice(answer).map_err(|e| e.to_string())?;
    if release.draft || release.prerelease || !is_newer(&release.tag_name, current) {
        return Ok(None);
    }
    let Some(asset) = release.assets.into_iter().find(|asset| asset.name.eq_ignore_ascii_case(name)) else { return Ok(None) };
    let start = format!("/{REPO}/releases/download/");
    let path = asset.browser_download_url.strip_prefix("https://github.com").filter(|path| path.to_lowercase().starts_with(&start.to_lowercase()));
    let digest = asset.digest.as_deref().and_then(digest);
    match (path, digest) {
        (Some(path), Some(digest)) => Ok(Some(File { version: release.tag_name.trim_start_matches(['v', 'V']).into(), path: path.into(), size: asset.size, digest })),
        _ => Err("alamat atau sidik jarinya tidak sah".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(tag: &str, url: &str, digest: &str) -> Vec<u8> {
        format!(r#"{{"tag_name":"{tag}","draft":false,"prerelease":false,"assets":[{{"name":"lain.zip","size":1,"browser_download_url":"x","digest":null}},{{"name":"Utakaze.exe","size":12,"browser_download_url":"{url}","digest":"{digest}"}}]}}"#).into_bytes()
    }

    #[test]
    fn versions_are_compared_by_number() {
        assert!(is_newer("v0.20.0", "0.19.9") && is_newer("1.0", "0.99.1") && is_newer("v0.20.10", "0.20.9"));
        assert!(!is_newer("0.20.0", "0.20.0") && !is_newer("v0.9.0", "0.20.0") && !is_newer("terbaru", "0.1.0") && !is_newer("1.2.3.4", "0.1.0"));
    }

    #[test]
    fn only_our_own_checked_files_are_accepted() {
        let good = "https://github.com/Redjri/utakaze/releases/download/v9.0.0/Utakaze.exe";
        let print = format!("sha256:{}", "0a".repeat(32));
        let file = find(&answer("v9.0.0", good, &print), "Utakaze.exe", "0.20.0").unwrap().unwrap();
        assert_eq!((file.version.as_str(), file.size, file.digest), ("9.0.0", 12, [10; 32]));
        assert!(file.path.starts_with("/Redjri/"));
        assert!(find(&answer("v0.20.0", good, &print), "Utakaze.exe", "0.20.0").unwrap().is_none());
        assert!(find(&answer("v9.0.0", good, &print), "Utakaze-Camera.exe", "0.20.0").unwrap().is_none());
        for (url, print) in [("https://contoh.com/Redjri/utakaze/releases/download/a.exe", print.as_str()), ("https://github.com/orang-lain/utakaze/releases/download/v9.0.0/Utakaze.exe", &print), (good, "md5:00"), (good, "sha256:zz")] {
            assert!(find(&answer("v9.0.0", url, print), "Utakaze.exe", "0.20.0").is_err(), "{url} {print}");
        }
        assert!(find(b"bukan json", "Utakaze.exe", "0.20.0").is_err());
    }
}

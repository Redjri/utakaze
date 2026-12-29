//! Folder bersama Utakaze dan Utakaze Camera: koleksi lagu, geseran per lagu, favorit, dan lirik
//! buatan pengguna. Berkas musiknya sendiri tetap di tempat asalnya.
use crate::{library::Library, lyrics::{lrc, word_timing::add_word_times, Line}, settings::Favorite};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{collections::BTreeMap, fs, hash::{Hash, Hasher}, path::{Path, PathBuf}, time::SystemTime};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memo {
    pub shifts: BTreeMap<String, f32>,
    pub favorites: Vec<Favorite>,
}

pub struct Shelf {
    folder: PathBuf,
    pub memo: Memo,
    pub library: Library,
    /// Kapan kedua berkasnya terakhir berubah, karena aplikasi satunya juga bisa mengubahnya.
    seen: [Option<SystemTime>; 2],
}

const FILES: [&str; 2] = ["memo.json", "library.json"];

fn load<T: DeserializeOwned>(file: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(file).ok()?).ok()
}

impl Shelf {
    pub fn new(folder: PathBuf) -> Shelf {
        let mut shelf = Shelf { folder, memo: Memo::default(), library: Library::default(), seen: [None; 2] };
        shelf.refresh();
        shelf
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Membaca ulang berkas yang berubah. Benar kalau ada yang baru.
    pub fn refresh(&mut self) -> bool {
        let times = FILES.map(|name| fs::metadata(self.folder.join(name)).and_then(|info| info.modified()).ok());
        let changed = [times[0] != self.seen[0], times[1] != self.seen[1]];
        if changed[0] {
            self.memo = load(&self.folder.join(FILES[0])).unwrap_or_default();
        }
        if changed[1] {
            self.library = load(&self.folder.join(FILES[1])).unwrap_or_default();
        }
        self.seen = times;
        changed[0] || changed[1]
    }

    /// Mengubah catatan terbaru, lalu langsung menyimpannya.
    pub fn change_memo(&mut self, change: impl FnOnce(&mut Memo)) {
        self.refresh();
        change(&mut self.memo);
        self.write(0, serde_json::to_vec_pretty(&self.memo));
    }

    pub fn change_library<T>(&mut self, change: impl FnOnce(&mut Library) -> T) -> T {
        self.refresh();
        let answer = change(&mut self.library);
        self.write(1, serde_json::to_vec(&self.library));
        answer
    }

    fn write(&mut self, file: usize, data: serde_json::Result<Vec<u8>>) {
        let (Ok(data), path) = (data, self.folder.join(FILES[file])) else { return };
        let temporary = path.with_extension("tmp");
        let _ = fs::create_dir_all(&self.folder);
        if fs::write(&temporary, data).is_ok() {
            let _ = fs::rename(&temporary, &path);
        }
        self.seen[file] = fs::metadata(path).and_then(|info| info.modified()).ok();
    }

    pub fn set_shift(&mut self, key: &str, shift: f32) {
        if !key.is_empty() && self.memo.shifts.get(key).copied().unwrap_or(0.0) != shift {
            self.change_memo(|memo| if shift == 0.0 { memo.shifts.remove(key); } else { memo.shifts.insert(key.into(), shift); });
        }
    }

    pub fn write_lyrics(&self, key: &str, text: &str) -> std::io::Result<()> {
        let file = lyrics_file(&self.folder, key);
        fs::create_dir_all(file.parent().unwrap_or(&self.folder))?;
        fs::write(file, text)
    }

    pub fn remove_lyrics(&self, key: &str) {
        let _ = fs::remove_file(lyrics_file(&self.folder, key));
    }
}

/// Tempat lirik buatan pengguna untuk satu lagu.
pub fn lyrics_file(folder: &Path, key: &str) -> PathBuf {
    let mut hasher = std::hash::DefaultHasher::new();
    key.hash(&mut hasher);
    let name: String = key.chars().filter(|c| c.is_ascii_alphanumeric() || *c == ' ').take(40).collect();
    folder.join("lyrics").join(format!("{} {:08x}.lrc", name.trim(), hasher.finish() as u32).trim_start().to_string())
}

pub fn read_text(file: &Path) -> Option<String> {
    let data = fs::read(file).ok().filter(|data| data.len() < 2 << 20)?;
    Some(match data.as_slice() {
        [0xff, 0xfe, rest @ ..] => String::from_utf16_lossy(&rest.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect::<Vec<_>>()),
        _ => String::from_utf8_lossy(&data).trim_start_matches('\u{feff}').to_string(),
    })
}

/// Lirik dari teks LRC. Kosong kalau tidak ada waktunya.
pub fn timed(text: &str, duration: f64) -> Vec<Line> {
    let mut lines = lrc::parse(text);
    lines.sort_by(|a, b| a.time.total_cmp(&b.time));
    add_word_times(lines, duration)
}

/// Lirik biasa yang sedang diberi waktu dengan mengetuk.
#[derive(Clone, Debug, Default)]
pub struct Tap {
    pub lines: Vec<String>,
    pub times: Vec<f64>,
}

/// Jari selalu sedikit terlambat dari telinga.
const REACTION: f64 = 0.12;

impl Tap {
    pub fn new(text: &str) -> Option<Tap> {
        let is_mark = |line: &str| line.starts_with('[') && line.ends_with(']');
        let lines: Vec<String> = text.lines().map(str::trim).filter(|line| !line.is_empty() && !is_mark(line)).map(str::to_string).collect();
        (!lines.is_empty()).then_some(Tap { lines, times: Vec::new() })
    }

    pub fn tap(&mut self, position: f64) {
        if self.times.len() < self.lines.len() {
            let least = self.times.last().map_or(0.0, |time| time + 0.05);
            self.times.push((position - REACTION).max(least));
        }
    }

    pub fn is_done(&self) -> bool {
        self.times.len() == self.lines.len()
    }

    pub fn to_lrc(&self) -> String {
        self.lines.iter().zip(&self.times).map(|(line, time)| format!("[{:02}:{:05.2}]{line}\n", (time / 60.0) as u32, time % 60.0)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Tune;

    #[test]
    fn two_apps_share_one_shelf() {
        let folder = std::env::temp_dir().join("utakaze-test-shelf");
        let _ = fs::remove_dir_all(&folder);
        let (mut a, mut b) = (Shelf::new(folder.clone()), Shelf::new(folder.clone()));
        a.set_shift("bulan bea", 0.4);
        a.change_library(|library| library.add(vec![Tune { title: "Bulan".into(), file: "x.mp3".into(), ..Default::default() }]));
        std::thread::sleep(std::time::Duration::from_millis(20));
        b.set_shift("pagi lia", -0.2);
        assert_eq!((b.memo.shifts.len(), b.library.songs.len()), (2, 1));
        assert!(a.refresh() && a.memo.shifts["pagi lia"] == -0.2 && !a.refresh());
        a.set_shift("bulan bea", 0.0);
        assert_eq!(a.memo.shifts.len(), 1);
        a.write_lyrics("夜の歌 bea", "[00:01.00]a").unwrap();
        assert!(read_text(&lyrics_file(&folder, "夜の歌 bea")).is_some() && lyrics_file(&folder, "夜の歌 bea") != lyrics_file(&folder, "朝の歌 bea"));
    }

    #[test]
    fn tapping_makes_timed_lyrics() {
        let mut tap = Tap::new("Satu dua\n\n[Reff]\nTiga empat\n").unwrap();
        tap.tap(61.12);
        assert!(!tap.is_done());
        tap.tap(64.12);
        tap.tap(70.0);
        assert!(tap.is_done());
        assert_eq!(tap.to_lrc(), "[01:01.00]Satu dua\n[01:04.00]Tiga empat\n");
        let lines = timed(&tap.to_lrc(), 80.0);
        assert!(lines.len() == 2 && lines[1].time == 64.0 && lines[0].words.len() == 2);
        assert!(Tap::new(" \n").is_none() && timed("tanpa waktu", 10.0).is_empty());
    }
}

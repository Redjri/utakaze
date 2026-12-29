//! Mencari lirik di LRCLIB dan menyimpannya di komputer supaya tidak dicari berulang.
use super::{lrc, lyricsfile, matching, matching::Record, word_timing::add_word_times, Lyrics, Status, Track};
use serde::{Deserialize, Serialize};
use std::{fs, hash::{Hash, Hasher}, path::PathBuf, time::{ SystemTime, UNIX_EPOCH}};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::mpsc;

/// Naikkan jika bentuk data berubah, supaya cache lama tidak dipakai.
const CACHE_VERSION: u32 = 2;
const RECHECK_MISSING: u64 = 6 * 60 * 60;
#[cfg(not(target_arch = "wasm32"))]
const EXTRA_WAIT: std::time::Duration = std::time::Duration::from_millis(1200);

/// Mengirim permintaan ke "/api/..." dan mengembalikan (kode status, isi).
pub type Fetch = fn(&str) -> Result<(u32, Vec<u8>), String>;

#[derive(Serialize, Deserialize)]
struct Cached {
    saved_at: u64,
    lyrics: Lyrics,
}

pub struct LyricsService {
    pub cache_folder: PathBuf,
    pub fetch: Fetch,
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl LyricsService {
    /// Berjalan di thread tersendiri, karena menunggu jaringan.
    pub fn find(&self, track: &Track) -> Result<Lyrics, String> {
        let mut hasher = std::hash::DefaultHasher::new();
        (CACHE_VERSION, &track.title, &track.artist, &track.album, track.duration.round() as i64).hash(&mut hasher);
        let file = self.cache_folder.join(format!("{:016x}.json", hasher.finish()));

        if let Some(cached) = fs::read(&file).ok().and_then(|data| serde_json::from_slice::<Cached>(&data).ok()) {
            let expired = matches!(cached.lyrics.status, Status::Missing | Status::Plain | Status::Near) && now().saturating_sub(cached.saved_at) > RECHECK_MISSING;
            if !expired {
                return Ok(cached.lyrics);
            }
        }
        let lyrics = self.download(track)?;
        let _ = fs::create_dir_all(&self.cache_folder);
        if let Ok(data) = serde_json::to_vec(&Cached { saved_at: now(), lyrics: lyrics.clone() }) {
            let _ = fs::write(&file, data);
        }
        Ok(lyrics)
    }

    pub fn download(&self, track: &Track) -> Result<Lyrics, String> {
        let mut search = format!("/api/search?track_name={}", encode(&matching::clean_title(&track.title)));
        if !track.artist.is_empty() {
            search += &format!("&artist_name={}", encode(matching::first_artist(&track.artist)));
        }
        // Kedua pencarian berjalan bersamaan supaya lirik lebih cepat siap
        let (fetch, wanted) = (self.fetch, track.clone());
        let searching = Later::start(move || {
            let records = request::<Vec<Record>>(fetch, &search);
            records.map(|found| matching::pick_best(&wanted, found.unwrap_or_default()))
        });

        let mut exact = None;
        if !track.artist.is_empty() {
            let mut path = format!("/api/get?track_name={}&artist_name={}", encode(&track.title), encode(&track.artist));
            if !track.album.is_empty() {
                path += &format!("&album_name={}", encode(&track.album));
            }
            if (1.0..=3600.0).contains(&track.duration) {
                path += &format!("&duration={}", track.duration.round());
            }
            exact = request::<Record>(self.fetch, &path)?;
        }

        if let Some(record) = exact.as_ref().filter(|r| matching::is_synced(track, r)) {
            if !record.has_word_sync {
                // Mungkin ada versi dengan waktu per kata. Tunggu sebentar saja.
                if let Some(Ok(Some(other))) = searching.soon() {
                    if other.has_word_sync && matching::is_synced(track, &other) {
                        return Ok(to_lyrics(track, Some(other)));
                    }
                }
            }
            return Ok(to_lyrics(track, exact));
        }
        let found = searching.wait()?;
        if found.as_ref().is_some_and(|r| matching::is_synced(track, r)) {
            return Ok(to_lyrics(track, found));
        }
        // Belum ada yang pas. Cari lagi dengan ejaan lain dan tanpa nama artis.
        let mut all: Vec<Record> = exact.into_iter().chain(found).collect();
        for path in self.wider_searches(track) {
            all.extend(request::<Vec<Record>>(self.fetch, &path)?.unwrap_or_default());
            if all.iter().any(|r| matching::is_synced(track, r) && matching::pick_best(track, vec![r.clone()]).is_some()) {
                break;
            }
        }
        Ok(to_lyrics(track, matching::pick_best(track, all)))
    }

    fn wider_searches(&self, track: &Track) -> Vec<String> {
        let artist = matching::first_artist(&track.artist);
        let forms = matching::title_forms(&track.title);
        let mut paths = vec![format!("/api/search?q={}", encode(format!("{} {artist}", forms[0]).trim()))];
        for form in forms.iter().skip(1).take(2) {
            paths.push(format!("/api/search?q={}", encode(format!("{form} {artist}").trim())));
        }
        paths.push(format!("/api/search?track_name={}", encode(forms.get(1).unwrap_or(&forms[0]))));
        paths
    }
}

type Answer = Result<Option<Record>, String>;

/// Pekerjaan di thread lain yang hasilnya ditunggu belakangan.
#[cfg(not(target_arch = "wasm32"))]
struct Later(mpsc::Receiver<Answer>);

#[cfg(not(target_arch = "wasm32"))]
impl Later {
    fn start(work: impl FnOnce() -> Answer + Send + 'static) -> Later {
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || { let _ = sender.send(work()); });
        Later(receiver)
    }
    fn soon(&self) -> Option<Answer> {
        self.0.recv_timeout(EXTRA_WAIT).ok()
    }
    fn wait(self) -> Answer {
        self.0.recv().map_err(|e| e.to_string())?
    }
}

/// Di Android jawabannya sudah diambil lebih dulu oleh aplikasinya, jadi tidak perlu thread.
#[cfg(target_arch = "wasm32")]
struct Later(Answer);

#[cfg(target_arch = "wasm32")]
impl Later {
    fn start(work: impl FnOnce() -> Answer) -> Later {
        Later(work())
    }
    fn soon(&self) -> Option<Answer> {
        Some(self.0.clone())
    }
    fn wait(self) -> Answer {
        self.0
    }
}

fn request<T: for<'a> Deserialize<'a>>(fetch: Fetch, path: &str) -> Result<Option<T>, String> {
    let (status, body) = fetch(path)?;
    match status {
        200 => serde_json::from_slice(&body).map(Some).map_err(|e| e.to_string()),
        400 | 404 => Ok(None), // Tidak ditemukan, atau judulnya tidak bisa dicari
        code => Err(format!("LRCLIB menjawab {code}")),
    }
}

fn to_lyrics(track: &Track, record: Option<Record>) -> Lyrics {
    let Some(record) = record else { return Lyrics::empty(Status::Missing) };
    if record.instrumental {
        return Lyrics::empty(Status::Instrumental);
    }
    let exact = matching::is_synced(track, &record);
    if exact || matching::is_near(track, &record) {
        let mut lines = Vec::new();
        if record.has_word_sync {
            lines = lyricsfile::parse(record.lyricsfile.as_deref().unwrap_or(""));
        }
        if lines.is_empty() {
            lines = lrc::parse(record.synced_lyrics.as_deref().unwrap_or(""));
        }
        if !lines.is_empty() {
            let word_sync = lines.iter().any(|line| !line.words.is_empty());
            return Lyrics { status: if exact { Status::Synced } else { Status::Near }, word_sync, lines: add_word_times(lines, track.duration), plain: String::new() };
        }
    }
    match record.plain_lyrics.filter(|text| !text.trim().is_empty()) {
        Some(plain) => Lyrics { plain, ..Lyrics::empty(Status::Plain) },
        None => Lyrics::empty(Status::Missing),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake(path: &str) -> Result<(u32, Vec<u8>), String> {
        if path.contains("Putus") {
            return Err("offline".into());
        }
        let word = r#"{"trackName":"Song","artistName":"Bea","duration":201,"syncedLyrics":"[00:01.00] a b","hasWordSync":true,"lyricsfile":"lines:\n  - text: a b\n    start_ms: 1000\n    words:\n      - {text: 'a ', start_ms: 1000}\n      - {text: b, start_ms: 1700}\n"}"#;
        let plain = r#"{"trackName":"Song","artistName":"Bea","duration":200,"syncedLyrics":"[00:01.00] a b"}"#;
        Ok(if path.starts_with("/api/get") { (200, plain.into()) } else { (200, format!("[{word}]").into_bytes()) })
    }

    #[test]
    fn upgrades_to_word_sync_and_caches() {
        let folder = std::env::temp_dir().join("utakaze-test-cache");
        let _ = fs::remove_dir_all(&folder);
        let service = LyricsService { cache_folder: folder.clone(), fetch: fake };
        let track = Track { title: "Song".into(), artist: "Bea".into(), album: String::new(), duration: 200.0 };
        let lyrics = service.find(&track).unwrap();
        assert!(lyrics.word_sync);
        assert_eq!(lyrics.lines[0].words[1].time, 1.7);
        let offline = LyricsService { cache_folder: folder, fetch: |_| Err("offline".into()) };
        assert!(offline.find(&track).unwrap().word_sync, "harus dari cache");
        assert!(service.find(&Track { title: "Putus".into(), ..track }).is_err());
    }

    #[test]
    fn searches_wider_when_the_first_try_fails() {
        fn only_by_keyword(path: &str) -> Result<(u32, Vec<u8>), String> {
            let song = r#"[{"trackName":"Lagu","artistName":"Bea","duration":207,"syncedLyrics":"[00:01.00] a b"}]"#;
            Ok(if path.starts_with("/api/search?q=") { (200, song.into()) } else if path.contains("/get") { (404, vec![]) } else { (200, b"[]".to_vec()) })
        }
        let folder = std::env::temp_dir().join("utakaze-test-wider");
        let _ = fs::remove_dir_all(&folder);
        let service = LyricsService { cache_folder: folder, fetch: only_by_keyword };
        let track = |duration| Track { title: "Lagu (Song)".into(), artist: "Bea".into(), album: String::new(), duration };
        assert_eq!(service.find(&track(206.0)).unwrap().status, Status::Synced);
        assert_eq!(service.find(&track(200.0)).unwrap().status, Status::Near);
        assert_eq!(service.find(&track(300.0)).unwrap().status, Status::Missing);
    }
}

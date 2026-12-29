//! Lagu milik pengguna: koleksi berkas musik, daftar putar, dan antrean yang sedang diputar.
//!
//! Berkas lagunya sendiri tidak pernah diambil dari Spotify. Yang dibaca hanya daftar judulnya,
//! lalu dicocokkan dengan berkas yang memang sudah dimiliki pengguna.
use crate::{lyrics::matching::Name, settings::Repeat};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tune {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
    /// Alamat berkasnya di komputer. Kosong untuk lagu yang belum dimiliki.
    pub file: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct List {
    pub name: String,
    pub songs: Vec<Tune>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub songs: Vec<Tune>,
    pub lists: Vec<List>,
}

impl Library {
    /// Menambah lagu. Berkas yang sudah ada diperbarui infonya. Mengembalikan banyaknya yang baru.
    pub fn add(&mut self, tunes: Vec<Tune>) -> usize {
        let before = self.songs.len();
        for tune in tunes {
            match self.songs.iter_mut().find(|song| song.file == tune.file) {
                Some(song) => *song = tune,
                None => self.songs.push(tune),
            }
        }
        self.songs.sort_by_cached_key(|song| (song.title.to_lowercase(), song.artist.to_lowercase()));
        self.songs.len() - before
    }

    pub fn add_list(&mut self, list: List) {
        self.lists.retain(|old| old.name != list.name);
        self.lists.insert(0, list);
    }

    /// Isi sebuah daftar, dengan berkas yang cocok dari koleksi. `None` = seluruh koleksi.
    pub fn open(&self, list: Option<usize>) -> Vec<Tune> {
        let Some(list) = list else { return self.songs.clone() };
        let Some(list) = self.lists.get(list) else { return Vec::new() };
        let names: Vec<Name> = self.songs.iter().map(|song| Name::new(&song.title, &song.artist)).collect();
        list.songs.iter().map(|wanted| {
            let same_file = || self.songs.iter().find(|song| !wanted.file.is_empty() && song.file == wanted.file);
            let same_name = || { let name = Name::new(&wanted.title, &wanted.artist); names.iter().position(|other| name.is_same(other)).map(|i| &self.songs[i]) };
            same_file().or_else(same_name).cloned().unwrap_or(Tune { file: String::new(), ..wanted.clone() })
        }).collect()
    }
}

/// Membaca berkas playlist: M3U, CSV, unduhan data Spotify (JSON), atau teks "Penyanyi - Judul".
pub fn parse(name: &str, data: &[u8]) -> Vec<List> {
    let text = match data {
        [0xff, 0xfe, rest @ ..] => String::from_utf16_lossy(&rest.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect::<Vec<_>>()),
        _ => String::from_utf8(data.to_vec()).unwrap_or_else(|_| data.iter().map(|b| *b as char).collect()),
    };
    let text = text.trim_start_matches('\u{feff}');
    let title = name.rsplit_once('.').map_or(name, |(name, _)| name).replace('_', " ");
    let mut lists = if let Ok(value) = serde_json::from_str::<Value>(text) {
        json(&value, &title)
    } else if text.trim_start().starts_with("#EXTM3U") || name.to_lowercase().ends_with(".m3u") || name.to_lowercase().ends_with(".m3u8") {
        vec![List { name: title, songs: m3u(text) }]
    } else {
        let songs = csv(text).unwrap_or_else(|| text.lines().filter_map(plain).collect());
        vec![List { name: title, songs }]
    };
    lists.retain(|list| !list.songs.is_empty());
    lists
}

fn tune(title: &str, artist: &str, album: &str) -> Option<Tune> {
    (!title.trim().is_empty()).then(|| Tune { title: title.trim().into(), artist: artist.trim().into(), album: album.trim().into(), ..Default::default() })
}

fn plain(line: &str) -> Option<Tune> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') || line.starts_with("http") {
        return None;
    }
    let (artist, title) = line.split_once(" - ").or_else(|| line.split_once(" – ")).unwrap_or(("", line));
    tune(title, artist, "")
}

/// Berkas dari "Unduh data Anda" di akun Spotify: Playlist1.json dan YourLibrary.json.
fn json(value: &Value, title: &str) -> Vec<List> {
    let text = |value: &Value, names: &[&str]| names.iter().find_map(|name| value.get(name)?.as_str()).unwrap_or("").to_string();
    let read = |item: &Value| {
        let track = item.get("track").filter(|track| track.is_object()).unwrap_or(item);
        tune(&text(track, &["trackName", "track", "title", "name"]), &text(track, &["artistName", "artist"]), &text(track, &["albumName", "album"]))
    };
    let all = |items: &Value| items.as_array().map_or(Vec::new(), |items| items.iter().filter_map(read).collect::<Vec<_>>());
    if let Some(lists) = value.get("playlists").and_then(Value::as_array) {
        return lists.iter().map(|list| List { name: text(list, &["name"]), songs: list.get("items").map_or(Vec::new(), all) }).collect();
    }
    let items = value.get("tracks").or_else(|| value.get("items")).unwrap_or(value);
    vec![List { name: text(value, &["name"]).trim().to_string(), songs: all(items) }].into_iter().map(|list| List { name: if list.name.is_empty() { title.into() } else { list.name }, ..list }).collect()
}

fn m3u(text: &str) -> Vec<Tune> {
    let (mut songs, mut info) = (Vec::new(), None);
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            info = rest.split_once(',').and_then(|(time, name)| Some(Tune { duration: time.trim().parse().unwrap_or(0.0_f64).max(0.0), ..plain(name)? }));
        } else if !line.starts_with('#') {
            let file = line.rsplit(['/', '\\']).next().unwrap_or(line);
            let from_name = plain(file.rsplit_once('.').map_or(file, |(name, _)| name));
            if let Some(song) = info.take().or(from_name) {
                songs.push(Tune { file: if line.starts_with("http") { String::new() } else { line.into() }, ..song });
            }
        }
    }
    songs
}

/// Tabel dengan judul kolom, misalnya dari Exportify.
fn csv(text: &str) -> Option<Vec<Tune>> {
    let head = text.lines().next()?;
    let split = [',', ';', '\t'].into_iter().max_by_key(|mark| head.matches(*mark).count())?;
    let mut rows = rows(text, split).into_iter();
    let names: Vec<String> = rows.next()?.iter().map(|name| name.trim().to_lowercase()).collect();
    let find = |wanted: &[&str]| wanted.iter().find_map(|name| names.iter().position(|column| column == name));
    let title = find(&["track name", "title", "track", "name", "song", "judul", "lagu"])?;
    let artist = find(&["artist name(s)", "artist name", "artists", "artist", "penyanyi", "artis"]);
    let album = find(&["album name", "album"]);
    let get = |row: &[String], column: Option<usize>| column.and_then(|i| row.get(i).cloned()).unwrap_or_default();
    Some(rows.filter_map(|row| tune(&get(&row, Some(title)), &get(&row, artist).replace(';', ", "), &get(&row, album))).collect())
}

fn rows(text: &str, split: char) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut cell, mut quoted) = (Vec::new(), Vec::new(), String::new(), false);
    let mut letters = text.chars().peekable();
    while let Some(c) = letters.next() {
        match c {
            '"' if quoted && letters.peek() == Some(&'"') => { cell.push('"'); letters.next(); }
            '"' => quoted = !quoted,
            c if c == split && !quoted => row.push(std::mem::take(&mut cell)),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            c => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

/// Antrean yang sedang diputar.
#[derive(Clone, Debug, Default)]
pub struct Queue {
    pub songs: Vec<Tune>,
    pub at: usize,
    /// Urutan acak yang sedang dipakai, dan angka untuk mengocoknya.
    order: Vec<usize>,
    seed: u64,
}

impl Queue {
    /// Hanya lagu yang berkasnya ada. `at` = lagu pertama yang diputar.
    pub fn new(songs: Vec<Tune>, at: usize, seed: u64) -> Queue {
        let first = songs.iter().take(at).filter(|song| !song.file.is_empty()).count();
        let songs: Vec<Tune> = songs.into_iter().filter(|song| !song.file.is_empty()).collect();
        Queue { at: first.min(songs.len().saturating_sub(1)), songs, order: Vec::new(), seed: seed | 1 }
    }

    pub fn now(&self) -> Option<&Tune> {
        self.songs.get(self.at)
    }

    fn shuffle(&mut self) {
        self.order = (0..self.songs.len()).collect();
        for i in (1..self.order.len()).rev() {
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 7;
            self.seed ^= self.seed << 17;
            self.order.swap(i, (self.seed % (i as u64 + 1)) as usize);
        }
        // Lagu yang sekarang menjadi yang pertama, supaya tidak langsung terulang
        if let Some(place) = self.order.iter().position(|i| *i == self.at) {
            self.order.swap(0, place);
        }
    }

    /// Pindah lagu. `ended` = lagunya habis sendiri, bukan karena tombol. Salah kalau antreannya selesai.
    pub fn step(&mut self, forward: bool, ended: bool, shuffle: bool, repeat: Repeat) -> bool {
        let count = self.songs.len();
        if count == 0 {
            return false;
        }
        if ended && repeat == Repeat::One {
            return true;
        }
        if !shuffle {
            self.order.clear();
        } else if self.order.len() != count || !self.order.contains(&self.at) {
            self.shuffle();
        }
        let place = if shuffle { self.order.iter().position(|i| *i == self.at).unwrap_or(0) } else { self.at };
        let next = if forward { place + 1 } else { place.checked_sub(1).unwrap_or(count - 1) };
        if next >= count && ended && repeat == Repeat::Off {
            return false;
        }
        if next >= count && shuffle {
            self.shuffle();
        }
        self.at = if shuffle { self.order[next % count] } else { next % count };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(songs: &[Tune]) -> Vec<String> {
        songs.iter().map(|song| format!("{}|{}", song.title, song.artist)).collect()
    }

    #[test]
    fn reads_every_kind_of_playlist() {
        let spotify = br#"{"playlists":[{"name":"Malam","items":[{"track":{"trackName":"Bulan","artistName":"Bea","albumName":"A"},"episode":null},{"track":null,"episode":{}}]},{"name":"Kosong","items":[]}]}"#;
        let lists = parse("Playlist1.json", spotify);
        assert_eq!((lists.len(), lists[0].name.as_str(), names(&lists[0].songs)), (1, "Malam", vec!["Bulan|Bea".to_string()]));
        let saved = parse("YourLibrary.json", br#"{"tracks":[{"artist":"Bea","album":"A","track":"Bulan"}]}"#);
        assert_eq!(names(&saved[0].songs), ["Bulan|Bea"]);
        let table = parse("jalan_pagi.csv", "\u{feff}\"Track URI\",\"Track Name\",\"Album Name\",\"Artist Name(s)\"\r\n\"x\",\"Kota, \"\"Lama\"\"\",\"B\",\"Bea;Lia\"\r\n".as_bytes());
        assert_eq!((table[0].name.as_str(), names(&table[0].songs)), ("jalan pagi", vec!["Kota, \"Lama\"|Bea, Lia".to_string()]));
        let m3u = parse("a.m3u8", "#EXTM3U\n#EXTINF:200,Bea - Bulan\nD:\\Musik\\x.mp3\nD:\\Musik\\Lia - Pagi.mp3\n".as_bytes());
        assert_eq!(names(&m3u[0].songs), ["Bulan|Bea", "Pagi|Lia"]);
        assert_eq!((m3u[0].songs[0].duration, m3u[0].songs[0].file.as_str()), (200.0, "D:\\Musik\\x.mp3"));
        assert_eq!(names(&parse("a.txt", b"Bea - Bulan\n\nPagi\n")[0].songs), ["Bulan|Bea", "Pagi|"]);
        assert!(parse("a.json", b"{}").is_empty() && parse("a.txt", b"").is_empty());
    }

    #[test]
    fn playlists_find_the_files_you_own() {
        let song = |title: &str, artist: &str, file: &str| Tune { title: title.into(), artist: artist.into(), file: file.into(), ..Default::default() };
        let mut library = Library::default();
        assert_eq!(library.add(vec![song("Bulan (Remastered 2011)", "Béa", "1.mp3"), song("Pagi", "Lia", "2.mp3")]), 2);
        assert_eq!(library.add(vec![song("Pagi", "Lia", "2.mp3")]), 0);
        library.add_list(List { name: "A".into(), songs: vec![song("Bulan", "Bea, Lia", ""), song("Hilang", "Bea", ""), song("pagi", "Orang Lain", "")] });
        assert_eq!(library.open(Some(0)).iter().map(|s| s.file.as_str()).collect::<Vec<_>>(), ["1.mp3", "", ""]);
        assert_eq!(library.open(None).len(), 2);
    }

    #[test]
    fn the_queue_ends_repeats_and_shuffles() {
        let songs: Vec<Tune> = (0..5).map(|i| Tune { title: i.to_string(), file: if i == 1 { String::new() } else { i.to_string() }, ..Default::default() }).collect();
        let mut queue = Queue::new(songs, 2, 7);
        assert_eq!((queue.songs.len(), queue.now().unwrap().title.as_str()), (4, "2"));
        assert!(queue.step(true, true, false, Repeat::Off) && queue.step(true, true, false, Repeat::Off));
        assert!(!queue.step(true, true, false, Repeat::Off) && queue.now().unwrap().title == "4");
        assert!(queue.step(true, true, false, Repeat::All) && queue.now().unwrap().title == "0");
        assert!(queue.step(false, false, false, Repeat::Off) && queue.now().unwrap().title == "4");
        assert!(queue.step(true, true, false, Repeat::One) && queue.now().unwrap().title == "4");
        let mut heard = vec![queue.at];
        while queue.step(true, true, true, Repeat::Off) {
            heard.push(queue.at);
        }
        heard.sort();
        assert_eq!(heard, [0, 1, 2, 3]);
        assert!(!Queue::new(Vec::new(), 0, 1).step(true, false, true, Repeat::All));
    }
}

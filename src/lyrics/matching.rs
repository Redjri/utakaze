//! Mencocokkan lagu yang diputar dengan hasil pencarian LRCLIB.
use super::Track;
use regex_lite::Regex;
use serde::Deserialize;
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

/// Satu hasil dari LRCLIB.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Record {
    pub track_name: String,
    pub artist_name: String,
    pub album_name: Option<String>,
    pub duration: f64,
    pub instrumental: bool,
    pub has_word_sync: bool,
    pub plain_lyrics: Option<String>,
    pub synced_lyrics: Option<String>,
    pub lyricsfile: Option<String>,
}

/// Lebih dari ini kemungkinan rekaman lain, jadi waktunya tidak cocok.
const MAX_DURATION_GAP: f64 = 3.0;
/// Masih dipakai jika tidak ada yang lebih cocok, dengan catatan waktunya bisa meleset.
const NEAR_DURATION_GAP: f64 = 12.0;

/// "Song - Remastered 2011" dan "Song (feat. X)" menjadi "Song".
pub fn clean_title(title: &str) -> String {
    let mut text = title.to_string();
    for pattern in [
        r"(?i)\s*[(\[](?:feat|ft|with|prod)\b[^)\]]*[)\]]",
        r"(?i)\s+-\s+[^-]*\b(?:remaster(?:ed)?|version|edit|mono|stereo|from)\b.*$",
        r"(?i)\s*[(\[][^)\]]*\bremaster(?:ed)?\b[^)\]]*[)\]]",
    ] {
        text = Regex::new(pattern).unwrap().replace_all(&text, "").into_owned();
    }
    let text = text.trim();
    if text.is_empty() { title.to_string() } else { text.to_string() }
}

/// Judul dari browser sering bergaya video: "Artis - Judul (Official Music Video)", dengan
/// nama kanal seperti "ArtisVEVO" atau "Artis - Topic". Rapikan supaya cocok dengan LRCLIB.
pub fn from_browser(track: Track) -> Track {
    let noise = Regex::new(r"(?i)\s*[(\[【][^)\]】]*\b(?:official|lyrics?|lirik|video|audio|visuali[sz]er|mv|m/v|hd|hq|4k|clip|color coded)\b[^)\]】]*[)\]】]").unwrap();
    let site = Regex::new(r"(?i)\s+[-–|]\s+youtube(?: music)?$").unwrap();
    let channel = Regex::new(r"(?i)\s*(?:- topic|vevo|official|- official)\s*$").unwrap();
    let title = noise.replace_all(&site.replace(&track.title, ""), "").trim().to_string();
    let artist = channel.replace(&track.artist, "").trim().to_string();
    let is_video = title != site.replace(&track.title, "").trim();
    let title = if title.is_empty() { track.title.clone() } else { title };
    let artist = if artist.is_empty() { track.artist.clone() } else { artist };
    if let Some((left, right)) = title.split_once(" - ").or_else(|| title.split_once(" – ")) {
        let compact = |text: &str| normalize(text).replace(' ', "");
        let (name, singer) = (compact(&artist), compact(left));
        let same = !name.is_empty() && !singer.is_empty() && (singer.contains(&name) || name.contains(&singer));
        if (same || is_video) && !right.trim().is_empty() {
            return Track { title: right.trim().into(), artist: left.trim().into(), ..track };
        }
    }
    Track { title, artist, ..track }
}

pub fn first_artist(artist: &str) -> &str {
    let separator = Regex::new(r"(?i)\s*(?:,|;|&|、|•| feat\.? | ft\.? | x | dan )\s*").unwrap();
    let end = separator.find(artist).map_or(artist.len(), |m| m.start());
    if end == 0 { artist } else { &artist[..end] }
}

fn normalize(text: &str) -> String {
    let plain: String = text.nfkd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).collect();
    plain.split(|c: char| !c.is_alphanumeric()).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

pub fn is_synced(track: &Track, record: &Record) -> bool {
    let close = track.duration <= 0.0 || (track.duration - record.duration).abs() <= MAX_DURATION_GAP;
    close && record.synced_lyrics.as_ref().is_some_and(|lyrics| !lyrics.is_empty())
}

pub fn is_near(track: &Track, record: &Record) -> bool {
    (track.duration - record.duration).abs() <= NEAR_DURATION_GAP && record.synced_lyrics.as_ref().is_some_and(|lyrics| !lyrics.is_empty())
}

/// Semua cara menulis judul yang sama: utuh, tanpa kurung, dan isi kurungnya.
/// Contoh: "夜に駆ける (Racing into the Night)" punya tiga bentuk.
pub fn title_forms(title: &str) -> Vec<String> {
    let clean = clean_title(title);
    let brackets = Regex::new(r"\s*[(\[（【「]([^)\]）】」]*)[)\]）】」]").unwrap();
    let mut forms = vec![clean.clone(), brackets.replace_all(&clean, "").trim().to_string()];
    forms.extend(brackets.captures_iter(&clean).map(|c| c[1].trim().to_string()));
    let mut unique: Vec<String> = Vec::new();
    for form in forms {
        if !normalize(&form).is_empty() && !unique.contains(&form) {
            unique.push(form);
        }
    }
    unique
}

/// Bentuk judul dan penyanyi yang siap dibandingkan, supaya ribuan lagu bisa dicocokkan dengan cepat.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Name {
    titles: Vec<String>,
    artists: Vec<String>,
}

impl Name {
    pub fn new(title: &str, artist: &str) -> Name {
        let compact = |text: &str| normalize(text).replace(' ', "");
        let artists = artist.split([',', ';', '&', '/', '、', '•']).map(compact).filter(|name| !name.is_empty()).collect();
        Name { titles: title_forms(title).iter().take(2).map(|form| compact(form)).collect(), artists }
    }

    pub fn is_same(&self, other: &Name) -> bool {
        self.titles.iter().any(|title| other.titles.contains(title))
            && (self.artists.is_empty() || other.artists.is_empty() || self.artists.iter().any(|a| other.artists.iter().any(|b| a.contains(b.as_str()) || b.contains(a.as_str()))))
    }
}

/// Nama tetap untuk satu lagu, sama di semua pemutar. Dipakai untuk menyimpan pilihan per lagu.
pub fn song_key(title: &str, artist: &str) -> String {
    let compact = |text: &str| normalize(text).replace(' ', "");
    let title_key = compact(&clean_title(title));
    if title_key.is_empty() { title.trim().to_string() } else { format!("{title_key} {}", compact(first_artist(artist))) }
}

fn same_title(a: &str, b: &str) -> bool {
    // Tanpa spasi, supaya "Good Bye" sama dengan "Goodbye"
    let forms = |title: &str| title_forms(title).iter().map(|form| normalize(form).replace(' ', "")).collect::<Vec<_>>();
    // Isi kurung hanya dibandingkan dengan judul utama, bukan dengan isi kurung lain ("Live")
    let (a, b) = (forms(a), forms(b));
    let main = |forms: &[String]| forms.iter().take(2).cloned().collect::<Vec<_>>();
    main(&a).iter().any(|form| b.contains(form)) || main(&b).iter().any(|form| a.contains(form))
}

fn same_artist(a: &str, b: &str) -> bool {
    let separator = Regex::new(r"(?i)\s*(?:,|;|&|、|•|/| feat\.? | ft\.? | x | dan | and )\s*").unwrap();
    let names = |text: &str| separator.split(text).map(|name| normalize(name).replace(' ', "")).filter(|name| !name.is_empty()).collect::<Vec<_>>();
    let (a, b) = (names(a), names(b));
    a.is_empty() || a.iter().any(|x| b.iter().any(|y| x.contains(y.as_str()) || y.contains(x.as_str())))
}

fn score(track: &Track, record: &Record) -> Option<f64> {
    if !same_title(&track.title, &record.track_name) {
        return None;
    }
    let gap = if track.duration > 0.0 { (track.duration - record.duration).abs() } else { 0.0 };
    let known_artist = same_artist(&track.artist, &record.artist_name);
    // Nama artis kadang ditulis dengan huruf lain. Terima hanya jika panjang lagunya sama persis.
    if !known_artist && (track.duration <= 0.0 || gap > 1.0) {
        return None;
    }
    let mut score = 10.0 - gap.min(10.0) / 2.0;
    if !known_artist {
        score -= 12.0;
    }
    if is_synced(track, record) {
        score += if record.has_word_sync { 25.0 } else { 20.0 };
    } else if is_near(track, record) {
        score += 8.0;
    }
    if !track.album.is_empty() && normalize(&track.album) == normalize(record.album_name.as_deref().unwrap_or("")) {
        score += 2.0;
    }
    Some(score)
}

pub fn pick_best(track: &Track, records: Vec<Record>) -> Option<Record> {
    records
        .into_iter()
        .filter_map(|record| Some((score(track, &record)?, record)))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, record)| record)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_titles() {
        assert_eq!(clean_title("Song - Remastered 2011"), "Song");
        assert_eq!(clean_title("Song (feat. A)"), "Song");
        assert_eq!(clean_title("Re - Do"), "Re - Do");
        assert_eq!(first_artist("Béa, B"), "Béa");
    }

    #[test]
    fn reads_titles_from_browsers() {
        let read = |title: &str, artist: &str| {
            let track = from_browser(Track { title: title.into(), artist: artist.into(), album: String::new(), duration: 0.0 });
            (track.title, track.artist)
        };
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(read("Song", "Bea"), pair("Song", "Bea"));
        assert_eq!(read("Song", "Bea - Topic"), pair("Song", "Bea"));
        assert_eq!(read("Bea Lee - Song (Official Music Video)", "BeaLeeVEVO"), pair("Song", "Bea Lee"));
        assert_eq!(read("Bea - Song [Lyrics]", "Some Channel"), pair("Song", "Bea"));
        assert_eq!(read("Song - Live", "Bea"), pair("Song - Live", "Bea"));
        assert_eq!(read("Alive", "Bea"), pair("Alive", "Bea"));
    }

    #[test]
    fn prefers_the_recording_with_the_same_length() {
        let track = Track { title: "Song - 2011 Remaster".into(), artist: "Béa, B".into(), album: "X".into(), duration: 200.0 };
        let record = |name: &str, duration| Record { track_name: name.into(), artist_name: "Bea".into(), duration, synced_lyrics: Some("[00:01.00] a".into()), ..Default::default() };
        let best = pick_best(&track, vec![record("Song", 240.0), record("Song", 201.0), record("Other", 200.0)]).unwrap();
        assert_eq!(best.duration, 201.0);
    }

    #[test]
    fn accepts_other_spellings_but_not_other_songs() {
        let track = |title: &str, artist: &str| Track { title: title.into(), artist: artist.into(), album: String::new(), duration: 200.0 };
        let record = |name: &str, artist: &str, duration| Record { track_name: name.into(), artist_name: artist.into(), duration, synced_lyrics: Some("[00:01.00] a".into()), ..Default::default() };
        let found = |t: &Track, r: Record| pick_best(t, vec![r]).is_some();
        assert!(found(&track("夜に駆ける (Racing into the Night)", "YOASOBI"), record("夜に駆ける", "YOASOBI", 201.0)));
        assert!(found(&track("Good Bye", "Lia & Bea"), record("Goodbye", "Bea", 199.0)));
        assert!(found(&track("Song", "ヨル"), record("Song", "Yoru", 200.4)));
        assert!(!found(&track("Song", "Lia"), record("Song", "Bea", 204.0)));
        assert!(!found(&track("Song (Live)", "Bea"), record("Other (Live)", "Bea", 200.0)));
        let near = track("Song", "Bea");
        assert!(is_near(&near, &record("Song", "Bea", 208.0)) && !is_synced(&near, &record("Song", "Bea", 208.0)));
    }
}

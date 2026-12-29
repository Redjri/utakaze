//! Membaca judul, penyanyi, album, dan panjang lagu dari berkas musik: MP3, M4A, FLAC, OGG, dan WAV.
use std::io::{Read, Seek, SeekFrom};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tags {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Dalam detik. 0 = tidak diketahui.
    pub duration: f64,
}

pub const KINDS: &[&str] = &["mp3", "m4a", "aac", "flac", "wav", "ogg", "opus", "wma"];
/// Info lagu hanya beberapa KB. Gambar sampulnya bisa besar, dan dilewati.
const MOST: u64 = 1 << 20;

/// `name` = nama berkasnya, dipakai kalau judulnya tidak tertulis di dalam berkas.
pub fn read(mut file: impl Read + Seek, name: &str) -> Tags {
    let mut tags = Tags::default();
    let _ = fill(&mut file, &mut tags);
    for text in [&mut tags.title, &mut tags.artist, &mut tags.album] {
        *text = text.trim_matches(|c: char| c.is_whitespace() || c == '\0').to_string();
    }
    if tags.title.is_empty() {
        let name = name.rsplit_once('.').map_or(name, |(name, _)| name).trim();
        // "01. Judul" dan "01 - Judul" biasanya nomor urut di album
        let rest = name.trim_start_matches(|c: char| c.is_ascii_digit());
        let name = if rest.len() < name.len() && name.len() - rest.len() <= 3 && rest.starts_with(['.', ' ', '-']) { rest.trim_start_matches(['.', ' ', '-']) } else { name };
        match name.split_once(" - ").filter(|_| tags.artist.is_empty()) {
            Some((artist, title)) => (tags.artist, tags.title) = (artist.trim().into(), title.trim().into()),
            None => tags.title = name.into(),
        }
    }
    tags
}

fn fill(file: &mut (impl Read + Seek), tags: &mut Tags) -> std::io::Result<()> {
    let length = file.seek(SeekFrom::End(0))?;
    file.seek(SeekFrom::Start(0))?;
    let mut head = [0u8; 12];
    file.read_exact(&mut head)?;
    let mut start = 0;
    if head.starts_with(b"ID3") {
        let size = head[6..10].iter().fold(0u64, |all, b| all << 7 | (*b as u64 & 127));
        file.seek(SeekFrom::Start(10))?;
        id3(&some(file, size)?, head[3], head[5] & 128 != 0, tags);
        start = 10 + size;
        file.seek(SeekFrom::Start(start))?;
        file.read_exact(&mut head)?;
    }
    if head.starts_with(b"fLaC") {
        flac(file, start + 4, tags)
    } else if head.starts_with(b"OggS") {
        ogg(file, length, tags)
    } else if &head[4..8] == b"ftyp" {
        boxes(file, 0, length, tags, 0)
    } else if head.starts_with(b"RIFF") {
        wav(file, length, tags)
    } else {
        mp3(file, start, length, tags)
    }
}

fn some(file: &mut impl Read, length: u64) -> std::io::Result<Vec<u8>> {
    let mut data = Vec::new();
    file.take(length.min(MOST)).read_to_end(&mut data)?;
    Ok(data)
}

fn big(data: &[u8]) -> u64 {
    data.iter().fold(0, |all, b| all << 8 | *b as u64)
}

fn little(data: &[u8]) -> u64 {
    data.iter().rev().fold(0, |all, b| all << 8 | *b as u64)
}

fn id3(data: &[u8], version: u8, unsynchronised: bool, tags: &mut Tags) {
    let clean: Vec<u8>;
    let data = if unsynchronised && version < 4 {
        let mut before = 0;
        clean = data.iter().copied().filter(|b| { let extra = before == 0xff && *b == 0; before = *b; !extra }).collect();
        &clean
    } else { data };
    let old = version == 2;
    let (name, header) = if old { (3, 6) } else { (4, 10) };
    let mut at = 0;
    while at + header <= data.len() && data[at] != 0 {
        let size = match version {
            2 => big(&data[at + 3..at + 6]),
            4 => data[at + 4..at + 8].iter().fold(0, |all, b| all << 7 | (*b as u64 & 127)),
            _ => big(&data[at + 4..at + 8]),
        } as usize;
        let Some(body) = data.get(at + header..at + header + size) else { break };
        let target = match &data[at..at + name] {
            b"TIT2" | b"TT2" => Some(&mut tags.title),
            b"TPE1" | b"TP1" => Some(&mut tags.artist),
            b"TALB" | b"TAL" => Some(&mut tags.album),
            _ => None,
        };
        if let Some(target) = target.filter(|target| target.is_empty()) {
            *target = id3_text(body);
        }
        if matches!(&data[at..at + name], b"TLEN" | b"TLE") {
            tags.duration = id3_text(body).trim().parse::<f64>().unwrap_or(0.0) / 1000.0;
        }
        at += header + size;
    }
}

fn id3_text(body: &[u8]) -> String {
    let Some((kind, text)) = body.split_first() else { return String::new() };
    let wide = |text: &[u8], big: bool| String::from_utf16_lossy(&text.chunks_exact(2).map(|b| if big { u16::from_be_bytes([b[0], b[1]]) } else { u16::from_le_bytes([b[0], b[1]]) }).collect::<Vec<_>>());
    let all = match kind {
        1 if text.starts_with(&[0xfe, 0xff]) => wide(&text[2..], true),
        1 if text.starts_with(&[0xff, 0xfe]) => wide(&text[2..], false),
        1 => wide(text, false),
        2 => wide(text, true),
        3 => String::from_utf8_lossy(text).into_owned(),
        // Banyak berkas menulis UTF-8 walaupun mengaku Latin-1
        _ => std::str::from_utf8(text).map_or_else(|_| text.iter().map(|b| *b as char).collect(), str::to_string),
    };
    // Beberapa penyanyi dipisahkan dengan huruf kosong
    all.trim_end_matches('\0').replace('\0', ", ")
}

fn comments(data: &[u8], tags: &mut Tags) {
    let mut at = 4 + data.get(..4).map_or(0, little) as usize;
    let count = data.get(at..at + 4).map_or(0, little);
    at += 4;
    for _ in 0..count.min(500) {
        let size = data.get(at..at + 4).map_or(u32::MAX as u64, little) as usize;
        let Some(text) = data.get(at + 4..(at + 4).saturating_add(size)) else { break };
        at += 4 + size;
        let text = String::from_utf8_lossy(text);
        let Some((name, value)) = text.split_once('=') else { continue };
        let target = match name.to_ascii_uppercase().as_str() {
            "TITLE" => &mut tags.title,
            "ARTIST" => &mut tags.artist,
            "ALBUM" => &mut tags.album,
            _ => continue,
        };
        if !target.is_empty() {
            target.push_str(", ");
        }
        target.push_str(value);
    }
}

fn flac(file: &mut (impl Read + Seek), mut at: u64, tags: &mut Tags) -> std::io::Result<()> {
    loop {
        file.seek(SeekFrom::Start(at))?;
        let mut head = [0u8; 4];
        file.read_exact(&mut head)?;
        let size = big(&head[1..]);
        match head[0] & 127 {
            0 => {
                let info = some(file, size)?;
                if info.len() >= 18 {
                    let rate = big(&info[10..13]) >> 4;
                    let samples = big(&info[13..18]) & 0xf_ffff_ffff;
                    tags.duration = samples as f64 / rate.max(1) as f64;
                }
            }
            4 => {
                // Lebih dipercaya daripada ID3 yang kadang ditempelkan di depannya
                let mut found = Tags { duration: tags.duration, ..Default::default() };
                comments(&some(file, size)?, &mut found);
                if !found.title.is_empty() {
                    *tags = found;
                }
            }
            _ => {}
        }
        at += 4 + size;
        if head[0] & 128 != 0 {
            return Ok(());
        }
    }
}

fn ogg(file: &mut (impl Read + Seek), length: u64, tags: &mut Tags) -> std::io::Result<()> {
    file.seek(SeekFrom::Start(0))?;
    let data = some(file, MOST)?;
    // Isi halamannya disambung lagi, karena komentar yang panjang bisa terpotong
    let (mut at, mut whole) = (0, Vec::new());
    while data.get(at..at + 4) == Some(b"OggS") && at + 27 < data.len() && whole.len() < 1 << 18 {
        let parts = data[at + 26] as usize;
        let Some(sizes) = data.get(at + 27..at + 27 + parts) else { break };
        let size: usize = sizes.iter().map(|b| *b as usize).sum();
        let from = at + 27 + parts;
        whole.extend_from_slice(&data[from.min(data.len())..(from + size).min(data.len())]);
        at = from + size;
    }
    let find = |mark: &[u8]| whole.windows(mark.len()).position(|part| part == mark);
    let mut rate = 48000;
    if let Some(at) = find(b"\x01vorbis") {
        rate = whole.get(at + 12..at + 16).map_or(rate, little);
    }
    if let Some(at) = find(b"\x03vorbis").map(|at| at + 7).or_else(|| find(b"OpusTags").map(|at| at + 8)) {
        comments(&whole[at..], tags);
    }
    // Halaman terakhir menyimpan nomor sampel terakhirnya
    file.seek(SeekFrom::Start(length.saturating_sub(1 << 16)))?;
    let end = some(file, 1 << 16)?;
    if let Some(at) = end.windows(4).rposition(|part| part == b"OggS") {
        tags.duration = end.get(at + 6..at + 14).map_or(0, little) as f64 / rate.max(1) as f64;
    }
    Ok(())
}

/// Kotak-kotak di berkas MP4. Yang diikuti hanya jalan menuju info lagunya.
fn boxes(file: &mut (impl Read + Seek), mut at: u64, end: u64, tags: &mut Tags, depth: usize) -> std::io::Result<()> {
    while at + 8 <= end {
        file.seek(SeekFrom::Start(at))?;
        let mut head = [0u8; 16];
        file.read_exact(&mut head[..8])?;
        let (mut size, mut skip) = (big(&head[..4]), 8);
        if size == 1 {
            file.read_exact(&mut head[8..])?;
            (size, skip) = (big(&head[8..]), 16);
        }
        if size == 0 {
            size = end - at;
        }
        if size < skip {
            break;
        }
        let (from, to) = (at + skip, (at + size).min(end));
        match &head[4..8] {
            b"moov" | b"udta" | b"ilst" if depth < 8 => boxes(file, from, to, tags, depth + 1)?,
            b"meta" if depth < 8 => boxes(file, from + 4, to, tags, depth + 1)?,
            b"mvhd" => {
                let info = some(file, 32)?;
                if info.len() == 32 {
                    let (scale, long) = if info[0] == 1 { (big(&info[20..24]), big(&info[24..32])) } else { (big(&info[12..16]), big(&info[16..20])) };
                    tags.duration = long as f64 / scale.max(1) as f64;
                }
            }
            name @ (b"\xa9nam" | b"\xa9ART" | b"\xa9alb") => {
                let data = some(file, to - from)?;
                let text = data.get(16..).map_or(String::new(), |text| String::from_utf8_lossy(text).into_owned());
                match name {
                    b"\xa9nam" => tags.title = text,
                    b"\xa9ART" => tags.artist = text,
                    _ => tags.album = text,
                }
            }
            _ => {}
        }
        at += size;
    }
    Ok(())
}

fn wav(file: &mut (impl Read + Seek), length: u64, tags: &mut Tags) -> std::io::Result<()> {
    let (mut at, mut speed) = (12, 0);
    while at + 8 <= length {
        file.seek(SeekFrom::Start(at))?;
        let mut head = [0u8; 8];
        file.read_exact(&mut head)?;
        let size = little(&head[4..]);
        match &head[..4] {
            b"fmt " => speed = some(file, 16)?.get(8..12).map_or(0, little),
            b"data" => tags.duration = size.min(length - at) as f64 / speed.max(1) as f64,
            b"LIST" => {
                let data = some(file, size)?;
                let mut i = 4;
                while i + 8 <= data.len() {
                    let long = little(&data[i + 4..i + 8]) as usize;
                    let text = String::from_utf8_lossy(data.get(i + 8..(i + 8).saturating_add(long)).unwrap_or(&[])).into_owned();
                    match &data[i..i + 4] {
                        b"INAM" => tags.title = text,
                        b"IART" => tags.artist = text,
                        b"IPRD" => tags.album = text,
                        _ => {}
                    }
                    i += 8 + long + long % 2;
                }
            }
            _ => {}
        }
        at += 8 + size + size % 2;
    }
    Ok(())
}

/// Panjang MP3: dari catatan pembuatnya (Xing), atau dari ukuran berkasnya.
fn mp3(file: &mut (impl Read + Seek), start: u64, length: u64, tags: &mut Tags) -> std::io::Result<()> {
    file.seek(SeekFrom::Start(start))?;
    let data = some(file, 1 << 16)?;
    let frame = |at: usize| -> Option<(f64, f64, usize)> {
        let h = data.get(at..at + 4)?;
        if h[0] != 0xff || h[1] & 0xe6 != 0xe2 {
            return None; // Hanya Layer III
        }
        let version = h[1] >> 3 & 3;
        let bits = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0];
        let low = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0];
        let bits = if version == 3 { bits } else { low }[h[2] as usize >> 4] * 1000;
        let rate = [44100, 48000, 32000, 0][h[2] as usize >> 2 & 3] >> match version { 3 => 0, 2 => 1, _ => 2 };
        if bits == 0 || rate == 0 || version == 1 {
            return None;
        }
        let samples = if version == 3 { 1152.0 } else { 576.0 };
        let size = (samples / 8.0) as usize * bits / rate + (h[2] as usize >> 1 & 1);
        Some((bits as f64, samples / rate as f64, size))
    };
    // Dua potongan berurutan, supaya angka yang kebetulan mirip tidak tertipu
    let Some((at, (bits, time, size))) = (0..data.len().saturating_sub(4)).find_map(|at| frame(at).filter(|f| frame(at + f.2).is_some()).map(|f| (at, f))) else { return Ok(()) };
    let first = &data[at..(at + size).min(data.len())];
    let note = first.windows(4).position(|part| part == b"Xing" || part == b"Info").filter(|i| first.get(i + 7).is_some_and(|flags| flags & 1 != 0));
    tags.duration = match note.and_then(|i| first.get(i + 8..i + 12)) {
        Some(count) => big(count) as f64 * time,
        None => (length - start - at as u64) as f64 * 8.0 / bits,
    };
    if tags.title.is_empty() && length > 128 {
        file.seek(SeekFrom::End(-128))?;
        let end = some(file, 128)?;
        if end.starts_with(b"TAG") {
            let text = |from: usize| end[from..from + 30].iter().take_while(|b| **b != 0).map(|b| *b as char).collect::<String>();
            (tags.title, tags.artist, tags.album) = (text(3), text(33), text(63));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn names_files_without_tags() {
        let read = |name: &str| { let tags = read(Cursor::new(vec![0u8; 40]), name); (tags.artist, tags.title) };
        let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(read("Bea - Lagu Kita.mp3"), pair("Bea", "Lagu Kita"));
        assert_eq!(read("03. Lagu Kita.mp3"), pair("", "Lagu Kita"));
        assert_eq!(read("1999.flac"), pair("", "1999"));
        assert_eq!(read("07 - Bea - Lagu.m4a"), pair("Bea", "Lagu"));
    }

    #[test]
    fn broken_files_never_crash() {
        for start in [&b"ID3\x03\0\0\x7f\x7f\x7f\x7fTIT2"[..], b"fLaC\0\0\0\x22", b"OggS\0\0", b"\0\0\0\x18ftypM4A \0\0\0\x01moov", b"RIFF\xff\xff\xff\xffWAVELIST\xff\xff\xff\xff", b"\xff\xfb\x90\0"] {
            for fill in [0u8, 0xff, 0x41] {
                let mut data = start.to_vec();
                data.resize(400, fill);
                assert!(!read(Cursor::new(data), "a.mp3").title.is_empty() || fill != 0);
            }
        }
    }
}

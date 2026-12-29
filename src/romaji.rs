//! Cara baca lirik Jepang dalam huruf Latin.
//!
//! Kanji dibaca memakai kamus IPADIC yang sudah dipadatkan. Kalimatnya dipecah menjadi kata dengan
//! biaya paling kecil, sama seperti cara kerja MeCab. Kamusnya hanya dimuat selama satu lagu diolah.
use crate::lyrics::Line;

/// Satu kata Latin dan kapan dinyanyikan.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub text: String,
    pub time: f64,
}

pub fn is_japanese(lines: &[Line]) -> bool {
    lines.iter().any(|line| line.text.chars().any(|c| matches!(c, 'ぁ'..='ゖ' | 'ァ'..='ヺ')))
}

/// Cara baca setiap baris. `data` = isi reading.bin.
pub fn read(data: &[u8], lines: &[Line]) -> Option<Vec<Vec<Reading>>> {
    let book = Book::open(data)?;
    Some(lines.iter().map(|line| book.line(line)).collect())
}

struct Book {
    /// Semua ejaan, urut dan disambung menjadi satu.
    spellings: Vec<u8>,
    starts: Vec<u32>,
    sounds: Vec<u32>,
    sound: Vec<u8>,
    kinds: Vec<u8>,
    costs: Vec<u8>,
    /// Seberapa wajar satu jenis kata diikuti jenis lainnya.
    links: Vec<u8>,
    size: usize,
    start: usize,
}

/// Satu kemungkinan kata di dalam kalimat.
#[derive(Clone, Copy)]
struct Step {
    from: usize,
    to: usize,
    kind: usize,
    entry: Option<usize>,
    cost: i32,
    before: usize,
}

struct Token {
    from: usize,
    sound: String,
    /// Menempel pada kata sebelumnya, misalnya "masu".
    joined: bool,
}

impl Book {
    fn open(data: &[u8]) -> Option<Book> {
        let size = u32::from_le_bytes(data.get(..4)?.try_into().ok()?) as usize;
        let all = miniz_oxide::inflate::decompress_to_vec_with_limit(&data[4..], size).ok()?;
        let number = |i: usize| all.get(i * 4..i * 4 + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
        let (count, size, a, b, l, start) = (number(0)?, number(1)?, number(2)?, number(3)?, number(4)?, number(5)?);
        let mut at = 24;
        let mut part = |length: usize| { at += length; all.get(at - length..at) };
        let (links, shapes, letters, kinds, costs, sound) = (part(size * size)?.to_vec(), part(a)?, part(b)?, part(count * 2)?.to_vec(), part(count)?.to_vec(), part(l)?.to_vec());
        let (mut spellings, mut starts, mut sounds) = (Vec::with_capacity(b * 4), Vec::with_capacity(count + 1), Vec::with_capacity(count));
        let (mut before, mut from, mut heard) = (0, 0, 0);
        for shape in shapes.chunks_exact(2) {
            let (same, new) = (shape[0] as usize, shape[1] as usize);
            starts.push(spellings.len() as u32);
            let here = spellings.len();
            spellings.extend_from_within(before..before + same);
            spellings.extend_from_slice(letters.get(from..from + new)?);
            (before, from) = (here, from + new);
            sounds.push(heard as u32);
            heard += 2 + *sound.get(heard)? as usize;
        }
        starts.push(spellings.len() as u32);
        Some(Book { spellings, starts, sounds, sound, kinds, costs, links, size, start })
    }

    fn spelling(&self, i: usize) -> &[u8] {
        &self.spellings[self.starts[i] as usize..self.starts[i + 1] as usize]
    }

    fn kind(&self, i: usize) -> (usize, bool) {
        let high = self.kinds[self.costs.len() + i];
        (self.kinds[i] as usize | (high as usize & 127) << 8, high & 128 != 0)
    }

    fn sound(&self, i: usize) -> String {
        let at = self.sounds[i] as usize;
        let (length, kept) = (self.sound[at] as usize, self.sound[at + 1] as usize);
        let mut text: String = self.sound[at + 2..at + 2 + length].iter().filter_map(|b| if *b == 0xf0 { Some('ー') } else { char::from_u32(0x3040 + *b as u32) }).collect();
        // Akhiran yang sama dengan ejaannya tidak disimpan dua kali
        let spelling = std::str::from_utf8(self.spelling(i)).unwrap_or("");
        text.extend(spelling.chars().skip(spelling.chars().count() - kept));
        text
    }

    fn line(&self, line: &Line) -> Vec<Reading> {
        // Kapan setiap huruf dinyanyikan, dari kata yang memuatnya
        let letters: Vec<char> = line.words.iter().flat_map(|word| word.text.chars()).collect();
        let times: Vec<f64> = line.words.iter().flat_map(|word| word.text.chars().map(|_| word.time)).collect();
        let mut out: Vec<Reading> = Vec::new();
        let mut at = 0;
        while at < letters.len() {
            if !is_letter(letters[at]) {
                at += 1;
                continue;
            }
            let end = at + letters[at..].iter().take_while(|c| is_letter(**c)).count();
            let tokens = if letters[at].is_ascii_alphanumeric() || letters[at] == '\'' { vec![Token { from: 0, sound: letters[at..end].iter().collect(), joined: false }] } else { self.split(&letters[at..end]) };
            for token in tokens {
                // Huruf kecil di awal kata menempel pada kata sebelumnya: "itt" + "a"
                let text = &token.sound;
                match out.last_mut().filter(|_| token.joined && token.from > 0) {
                    Some(last) => last.text.push_str(text),
                    None => out.push(Reading { text: text.clone(), time: times[at + token.from] }),
                }
            }
            at = end;
        }
        out.iter_mut().for_each(|word| word.text = latin(&word.text));
        out.retain(|word| !word.text.is_empty());
        out
    }

    /// Memecah kalimat menjadi kata: jalan dengan biaya total paling kecil.
    fn split(&self, letters: &[char]) -> Vec<Token> {
        let mut steps = vec![Step { from: 0, to: 0, kind: self.start, entry: None, cost: 0, before: 0 }];
        let mut ends: Vec<Vec<usize>> = vec![Vec::new(); letters.len() + 1];
        ends[0].push(0);
        for at in 0..letters.len() {
            if ends[at].is_empty() {
                continue;
            }
            let before = ends[at].clone();
            let mut add = |to: usize, kind: usize, entry: Option<usize>, cost: i32| {
                let link = |step: &Step| step.cost + self.links[step.kind * self.size + kind] as i8 as i32 * 100;
                let best = before.iter().copied().min_by_key(|i| link(&steps[*i])).unwrap();
                let cost = cost + link(&steps[best]);
                steps.push(Step { from: at, to, kind, entry, cost, before: best });
                ends[to].push(steps.len() - 1);
            };
            let mut spelling = String::new();
            let (mut low, mut high) = (0, self.costs.len());
            for (i, letter) in letters[at..].iter().enumerate().take(12) {
                spelling.push(*letter);
                let word = spelling.as_bytes();
                let starts = |i: usize| { let s = self.spelling(i); &s[..s.len().min(word.len())] };
                low += partition(high - low, |i| starts(low + i) < word);
                high = low + partition(high - low, |i| starts(low + i) <= word);
                if low == high {
                    break;
                }
                for entry in (low..high).take_while(|entry| self.spelling(*entry).len() == word.len()) {
                    add(at + i + 1, self.kind(entry).0, Some(entry), self.costs[entry] as i32 * 75 - 4000);
                }
            }
            // Kata yang tidak ada di kamus: sederet katakana, atau satu huruf
            let is_katakana = |c: char| matches!(c, 'ァ'..='ヺ' | 'ー');
            let run = letters[at..].iter().take_while(|c| is_katakana(**c)).count();
            if run > 0 {
                if at == 0 || !is_katakana(letters[at - 1]) {
                    add(at + run, self.start, None, 6000);
                }
                add(at + 1, self.start, None, 14000);
            } else {
                add(at + 1, self.start, None, if matches!(letters[at], 'ぁ'..='ゖ') { 10000 } else { 14000 });
            }
        }
        let mut at = ends[letters.len()].iter().copied().min_by_key(|i| steps[*i].cost).unwrap_or(0);
        let mut out = Vec::new();
        while at > 0 {
            let step = steps[at];
            let (sound, joined) = match step.entry {
                Some(entry) => (self.sound(entry), self.kind(entry).1),
                None => (letters[step.from..step.to].iter().collect(), false),
            };
            out.push(Token { from: step.from, sound, joined });
            at = step.before;
        }
        out.reverse();
        out
    }
}

/// Banyaknya yang benar dari depan, di daftar yang sudah urut.
fn partition(length: usize, test: impl Fn(usize) -> bool) -> usize {
    let (mut low, mut high) = (0, length);
    while low < high {
        let middle = (low + high) / 2;
        if test(middle) { low = middle + 1 } else { high = middle }
    }
    low
}

fn is_letter(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, 'ー' | '々' | '〆' | '\'')
}

/// Kana menjadi huruf Latin dengan ejaan Hepburn.
pub fn latin(text: &str) -> String {
    const ROWS: [(&str, [&str; 5]); 16] = [
        ("あいうえお", ["a", "i", "u", "e", "o"]), ("かきくけこ", ["ka", "ki", "ku", "ke", "ko"]), ("がぎぐげご", ["ga", "gi", "gu", "ge", "go"]),
        ("さしすせそ", ["sa", "shi", "su", "se", "so"]), ("ざじずぜぞ", ["za", "ji", "zu", "ze", "zo"]), ("たちつてと", ["ta", "chi", "tsu", "te", "to"]),
        ("だぢづでど", ["da", "ji", "zu", "de", "do"]), ("なにぬねの", ["na", "ni", "nu", "ne", "no"]), ("はひふへほ", ["ha", "hi", "fu", "he", "ho"]),
        ("ばびぶべぼ", ["ba", "bi", "bu", "be", "bo"]), ("ぱぴぷぺぽ", ["pa", "pi", "pu", "pe", "po"]), ("まみむめも", ["ma", "mi", "mu", "me", "mo"]),
        ("やゐゆゑよ", ["ya", "i", "yu", "e", "yo"]), ("らりるれろ", ["ra", "ri", "ru", "re", "ro"]), ("わをゔゎっ", ["wa", "o", "vu", "wa", ""]), ("ぁぃぅぇぉ", ["a", "i", "u", "e", "o"]),
    ];
    let sound = |c: char| ROWS.iter().find_map(|(row, sounds)| row.chars().position(|k| k == c).map(|i| sounds[i]));
    let mut out = String::new();
    let mut double = false;
    for c in text.chars() {
        let c = if matches!(c, 'ァ'..='ヴ') { char::from_u32(c as u32 - 0x60).unwrap() } else { c };
        let small = matches!(c, 'ゃ' | 'ゅ' | 'ょ' | 'ぁ' | 'ぃ' | 'ぅ' | 'ぇ' | 'ぉ');
        if small && !out.is_empty() {
            let vowel = match c { 'ゃ' | 'ぁ' => 'a', 'ゅ' | 'ぅ' => 'u', 'ょ' | 'ぉ' => 'o', 'ぃ' => 'i', _ => 'e' };
            let glide = matches!(c, 'ゃ' | 'ゅ' | 'ょ');
            let last = out.pop().unwrap();
            // "ki" + "ya" menjadi "kya", "shi" + "ya" menjadi "sha", "fu" + "a" menjadi "fa"
            if glide && last == 'i' {
                if !out.ends_with("sh") && !out.ends_with("ch") && !out.ends_with('j') {
                    out.push('y');
                }
            } else if !(matches!(last, 'u' | 'e' | 'o') && out.ends_with(|c: char| c.is_ascii_alphabetic())) || glide {
                out.push(last);
            } else if last == 'u' && out.ends_with('k') {
                out.push('w');
            }
            out.push(vowel);
            continue;
        }
        match c {
            'っ' => double = true,
            'ー' => if let Some(last) = out.chars().last().filter(|c| "aiueo".contains(*c)) { out.push(last) },
            'ん' => out.push('n'),
            _ => {
                let piece = sound(c).map_or_else(|| c.to_string(), str::to_string);
                if out.ends_with('n') && !out.ends_with("nn") && matches!(c, 'あ' | 'い' | 'う' | 'え' | 'お' | 'や' | 'ゆ' | 'よ') && text.contains(['ん', 'ン']) {
                    out.push('\'');
                }
                if std::mem::take(&mut double) {
                    if let Some(first) = piece.chars().next().filter(|c| c.is_ascii_alphabetic()) {
                        out.push(if piece.starts_with("ch") { 't' } else { first });
                    }
                }
                out.push_str(&piece);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::{word_timing::add_word_times, RawLine};

    #[test]
    fn spells_kana() {
        for (kana, expected) in [("きょう", "kyou"), ("しゃしん", "shashin"), ("マッチ", "matchi"), ("ずっと", "zutto"), ("コーヒー", "koohii"), ("ファン", "fan"), ("パーティー", "paatii"), ("ちょっと", "chotto"), ("しんや", "shin'ya"), ("こんな", "konna")] {
            assert_eq!(latin(kana), expected, "{kana}");
        }
    }

    #[test]
    fn reads_kanji_in_context() {
        let data = std::fs::read("assets/reading/reading.bin").unwrap();
        for (text, expected) in [
            ("今日は空が青い", "kyou wa sora ga aoi"),
            ("私は毎日ご飯を食べています", "watashi wa mainichi gohan o tabete imasu"),
            ("東京へ行った", "toukyou e itta"),
            ("君の声が聞こえない", "kimi no koe ga kikoenai"),
            ("一人で歩く夜", "hitori de aruku yoru"),
            ("Hello 世界", "Hello sekai"),
        ] {
            let lines = add_word_times(vec![RawLine { time: 1.0, text: text.into(), ..Default::default() }], 6.0);
            let words = &read(&data, &lines).unwrap()[0];
            assert_eq!(words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "), expected);
            assert!(words.windows(2).all(|w| w[0].time <= w[1].time) && words[0].time == 1.0);
        }
    }
}

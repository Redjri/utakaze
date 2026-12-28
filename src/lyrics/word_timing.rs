//! Memastikan setiap baris punya waktu per kata. Jika LRCLIB tidak menyediakannya,
//! waktunya diperkirakan dari suku kata dan kecepatan bernyanyi lagu itu.
use super::{Line, RawLine, Word};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

fn is_kana(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{30ff}')
}
fn is_hiragana(c: char) -> bool {
    matches!(c, '\u{3040}'..='\u{309f}')
}
fn is_han(c: char) -> bool {
    matches!(c, '\u{4e00}'..='\u{9fff}' | '\u{3400}'..='\u{4dbf}')
}

pub(crate) fn split_words(text: &str) -> Vec<String> {
    if !text.chars().any(|c| is_kana(c) || is_han(c)) {
        let words: Vec<&str> = text.split_whitespace().collect();
        let last = words.len().saturating_sub(1);
        return words.iter().enumerate().map(|(i, w)| if i < last { format!("{w} ") } else { w.to_string() }).collect();
    }
    // Jepang dan Mandarin tidak memakai spasi. Kata baru dimulai setelah spasi,
    // setelah akhiran hiragana, atau setiap empat huruf.
    let mut words: Vec<String> = Vec::new();
    let mut previous = ' ';
    for c in text.trim().chars() {
        let long = words.last().is_some_and(|w| w.chars().count() >= 4);
        let boundary = is_hiragana(previous) && !is_hiragana(c) || long && c.is_alphanumeric() && !c.is_ascii();
        if words.is_empty() || previous.is_whitespace() || boundary && !c.is_whitespace() {
            words.push(String::new());
        }
        words.last_mut().unwrap().push(c);
        previous = c;
    }
    words
}

fn syllables(word: &str) -> f64 {
    let small = |c: char| "ゃゅょャュョ".contains(c);
    let asian: f64 = word.chars().map(|c| if small(c) { 0.0 } else if is_kana(c) { 1.0 } else if is_han(c) { 1.6 } else if matches!(c, '\u{ac00}'..='\u{d7af}') { 1.0 } else { 0.0 }).sum();
    if asian > 0.0 {
        return asian;
    }
    let plain: Vec<char> = word.nfkd().filter(|c| !is_combining_mark(*c)).flat_map(char::to_lowercase).collect();
    let is_vowel = |c: char| "aeiouyаеиоуыэюяіє".contains(c);
    let groups = plain.iter().enumerate().filter(|(i, c)| is_vowel(**c) && (*i == 0 || !is_vowel(plain[i - 1]))).count();
    if groups > 0 {
        return groups as f64;
    }
    (plain.iter().filter(|c| c.is_alphanumeric()).count() as f64 / 2.5).round().max(1.0)
}

/// Suku kata, sedikit jeda antar kata, dan jeda setelah tanda baca.
fn weigh(word: &str) -> f64 {
    let pause = word.trim_end().ends_with(|c| ",;:.!?…、。".contains(c));
    syllables(word) + 0.3 + if pause { 0.7 } else { 0.0 }
}

/// Suku kata terakhir biasanya ditahan lebih lama.
const HELD_ENDING: f64 = 1.0;

pub fn add_word_times(lines: Vec<RawLine>, song_duration: f64) -> Vec<Line> {
    struct Prepared { line: RawLine, gap: f64, words: Vec<String>, weights: Vec<f64>, total: f64 }
    let times: Vec<f64> = lines.iter().map(|line| line.time).collect();
    let prepared: Vec<Prepared> = lines
        .into_iter()
        .enumerate()
        .map(|(i, line)| {
            let next = times.get(i + 1).copied().unwrap_or(if song_duration > 0.0 { song_duration } else { line.time + 6.0 });
            let end = line.end.unwrap_or(next).min(next).max(line.time + 0.2);
            let words = if line.words.is_empty() { split_words(&line.text) } else { Vec::new() };
            let weights: Vec<f64> = words.iter().map(|w| weigh(w)).collect();
            let total = weights.iter().sum::<f64>() + HELD_ENDING;
            Prepared { gap: end - line.time, line, words, weights, total }
        })
        .collect();

    // Kecepatan lagu diambil dari baris yang rapat. Baris yang diikuti musik panjang
    // terlihat lebih lambat dari aslinya, jadi kita ambil di bawah nilai tengah.
    let mut paces: Vec<f64> = prepared.iter().filter(|p| p.words.len() > 1).map(|p| p.gap / p.total).collect();
    paces.sort_by(f64::total_cmp);
    let pace = paces.get((paces.len() as f64 * 0.4) as usize).copied().unwrap_or(0.3).clamp(0.1, 0.5);

    prepared
        .into_iter()
        .map(|p| {
            let Prepared { line, gap, words, weights, total } = p;
            if !line.words.is_empty() {
                return Line { time: line.time, text: line.text, words: line.words };
            }
            let singing = (gap * 0.96).min(total * pace * 1.15);
            let mut before = 0.0;
            let words = words
                .into_iter()
                .zip(weights)
                .map(|(text, weight)| {
                    let time = line.time + singing * before / total;
                    before += weight;
                    Word { text, time }
                })
                .collect();
            Line { time: line.time, text: line.text, words }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw(time: f64, text: &str) -> RawLine {
        RawLine { time, text: text.into(), ..Default::default() }
    }

    #[test]
    fn spreads_words_inside_their_line() {
        let lines = add_word_times(vec![raw(1.0, "Tinggallah sebentar"), raw(4.0, "Sampai cahaya ini penuh")], 10.0);
        assert_eq!(lines[0].words[0].time, 1.0);
        assert!(lines[0].words[1].time > 1.5 && lines[0].words[1].time < 4.0);
        assert_eq!(lines[1].words.iter().map(|w| w.text.as_str()).collect::<String>(), "Sampai cahaya ini penuh");
    }

    #[test]
    fn splits_japanese_without_losing_text() {
        let words = split_words("夜空を見上げて 君を想う");
        assert_eq!(words.concat(), "夜空を見上げて 君を想う");
        assert!(words.len() >= 4, "{words:?}");
    }
}

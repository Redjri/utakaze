//! Membaca Lyricsfile, format LRCLIB yang bisa menyimpan waktu asli setiap kata.
use super::{RawLine, Word};
use yaml_rust2::{Yaml, YamlLoader};

fn seconds(value: &Yaml) -> Option<f64> {
    value.as_i64().map(|ms| ms as f64 / 1000.0).or_else(|| value.as_f64().map(|ms| ms / 1000.0))
}

pub fn parse(source: &str) -> Vec<RawLine> {
    let Ok(documents) = YamlLoader::load_from_str(source) else { return Vec::new() };
    let Some(rows) = documents.first().and_then(|d| d["lines"].as_vec()) else { return Vec::new() };
    let mut lines: Vec<RawLine> = rows
        .iter()
        .filter_map(|row| {
            let words: Vec<Word> = row["words"]
                .as_vec()
                .into_iter()
                .flatten()
                .filter_map(|w| Some(Word { text: w["text"].as_str()?.to_string(), time: seconds(&w["start_ms"])? }))
                .filter(|w| !w.text.trim().is_empty())
                .collect();
            let text = match row["text"].as_str() {
                Some(text) => text.trim().to_string(),
                None => words.iter().map(|w| w.text.as_str()).collect::<String>().trim().to_string(),
            };
            Some(RawLine { time: seconds(&row["start_ms"])?, end: seconds(&row["end_ms"]), text, words })
        })
        .collect();
    lines.sort_by(|a, b| a.time.total_cmp(&b.time));
    lines
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_word_times() {
        let lines = super::parse("version: '1.0'\nlines:\n  - text: Halo dunia\n    start_ms: 1000\n    end_ms: 2500\n    words:\n      - {text: 'Halo ', start_ms: 1000}\n      - {text: dunia, start_ms: 1900}\n");
        assert_eq!(lines[0].end, Some(2.5));
        assert_eq!(lines[0].words[1].time, 1.9);
        assert!(super::parse("bukan: [yaml").is_empty());
    }
}

//! Membaca LRC: "[01:23.45] Lirik", termasuk waktu per kata "<01:23.45>".
use super::{RawLine, Word};
use regex_lite::{Captures, Regex};

fn seconds(c: &Captures) -> f64 {
    let number = |i: usize| c.get(i).map_or(0.0, |m| m.as_str().parse::<f64>().unwrap_or(0.0));
    let fraction = c.get(3).map_or(0.0, |m| format!("0.{}", m.as_str()).parse().unwrap_or(0.0));
    number(1) * 60.0 + number(2) + fraction
}

pub fn parse(source: &str) -> Vec<RawLine> {
    let line_stamp = Regex::new(r"\[(\d+):(\d{1,2})(?:[.:](\d{1,3}))?\]").unwrap();
    let word_stamp = Regex::new(r"<(\d+):(\d{1,2})(?:[.:](\d{1,3}))?>").unwrap();
    let offset_tag = Regex::new(r"(?i)\[offset:\s*([+-]?\d+)\s*\]").unwrap();
    let offset = offset_tag
        .captures(source)
        .and_then(|c| c[1].trim_start_matches('+').parse::<f64>().ok())
        .unwrap_or(0.0) / 1000.0;

    let mut lines = Vec::new();
    for row in source.lines() {
        let times: Vec<f64> = line_stamp.captures_iter(row).map(|c| (seconds(&c) - offset).max(0.0)).collect();
        let Some(&first) = times.first() else { continue };
        let content = line_stamp.replace_all(row, "");
        let text = word_stamp.replace_all(&content, "").split_whitespace().collect::<Vec<_>>().join(" ");

        let mut words = Vec::new();
        if times.len() == 1 {
            let stamps: Vec<_> = word_stamp.captures_iter(&content).collect();
            if let Some(start) = stamps.first().map(|c| c.get(0).unwrap().start()) {
                // Kata sebelum penanda pertama dimulai bersama barisnya
                words.push(Word { text: content[..start].trim_start().to_string(), time: first });
                for (i, stamp) in stamps.iter().enumerate() {
                    let from = stamp.get(0).unwrap().end();
                    let to = stamps.get(i + 1).map_or(content.len(), |next| next.get(0).unwrap().start());
                    words.push(Word { text: content[from..to].to_string(), time: (seconds(stamp) - offset).max(0.0) });
                }
                words.retain(|word| !word.text.trim().is_empty());
            }
        }
        for &time in &times {
            lines.push(RawLine { time, end: None, text: text.clone(), words: words.clone() });
        }
    }
    lines.sort_by(|a, b| a.time.total_cmp(&b.time));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_repeated_and_word_stamps() {
        let lines = parse("[ar:x]\n[00:01.50] Halo <00:01.60>dunia\n[00:03.00][00:09.250] Ulang\n[00:05.00]\n");
        let summary: Vec<_> = lines.iter().map(|l| (l.time, l.text.as_str())).collect();
        assert_eq!(summary, [(1.5, "Halo dunia"), (3.0, "Ulang"), (5.0, ""), (9.25, "Ulang")]);
        assert_eq!(lines[0].words[0], Word { text: "Halo ".into(), time: 1.5 });
        assert_eq!(lines[0].words[1], Word { text: "dunia".into(), time: 1.6 });
    }
}

//! Mencoba Lirik AI pada berkas WAV 16 kHz mono 16 bit.
//! cargo run --release --example listen -- model.bin lagu.wav
use std::time::Instant;
use utakaze::ai::whisper::{Whisper, RATE, WINDOW};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let started = Instant::now();
    let model = Whisper::new(&std::fs::read(&args[1]).unwrap()).expect("model tidak dikenal");
    println!("model siap dalam {:?}", started.elapsed());
    let sound: Vec<f32> = std::fs::read(&args[2]).unwrap()[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
    let (mut at, mut language) = (0, None);
    while at < sound.len() {
        let started = Instant::now();
        let end = (at + WINDOW).min(sound.len());
        let heard = model.hear(&sound[at..end], language, end == sound.len());
        let from = at as f64 / RATE as f64;
        println!("-- {from:.1} dtk, bahasa {}, {:?}", heard.language, started.elapsed());
        for piece in &heard.pieces {
            println!("[{:.2} - {:.2}]{}", from + piece.start, from + piece.end, piece.text);
            let marks: Vec<String> = piece.text.chars().zip(&piece.times).filter(|(c, _)| *c == ' ').map(|(_, t)| format!("{:.2}", from + t)).collect();
            println!("   {}", marks.join(" "));
        }
        language = language.or((!heard.pieces.is_empty()).then_some(heard.language));
        at += ((heard.used * RATE as f64) as usize).max(RATE);
    }
}

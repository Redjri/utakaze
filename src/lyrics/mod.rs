//! Lirik: mengunduh, mencocokkan, membaca format, dan menghitung waktu per kata.
pub mod lrc;
pub mod lyricsfile;
pub mod matching;
pub mod service;
pub mod word_timing;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub text: String,
    pub time: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub time: f64,
    pub text: String,
    pub words: Vec<Word>,
}

/// Baris yang baru dibaca. Waktu per katanya belum tentu ada.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawLine {
    pub time: f64,
    pub end: Option<f64>,
    pub text: String,
    pub words: Vec<Word>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Status {
    Idle,
    Loading,
    Synced,
    /// Dari rekaman yang panjangnya sedikit berbeda, jadi waktunya bisa meleset.
    Near,
    Plain,
    Instrumental,
    /// Ditulis oleh Lirik AI dari suaranya.
    Ai,
    Missing,
    Error,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lyrics {
    pub status: Status,
    pub word_sync: bool,
    pub lines: Vec<Line>,
}

impl Lyrics {
    pub fn empty(status: Status) -> Self {
        Lyrics { status, word_sync: false, lines: Vec::new() }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
}

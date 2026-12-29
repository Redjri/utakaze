//! Utakaze: bagian yang tidak bergantung pada Windows.
//! Semuanya bisa diuji tanpa membuka jendela.
pub mod art;
pub mod canvas;
pub mod collage;
pub mod control;
pub mod language;
pub mod film;
pub mod look;
pub mod lyrics;
pub mod motion;
pub mod moves;
pub mod music;
pub mod overlay;
pub mod person;
pub mod presets;
pub mod library;
pub mod romaji;
pub mod shelf;
pub mod tags;
pub mod settings;
pub mod stage;
pub mod shutter;
pub mod studio;
pub mod text;
pub mod update;
pub mod upright;
pub mod wear;
#[cfg(windows)]
pub mod win;

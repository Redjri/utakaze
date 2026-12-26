//! Utakaze: bagian yang tidak bergantung pada Windows.
//! Semuanya bisa diuji tanpa membuka jendela.
pub mod art;
pub mod canvas;
pub mod control;
pub mod language;
pub mod lyrics;
pub mod motion;
pub mod music;
pub mod overlay;
pub mod presets;
pub mod settings;
pub mod text;
#[cfg(windows)]
pub mod win;

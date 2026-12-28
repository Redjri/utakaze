//! Utakaze: bagian yang tidak bergantung pada Windows.
//! Semuanya bisa diuji tanpa membuka jendela.
#[cfg(not(target_arch = "wasm32"))]
pub mod ai;
pub mod art;
pub mod canvas;
pub mod collage;
pub mod control;
pub mod language;
pub mod film;
pub mod look;
pub mod lyrics;
pub mod motion;
pub mod music;
pub mod overlay;
pub mod person;
pub mod presets;
pub mod settings;
pub mod stage;
pub mod shutter;
pub mod studio;
pub mod text;
pub mod update;
pub mod wear;
#[cfg(windows)]
pub mod win;

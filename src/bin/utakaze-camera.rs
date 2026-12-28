//! Utakaze Camera: lirik yang sama, tetapi tampil di gambar kamera.
#![windows_subsystem = "windows"]

fn main() {
    #[cfg(windows)]
    utakaze::win::run_camera();
    #[cfg(not(windows))]
    println!("Utakaze Camera hanya berjalan di Windows. Coba: cargo run --example camera");
}

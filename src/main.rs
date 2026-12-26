// Jangan membuka jendela terminal saat aplikasi dijalankan
#![windows_subsystem = "windows"]

fn main() {
    #[cfg(windows)]
    utakaze::win::run();
    #[cfg(not(windows))]
    println!("Utakaze hanya berjalan di Windows. Coba: cargo run --example preview");
}

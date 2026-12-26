//! Memasang ikon dan keterangan versi ke Utakaze.exe. Dijalankan otomatis oleh cargo.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon/utakaze.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("assets/icon/utakaze.ico");
    resource.set("ProductName", "Utakaze").set("FileDescription", "Utakaze").set("OriginalFilename", "Utakaze.exe");
    resource.compile().expect("ikon tidak bisa dipasang");
}

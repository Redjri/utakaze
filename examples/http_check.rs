//! Memeriksa pengunduh: cargo run --example http_check -- <host> <port> <alamat>
fn main() {
    #[cfg(windows)]
    {
        let args: Vec<String> = std::env::args().collect();
        let port = args[2].parse().unwrap();
        match utakaze::win::http::get(&args[1], port, port == 443, &args[3]) {
            Ok((status, body)) => println!("{status} {} byte: {}", body.len(), String::from_utf8_lossy(&body[..body.len().min(60)])),
            Err(error) => println!("gagal: {error}"),
        }
    }
}

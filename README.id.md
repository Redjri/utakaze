<img src="assets/icon/utakaze.svg" width="96" alt="">

# Utakaze

[English](README.md)

Lirik lagu yang tampil langsung di layar komputer Anda, mengikuti nyanyiannya kata demi kata. Bekerja dengan Spotify dan YouTube Music di Windows 10 dan 11.

![Contoh lirik Utakaze dengan tiga gaya berbeda](docs/images/demo.gif)

## Mulai dalam 3 langkah

1. **Unduh** `Utakaze.exe` dari halaman [Releases](../../releases/latest).
2. **Klik dua kali** file itu. Tidak perlu diinstal.
3. **Putar lagu** di Spotify atau YouTube Music. Liriknya muncul di layar.

Saat pertama dibuka, ada tutorial singkat yang memandu Anda. Di akhir tutorial, Anda ditawari pintasan desktop.

> **Muncul "Windows protected your PC"?** Itu karena file ini belum punya tanda tangan digital. Kalau Anda mengunduhnya dari halaman Releases ini, pilih **More info**, lalu **Run anyway**.

Belum pernah memakai aplikasi seperti ini? Baca **[Panduan lengkap untuk pemula](docs/PANDUAN.md)**. Semuanya dijelaskan langkah demi langkah.

## Yang bisa dilakukan

- **5 mode lirik:** menyebar di layar, satu baris, gaya film, panel kecil, atau satu kata di tengah
- **Puluhan animasi** dan preset warna, dengan zoom dan getaran mengikuti beat
- **Gerak 3D:** teks berputar, melesat, dan melayang dengan perspektif sungguhan
- **Elemen bergerak:** kelopak, kupu-kupu, lampion, tetesan air, dan lainnya
- **Font sendiri** dari file `.ttf` atau `.otf`
- **Bahasa** Indonesia dan Inggris
- **Ringan:** satu file kecil, tanpa instalasi

![Halaman Tampilan di jendela Utakaze](docs/images/tampilan-id.png)

## Tombol cepat

| Tombol | Fungsi |
|---|---|
| Ctrl + Alt + L | Sembunyikan atau tampilkan lirik |
| Ctrl + Alt + M | Pindahkan letak lirik, lalu Esc untuk selesai (tidak berlaku di mode Menyebar) |
| Ctrl + Alt + titik | Lirik terlambat: percepat 0,1 detik |
| Ctrl + Alt + koma | Lirik terlalu cepat: perlambat 0,1 detik |

## Privasi

- Tidak perlu akun dan tidak perlu login.
- Judul, artis, album, dan panjang lagu dikirim ke [LRCLIB](https://lrclib.net) untuk mencari lirik.
- Suara komputer hanya dianalisis saat itu juga untuk mencari beat. Tidak direkam dan tidak dikirim.
- Pengaturan dan lirik yang tersimpan ada di `%APPDATA%\Utakaze` di komputer Anda.

## Dukung Utakaze

Utakaze gratis. Kalau Anda suka, Anda bisa mendukung pengembangannya lewat **[Saweria](https://saweria.co/redjri)**.

Belum bisa berdonasi? Memberi bintang di repositori ini juga sangat membantu.

## Untuk pengembang

<details>
<summary>Membangun dari kode dan isi folder</summary>

1. Pasang Rust dari https://rustup.rs. Ikuti sarannya untuk memasang Visual Studio Build Tools (pilih "Desktop development with C++").
2. Jalankan `cargo run --release` di folder ini. Hasilnya ada di `target\release\utakaze.exe`.

Semua kode di luar `src/win/` tidak bergantung pada Windows, jadi bisa diuji tanpa membuka jendela:

```
cargo test --release
cargo run --release --example preview
cargo run --release --example control
```

Untuk menambah preset warna, tambahkan satu baris di `COLORS` pada `src/presets.rs`, misalnya `color("Nama", 0xffffff, 0xff0088),`. Angka pertama warna teks, angka kedua warna sorotan. Terjemahan Inggrisnya ada di `src/language.rs`.

### Isi folder

| Lokasi | Tugas |
|---|---|
| `src/main.rs` | Titik awal, hanya beberapa baris |
| `src/settings.rs` | Daftar pengaturan, batas nilainya, dan penyimpanannya |
| `src/language.rs` | Terjemahan Indonesia dan Inggris |
| `src/presets.rs` | Tema, preset warna, dan preset animasi |
| `src/lyrics/` | Mencari, mencocokkan, dan membaca lirik dari LRCLIB |
| `src/music/` | Membaca Spotify dan browser, menghitung posisi lagu, mendeteksi beat |
| `src/motion.rs` | Bentuk gerakan setiap gaya animasi |
| `src/text.rs`, `src/canvas.rs` | Mengubah teks menjadi gambar dan menggabungkannya |
| `src/overlay/` | Mode Menyebar, mode Per kata, mode baris, tetesan gaya Splash, elemen bergerak (termasuk tetesan air), dan intro lagu |
| `src/art.rs`, `assets/scenes/` | Gambar setiap tema |
| `src/control/` | Tampilan jendela kontrol |
| `src/win/` | Semua yang berhubungan langsung dengan Windows |

Dua perintah terakhir menggambar contoh tampilan ke folder `preview`.

</details>

## Sumber dan lisensi pihak lain

- Lirik berasal dari [LRCLIB](https://lrclib.net), yang diisi oleh komunitasnya.
- Font bawaan memakai lisensi terbuka. Teks lisensinya ada di `assets/fonts`.
- Utakaze tidak berafiliasi dengan Spotify, YouTube, atau LRCLIB.

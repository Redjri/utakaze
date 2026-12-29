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

### Mode lirik

| Mode | Tampilannya |
|---|---|
| **Menyebar** | Potongan lirik melayang di sekitar layar |
| **Floating** | Satu baris penuh, dengan baris sebelum dan sesudahnya |
| **Cinematic** | Teks besar yang menyala kata demi kata, seperti di film |
| **Compact** | Panel kecil yang tidak banyak memakan tempat |
| **Per kata** | Satu kata di tengah layar, berganti mengikuti lagu |

### Teks

- 15 pilihan font, ditambah font Anda sendiri dari file `.ttf` atau `.otf`
- Ukuran, ketebalan, posisi, perataan, dan lebar
- Puluhan preset warna, atau warna teks dan sorotan pilihan Anda sendiri

### Animasi

Ada 38 animasi, atau pilih preset gerak yang sudah jadi kalau tidak mau mengatur satu per satu. Ini delapan di antaranya:

![Delapan animasi teks Utakaze beserta namanya](docs/images/animations-id.gif)

Tujuh di antaranya bergaya kartun, lengkap dengan gambar awan, ledakan komik, dan kepulan debu. Di mode Menyebar dan Per kata, tampilannya seperti ini:

![Animasi kartun Utakaze beserta namanya](docs/images/kartun-id.gif)

- **Kedalaman 3D** membuat teks berputar pelan di ruang 3D, untuk hampir semua animasi
- **Ikuti beat** menambah zoom dan getaran mengikuti musik
- **Hentakan akhir** memberi hentakan di kata terakhir setiap baris

### Elemen bergerak

Ada 15 elemen yang melayang di sekitar lirik dan ikut bereaksi pada beat. Jumlah dan ukurannya bisa diatur.

![Lima belas elemen bergerak beserta namanya](docs/images/elements-id.gif)

### Tema dan pengaturan

Empat tema mengubah jendela pengaturan, warna, dan ikonnya: **Santai**, **Bebek**, **Kucing**, dan **Bulan**. Setiap perubahan langsung terlihat di lirik.

![Mengganti tema, elemen, gerakan, dan font di Utakaze](docs/images/settings-id.gif)

### Lainnya

- Intro judul lagu sebelum lirik dimulai
- Waktu lirik bisa digeser kalau terlambat atau terlalu cepat, untuk semua lagu atau hanya lagu yang sedang diputar
- **Lirik sendiri:** seret berkas `.lrc` ke jendela pengaturan, atau tempel teksnya lalu tekan spasi setiap barisnya dinyanyikan
- **Romaji** kecil di bawah lirik Jepang
- **Favorit:** simpan tampilan dengan nama sendiri dan ganti dengan satu klik
- Pengaturan kelancaran, dari hemat sampai halus, yang lebih ringan saat Anda main game
- Bahasa Indonesia dan Inggris
- Satu file kecil, tanpa instalasi

## Memutar lagu sendiri tanpa internet

Buka halaman **Koleksi** di Utakaze atau Utakaze Camera, atau **Lagu** di HP, lalu tambahkan berkas musik Anda: MP3, M4A, FLAC, WAV, dan format lain yang didukung perangkatnya. Lagunya bisa diputar tanpa internet, lengkap dengan lirik, acak, dan ulangi. Liriknya diambil selagi ada internet, lalu disimpan.

Di Windows, berkas Anda tetap di tempatnya. Di HP, lagunya disalin ke Utakaze, jadi memakai ruang sebesar berkasnya.

### Memindahkan playlist dari Spotify

1. Di spotify.com, buka **Akun**, lalu **Privasi akun**, dan minta unduhan data akun Anda. Spotify mengirim emailnya dalam beberapa hari.
2. Buka berkas zip-nya, lalu tambahkan `Playlist1.json` ke Koleksi. Daftar CSV, M3U, dan teks "Penyanyi - Judul" juga bisa.
3. Lagu yang berkasnya Anda punya cocok sendiri. Lagu lainnya ditandai belum ada sampai Anda menambahkannya.

Yang dipindahkan hanya daftarnya. Lagu unduhan Spotify terkunci untuk Spotify, jadi berkas musiknya harus milik Anda sendiri.

## Utakaze Camera

Lirik yang sama, tetapi tampil di gambar webcam Anda. `Utakaze-Camera.exe` adalah aplikasi terpisah di halaman [Releases](../../releases/latest), dan pengaturannya tidak tercampur dengan Utakaze.

![Halaman Kamera di pengaturan Utakaze Camera](docs/images/kamera-id.png)

- **Mengenali orang** di gambar, lalu menata liriknya: **di sekitar**, **di belakang**, atau **di depan** Anda
- **Dua puluh efek kamera** yang bergerak mengikuti Anda, dengan kata yang muncul saat dinyanyikan:
  - **Cincin:** lirik mengelilingi badan, lewat di depan lalu di belakang Anda
  - **Halo:** lingkaran kecil di atas kepala
  - **Spiral:** pita lirik melilit dari bawah ke atas
  - **Pancaran:** setiap kata melesat dari balik badan saat dinyanyikan
  - **Dinding:** lirik besar memenuhi latar di belakang Anda
  - **Bola:** kata-kata berputar di permukaan bola 3D
  - **Atom:** kata berjalan di tiga lingkaran miring yang saling menyilang
  - **Tornado:** kata berputar naik dan makin melebar
  - **Hiperruang:** kata datang dari kejauhan, lalu melesat melewati Anda
  - **Bubble chat:** lirik diketik di gelembung obrolan di samping kepala
  - **Awan pikiran:** lirik muncul di awan di dekat kepala, seperti sedang dibayangkan
  - **Hujan kata:** kata jatuh, lalu mendarat di kepala dan bahu
  - **Sayap:** kata menjadi sayap di belakang Anda yang mengepak mengikuti beat
  - **Drama:** judul besar seperti film lawas, dengan sorot lampu dan kelopak bunga
  - **Pita peringatan:** lirik berjalan di pita yang melintang di depan dan belakang Anda
  - **Ikatan balon:** setiap kata menjadi balon yang talinya Anda pegang
  - **Rasi bintang:** kata menjadi bintang yang tersambung di atas kepala
  - **Mode game:** wajah dibidik, bar darah berkurang setiap kata, dan kata menghantam layar
  - **Papan neon:** papan lampu di dinding belakang yang katanya berkedip menyala saat dinyanyikan
  - **Gema:** kata besar yang garis luarnya menggema ke atas di belakang Anda
- **Delapan gerakan kamera** yang mengikuti lagu, contohnya [di bawah](#gerakan-kamera)
- **Foto dan video** seperti kamera biasa, dengan hitung mundur 3 atau 10 detik. Bentuknya mendatar, kotak, atau **tegak 9:16** untuk TikTok, Reels, dan Shorts. Videonya MP4 lengkap dengan lagunya, dan suara mikrofon kalau Anda mau
- **Bingkai, stiker, dan kolase.** Dua belas bingkai, enam susunan stiker, dan photobooth yang mengambil sampai sembilan foto lalu menyatukannya
- **Editor foto dan video.** Pilih **Edit foto dan video** di halaman Kamera. Editornya terbuka di browser, dan berkas Anda tetap di komputer
- **13 filter warna**, misalnya Hangat, Senja, Film, Retro, Noir, dan Malam neon, dengan kekuatan yang bisa diatur
- **Pengaturan cahaya**: terang, kontras, sorotan, bayangan, suhu warna, hijau ke ungu, kepekatan, dan pinggir gelap
- **Color grading** dengan warna sendiri untuk bagian gelap, tengah, dan terang
- **Aksesori 3D** yang ikut menoleh bersama kepala: 13 topi dan telinga, 6 kacamata, dan 7 hiasan wajah, dengan setelan serasi seperti Bebek dan Love
- **Latar kabur** yang kekuatannya bisa diatur, atau hitam putih, sementara Anda tetap tajam dan berwarna
- **Menggelapkan latar** sementara Anda tetap terang, supaya lirik lebih mudah dibaca
- **Semua mode, animasi, elemen, dan tema** dari Utakaze, dan sinkron dengan pemutar musik yang sama
- **Zoom** sampai 4x dengan roda mouse. Tarik gambarnya untuk menggeser
- **Layar penuh** dengan klik dua kali atau F11
- **Selalu di atas** jendela lain, di bagian bawah halaman Kamera
- **Kamera virtual** untuk Discord, Zoom, Google Meet, OBS, dan aplikasi lain
- **Avatar VTuber** dari VTube Studio dan aplikasi sejenis, dengan mode layar hijau

Gerakkan mouse di jendela kamera untuk menampilkan tombolnya, atau pakai keyboard:

| Tombol | Fungsi |
|---|---|
| Spasi | Mengambil foto |
| R | Mulai atau berhenti merekam |
| Panah kiri dan kanan | Mengganti filter |
| + dan - | Zoom |
| F11 | Layar penuh |

Foto dan video disimpan di folder Gambar, di dalam `Utakaze Camera`. Tombol-tombolnya tidak ikut masuk.

### Gerakan kamera

Seluruh gambarnya bergerak mengikuti lagu, lengkap dengan liriknya. Pilih di bagian **Gerakan kamera** di halaman Kamera, atau **Gerakan** di HP.

![Delapan gerakan kamera beserta namanya](docs/images/gerakan-id.gif)

- **Di setiap beat:** Zoom beat, Guncang, Goyang, Glitch warna, dan Jejak zoom
- **Saat barisnya berganti:** Putar kilat dan Sapuan kilat
- **Selama satu baris:** Dorong pelan, untuk lagu yang lebih tenang

Di Windows, gerakannya mengikuti beat dari pemutar apa pun. HP tidak bisa mendengar aplikasi lain, jadi di sana gerakannya mengikuti kata di lirik. Untuk lagu dari koleksi sendiri di Android, gerakannya mengikuti beat aslinya.

### Memakainya di Discord dan aplikasi lain

1. Di halaman Kamera, pilih **Pasang kamera virtual**. Windows akan meminta izin Anda. Ini cukup sekali.
2. Buka lagi Discord, masuk ke Pengaturan, Suara & Video, lalu pilih kamera **Utakaze Camera**.
3. Biarkan jendela Utakaze Camera terbuka selama panggilan. Jendelanya boleh dikecilkan ke taskbar.

Tulisannya terbalik hanya di pratinjau Discord Anda sendiri. Teman Anda melihatnya dengan benar. Kamera tidak mengirim suara, jadi bagikan lagunya secara terpisah. Kamera virtualnya hanya untuk aplikasi 64-bit, dan aplikasi Kamera bawaan Windows tidak menampilkan kamera jenis ini.

### Memakainya dengan avatar VTuber

![Lirik bergerak di sekitar avatar dengan layar hijau](docs/images/avatar.png)

1. Nyalakan kamera virtual di aplikasi avatar Anda. Di VTube Studio namanya VTubeStudioCam.
2. Beri latar hijau polos di aplikasi avatarnya.
3. Di Utakaze Camera, pilih kamera itu di bagian **Kamera**, lalu atur **Kenali orang** ke **Layar hijau**. Warna hijaunya diganti, dan lirik bisa lewat di belakang avatar.

Kalau kamera pilihan Anda hilang, Utakaze Camera tidak menampilkan gambar apa pun. Aplikasi ini tidak pernah pindah sendiri ke webcam, jadi wajah Anda tidak terlihat tanpa sengaja.

### Kamera dan privasi Anda

Gambar kamera hanya diolah di komputer Anda dan tidak dikirim ke mana pun oleh Utakaze. Foto dan video baru disimpan kalau Anda menekan tombolnya, dan kameranya mati saat jendelanya ditutup.

Aplikasi kameranya masih baru, jadi belum dicoba di banyak webcam. Kalau webcam Anda tidak berfungsi, silakan buat [issue](../../issues) dan sebutkan namanya.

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
- Suara komputer hanya dianalisis saat itu juga untuk mencari beat. Tidak direkam dan tidak dikirim. Pengecualiannya hanya saat Anda merekam video di Utakaze Camera: suaranya disimpan di video itu, di komputer Anda. Mikrofon hanya dipakai kalau Anda memilihnya.
- Kalau pembaruan otomatis menyala, aplikasinya bertanya ke GitHub tentang versi terbaru setiap beberapa jam. Tidak ada data tentang Anda atau musik Anda yang dikirim.
- Pengaturan dan lirik yang tersimpan ada di `%APPDATA%\Utakaze` di komputer Anda (`%APPDATA%\Utakaze Camera` untuk aplikasi kameranya). Koleksi, favorit, dan lirik buatan sendiri dipakai bersama kedua aplikasi di `%APPDATA%\Utakaze Library`.
- Kalau aplikasinya berhenti karena kesalahan, catatan singkat letak kesalahannya disimpan di `crash.txt` di folder yang sama. Tidak pernah dikirim sendiri.
- Utakaze Camera hanya mengolah gambar kamera di komputer Anda. Foto dan video disimpan saat Anda menekan tombolnya, dan tidak pernah dikirim. Aplikasi lain hanya melihat gambarnya kalau Anda memasang kamera virtual dan memilihnya di sana.

## Utakaze Camera untuk Android

Aplikasi kameranya sekarang ada versi HP, dengan filter, cahaya, color grading, latar kabur, dan aksesori 3D yang sama. Ini versi awal yang belum dicoba di banyak HP.

![Aksesori, color grading, dan lirik di Utakaze Camera untuk Android](docs/images/android-id.png)

- **Mengambil foto dan merekam video.** Hasilnya tersimpan di Galeri, di folder `DCIM/Utakaze`
- **Dibuka dengan menu sederhana**, lengkap dengan tutorial singkat, panduan, dan kabar versi baru
- **Mengedit foto dan video yang sudah ada.** Ketuk **Edit**, lalu pilih dari Galeri. Liriknya bisa digeser ke mana saja, diputar, dan diubah ukurannya. Semua yang ada di kamera bisa dipakai, ditambah potong, putar, potong durasi, teks, 26 stiker, bingkai, dan kolase sampai sembilan foto
- **Memutar lagu sendiri** tanpa internet, dan tetap berbunyi saat layarnya mati. Lagunya bisa langsung masuk ke video
- **Mengikuti Spotify dan YouTube Music** di HP yang sama, dengan semua efek kamera dan preset gerak
- **Bisa tegak dan mendatar.** Putar HP untuk video landscape, atau kunci arahnya di pengaturan
- **Zoom** sampai 4x dengan dua jari
- **Tetap di atas aplikasi lain** dalam jendela kecil, dengan kamera tetap menyala. Ketuk tombol jendela di atas
- **Geser gambarnya** ke kiri atau kanan untuk mengganti filter, atau tahan untuk melihat aslinya

### Cara memasang

1. Unduh `Utakaze-Camera.apk` dari halaman [Releases](../../releases/latest) di HP Anda, lalu buka. Izinkan browser memasang aplikasi kalau Android bertanya.
2. Buka aplikasinya, pilih **Kamera**, lalu izinkan kamera.
3. Ketuk **Belum ada lagu** di atas, lalu **Buka pengaturan izin**, dan nyalakan Utakaze. Android hanya memberi tahu lagu yang sedang diputar kepada aplikasi dengan izin akses notifikasi. Utakaze tidak membaca atau menyimpan notifikasi Anda.

Kalau pilihan di langkah 3 abu-abu atau ditolak, buka info aplikasi, tekan titik tiga di kanan atas, lalu pilih **Izinkan setelan terbatas**. Android meminta ini untuk aplikasi dari luar Play Store.

Yang perlu diketahui:

- Perlu Android 8 atau lebih baru, dengan Android System WebView dan Chrome yang sudah diperbarui.
- Android tidak mengizinkan aplikasi merekam suara Spotify langsung. Putar lagunya lewat pengeras suara supaya terdengar mikrofon, atau putar berkas Anda sendiri dari **Lagu** dan pilih **Lagu dari Koleksi** sebagai suara video.
- Android tidak mengizinkan aplikasi menjadi kamera untuk aplikasi lain. Untuk menampilkan Utakaze di Discord, Zoom, atau WhatsApp di HP, pakai berbagi layar. Di komputer, pakai kamera virtualnya.
- Orang dan wajah dikenali di HP Anda. Yang dikirim ke LRCLIB hanya judul, artis, album, dan panjang lagunya.

## Utakaze Camera untuk iPhone

Versi iPhone berjalan di Safari, jadi tidak perlu mengunduh apa pun dari App Store. Filter, cahaya, color grading, latar kabur, aksesori 3D, efek lirik, dan editornya sama. Versi ini masih baru dan belum dicoba di banyak iPhone.

1. Buka **[redjri.github.io/utakaze/camera](https://redjri.github.io/utakaze/camera/)** di Safari, pilih **Kamera**, lalu izinkan kamera. Perlu iOS 16.4 atau lebih baru.
2. Tekan tombol Bagikan, lalu pilih **Tambah ke Layar Utama**. Sesudah itu Utakaze terbuka seperti aplikasi biasa, bahkan tanpa internet.
3. Ketuk **Belum ada lagu**, cari lagunya, putar, lalu ketuk baris yang sedang dinyanyikan. Liriknya mengikuti dari situ.

Yang perlu diketahui:

- Jendela yang tetap di atas aplikasi lain hanya ada di Android. iPhone mematikan kamera saat Anda keluar dari Safari.
- Berkas musik sendiri juga bisa diputar dari **Lagu**. Pasang dulu Utakaze di layar utama, karena Safari bisa menghapus berkas dari halaman yang jarang dibuka.
- iPhone tidak memberi tahu aplikasi lain lagu apa yang sedang diputar di Spotify, jadi lagunya dipilih sendiri.
- Untuk menyimpan foto atau video, tekan **Simpan**, lalu pilih Simpan Gambar atau Simpan Video.
- iPhone bisa menghentikan lagu saat mikrofon merekam. Untuk video bersuara, putar lagunya dari perangkat lain.
- Halaman yang sama juga berjalan di Chrome dan browser lain.

Lirik yang melayang di atas aplikasi HP lain masih direncanakan untuk Android. iOS tidak mengizinkan aplikasi tampil di atas aplikasi lain.

## Pembaruan otomatis

| Versi | Cara memperbarui |
|---|---|
| **Windows**, kedua aplikasi | Mengunduh versi baru sendiri dan memakainya saat dibuka lagi, atau langsung dengan **Mulai ulang sekarang** |
| **Android** | Mengunduh versi baru sendiri, lalu meminta Anda memasangnya |
| **iPhone** | Diperbarui sendiri saat dibuka |

Versi baru diambil dari halaman [Releases](../../releases) repositori ini, dan setiap unduhan diperiksa sebelum dipasang. Fitur ini bisa dimatikan di pengaturan. Versi sebelum 0.20 belum bisa memperbarui diri, jadi pasang 0.20 sendiri sekali saja.

## Dukung Utakaze

Utakaze gratis untuk semua orang. Kalau Utakaze membuat waktu mendengarkan musik Anda lebih menyenangkan, Anda boleh memberi dukungan lewat:

### [Donasi di Saweria](https://saweria.co/redjri)

Berapa pun nilainya sangat membantu untuk membuat animasi baru, elemen baru, dan versi HP. Pembayarannya bisa lewat QRIS dan dompet digital.

Donasi sepenuhnya sukarela. Memberi bintang di repositori ini atau mengenalkan Utakaze ke teman juga sama berartinya. Terima kasih!

## Untuk pengembang

<details>
<summary>Membangun dari kode dan isi folder</summary>

1. Pasang Rust dari https://rustup.rs. Ikuti sarannya untuk memasang Visual Studio Build Tools (pilih "Desktop development with C++").
2. Jalankan `cargo run --release` di folder ini. Hasilnya ada di `target\release\utakaze.exe`.
3. Untuk aplikasi kameranya, jalankan `cargo run --release --bin utakaze-camera`. Tanpa webcam, tambahkan `--features photo` dan isi `UTAKAZE_PHOTO` dengan foto PNG.
4. Kamera virtualnya sudah jadi di `assets/virtual-camera/`. Untuk membuatnya sendiri, jalankan `cargo build --release` di folder `virtual-camera`, salin DLL dari `target\release` ke sana, lalu naikkan nomor di `FILE` di `src/win/virtual_camera.rs`.
5. Aplikasi Android disusun di Linux dengan `bash tools/build_android.sh`. Paket yang diperlukan tertulis di bagian atas berkas itu. Saat pertama kali, dibuat kunci di `android/utakaze.keystore`. Simpan baik-baik dan jangan pernah diunggah: HP hanya menerima pembaruan dengan kunci yang sama.
6. Versi iPhone disusun dengan `bash tools/build_web.sh` ke `docs/camera/`, lalu ditampilkan oleh GitHub Pages.

Cara menerbitkan versi baru:

1. Naikkan `version` di `Cargo.toml`, lalu susun semua aplikasinya.
2. Push kodenya. Versi iPhone langsung diperbarui dari `docs/camera/`.
3. Buat release dengan tag `v` dan nomor versinya, misalnya `v0.24.0`, lalu lampirkan berkas dengan nama persis ini: `Utakaze.exe`, `Utakaze-Camera.exe`, dan `Utakaze-Camera.apk`. Aplikasi yang sudah terpasang akan menemukannya dalam beberapa jam.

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
| `src/main.rs`, `src/bin/utakaze-camera.rs` | Titik awal kedua aplikasi, hanya beberapa baris |
| `src/settings.rs` | Daftar pengaturan, batas nilainya, dan penyimpanannya |
| `src/language.rs` | Terjemahan Indonesia dan Inggris |
| `src/presets.rs` | Tema, preset warna, dan preset animasi |
| `src/lyrics/` | Mencari, mencocokkan, dan membaca lirik dari LRCLIB |
| `src/music/` | Membaca Spotify dan browser, menghitung posisi lagu, mendeteksi beat |
| `src/motion.rs` | Bentuk gerakan setiap gaya animasi |
| `src/text.rs`, `src/canvas.rs` | Mengubah teks menjadi gambar dan menggabungkannya |
| `src/overlay/` | Mode Menyebar, mode Per kata, mode baris, tetesan gaya Splash, efek kamera, elemen bergerak (termasuk tetesan air), dan intro lagu |
| `src/person/`, `assets/models/` | Mengenali orang dan wajah di gambar kamera, dan mencari tempat kosong untuk lirik |
| `src/studio.rs`, `src/look.rs` | Mengolah setiap gambar kamera: ukuran, orang, filter, dan latar |
| `src/wear.rs`, `src/wear/` | Topi, kacamata, dan hiasan wajah 3D |
| `android/core/`, `android/web/` | Aplikasi Android dan iPhone: kode Rust yang sama dalam bentuk WebAssembly, dan tampilannya |
| `docs/camera/` | Versi iPhone yang sudah jadi, buatan `tools/build_web.sh` |
| `src/library.rs`, `src/tags.rs`, `src/shelf.rs` | Koleksi lagu, playlist, info lagu, dan tempat menyimpannya |
| `src/romaji.rs`, `assets/reading/` | Romaji untuk lirik Jepang, dan kamusnya |
| `src/update.rs`, `src/win/update.rs` | Mencari dan memasang versi baru |
| `android/app/` | Bagian Java yang kecil: jendela, info lagu, dan menyimpan ke Galeri |
| `virtual-camera/` | Kamera virtual, DLL kecil yang dimuat Discord dan aplikasi lain |
| `src/stage.rs` | Memadukan gambar kamera dengan lirik |
| `src/moves.rs` | Gerakan kamera yang mengikuti beat |
| `src/collage.rs` | Bingkai, stiker, dan kolase foto |
| `src/shutter.rs`, `src/film.rs` | Tombol di jendela kamera, dan hitungan untuk merekam |
| `src/art.rs`, `assets/scenes/` | Gambar setiap tema |
| `src/control/` | Tampilan jendela kontrol |
| `src/win/` | Semua yang berhubungan langsung dengan Windows |

Dua perintah terakhir menggambar contoh tampilan ke folder `preview`.

</details>

## Sumber dan lisensi pihak lain

- Orang dan wajah dikenali dengan [MediaPipe](https://github.com/google-ai-edge/mediapipe) Selfie Segmentation, Face Detection, dan Face Mesh dari Google (Apache 2.0, lihat `assets/models`).
- Lirik berasal dari [LRCLIB](https://lrclib.net), yang diisi oleh komunitasnya.
- Romaji memakai kamus IPADIC dari Nara Institute of Science and Technology. Lisensinya ada di `assets/reading`.
- Font bawaan memakai lisensi terbuka. Teks lisensinya ada di `assets/fonts`.
- Utakaze tidak berafiliasi dengan Spotify, YouTube, atau LRCLIB.

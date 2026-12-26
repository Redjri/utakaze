//! Bahasa tampilan. Teks ditulis dalam bahasa Indonesia di kode, dan padanan Inggrisnya ada
//! di daftar ini. Untuk mengubah terjemahan, cukup ubah pasangannya di sini.
use crate::settings::Language;
use std::sync::atomic::{AtomicBool, Ordering};

#[cfg(not(test))]
static ENGLISH: AtomicBool = AtomicBool::new(false);
// Pengujian berjalan bersamaan, jadi masing-masing punya pilihan bahasanya sendiri
#[cfg(test)]
thread_local!(static ENGLISH: AtomicBool = const { AtomicBool::new(false) });

#[cfg(not(test))]
fn with<T>(work: impl FnOnce(&AtomicBool) -> T) -> T {
    work(&ENGLISH)
}
#[cfg(test)]
fn with<T>(work: impl FnOnce(&AtomicBool) -> T) -> T {
    ENGLISH.with(work)
}

pub fn set(language: Language) {
    with(|english| english.store(language == Language::English, Ordering::Relaxed));
}

/// Teks dalam bahasa yang sedang dipakai. Yang tidak ada di daftar dikembalikan apa adanya.
pub fn t(text: &str) -> &str {
    if !with(|english| english.load(Ordering::Relaxed)) {
        return text;
    }
    WORDS.iter().find(|pair| pair.0 == text).map_or(text, |pair| pair.1)
}

#[rustfmt::skip]
const WORDS: &[(&str, &str)] = &[
    // Halaman
    ("Tampilan", "Look"), ("Teks", "Text"), ("Gerak", "Motion"), ("Lagu", "Music"), ("Panduan", "Guide"),
    // Pemutar di kiri
    ("Belum ada lagu", "No song yet"),
    ("Lagu contoh", "Sample song"),
    ("Jeda", "Pause"), ("Putar", "Play"), ("Sembunyikan", "Hide"), ("Tampilkan", "Show"),
    ("Geser", "Move"), ("Selesai", "Done"), ("Keluar", "Quit"),
    ("Lirik tetap jalan walau jendela ini ditutup.", "Lyrics keep running when this window is closed."),
    ("Ctrl+Alt+L sembunyikan, Ctrl+Alt+M geser.", "Ctrl+Alt+L to hide, Ctrl+Alt+M to move."),
    // Status
    ("Putar lagu di Spotify atau YouTube Music.", "Play a song on Spotify or YouTube Music."),
    ("Mencari lirik...", "Looking for lyrics..."),
    ("Lirik tersinkron per kata", "Synced word by word"),
    ("Lirik tersinkron", "Lyrics synced"),
    ("Lirik dari versi lain, bisa meleset", "Lyrics from another version, may drift"),
    ("Lirik ada, tetapi tanpa waktu", "Lyrics found, but without timing"),
    ("Lagu instrumental", "Instrumental song"),
    ("Lirik tidak ditemukan di LRCLIB", "No lyrics found on LRCLIB"),
    ("LRCLIB tidak terhubung, mencoba lagi...", "Can't reach LRCLIB, trying again..."),
    ("dari Spotify", "from Spotify"), ("dari browser", "from your browser"), ("dari YouTube Music", "from YouTube Music"),
    ("dari pemutar lain", "from another player"), ("lagu contoh tanpa suara", "sample song without sound"),
    // Halaman Tampilan
    ("Santai", "Relax"), ("Bulan", "Moon"), ("Bebek", "Duck"), ("Kucing", "Cat"),
    ("Laut senja", "Sea at dusk"), ("Kolam sore", "Evening pond"), ("Jendela hujan", "Rainy window"), ("Malam bulan", "Moonlit night"),
    ("Mode lirik", "Lyric mode"), ("Menyebar", "Scattered"), ("Per kata", "Word by word"),
    ("Preset warna", "Color preset"), ("Pantai", "Beach"), ("Senja", "Dusk"), ("Laut", "Sea"), ("Es", "Ice"),
    ("Kopi", "Coffee"), ("Persik", "Peach"), ("Anggur", "Grape"), ("Karang", "Coral"), ("Madu", "Honey"), ("Zaitun", "Olive"), ("Hutan", "Forest"),
    ("Fajar", "Dawn"), ("Galaksi", "Galaxy"), ("Permen", "Candy"), ("Mawar", "Rose"), ("Kota", "City"), ("Air", "Water"), ("Api biru", "Blue flame"),
    ("Warna sendiri", "Your own colors"), ("Buatan sendiri", "Your own mix"), ("Tutup", "Close"),
    ("Berlaku untuk semua mode, intro, dan elemen.", "Applies to every mode, the intro and the elements."),
    ("Purnama", "Full moon"), ("Bara", "Ember"), ("Monokrom", "Mono"),
    ("Warna teks", "Text color"), ("Warna sorotan", "Highlight color"), ("Ganti", "Change"), ("Opasitas", "Opacity"),
    ("Elemen", "Elements"), ("Ikut tema", "Match theme"), ("Kelopak", "Petals"), ("Kunang-kunang", "Fireflies"), ("Gelembung", "Bubbles"),
    ("Tetesan air", "Water drops"), ("Hujan", "Rain"), ("Salju", "Snow"), ("Bintang", "Stars"), ("Not musik", "Notes"), ("Hati", "Hearts"), ("Riak beat", "Beat ripples"),
    ("Kupu-kupu", "Butterflies"), ("Lampion", "Lanterns"), ("Bintang jatuh", "Shooting stars"), ("Prisma", "Prism"),
    ("Jumlah", "Amount"), ("Ukuran elemen", "Element size"),
    // Halaman Teks
    ("Ketebalan", "Weight"), ("Sedang", "Medium"), ("Tebal", "Bold"), ("Ukuran", "Size"),
    ("Font sendiri", "Your fonts"), ("Tambah font...", "Add a font..."), ("Buka foldernya", "Open the folder"),
    ("File .ttf atau .otf dari komputer Anda.", ".ttf or .otf files from your computer."),
    ("Pilih file font", "Choose a font file"), ("File ini bukan font yang bisa dibaca.", "This file isn't a font Utakaze can read."),
    ("Kata sekaligus", "Words at once"), ("Luas sebaran", "Spread"), ("Lama bertahan", "Stays for"), (" dtk", " s"),
    ("Posisi", "Position"), ("Atas", "Top"), ("Tengah", "Center"), ("Bawah", "Bottom"),
    ("Rata", "Align"), ("Kiri", "Left"), ("Kanan", "Right"), ("Lebar", "Width"),
    ("Lirik sebelumnya", "Previous line"), ("Lirik berikutnya", "Next line"), ("Selalu di atas", "Always on top"),
    ("Nyala", "On"), ("Mati", "Off"),
    // Halaman Gerak
    ("Preset gerak", "Motion preset"),
    ("Melayang", "Floaty"), ("Seimbang", "Balanced"), ("Tenang", "Calm"), ("Lembut, tanpa beat", "Soft, no beat"),
    ("Mimpi", "Dreamy"), ("Kabut panjang", "Long mist"), ("Ombak", "Waves"), ("Huruf mengalun", "Swaying letters"),
    ("Mesin ketik", "Typewriter"), ("Huruf demi huruf", "Letter by letter"),
    ("Lirik edit", "Lyric edit"), ("Hentakan di akhir baris", "Punch at the end of a line"),
    ("Teks kental menetes", "Thick dripping text"), ("Acak, beat kuat", "Random, strong beat"),
    ("Memantul keras", "Bounces hard"), ("Gerak patah-patah", "Broken, jumpy motion"),
    ("Animasi", "Animation"), ("Geser masuk", "Slide"), ("Pudar", "Fade"), ("Kabut", "Mist"), ("Pantul", "Bounce"), ("Balik 3D", "3D flip"),
    ("Ketik", "Type"), ("Gelombang", "Wave"), ("Hentak", "Slam"), ("Berputar", "Spin"), ("Tarik", "Stretch"), ("Acak", "Random"),
    ("Rakit", "Assemble"), ("Letup", "Pop"), ("Jatuh", "Fall"), ("Ayun", "Swing"),
    ("Lampu neon", "Neon light"), ("Berkedip lalu menyala", "Flickers, then lights up"), ("Huruf terbang lalu menyatu", "Letters fly in and join"),
    ("Merapat", "Close in"), ("Pusaran", "Vortex"), ("Gulung", "Roll"), ("Angin", "Breeze"), ("Bias cahaya", "Refract"),
    ("Cahaya terurai, mekar di beat", "Split light that blooms on the beat"), ("Hembusan", "Gust"), ("Terbawa angin", "Carried by the wind"),
    ("Judul film", "Film title"), ("Huruf merapat perlahan", "Letters slowly close in"),
    ("Terowongan 3D", "3D tunnel"), ("Kartu 3D", "3D card"), ("Kubus 3D", "3D cube"), ("Korsel 3D", "3D carousel"), ("Heliks 3D", "3D helix"),
    ("Selang-seling", "Alternate"), ("Kenyal", "Rubbery"), ("Fokus", "Focus"),
    ("Kedalaman 3D", "3D depth"), ("Teks berputar pelan di ruang 3D, untuk semua animasi.", "Text slowly turns in 3D space, with any animation."),
    ("Ruang 3D", "3D space"), ("Melesat dari kejauhan", "Flies in from far away"), ("Panggung 3D", "3D stage"), ("Berputar seperti korsel", "Turns like a carousel"),
    ("Karet", "Rubber"), ("Kenyal dan lucu", "Bouncy and playful"),
    ("Menyiapkan lirik Anda...", "Getting your lyrics ready..."),
    ("Tambahkan pintasan ke desktop?", "Add a desktop shortcut?"), ("Tidak apa-apa", "No problem"),
    ("Dengan pintasan, Utakaze bisa dibuka langsung dari desktop, tanpa mencari filenya lagi.", "With a shortcut you can open Utakaze straight from your desktop, without looking for the file again."),
    ("Kalau Utakaze.exe nanti dipindahkan, buat pintasannya sekali lagi dari halaman Panduan.", "If you move Utakaze.exe later, create the shortcut again from the Guide page."),
    ("Pintasan bisa ditambahkan kapan saja. Buka halaman Panduan, lalu tekan Buat pintasan di desktop.", "You can add the shortcut at any time. Open the Guide page, then press Create a desktop shortcut."),
    ("Ya, tambahkan", "Yes, add it"), ("Tidak, nanti saja", "No, maybe later"),
    ("Buat pintasan di desktop", "Create a desktop shortcut"),
    ("Pintasan Utakaze sudah ada di desktop. Kalau Utakaze.exe nanti dipindahkan, buat pintasannya sekali lagi.", "The Utakaze shortcut is on your desktop. If you move Utakaze.exe later, create the shortcut again."),
    ("Pintasan tidak bisa dibuat di desktop.", "The desktop shortcut could not be created."),
    ("Durasi", "Duration"), ("Hentakan akhir", "Final punch"),
    ("Kata terakhir setiap baris membesar dan bergetar.", "The last word of each line grows and shakes."),
    ("Ikuti beat", "Follow beat"),
    ("Suara komputer tidak bisa dibaca.", "The computer's sound can't be read."),
    ("Dibaca dari suara komputer, tidak direkam.", "Read from the computer's sound, never recorded."),
    // Halaman Lagu
    ("Sumber", "Source"), ("Otomatis", "Automatic"),
    ("Spotify lebih dulu, lalu browser atau pemutar lain.", "Spotify first, then a browser or another player."),
    ("Hanya aplikasi Spotify di komputer ini.", "Only the Spotify app on this computer."),
    ("Lagu dari browser atau aplikasi YouTube Music.", "Songs from a browser or a YouTube Music app."),
    ("Lagu buatan kami untuk mencoba tampilan, tanpa suara.", "Our own song for trying things out, without sound."),
    ("Geser waktu", "Shift timing"),
    ("Ke kanan jika lirik terlambat, ke kiri jika terlalu cepat.", "Right if lyrics are late, left if they're early."),
    ("Bisa juga dengan Ctrl+Alt+titik dan Ctrl+Alt+koma.", "Or press Ctrl+Alt+period and Ctrl+Alt+comma."),
    ("Intro judul lagu", "Song title intro"),
    ("Kembalikan semua pengaturan ke awal", "Reset all settings"),
    // Halaman Panduan
    ("Bahasa", "Language"),
    ("Ulangi tutorial awal", "Replay the first-time tutorial"),
    ("Cara mulai", "Getting started"),
    ("1. Buka Spotify atau YouTube Music. 2. Putar satu lagu. 3. Tunggu beberapa detik. Judul lagunya muncul di kiri bawah jendela ini, dan liriknya tampil di layar.",
     "1. Open Spotify or YouTube Music. 2. Play a song. 3. Wait a few seconds. Its title shows at the bottom left of this window, and the lyrics appear on your screen."),
    ("Memakai YouTube Music", "Using YouTube Music"),
    ("Buka music.youtube.com di Chrome, Edge, atau Firefox, lalu putar lagu. Di halaman Lagu, pilih sumber YouTube Music. Jeda video di tab lain, karena video itu bisa ikut terbaca.",
     "Open music.youtube.com in Chrome, Edge or Firefox and play a song. On the Music page, set the source to YouTube Music. Pause videos in other tabs, because they can be picked up too."),
    ("Mengganti tampilan", "Changing the look"),
    ("Di halaman Tampilan, pilih mode lirik dan warnanya. Di halaman Gerak, pilih preset gerak. Semuanya langsung terlihat, jadi coba saja satu per satu.",
     "Pick a lyric mode and colors on the Look page, and a motion preset on the Motion page. Changes show right away, so just try them one by one."),
    ("Lirik tidak muncul", "Lyrics don't show up"),
    ("Baca tulisan di bawah judul lagu, di kiri bawah. Kalau tertulis tidak ditemukan, lirik lagu itu memang belum ada di LRCLIB, gudang lirik gratis yang dipakai Utakaze. Coba lagu lain. Di YouTube Music, pilih versi lagu, bukan video.",
     "Read the text under the song title at the bottom left. If it says no lyrics were found, LRCLIB, the free lyrics library Utakaze uses, doesn't have that song yet. Try another one. On YouTube Music, pick the song, not the video."),
    ("Lirik terlambat atau terlalu cepat", "Lyrics are late or early"),
    ("Terlambat: tekan Ctrl+Alt+titik. Terlalu cepat: tekan Ctrl+Alt+koma. Tekan beberapa kali sampai pas.",
     "Late: press Ctrl+Alt+period. Early: press Ctrl+Alt+comma. Press a few times until they match."),
    ("Terasa berat atau lag", "It feels slow or laggy"),
    ("Di halaman Tampilan, pilih kelancaran Hemat. Kalau masih berat, ubah Elemen menjadi Mati.",
     "On the Look page, set Smoothness to Light. If it's still slow, turn Elements off."),
    ("Jendela ini hilang", "This window is gone"),
    ("Klik ikon Utakaze di dekat jam Windows. Kalau tidak kelihatan, klik tanda panah kecil di sebelahnya, atau jalankan Utakaze.exe sekali lagi.",
     "Click the Utakaze icon near the Windows clock. If you can't see it, click the small arrow beside it, or run Utakaze.exe again."),
    ("Mematikan Utakaze", "Turning Utakaze off"),
    ("Tekan Keluar di kiri bawah. Tombol X hanya menutup jendela ini, dan liriknya tetap jalan.",
     "Press Quit at the bottom left. The X only closes this window, and the lyrics keep running."),
    ("Kelancaran", "Smoothness"), ("Hemat", "Light"), ("Halus", "Smooth"),
    ("30 gambar per detik dan elemen lebih sedikit.", "30 frames per second and fewer elements."),
    ("60 gambar per detik. Lebih ringan saat main game.", "60 frames per second. Gets lighter while you play games."),
    ("Sampai 120 gambar per detik. Untuk komputer yang kuat.", "Up to 120 frames per second. For fast computers."),
    // Tutorial
    ("Selamat datang", "Welcome"),
    ("Utakaze menampilkan lirik lagu yang sedang Anda putar, langsung di atas desktop dan mengikuti nyanyiannya.",
     "Utakaze shows the lyrics of the song you're playing, right on your desktop and in time with the singing."),
    ("Lirik tidak menghalangi klik, jadi Anda tetap bisa bekerja atau bermain seperti biasa.",
     "The lyrics never block your clicks, so you can keep working or playing as usual."),
    ("Sambungkan musik Anda", "Connect your music"),
    ("Buka aplikasi Spotify di komputer ini, lalu putar satu lagu. Tidak perlu login di sini.",
     "Open the Spotify app on this computer and play a song. There's nothing to sign in to here."),
    ("Buka music.youtube.com di Chrome, Edge, atau Firefox, lalu putar satu lagu. Jeda dulu video di tab lain.",
     "Open music.youtube.com in Chrome, Edge or Firefox and play a song. Pause videos in other tabs first."),
    ("Putar satu lagu di Spotify, browser, atau pemutar lain. Spotify didahulukan kalau ada dua yang berputar.",
     "Play a song on Spotify, in a browser or in another player. Spotify goes first if two are playing."),
    ("Tidak perlu memutar apa pun. Lagu contoh ini tidak bersuara, hanya untuk melihat liriknya.",
     "You don't need to play anything. This sample song is silent and only shows how lyrics look."),
    ("Terbaca", "Found"), ("Belum terbaca. Putar satu lagu, lalu tunggu sebentar.", "Nothing yet. Play a song and wait a moment."),
    ("Lirik mau tampil seperti apa?", "How should the lyrics look?"),
    ("Potongan lirik melayang di sekitar layar.", "Pieces of the lyrics float around the screen."),
    ("Satu baris penuh, dengan baris sebelum dan sesudahnya.", "One full line, with the lines before and after it."),
    ("Teks besar yang menyala kata demi kata, seperti di film.", "Large text that lights up word by word, like in a film."),
    ("Panel kecil yang tidak banyak memakan tempat.", "A small panel that stays out of the way."),
    ("Satu kata di tengah layar, berganti mengikuti lagu.", "One word in the middle of the screen, changing with the song."),
    ("Pilih gerakannya", "Pick a motion"),
    ("Semua bisa diatur lebih rinci nanti di halaman Gerak.", "You can fine-tune all of this later on the Motion page."),
    ("Sebelum mulai", "Before you start"),
    ("Menutup jendela ini", "Closing this window"),
    ("Lirik tetap berjalan. Buka lagi lewat ikon Utakaze di dekat jam Windows. Untuk berhenti, tekan Keluar.",
     "The lyrics keep running. Open it again from the Utakaze icon near the Windows clock. To stop, press Quit."),
    ("Tombol cepat", "Shortcuts"),
    ("Ctrl+Alt+L menyembunyikan lirik. Ctrl+Alt+M menggeser letaknya, kecuali di mode Menyebar.",
     "Ctrl+Alt+L hides the lyrics. Ctrl+Alt+M moves them, except in Scattered mode."),
    ("Butuh bantuan?", "Need help?"),
    ("Jawaban singkat dan tutorial ini ada di halaman Panduan.", "Short answers and this tutorial are on the Guide page."),
    ("Kembali", "Back"), ("Lanjut", "Next"), ("Lewati tutorial", "Skip the tutorial"), ("Mulai pakai Utakaze", "Start using Utakaze"),
    // Menu di dekat jam dan bingkai geser
    ("Buka pengaturan", "Open settings"), ("Sembunyikan lirik", "Hide lyrics"), ("Tampilkan lirik", "Show lyrics"), ("Geser lirik", "Move lyrics"),
    ("Seret ke tempat yang Anda mau, lalu tekan Esc", "Drag it where you want, then press Esc"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_text_is_listed_twice() {
        for (i, pair) in WORDS.iter().enumerate() {
            assert!(!WORDS[..i].iter().any(|other| other.0 == pair.0), "{}", pair.0);
        }
    }
}

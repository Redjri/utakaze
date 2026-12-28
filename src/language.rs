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
    ("Awan", "Cloud"), ("Komik", "Comic"), ("Ngebut", "Dash"), ("Lompat", "Hop"), ("Balon", "Balloon"), ("Coretan", "Doodle"), ("Gepeng", "Pancake"),
    ("Di atas awan", "On a cloud"), ("Kata mengapung di awan", "Words float on clouds"), ("Kartun", "Cartoon"), ("Huruf melompat lucu", "Letters hop around"),
    ("Buku komik", "Comic book"), ("Meledak di setiap kata", "Every word goes boom"),
    ("Kedalaman 3D", "3D depth"), ("Teks berputar pelan di ruang 3D, untuk semua animasi.", "Text slowly turns in 3D space, with any animation."),
    ("Ruang 3D", "3D space"), ("Melesat dari kejauhan", "Flies in from far away"), ("Panggung 3D", "3D stage"), ("Berputar seperti korsel", "Turns like a carousel"),
    ("Karet", "Rubber"), ("Kenyal dan lucu", "Bouncy and playful"),
    ("Menyiapkan kamera dan lirik...", "Getting your camera and lyrics ready..."), ("Pengaturan", "Settings"),
    ("Utakaze Camera menampilkan lirik lagu yang sedang Anda putar di gambar kamera, mengikuti nyanyiannya.", "Utakaze Camera shows the lyrics of the song you're playing in your camera picture, in time with the singing."),
    ("Bola", "Globe"), ("Hiperruang", "Hyperspace"), ("Muncul per kata", "Word by word"),
    ("Kata-kata berputar di permukaan bola.", "Words turn on the surface of a globe."), ("Tiga lingkaran miring yang saling menyilang.", "Three tilted circles that cross each other."),
    ("Kata berputar naik dan makin melebar.", "Words spin upwards in a widening funnel."), ("Kata datang dari kejauhan, lalu melesat melewati Anda.", "Words arrive from far away, then fly past you."),
    ("Cara katanya muncul mengikuti Animasi di halaman Gerak.", "Words appear with the Animation chosen on the Motion page."),
    ("Aplikasinya berhenti sendiri", "The app closes by itself"),
    ("Catatan penyebabnya ada di file crash.txt di folder %APPDATA%\\Utakaze Camera. Kirim isinya kepada pembuat Utakaze supaya bisa diperbaiki.", "The cause is noted in the file crash.txt in the folder %APPDATA%\\Utakaze Camera. Send its contents to the maker of Utakaze so it can be fixed."),
    ("Maaf, terjadi kesalahan dan aplikasinya harus ditutup. Catatannya tersimpan di:", "Sorry, something went wrong and the app has to close. The details were saved in:"),
    ("Lirik AI (beta)", "AI lyrics (beta)"), ("AI sedang mendengarkan lagunya", "AI is listening to the song"), ("Lirik AI, bisa salah dengar", "AI lyrics, may be misheard"),
    ("Untuk lagu tanpa lirik. AI mendengarkan lagunya di komputer ini.", "For songs without lyrics. AI listens to the song on this computer."), ("Modelnya diunduh sekali saat dinyalakan, sekitar 57 MB.", "Its model is downloaded once when you turn this on, about 57 MB."),
    ("Menunggu lagu yang tidak punya lirik.", "Waiting for a song without lyrics."), ("Mengunduh modelnya, sekitar 57 MB...", "Downloading the model, about 57 MB..."), ("Modelnya gagal diunduh. Dicoba lagi beberapa menit lagi.", "The model could not be downloaded. Trying again in a few minutes."),
    ("Spotify melarang lagunya diolah AI. Putar lagunya di YouTube Music.", "Spotify does not allow AI to process its songs. Play the song in YouTube Music."),
    ("Sudah didengar", "Heard so far:"), ("Liriknya tampil saat lagunya diulang.", "The lyrics appear when the song is played again."), ("Selesai didengar. Kata-katanya bisa saja keliru.", "Finished listening. Some words may be wrong."),
    ("Mode game", "Game mode"), ("Papan neon", "Neon sign"), ("Gema", "Echo"),
    ("Wajah dibidik, darah berkurang, dan kata menghantam layar.", "Your face is targeted, health drops, and words slam into the screen."), ("Lampu neon di dinding yang menyala kata demi kata.", "Neon lights on the wall that turn on word by word."), ("Kata besar yang garis luarnya menggema di belakang.", "Big words whose outlines echo behind you."),
    ("Pita peringatan", "Caution tape"), ("Ikatan balon", "Balloon bunch"), ("Rasi bintang", "Constellation"),
    ("Judul film lawas dengan sorot lampu dan kelopak bunga.", "An old movie title with spotlights and flower petals."), ("Lirik berjalan di pita yang melintang di depan dan belakang.", "Lyrics run along tapes in front of you and behind you."),
    ("Setiap kata menjadi balon yang talinya Anda pegang.", "Every word becomes a balloon on a string you hold."), ("Kata menjadi bintang yang tersambung di atas kepala.", "Words become stars that connect above your head."),
    ("Hujan kata", "Word rain"), ("Sayap", "Wings"), ("Awan pikiran", "Thought cloud"), ("Lirik muncul di awan, seperti sedang dibayangkan.", "Lyrics appear in a cloud, as if you were imagining them."),
    ("Lirik diketik di gelembung obrolan di dekat kepala.", "Lyrics are typed in chat bubbles near your head."), ("Kata jatuh, lalu mendarat di kepala dan bahu.", "Words fall and land on your head and shoulders."),
    ("Kata menjadi sayap yang mengepak mengikuti beat.", "Words become wings that flap to the beat."),
    ("Foto tersimpan", "Photo saved"), ("Foto tidak bisa disimpan. Periksa ruang kosong di komputer.", "The photo could not be saved. Check the free space on this computer."),
    ("Video tersimpan", "Video saved"), ("Menyimpan video...", "Saving the video..."),
    ("Video tidak bisa direkam. Di Windows edisi N, pasang Media Feature Pack dulu.", "The video could not be recorded. On Windows N editions, install the Media Feature Pack first."),
    ("Mikrofon tidak bisa dibaca, jadi hanya lagunya yang direkam.", "The microphone could not be read, so only the music is recorded."),
    ("Folder Gambar tidak bisa dibuka.", "The Pictures folder could not be opened."),
    ("Kamera pilihan Anda tidak ada. Sambungkan lagi, atau pilih kamera lain di pengaturan.", "The camera you chose is missing. Connect it again, or choose another one in the settings."),
    ("Tidak terhubung", "Not connected"), ("Kenali orang", "Find people"), ("Layar hijau", "Green screen"), ("Warna tema", "Theme color"), ("Untuk avatar atau kain hijau di belakang Anda.", "For avatars, or a green cloth behind you."),
    ("Kamera virtual", "Virtual camera"), ("Pasang kamera virtual", "Install the virtual camera"), ("Lepas kamera virtual", "Remove the virtual camera"),
    ("Tampil sebagai kamera di Discord, Zoom, OBS, dan aplikasi lain. Cukup dipasang sekali, dan Windows akan meminta izin Anda.", "Shows up as a camera in Discord, Zoom, OBS and other apps. You only install it once, and Windows will ask for your permission."),
    ("Sudah terpasang. Pilih kamera Utakaze Camera di Discord atau aplikasi lain, dan biarkan aplikasi ini tetap terbuka.", "Installed. Choose the Utakaze Camera camera in Discord or another app, and keep this app open."),
    ("Sedang dilihat aplikasi lain.", "Another app is watching it now."),
    ("Kamera virtual terpasang. Buka lagi Discord supaya kameranya muncul.", "Virtual camera installed. Reopen Discord to make it appear."),
    ("Kamera virtual dilepas.", "Virtual camera removed."), ("Kamera virtual tidak bisa diubah. Izinkan saat Windows bertanya.", "The virtual camera could not be changed. Allow it when Windows asks."),
    ("Memakainya di Discord", "Using it in Discord"),
    ("Pasang kamera virtual di halaman Kamera, lalu buka lagi Discord. Di Pengaturan Discord, bagian Suara & Video, pilih kamera Utakaze Camera. Cara yang sama berlaku di Zoom, Google Meet, dan OBS.", "Install the virtual camera on the Camera page, then reopen Discord. In Discord's settings, under Voice & Video, choose the Utakaze Camera camera. It works the same way in Zoom, Google Meet and OBS."),
    ("Tulisannya terbalik di Discord", "The text is mirrored in Discord"),
    ("Itu hanya di pratinjau Anda sendiri, karena Discord mencerminkannya. Teman Anda melihat tulisannya dengan benar.", "That is only your own preview, because Discord mirrors it. Your friends see the text the right way around."),
    ("Teman tidak mendengar lagunya", "Friends can't hear the song"),
    ("Kamera hanya mengirim gambar. Bagikan suaranya terpisah, misalnya lewat berbagi layar di Discord.", "A camera only sends pictures. Share the sound separately, for example by sharing your screen in Discord."),
    ("Memakai avatar VTuber", "Using a VTuber avatar"),
    ("Nyalakan kamera virtual di aplikasi avatar Anda, misalnya VTube Studio, lalu pilih kameranya di halaman Kamera. Beri latar hijau di aplikasi avatarnya, lalu pilih Layar hijau di Kenali orang, supaya liriknya bisa lewat di belakang avatar.", "Turn on the virtual camera in your avatar app, such as VTube Studio, then choose it on the Camera page. Give the avatar app a green background and set Find people to Green screen, so lyrics can pass behind your avatar."),
    ("Cahaya", "Light"), ("Diubah", "Changed"), ("Terang", "Brightness"), ("Kontras", "Contrast"), ("Sorotan terang", "Highlights"), ("Bayangan", "Shadows"), ("Suhu warna", "Warmth"), ("Hijau ke ungu", "Tint"), ("Kepekatan", "Saturation"), ("Pinggir gelap", "Vignette"), ("Bagian gelap", "Shadows color"), ("Bagian tengah", "Midtones color"), ("Bagian terang", "Highlights color"), ("Kembalikan cahaya dan warna", "Reset light and color"), ("Kekuatan kabur", "Blur strength"),
    ("Update otomatis", "Auto updates"), ("Memeriksa versi baru", "Checking for a new version"), ("Ini sudah versi terbaru.", "This is the latest version."),
    ("Mengunduh versi", "Downloading version"), ("Sudah terpasang: versi", "Installed: version"), ("Dipakai saat dibuka lagi.", "Used the next time you open it."), ("Ada versi", "There is a version"),
    ("Foldernya tidak bisa ditulis, jadi unduh sendiri.", "This folder can't be written to, so download it yourself."), ("Versi baru tidak bisa diperiksa. Dicoba lagi nanti.", "Could not check for a new version. Trying again later."),
    ("Versi", "Version"), ("Mulai ulang sekarang", "Restart now"), ("Buka halaman unduhan", "Open the download page"), ("Periksa pembaruan", "Check for updates"),
    ("Bingkai", "Frame"), ("Stiker", "Stickers"), ("Kolase", "Collage"), ("Warna kertas", "Paper color"), ("Edit foto dan video", "Edit photos and videos"), ("Terbuka di browser. Fotonya tetap di komputer Anda.", "Opens in your browser. Your photos stay on your computer."), ("Tekan tombol foto sekali. Setiap foto diambil bergantian, lalu digabung sendiri.", "Press the photo button once. The photos are taken one after another, then combined for you."), ("Foto", "Photo"), ("Rol film", "Film strip"), ("Sudut bulat", "Round corners"), ("Selotip", "Tape"), ("Buku catatan", "Notebook"), ("Perangko", "Stamp"), ("Kotak-kotak", "Checkered"), ("Pita", "Ribbon"), ("Langit malam", "Night sky"), ("Jendela retro", "Retro window"), ("Krem", "Cream"), ("Putih", "White"), ("Merah muda", "Pink"), ("Biru", "Blue"), ("Ungu muda", "Lilac"), ("Taman", "Garden"), ("Manis", "Sweet"), ("Musik", "Music"), ("Satu foto", "One photo"), ("2 atas bawah", "2 stacked"), ("2 berdampingan", "2 side by side"), ("3 dengan utama", "3 with a main photo"), ("3 baris", "3 rows"), ("4 kotak", "4 squares"), ("4 strip", "4 in a strip"), ("5 mosaik", "5 mosaic"), ("6 kotak", "6 squares"), ("9 kotak", "9 squares"), ("Selotip garis", "Striped tape"), ("Selotip kotak", "Checked tape"), ("Kertas sobek", "Torn paper"), ("Klip kertas", "Paper clip"), ("Bunga", "Flower"), ("Daun", "Leaf"), ("Ceri", "Cherry"), ("Stroberi", "Strawberry"), ("Pelangi", "Rainbow"), ("Kilau", "Sparkle"), ("Kaset", "Cassette"), ("Piringan hitam", "Vinyl record"), ("Balon kata", "Speech bubble"), ("Coretan lingkaran", "Circle doodle"), ("Coretan panah", "Arrow doodle"), ("Coretan hati", "Heart doodle"), ("Coretan garis", "Line doodle"),
    ("Kekuatan filter", "Filter strength"), ("Latar", "Background"), ("Asli", "Original"), ("Kabur", "Blurred"), ("Hitam putih", "Black and white"),
    ("Cerah", "Vivid"), ("Hangat", "Warm"), ("Sejuk", "Cool"), ("Malam neon", "Neon night"), ("Dramatis", "Dramatic"),
    ("Kepala", "Head"), ("Kacamata", "Glasses"), ("Hiasan wajah", "Face"), ("Tanpa", "None"), ("Topi", "Cap"), ("Kupluk", "Beanie"), ("Topi jerami", "Straw hat"), ("Topi pesta", "Party hat"),
    ("Mahkota", "Crown"), ("Mahkota bunga", "Flower crown"), ("Telinga kucing", "Cat ears"), ("Telinga kelinci", "Bunny ears"), ("Bulat", "Round"), ("Hitam", "Dark"), ("Piksel", "Pixel"),
    ("Pipi merona", "Blush"), ("Bintang kecil", "Little stars"), ("Plester", "Bandage"), ("Kumis kucing", "Whiskers"), ("Kumis", "Mustache"),
    ("Setelan", "Outfit"), ("Topi bebek", "Duck hat"), ("Anak bebek", "Duckling"), ("Bando hati", "Heart headband"), ("Hati melayang", "Floating hearts"), ("Kacamata bebek", "Duck glasses"), ("Paruh bebek", "Duck bill"), ("Pipi hati", "Heart cheeks"),
    ("Ambil foto", "Take a photo"), ("Mulai merekam video", "Start recording"), ("Berhenti merekam", "Stop recording"), ("Buka folder foto dan video", "Open the photo and video folder"),
    ("Kualitas", "Quality"), ("Pas seukuran jendela, paling ringan.", "Matches the window, uses the least power."), ("1280 x 720 piksel.", "1280 x 720 pixels."), ("1920 x 1080 piksel, untuk komputer yang kuat.", "1920 x 1080 pixels, for powerful computers."),
    ("Hitung mundur", "Countdown"), ("Langsung", "Right away"), ("3 detik", "3 seconds"), ("10 detik", "10 seconds"),
    ("Suara video", "Video sound"), ("Lagu dan mikrofon", "Music and microphone"), ("Tanpa suara", "No sound"),
    ("Tombol di jendela kamera", "Buttons in the camera window"),
    ("Spasi mengambil foto. R mulai dan berhenti merekam. Panah kiri dan kanan mengganti filter. Roda mouse atau tombol + dan - untuk zoom. Tarik gambarnya untuk menggeser. F11 atau klik dua kali untuk layar penuh. Klik kanan membuka pengaturan.", "Space takes a photo. R starts and stops recording. The left and right arrows change the filter. The mouse wheel or the + and - keys zoom. Drag the picture to move it. F11 or a double-click switches to full screen. A right-click opens the settings."),
    ("Foto dan video", "Photos and videos"),
    ("Gerakkan mouse di jendela kamera, lalu tekan tombol putih untuk foto atau tombol merah untuk video. Hasilnya ada di folder Gambar, di dalam folder Utakaze Camera.", "Move the mouse over the camera window, then press the white button for a photo or the red button for a video. They are saved in your Pictures folder, inside the Utakaze Camera folder."),
    ("Filter dan aksesori", "Filters and accessories"),
    ("Di halaman Kamera ada filter warna, latar kabur, topi, kacamata, dan hiasan wajah. Panah kiri dan kanan di jendela kamera mengganti filter.", "The Camera page has color filters, a blurred background, hats, glasses and face decorations. The left and right arrows in the camera window change the filter."),
    ("Topi atau kacamata tidak pas", "The hat or glasses don't fit"),
    ("Hadapkan wajah ke kamera dan tambah cahaya dari depan. Kalau wajahnya sangat miring atau tertutup, aksesorinya bisa hilang sebentar.", "Face the camera and add light from the front. If your face is turned far away or covered, accessories can disappear for a moment."),
    ("Efek", "Effect"), ("Cincin", "Ring"), ("Pancaran", "Burst"), ("Dinding", "Wall"),
    ("Lirik memakai mode di halaman Tampilan.", "Lyrics use the mode on the Look page."), ("Lirik berputar mengelilingi badan.", "Lyrics circle around your body."),
    ("Lingkaran kecil di atas kepala.", "A small circle above your head."), ("Pita lirik melilit dari bawah ke atas.", "A ribbon of lyrics winds upwards around you."),
    ("Setiap kata melesat keluar dari balik badan.", "Each word shoots out from behind you."), ("Lirik besar memenuhi latar di belakang.", "Large lyrics fill the background behind you."),
    ("Kamera", "Camera"), ("Cermin", "Mirror"), ("Letak lirik", "Lyrics go"), ("Gelapkan latar", "Dim background"), ("Privasi", "Privacy"),
    ("Di sekitar", "Around me"), ("Di belakang", "Behind me"), ("Di depan", "In front"),
    ("Membuka kamera...", "Opening the camera..."), ("Kamera menyala.", "The camera is on."),
    ("Kamera tidak ditemukan. Pasang webcam, lalu tunggu sebentar.", "No camera found. Plug in a webcam, then wait a moment."),
    ("Izin kamera mati. Nyalakan di Pengaturan Windows, bagian Privasi, Kamera.", "Camera access is off. Turn it on in Windows Settings, under Privacy, Camera."),
    ("Kamera tidak bisa dibuka. Tutup aplikasi lain yang memakainya.", "The camera can't be opened. Close other apps that are using it."),
    ("Mencari tempat kosong di sekitar orang.", "Finds the empty space around people."), ("Lirik mengintip dari belakang orang.", "Lyrics peek out from behind people."),
    ("Selalu di depan, tanpa menghindari orang.", "Always in front, without avoiding people."),
    ("Gambar kamera hanya diolah di komputer ini dan tidak dikirim ke mana pun. Foto dan video baru disimpan kalau Anda menekan tombolnya. Aplikasi lain hanya melihatnya kalau Anda memilih kamera virtualnya di sana.", "The camera picture is only processed on this computer and never sent anywhere. Photos and videos are only saved when you press the button. Other apps only see it if you choose the virtual camera there."),
    
    ("Lirik tampil di jendela kamera.", "Lyrics appear in the camera window."), ("Klik kanan di sana untuk membuka jendela ini.", "Right-click there to open this window."),
    ("Utakaze mengenali Anda di kamera, lalu menaruh lirik di tempat yang kosong. Bisa juga di belakang Anda. Pilih di halaman Kamera.", "Utakaze finds you in the camera picture and puts the lyrics where there is room. They can also go behind you. Choose on the Camera page."),
    
    ("1. Buka Spotify atau YouTube Music. 2. Putar satu lagu. 3. Tunggu beberapa detik. Liriknya muncul di jendela kamera, di sekitar Anda.", "1. Open Spotify or YouTube Music. 2. Play a song. 3. Wait a few seconds. The lyrics appear in the camera window, around you."),
    ("Kamera tidak muncul", "The camera doesn't show up"),
    ("Tutup aplikasi lain yang memakai kamera, misalnya Zoom atau Discord. Lalu buka Pengaturan Windows, bagian Privasi, Kamera, dan izinkan aplikasi desktop.", "Close other apps that use the camera, such as Zoom or Discord. Then open Windows Settings, under Privacy, Camera, and allow desktop apps."),
    ("Orangnya kurang dikenali", "People aren't recognized well"),
    ("Tambah cahaya dari depan, dan jangan membelakangi jendela yang terang. Benda yang dipegang kadang ikut dianggap orang.", "Add light from the front, and don't sit with a bright window behind you. Things you hold are sometimes taken for part of you."),
    ("Mematikan kamera", "Turning the camera off"), ("Tutup jendela kamera, atau tekan Keluar di kiri bawah. Kameranya langsung mati.", "Close the camera window, or press Quit at the bottom left. The camera turns off right away."),
    ("Menyiapkan lirik Anda...", "Getting your lyrics ready..."),
    ("Tambahkan pintasan ke desktop?", "Add a desktop shortcut?"), ("Tidak apa-apa", "No problem"),
    ("Dengan pintasan, Utakaze bisa dibuka langsung dari desktop, tanpa mencari filenya lagi.", "With a shortcut you can open Utakaze straight from your desktop, without looking for the file again."),
    ("Kalau file aplikasinya nanti dipindahkan, buat pintasannya sekali lagi dari halaman Panduan.", "If you move the app file later, create the shortcut again from the Guide page."),
    ("Pintasan bisa ditambahkan kapan saja. Buka halaman Panduan, lalu tekan Buat pintasan di desktop.", "You can add the shortcut at any time. Open the Guide page, then press Create a desktop shortcut."),
    ("Ya, tambahkan", "Yes, add it"), ("Tidak, nanti saja", "No, maybe later"),
    ("Buat pintasan di desktop", "Create a desktop shortcut"),
    ("Pintasannya sudah ada di desktop. Kalau file aplikasinya nanti dipindahkan, buat pintasannya sekali lagi.", "The shortcut is on your desktop. If you move the app file later, create the shortcut again."),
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

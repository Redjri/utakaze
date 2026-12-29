// Menu awal, tutorial untuk pengguna baru, panduan, dan kabar tentang versi baru.
import { changeOwn, closeCamera, openCamera, own, phone, pickFiles, select, settings, startEdit, stopFilm, t } from './app.js';
import { found, showUpdate, useUpdate } from './update.js';

const $ = id => document.getElementById(id);
const make = (tag, values = {}, parent) => { const made = Object.assign(document.createElement(tag), values); parent?.append(made); return made; };

/** Yang baru di versi ini. Tampil sekali sesudah aplikasinya diperbarui. */
const NEWS = '0.24.0';
const news = () => [
  [t('Gerakan kamera', 'Camera moves'), t('Delapan gerakan yang mengikuti lagu, seperti Zoom beat, Guncang, dan Putar kilat. Buka bagian Gerakan di kamera.', 'Eight moves that follow the song, such as Beat zoom, Shake and Spin. Open Moves in the camera.')],
  [t('Koleksi lagu', 'Song library'), t('Simpan berkas musik Anda sendiri di Utakaze dan putar tanpa internet, lengkap dengan liriknya.', 'Keep your own music files in Utakaze and play them without internet, lyrics included.')],
  [t('Playlist dari Spotify', 'Playlists from Spotify'), t('Daftar lagunya bisa dipindahkan, lalu cocok sendiri dengan berkas musik yang Anda punya. Caranya ada di Koleksi.', 'The song list can move over, and it matches the music files you own by itself. The Library shows how.')],
  [t('Lirik buatan sendiri', 'Your own lyrics'), t('Pasang berkas .lrc, atau tempel teksnya lalu ketuk mengikuti lagu.', 'Add an .lrc file, or paste the text and tap along with the song.')],
  ['Romaji', t('Cara baca lirik Jepang tampil kecil di bawahnya. Nyalakan di bagian Lirik.', 'How to read Japanese lyrics, shown small below them. Turn it on under Lyrics.')],
  [t('Geser waktu per lagu', 'Timing for each song'), t('Lirik yang meleset cukup digeser sekali, dan diingat untuk lagu itu.', 'Shift lyrics that are off once, and it is remembered for that song.')],
  [t('Setelan favorit', 'Favorite looks'), t('Simpan filter, warna, dan aksesori dengan nama sendiri, lalu ganti dengan satu ketukan.', 'Save filters, colors and accessories under your own name, then switch with one tap.')],
];

let home = false;
export const isHome = () => home;

export function showHome() {
  stopFilm();
  closeCamera();
  home = true;
  document.body.classList.add('home');
  $('home').hidden = false;
  select('');
  drawHome();
  showUpdate();
}
export function hideHome() {
  if (!home) return;
  select('');
  home = false;
  document.body.classList.remove('home');
  $('home').hidden = $('scrim').hidden = true;
  showUpdate();
}

// ---------- Tampilan menu ----------
/** Ilalang di bawah bulan, sama seperti gambar di versi desktop. */
function scene() {
  let grass = '';
  for (let i = 0; i < 15; i++) {
    const x = -8 + i * 27 + (i * 37 % 17), high = 120 + (i * 71 % 165), lean = 30 + high * 0.16 + (i * 29 % 22), top = 400 - high;
    // Batangnya melengkung ke arah angin, dan malainya menunduk di ujungnya
    const stem = k => { const a = 1 - k; return [a * a * x + 2 * a * k * (x + 3) + k * k * (x + lean), a * a * 400 + 2 * a * k * (400 - high * 0.75) + k * k * top]; };
    let plume = '', leaf = '';
    for (let n = 0; n < 26; n++) {
      const k = 0.66 + n * 0.0135, [px, py] = stem(k), near = Math.sin((n + 3) / 29 * Math.PI), long = (9 + 15 * near) * (0.8 + (n * 7 % 5) * 0.09);
      plume += `M${px.toFixed(1)} ${py.toFixed(1)}q${(long * 0.55).toFixed(1)} ${(-long * 0.28).toFixed(1)} ${long.toFixed(1)} ${(long * 0.42).toFixed(1)}`;
      if (n % 2) plume += `M${px.toFixed(1)} ${py.toFixed(1)}q${(-long * 0.12).toFixed(1)} ${(-long * 0.3).toFixed(1)} ${(long * 0.3).toFixed(1)} ${(-long * 0.62).toFixed(1)}`;
    }
    if (i % 2) leaf = `<path d="M${x} 400q${-6 - i} -${50 + i * 3} ${-26 - i} -${66 + i * 4}q${22 + i} 18 ${29 + i} ${66 + i * 4}z" fill="#141a22" stroke="none"/>`;
    grass += `<g style="transform-origin:${x}px 400px;animation-delay:${-(i * 0.83).toFixed(2)}s">${leaf}<path d="M${x} 400Q${x + 3} ${400 - high * 0.75} ${x + lean} ${top}" stroke-width="1.500"/><path d="${plume}" stroke-width=".9" stroke-linecap="round"/></g>`;
  }
  return `<svg class="scene" viewBox="0 0 400 400" preserveAspectRatio="xMidYMax slice" aria-hidden="true">${grass}</svg>`;
}
const ICONS = {
  music: 'M9 17.500V6l10-2v11.500M9 17.500a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0zM19 15.500a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0z',
  camera: 'M4 8h3.500l1.500-2.500h6L16.500 8H20v11H4zM12 16.700a3.400 3.400 0 1 0 0-6.800 3.400 3.400 0 0 0 0 6.800z',
  edit: 'M4 5h16v14H4zM4 15.500l4.500-4.500 4 4 2.500-2.500 5 5M15.500 9h.01',
};
const icon = name => `<svg viewBox="0 0 24 24"><path d="${ICONS[name]}"/></svg>`;

export function drawHome() {
  if (!home) return;
  const page = $('home');
  page.innerHTML = '<i class="moon"></i>' + scene();
  const top = make('div', { className: 'name' }, page);
  make('h1', { textContent: 'Utakaze' }, top);
  make('p', { textContent: t('Foto dan video dengan lirik lagu yang sedang diputar', 'Photos and videos with the lyrics of your song') }, top);
  const low = make('div', { className: 'choices' }, page);
  make('div', { id: 'found' }, low);
  const big = (name, title, text, work) => { const button = make('button', { className: 'big ' + name, innerHTML: icon(name), onclick: work }, low); const words = make('span', {}, button); make('b', { textContent: title }, words); make('small', { textContent: text }, words); };
  big('camera', t('Kamera', 'Camera'), t('Ambil foto atau rekam video', 'Take photos or record video'), () => { hideHome(); openCamera(); });
  big('edit', 'Edit', t('Pilih foto atau video dari galeri', 'Choose photos or a video from your gallery'), () => { startEdit(); pickFiles(0); });
  big('music', t('Lagu', 'Songs'), t('Putar lagu sendiri tanpa internet', 'Play your own songs offline'), () => select('library'));
  const row = make('nav', {}, low);
  for (const [name, text] of [['guide', t('Panduan', 'Guide')], ['news', t('Yang baru', "What's new")], ['more', t('Pengaturan', 'Settings')]]) make('button', { textContent: text, onclick: () => select(name) }, row);
  drawNews();
}

/** Kartu versi baru di menu awal. */
export function drawNews() {
  const card = $('found');
  if (!card) return;
  card.innerHTML = '';
  card.hidden = !found;
  if (!found) return;
  const words = make('span', {}, card), name = found.version ? ' ' + found.version : '';
  make('b', { textContent: found.ready ? t('Versi baru', 'New version') + name + t(' siap', ' is ready') : t('Ada versi baru', 'New version') + name }, words);
  if (found.notes) make('button', { textContent: t('Lihat isinya', "See what's in it"), onclick: () => select('found') }, words);
  else make('small', { textContent: found.ready ? t('Pasang untuk mendapat yang terbaru', 'Install it to get the latest') : t('Sedang diunduh', 'Downloading') }, words);
  if (found.ready) make('button', { className: 'go', textContent: phone ? t('Pasang', 'Install') : t('Pakai', 'Use it'), onclick: useUpdate }, card);
}

// ---------- Tutorial singkat ----------
/** Gambar kecil untuk setiap langkah: layar HP dan jari yang bergerak. */
const screen = inside => `<svg class="show" viewBox="0 0 240 200" aria-hidden="true"><rect class="glass" x="66" y="6" width="108" height="188" rx="14"/>${inside}</svg>`;
const person = '<path class="body" d="M84 160c2-26 16-36 36-36s34 10 36 36z"/><circle class="head" cx="120" cy="96" r="21"/>';
const SHOWS = [
  screen(person + '<rect class="sun" x="86" y="168" width="68" height="5" rx="2.500"/><path class="line lit" d="M88 34h64"/><path class="line" d="M98 46h44"/>'),
  screen('<circle class="disc" cx="120" cy="72" r="28"/><circle class="hole" cx="120" cy="72" r="6"/><path class="line lit a" d="M88 122h64"/><path class="line b" d="M94 138h52"/><path class="line c" d="M90 154h60"/>'),
  screen(person + '<g class="pinch"><circle class="finger one" cx="104" cy="104" r="8"/><circle class="finger two" cx="136" cy="88" r="8"/></g>'),
  screen(person + '<g class="drag"><rect class="hold" x="82" y="24" width="76" height="28" rx="4"/><path class="line lit" d="M90 33h60"/><path class="line" d="M98 43h44"/><circle class="finger" cx="140" cy="50" r="8"/></g>'),
];
const steps = () => [
  [t('Kamera atau Edit', 'Camera or Edit'), t('Kamera untuk mengambil foto dan video dengan lirik. Edit untuk foto dan video yang sudah ada di galeri.', 'Camera takes photos and videos with lyrics. Edit is for photos and videos already in your gallery.')],
  phone ? [t('Hubungkan lagunya', 'Connect your music'), t('Izinkan Utakaze melihat judul lagu dari Spotify atau YouTube Music. Bisa juga nanti, dengan mengetuk nama lagu di atas.', 'Let Utakaze see the song title from Spotify or YouTube Music. You can also do it later by tapping the song name at the top.'), [t('Buka pengaturan izin', 'Open the permission settings'), () => phone.allowMusic()]]
    : [t('Pilih lagunya', 'Choose your song'), t('Ketuk nama lagu di atas, cari judulnya, lalu ketuk baris yang sedang dinyanyikan.', 'Tap the song name at the top, find the title, then tap the line being sung.')],
  [t('Gerakan di kamera', 'Camera gestures'), t('Cubit untuk zoom. Geser ke kiri atau kanan untuk mengganti filter. Tahan untuk melihat gambar aslinya.', 'Pinch to zoom. Swipe left or right to change the filter. Hold to see the original.')],
  [t('Pindahkan liriknya', 'Move the lyrics'), t('Di Edit, pilih lagu di bagian Lirik, lalu geser liriknya ke mana saja. Cubit untuk mengubah ukurannya.', 'In Edit, choose a song under Lyrics, then drag the lyrics anywhere. Pinch to resize them.')],
];
let step = -1;
export const isTouring = () => step >= 0;
export function startTour() { if (home) select(''); step = 0; drawTour(); }
export function endTour() {
  step = -1;
  $('tour').hidden = true;
  $('tour').innerHTML = '';
  changeOwn({ guided: true, news: NEWS });
}
function drawTour() {
  const all = steps(), [title, text, action] = all[step], page = $('tour'), last = step === all.length - 1;
  page.hidden = false;
  page.innerHTML = SHOWS[step];
  const words = make('div', {}, page);
  make('h2', { textContent: title }, words);
  make('p', { textContent: text }, words);
  if (action) make('button', { className: 'quiet', textContent: action[0], onclick: action[1] }, words);
  const row = make('nav', {}, page);
  make('button', { textContent: step ? t('Kembali', 'Back') : t('Lewati', 'Skip'), onclick: () => { if (!step) return endTour(); step--; drawTour(); } }, row);
  make('span', { textContent: `${step + 1} / ${all.length}` }, row);
  make('button', { className: 'wide', textContent: last ? t('Mulai', 'Start') : t('Lanjut', 'Next'), onclick: () => { if (last) return endTour(); step++; drawTour(); } }, row);
}

// ---------- Halaman panduan dan kabar ----------
const guide = () => [
  [t('Mengambil foto dan video', 'Taking photos and videos'), t('Buka Kamera, pilih Foto atau Video di bawah, lalu tekan tombol besar. Tombol jam di kanan atas untuk hitung mundur.', 'Open Camera, choose Photo or Video at the bottom, then press the big button. The clock button at the top right sets a countdown.')],
  [t('Memunculkan lirik', 'Showing lyrics'), phone ? t('Ketuk nama lagu di atas dan izinkan akses musik. Sesudah itu putar lagu di Spotify atau YouTube Music, dan liriknya muncul sendiri.', 'Tap the song name at the top and allow music access. Then play a song on Spotify or YouTube Music, and the lyrics appear by themselves.') : t('Ketuk nama lagu di atas, cari judulnya, putar lagunya, lalu ketuk baris yang sedang dinyanyikan.', 'Tap the song name at the top, find the title, play the song, then tap the line being sung.')],
  [t('Lirik tidak muncul atau meleset', 'Lyrics are missing or off'), t('Tidak semua lagu punya lirik di LRCLIB. Ketuk nama lagunya untuk menggeser waktu, memasang berkas .lrc, atau menempel liriknya sendiri.', 'Not every song has lyrics on LRCLIB. Tap the song name to shift the timing, add an .lrc file, or paste the lyrics yourself.')],
  [t('Memutar lagu sendiri', 'Playing your own songs'), t('Buka Lagu di menu utama, lalu tambahkan berkas musik atau playlist. Lagunya disalin ke Utakaze dan bisa diputar tanpa internet.', 'Open Songs in the main menu, then add music files or playlists. They are copied into Utakaze and play without internet.')],
  [t('Zoom, filter, dan gambar asli', 'Zoom, filters, and the original'), t('Cubit untuk zoom, geser untuk mengganti filter, dan tahan gambarnya untuk melihat aslinya.', 'Pinch to zoom, swipe to change the filter, and hold the picture to see the original.')],
  [t('Mengedit foto dan video', 'Editing photos and videos'), t('Buka Edit dan pilih dari galeri. Pilih beberapa foto sekaligus untuk membuat kolase. Durasi video dipotong di bagian Potong.', 'Open Edit and choose from your gallery. Choose several photos at once to make a collage. Trim videos under Crop.')],
  [t('Memindahkan lirik di Edit', 'Moving lyrics in Edit'), t('Pilih lagu dan barisnya di bagian Lirik. Geser liriknya di gambar, cubit untuk ukurannya, atau tarik pojok kotaknya untuk memutar. Tanda silang menghapusnya.', 'Choose the song and line under Lyrics. Drag the lyrics on the picture, pinch to resize, or pull the corner of the box to turn them. The cross removes them.')],
  [t('Aksesori', 'Accessories'), t('Di bagian Aksesori, pilih Setelan untuk memasang topi, kacamata, dan hiasan wajah yang serasi sekaligus.', 'Under Wear, choose an outfit to put on a matching hat, glasses and face decoration at once.')],
  ...phone ? [[t('Tampil di atas aplikasi lain', 'Showing on top of other apps'), t('Tekan tombol jendela di kanan atas kamera. Gambarnya mengecil dan tetap terlihat saat Anda membuka aplikasi lain.', 'Press the window button at the top right of the camera. The picture shrinks and stays visible while you use other apps.')]] : [],
  [t('Dipakai di Discord, Zoom, atau WhatsApp', 'Using it in Discord, Zoom or WhatsApp'), t('HP tidak mengizinkan aplikasi ini menjadi kamera untuk aplikasi lain. Pakai berbagi layar di panggilannya, atau pakai Utakaze Camera di komputer.', 'Phones do not let this app act as a camera for other apps. Share your screen in the call, or use Utakaze Camera on a computer.')],
  [t('Tempat hasilnya disimpan', 'Where your files are saved'), phone ? t('Di Galeri, folder DCIM/Utakaze.', 'In your gallery, in the DCIM/Utakaze folder.') : t('Tekan Simpan, lalu pilih Simpan Gambar atau Simpan Video.', 'Press Save, then choose Save Image or Save Video.')],
  [t('Privasi', 'Privacy'), t('Foto, video, wajah, dan berkas lagu hanya diolah di HP ini. Yang dikirim ke LRCLIB hanya info lagunya, untuk mencari lirik.', 'Photos, videos, faces and song files are only processed on this phone. Only the song details are sent to LRCLIB, to find the lyrics.')],
];

export const homePages = ({ add, title, about }) => ({
  guide() {
    title(t('Panduan', 'Guide'));
    add('button', { className: 'wide', textContent: t('Lihat tutorial', 'Watch the tutorial'), onclick: startTour });
    for (const [name, text] of guide()) {
      const item = add('details');
      add('summary', { textContent: name }, item);
      add('p', { textContent: text }, item);
    }
  },
  news() {
    title(t('Yang baru di versi ', "What's new in version ") + NEWS);
    for (const [name, text] of news()) { const item = add('div', { className: 'fact' }); add('b', { textContent: name }, item); add('small', { textContent: text }, item); }
  },
  /** Catatan rilis dari GitHub, sebagai teks biasa. */
  found() {
    if (!found) return;
    title(t('Versi ', 'Version ') + found.version);
    for (const line of found.notes.split('\n').map(line => line.replace(/^[#>\s]+|^\s*[-*]\s+|[*`_]{1,3}/g, '').trim()).filter(line => line && !/^[|\-\s:]+$/.test(line) && !line.startsWith('|')).slice(0, 30)) about(line);
    if (found.ready) add('button', { className: 'wide', textContent: t('Pasang', 'Install'), onclick: useUpdate });
  },
});

/** Dipanggil sekali saat aplikasinya dibuka. */
export function startHome() {
  const known = !!localStorage.getItem('settings');
  if (location.hash === '#edit') return;
  showHome();
  if (!own.guided && !known) startTour();
  else if (own.news !== NEWS) { changeOwn({ guided: true, news: NEWS }); select('news'); }
}

// Utakaze Camera untuk Android. Berkas ini mengatur kamera, tombol, lagu, foto, dan video.
// Hitungannya ada di inti Rust (core.js), dan gambarnya dibuat di draw.js.
import { keep, load, read } from './core.js';
import { Painter } from './draw.js';
import { openPanel, refreshPanel } from './panel.js';
import { showUpdate, startUpdates } from './update.js';
import { addFiles, addShots, board, clear, clock, compose, edit, isEmpty, isMovie, isOver, play, seek, soundTracks } from './edit.js';
import { drawHome, isHome, isTouring, endTour, showHome, startHome, hideHome } from './home.js';
import * as layer from './layer.js';
import * as songs from './songs.js';
import { listen } from './touch.js';

const $ = id => document.getElementById(id);
export const phone = window.Android; // Jembatan ke bagian Java. Kosong di iPhone dan browser biasa.
export const canvas = $('view'), video = $('video');
export const [core, module] = await load();
export const painter = new Painter(canvas);
export const menu = core.menu();

// ---------- Pengaturan ----------
const guess = (phone?.language() ?? navigator.language).startsWith('en') ? 'en' : 'id';
export const settings = { ...menu.settings, language: guess, ...read('settings', {}) };
/** Pilihan yang hanya ada di HP. */
export const own = { front: true, movie: false, timer: 0, full: true, voice: true, source: 'auto', turn: 'auto', float: false, collage: 'off', shuffle: false, repeat: 'off', items: [], ...read('own', {}) };
/** Teks dalam bahasa yang dipilih. */
export const t = (id, en) => settings.language === 'en' ? en : id;

let saving = 0, still = 0, redraw = true;
/** Hiasannya berubah, jadi gambarnya perlu digambar lagi walaupun fotonya diam. */
export const touchLayer = () => { redraw = true; };
export function change(values = {}) {
  Object.assign(settings, values);
  if (core.settings(settings)) painter.setGear([0, 1, 2].map(i => core.gear(i)));
  painter.setLook(core.curves(), core.tone());
  clearTimeout(saving);
  // Pengaturan mode edit hanya untuk foto itu, jadi tidak disimpan
  if (!edit.on) saving = setTimeout(() => keep('settings', settings), 400);
  if ('frame' in values || 'tone' in values) { layer.redraw(); edit.dirty = true; }
  [still, redraw] = [14, true];
  markTabs();
}
export function changeOwn(values) {
  Object.assign(own, values);
  keep('own', own);
  labels();
  tellShape();
}
/** Memberi tahu Android bentuk gambarnya, untuk jendela kecil di atas aplikasi lain. */
const tellShape = () => phone?.shape(canvas.width, canvas.height, own.float && !edit.on && !isHome());

/** Zoom kamera. `near` bergerak halus menuju `wanted`. */
const FACE = [0.5, 0.36]; // Wajah biasanya sedikit di atas tengah
let wanted = 1, near = 1, aim = FACE;
const inside = (at, zoom) => at.map(v => Math.max(0.5 / zoom, Math.min(1 - 0.5 / zoom, v)));
function zoomTo(value, dx = 0, dy = 0) {
  wanted = Math.max(1, Math.min(4, value));
  if (wanted < 1.04) wanted = 1;
  aim = wanted === 1 ? FACE : inside([aim[0] - dx / wanted, aim[1] - dy / wanted], wanted);
  $('zoom').textContent = (Math.round(wanted * 10) / 10) + 'x';
  $('zoom').classList.toggle('used', wanted > 1);
}

// ---------- Kamera ----------
let stream = null, opening = 0;
const show = text => { $('notice').textContent = text; $('notice').hidden = !text; };

export async function openCamera() {
  if (edit.on || isHome()) return;
  const turn = ++opening;
  stream?.getTracks().forEach(track => track.stop());
  stream = null;
  show(t('Membuka kamera', 'Opening the camera'));
  const [long, short] = own.full ? [1920, 1080] : [1280, 720];
  try {
    const next = await navigator.mediaDevices.getUserMedia({ audio: false, video: { facingMode: own.front ? 'user' : 'environment', width: { ideal: long }, height: { ideal: short }, frameRate: { ideal: 30 } } });
    if (turn !== opening) return next.getTracks().forEach(track => track.stop());
    stream = next;
    // Aplikasi lain mengambil kameranya, misalnya panggilan video
    stream.getVideoTracks()[0].onended = () => { if (turn === opening) show(t('Kamera sedang dipakai aplikasi lain. Ketuk tombol foto untuk membukanya lagi.', 'Another app is using the camera. Tap the photo button to open it again.')); };
    video.srcObject = stream;
    await video.play();
    show('');
  } catch (error) {
    if (turn !== opening) return;
    show(error.name === 'NotAllowedError'
      ? t('Izinkan kamera untuk Utakaze di pengaturan HP, lalu buka lagi aplikasinya.', 'Allow the camera for Utakaze in the phone settings, then open the app again.')
      : t('Kamera tidak bisa dibuka. Tutup aplikasi lain yang memakainya, lalu coba lagi.', 'The camera could not be opened. Close other apps that use it, then try again.'));
  }
}

/** Kamera mati selama menu, mode edit, atau aplikasi lain dibuka. */
export function closeCamera() {
  opening++;
  stream?.getTracks().forEach(track => track.stop());
  stream = null;
  show('');
}

// ---------- Mengenali orang dan wajah di latar belakang ----------
const source = URL.createObjectURL(new Blob([await (await fetch('worker.js')).text()], { type: 'text/javascript' }));
class Watcher {
  constructor(want, tell) {
    [this.want, this.tell, this.busy, this.time, this.spare, this.old] = [want, tell, true, 20, null, false];
  }

  start() {
    this.worker = new Worker(source);
    this.worker.postMessage({ module });
    this.worker.onmessage = ({ data }) => {
      this.busy = false;
      if (data.ready) return;
      this.spare = data.pixels;
      this.time += (data.time - this.time) * 0.1;
      // Jawaban untuk gambar sebelum HP-nya diputar tidak berlaku lagi
      if (this.old) this.old = false; else this.tell(data);
    };
  }

  /** Benar kalau siap menerima gambar baru. Pekerjanya baru dibuat saat pertama diperlukan. */
  ready() {
    if (!this.worker) this.start();
    return !this.busy;
  }

  look(pixels, width, height) {
    this.busy = true;
    const copy = this.spare?.byteLength === pixels.byteLength ? this.spare : new ArrayBuffer(pixels.byteLength);
    new Uint8Array(copy).set(pixels);
    this.worker.postMessage({ pixels: copy, width, height, want: this.want }, [copy]);
  }

  stop() {
    this.worker?.terminate();
    [this.worker, this.busy, this.spare, this.old] = [null, true, null, false];
  }
}

let heads = [], light = 1, waiting = false, small = new Uint8Array(0), personSeen = 0;
const people = new Watcher(1, ({ numbers, edges }) => {
  if (!wantsPeople()) return;
  painter.setEdges(numbers[1] ? edges : null, numbers[8], numbers[9]);
  redraw = true;
  core.person(numbers);
  personSeen = performance.now();
});
const faces = new Watcher(2, ({ numbers }) => {
  heads = Array.from({ length: numbers[0] }, (_, i) => numbers.subarray(numbers.length - 13 * (numbers[0] - i)).subarray(0, 13));
  if (numbers[7]) light = numbers[7];
  if (waiting) { waiting = false; painter.show(); fresh = true; }
});

const lyricsOn = () => !!song.lines.length || settings.decor !== 'off';
const wantsFaces = () => settings.hat !== 'off' || settings.glasses !== 'off' || settings.extra !== 'off';
const wantsPeople = () => settings.backdrop !== 'plain' || settings.dim > 0 || (lyricsOn() && (settings.person !== 'front' || settings.effect !== 'off'));

let fresh = false, seenTime = -1;
/** HP diputar atau kualitasnya diganti: letak orang di gambar lama dilupakan. */
function resize(width, height) {
  [canvas.width, canvas.height] = [width, height];
  heads = [];
  painter.gearReady = false;
  painter.setEdges(null);
  core.person(new Float32Array(0));
  layer.redraw();
  tellShape();
  for (const watcher of [faces, people]) watcher.old = !!watcher.worker && watcher.busy;
}
/** Mengambil gambar yang baru, dari kamera atau dari papan edit. */
function takePhoto() {
  if (waiting) return;
  const [face, body] = [wantsFaces(), wantsPeople()];
  if (edit.on) {
    if (isEmpty()) return;
    // Foto yang diam cukup dikenali beberapa kali, sampai hasilnya mantap
    if (compose()) still = 14; else if (still <= 0 || !(face || body)) return;
    // Pekerja yang masih menyiapkan diri atau sibuk belum dihitung
    if (feed(board, board.width, board.height, face, body, false)) still--;
    return;
  }
  if (!stream || video.readyState < 2 || video.currentTime === seenTime) return;
  // HP yang lambat: tampilkan dulu, aksesorinya menyusul sedikit
  if (face && faces.time < 42 && !faces.ready()) return;
  seenTime = video.currentTime;
  near = Math.abs(wanted - near) < 0.01 ? wanted : near + (wanted - near) * 0.35;
  feed(video, video.videoWidth, video.videoHeight, face, body, own.front);
}

/** Kalau ada aksesori, gambarnya tampil bersama hasil pengenalan wajahnya. */
function feed(source, width, height, face, body, mirror) {
  if ((canvas.width !== width || canvas.height !== height) && !film) resize(width, height);
  painter.mirror = mirror;
  [painter.zoom, painter.aim] = edit.on ? [1, [0.5, 0.5]] : [near, inside(aim, near)];
  painter.take(source);
  const askFace = face && faces.ready(), askBody = body && people.ready();
  if (askFace || askBody) {
    const zoom = 360 / Math.min(width, height), [w, h] = [Math.round(width * zoom), Math.round(height * zoom)];
    if (small.length !== w * h * 4) small = new Uint8Array(w * h * 4);
    painter.small(w, h, small);
    if (askFace) faces.look(small, w, h);
    if (askBody) people.look(small, w, h);
  }
  waiting = askFace && faces.time < 42;
  if (!waiting) { painter.show(); fresh = true; }
  if (!face && faces.worker) { faces.stop(); heads = []; }
  if (!body && people.worker) { people.stop(); painter.setEdges(null); core.person(new Float32Array(0)); }
  return askFace === face && askBody === body;
}

// ---------- Lagu dan lirik ----------
export const song = { title: '', artist: '', duration: 0, lines: [], status: 'Idle', playing: false, demo: 0, own: null, id: '', plain: '' };
const players = { spotify: 'com.spotify.music', youtube: 'com.google.android.apps.youtube.music' };
let key = '', searched = 0, lookup = 0, allowed = !phone;

export const canHear = () => allowed;

/** Bertanya ke Android lagu apa yang sedang diputar. */
export function askMusic() {
  if (song.demo || song.own || edit.on) return;
  let state = { allowed: false, sessions: [] };
  try { if (phone) state = JSON.parse(phone.music()); } catch { /* jawabannya rusak: anggap tidak ada lagu */ }
  if (state.allowed !== allowed) { allowed = state.allowed; refreshPanel('music'); }
  const wanted = players[own.source], all = state.sessions.filter(s => s.title && s.app !== 'utakaze.camera' && (!wanted || s.app === wanted));
  const known = s => Object.values(players).includes(s.app);
  const playing = all.sort((a, b) => (b.playing * 2 + known(b)) - (a.playing * 2 + known(a)))[0];
  core.music(playing);
  if (!playing) {
    if (key) { key = ''; setSong({ title: '', artist: '', duration: 0, lines: [], status: 'Idle', playing: false }); }
    return labels();
  }
  const name = [playing.app, playing.title, playing.artist].join('\n');
  const longer = Math.abs(playing.duration - searched) > 1.5 && playing.duration > 0;
  song.playing = playing.playing;
  if (name !== key || longer) {
    if (name !== key) setSong({ title: playing.title, artist: playing.artist, duration: playing.duration, lines: [], status: 'Loading' });
    [key, searched] = [name, playing.duration];
    clearTimeout(lookup);
    // Panjang lagunya sering baru terisi sesaat setelah lagunya berganti
    lookup = setTimeout(() => findLyrics(playing, name), playing.duration > 0 ? 150 : 900);
  }
  labels();
}

export function setSong(values) {
  // Lagu lain dipilih: pemutar koleksinya berhenti
  if ('own' in values && song.own?.player && !values.own?.player) { song.own = null; songs.closePlayer(false); }
  if (values.title !== undefined) values = { plain: '', id: values.title && core.nameSong(values.title, values.artist ?? ''), ...values };
  Object.assign(song, values);
  core.song(song.title ? { title: song.title, artist: song.artist, duration: song.duration, lines: song.lines } : null);
  labels();
}

let calls = 0;
const waitingCalls = new Map();
window.answer = (id, code, body) => { waitingCalls.get(id)?.([code, body]); waitingCalls.delete(id); };
/** Mengambil satu alamat dari LRCLIB. Di aplikasi lewat Java, di browser langsung. */
export const ask = async path => {
  if (phone) return new Promise(done => { const id = ++calls; waitingCalls.set(id, done); typeof path === 'function' ? path(id) : phone.fetch(id, path); });
  try { const reply = await fetch('https://lrclib.net' + path); return [reply.status, await reply.text()]; } catch { return [0, '']; }
};

/** Semua lirik yang sudah ditemukan disimpan, supaya tidak dicari berulang dan tetap ada tanpa internet. */
const placeOf = playing => [playing.title, playing.artist, Math.round(playing.duration)].join('\n');
/** Mencari di LRCLIB. Hasilnya null kalau tidak ada internet. `still` = apakah masih diperlukan. */
async function search(playing, still) {
  const question = { title: playing.title, artist: playing.artist, album: playing.album ?? '', duration: playing.duration, web: playing.app === players.youtube, answers: {} };
  for (let round = 0; round < 8; round++) {
    const reply = core.findLyrics(question);
    if (reply.lyrics) {
      if (reply.lyrics.lines.length) songs.put('found', placeOf(playing), reply.lyrics).catch(() => {});
      return reply.lyrics;
    }
    if (!reply.need) return null;
    const answers = await Promise.all(reply.need.map(async path => [path, await ask(path)]));
    if (!still()) return null;
    for (const [path, [code, body]] of answers) { if (!code) return null; question.answers[path] = [code, body]; }
  }
  return null;
}

let latest = null;
async function findLyrics(playing, name) {
  latest = [playing, name];
  const still = () => name === key, id = core.nameSong(playing.title, playing.artist);
  const mine = await songs.get('lyrics', id);
  if (!still()) return;
  if (mine) {
    const lines = core.timed(mine, playing.duration);
    if (lines.length) return setSong({ lines, status: 'Own', plain: '' });
  }
  const lyrics = await songs.get('found', placeOf(playing)) ?? (still() ? await search(playing, still) : null);
  if (!still()) return;
  if (!lyrics) {
    setSong({ lines: [], status: 'Error' });
    lookup = setTimeout(() => still() && findLyrics(playing, name), 20000);
    return;
  }
  setSong({ lines: lyrics.lines, status: lyrics.status, plain: lyrics.plain ?? '' });
}
/** Untuk koleksi: lirik sebuah lagu diambil dari sekarang. Tanpa lagu: lirik yang tampil dicari ulang. */
export async function findOffline(tune) {
  if (!tune) { clearTimeout(lookup); return latest && latest[1] === key ? findLyrics(...latest) : undefined; }
  return await songs.get('found', placeOf(tune)) ?? search(tune, () => true);
}

/** Lagu dari koleksi mulai atau berhenti diputar. */
export function startOwn(tune) {
  clearTimeout(lookup);
  if (!tune) { playDemo(false); return refreshPanel('library'); }
  key = 'own\n' + tune.file + '\n' + performance.now();
  setSong({ title: tune.title, artist: tune.artist, duration: tune.duration, lines: [], status: 'Loading', playing: false, demo: 0, own: { player: true } });
  findLyrics({ app: '', ...tune }, key).then(() => { refreshPanel('library'); refreshPanel('tap'); });
}

export function playDemo(on) {
  key = '';
  if (on) { setSong({ ...core.demoSong(), own: null, status: 'Synced', playing: true, demo: performance.now() - 6000 }); } else { setSong({ title: '', artist: '', duration: 0, lines: [], status: 'Idle', playing: false, demo: 0, own: null }); askMusic(); }
}

// ---------- Lagu yang dipilih sendiri ----------
// iPhone tidak memberi tahu halaman web lagu apa yang sedang diputar. Jadi lagunya dicari di LRCLIB,
// dan waktunya dicocokkan dengan mengetuk baris yang sedang dinyanyikan.
export async function searchSongs(words) {
  const [code, body] = await ask('/api/search?q=' + encodeURIComponent(words));
  if (code !== 200) return null;
  try { return JSON.parse(body).filter(record => record.syncedLyrics).slice(0, 15); } catch { return null; }
}
export function chooseSong(record) {
  const playing = { app: '', title: record.trackName, artist: record.artistName, album: record.albumName ?? '', duration: record.duration };
  key = 'own\n' + record.id;
  setSong({ title: playing.title, artist: playing.artist, duration: playing.duration, lines: [], status: 'Loading', playing: false, demo: 0, own: { since: 0, at: 0 } });
  return findLyrics(playing, key);
}
/** Lagunya sekarang berada di detik `at`. */
export function startSong(at, end = at) {
  // Di video, liriknya menempel pada waktu videonya. Di foto, barisnya diam dan tampil utuh.
  song.own = edit.on ? (isMovie() ? { shift: at - clock(), at } : { still: true, at: end, line: at }) : { since: performance.now() - at * 1000, at };
  song.playing = true;
  labels();
}
export function pauseSong() {
  song.own.at = songPosition();
  song.playing = false;
  labels();
}
export const songPlace = () => songPosition();

/** Font dari HP untuk huruf yang tidak ada di font utama, misalnya Korea. Diambil sekali saja. */
const givenFonts = {}, brokenFonts = new Set();
async function lookForFont() {
  const letter = core.raw.missing_letter();
  if (!letter) return;
  const kind = letter >= 0x2e80 && letter < 0xfb00 || letter >= 0x1100 && letter < 0x1200 || letter >= 0xff00 && letter < 0x20000 ? 1 : letter < 0x590 || letter >= 0x1e00 && letter < 0x2100 ? 0 : 2;
  // Di web hanya ada empat font tambahan, masing-masing diunduh saat diperlukan
  const hangul = letter >= 0x1100 && letter < 0x1200 || letter >= 0xac00 && letter < 0xd7b0;
  const japanese = song.lines.some(line => /[\u3040-\u30ff]/.test(line.text));
  const slot = !phone && (hangul || kind === 2) ? 2 : kind;
  const name = phone ? 'font/' + (kind === 2 ? letter : ['latin', 'cjk'][kind]) : 'font/' + (hangul ? 'kr' : kind === 1 ? (japanese ? 'jp' : 'sc') : letter >= 0xe00 && letter < 0xe80 ? 'th' : 'none') + '.ttf';
  if (name.includes('none') || givenFonts[slot] === name || brokenFonts.has(name)) return;
  givenFonts[slot] = name;
  const reply = await fetch(name).catch(() => null);
  if (reply?.ok) core.font(slot, new Uint8Array(await reply.arrayBuffer())); else { brokenFonts.add(name); givenFonts[slot] = ''; }
}

// ---------- Setiap gambar ----------
let last = performance.now(), slow = 0, asked = 0, compare = 1;
const wake = new Set();
function frame(now) {
  requestAnimationFrame(frame);
  if (document.hidden) return;
  takePhoto();
  if (now - asked > 700) { asked = now; askMusic(); lookForFont(); songs.bringBook(); }
  if (edit.on) {
    showReel();
    if (isOver()) { if (film) stopFilm(); else play(false); }
    // Foto yang diam tidak perlu digambar terus
    if (!fresh && !redraw && !song.playing) return;
  }
  // Kamera memberi 30 gambar per detik. Liriknya bergerak bersama gambarnya, jadi tidak perlu lebih.
  if (!fresh && now - last < (stream ? 42 : 31)) return;
  watchSpeed(now);
  render(now, Math.min((now - last) / 1000, 0.1));
  last = now;
}

const songPosition = () => song.own?.player ? songs.place() : song.own?.still ? song.own.at : song.own && 'shift' in song.own ? clock() + song.own.shift : song.own ? (song.playing ? (performance.now() - song.own.since) / 1000 : song.own.at) : song.demo ? ((performance.now() - song.demo) / 1000) % song.duration : core.raw.position(Date.now());

function render(now, delta, bare = false) {
  redraw = false;
  layer.update();
  if (fresh || !painter.gearReady) painter.dress(wantsFaces() ? heads : [], light);
  fresh = false;
  if (!stream && !edit.on) return;
  // Saat melihat gambar aslinya, kameranya juga diam
  songs.feelBeat(now / 1000);
  const shot = compare === 1 && core.camera(now / 1000, delta, songPosition() + songs.shift(), song.playing);
  painter.begin(shot);
  painter.picture(compare, bare);
  // Lirik dihitung prosesor. Di Full HD sedikit lebih kecil, karena matanya tidak bisa membedakan.
  const zoom = Math.min(1, 810 / Math.min(canvas.width, canvas.height));
  const [width, height] = [canvas.width, canvas.height].map(v => Math.round(v * zoom));
  painter.startPieces(width, height);
  layer.startWords();
  core.onPiece = (pixels, x, y, w, h, flags) => {
    const move = edit.on && !(flags & 2) ? layer.lyric : null;
    if (move) layer.addWords(x / width, y / height, (x + w) / width, (y + h) / height);
    painter.piece(pixels, x, y, w, h, flags & 1, move);
  };
  core.raw.draw(now / 1000, delta, songPosition() + songs.shift(), song.playing, width, height);
  core.onPiece = null;
  if (shot) painter.finish(shot, !bare);
  layer.endWords();
}

/** HP yang tidak sanggup Full HD dipindahkan ke HD, sekali saja. */
function watchSpeed(now) {
  const long = now - last > 55 && now - last < 1000;
  slow = Math.max(0, slow + (long ? 1 : -0.6));
  if (slow > 60 && own.full && !film && stream && !read('kept')) {
    slow = 0;
    keep('kept', true);
    changeOwn({ full: false });
    openCamera();
    tell(t('Kualitas diubah ke HD supaya gambarnya lancar', 'Quality changed to HD to keep the picture smooth'));
  }
}

// ---------- Foto dan video ----------
let film = null, counting = 0;
export const isFilming = () => !!film;

// ---------- Hasil di iPhone dan browser ----------
/** Safari hanya mau menyimpan ke Foto lewat tombol Bagikan, jadi hasilnya ditampilkan dulu. */
let made = null;
function showResult(file) {
  const page = $('result'), movie = file.type.startsWith('video'), address = URL.createObjectURL(file);
  const canShare = !!navigator.canShare?.({ files: [file] });
  page.innerHTML = '';
  const add = (parent, tag, values) => { const item = Object.assign(document.createElement(tag), values); parent.append(item); return item; };
  add(page, movie ? 'video' : 'img', movie ? { src: address, controls: true, playsInline: true, loop: true } : { src: address, alt: '' });
  add(page, 'p', { textContent: canShare ? (movie ? t('Tekan Simpan, lalu pilih "Simpan Video".', 'Press Save, then choose "Save Video".') : t('Tekan Simpan, lalu pilih "Simpan Gambar".', 'Press Save, then choose "Save Image".')) : '' });
  const row = add(page, 'div', {}), close = () => { page.hidden = true; page.innerHTML = ''; URL.revokeObjectURL(address); };
  const download = () => add(document.body, 'a', { href: address, download: file.name, hidden: true }).click();
  add(row, 'button', { className: 'quiet', textContent: t('Tutup', 'Close'), onclick: close });
  add(row, 'button', { className: 'wide', textContent: t('Simpan', 'Save'), onclick: async () => {
    if (!canShare) return download();
    try { await navigator.share({ files: [file] }); close(); } catch (error) { if (error.name !== 'AbortError') download(); }
  } });
  page.hidden = false;
}

/** Menyimpan sedikit demi sedikit, supaya video panjang tidak memenuhi memori. */
class File {
  constructor(name, type) {
    [this.name, this.type, this.parts, this.queue] = [name, type, [], Promise.resolve()];
    this.id = phone ? phone.open(name, type) : 0;
    this.good = !phone || this.id > 0;
  }

  write(blob) {
    this.queue = this.queue.then(async () => {
      if (!this.good) return;
      if (!phone) return this.parts.push(blob);
      const bytes = new Uint8Array(await blob.arrayBuffer());
      for (let i = 0; i < bytes.length && this.good; i += 393216) {
        const part = bytes.subarray(i, i + 393216);
        let text = '';
        for (let k = 0; k < part.length; k += 8192) text += String.fromCharCode.apply(null, part.subarray(k, k + 8192));
        this.good = phone.write(this.id, btoa(text));
      }
    });
  }

  async close(cancelled) {
    await this.queue;
    if (phone) return phone.close(this.id, this.good) && this.good;
    if (cancelled) return false;
    showResult(made = new window.File(this.parts, this.name, { type: this.type }));
    return true;
  }
}

const stamp = () => { const d = new Date(), two = v => String(v).padStart(2, '0'); return `Utakaze ${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}.${two(d.getMinutes())}.${two(d.getSeconds())}`; };
const FULL = () => t('Tidak bisa disimpan. Periksa ruang kosong di HP.', 'Could not be saved. Check the free space on your phone.');

const report = (good, text) => { if (!good) tell(FULL()); else if (phone) tell(text); };

async function takePicture() {
  render(performance.now(), 0.001);
  if (!edit.on) thumb();
  $('flash').className = '';
  requestAnimationFrame(() => $('flash').className = 'on');
  phone?.click();
  const blob = await new Promise(done => canvas.toBlob(done, 'image/jpeg', 0.95));
  const file = new File(stamp() + '.jpg', 'image/jpeg');
  file.write(blob);
  report(await file.close(), t('Foto tersimpan di Galeri', 'Photo saved to your gallery'));
}

// H.264 bisa diputar di semua galeri, jadi dicoba lebih dulu
const KINDS = ['video/mp4;codecs=avc1.640028,mp4a.40.2', 'video/mp4;codecs=avc1.42E028,mp4a.40.2', 'video/mp4;codecs=avc1.42E01F,mp4a.40.2', 'video/mp4;codecs=avc1.42E01F,opus', 'video/webm;codecs=h264,opus', 'video/webm;codecs=vp8,opus', 'video/webm'];
async function startFilm() {
  // Ukuran video tidak bisa berubah di tengah jalan, jadi arah layarnya ditahan
  phone?.turn('hold');
  await (edit.on ? recordEdit() : record());
  if (!film) phone?.turn(own.turn);
}

/** Menyimpan video yang diedit: diputar sekali dari awal sampai akhir sambil direkam. */
async function recordEdit() {
  await play(false);
  await seek(edit.start);
  compose();
  await record(soundTracks());
  if (film) await play(true);
}

async function record(sound) {
  if (!sound && own.voice === 'song' && songs.canMix()) sound = songs.soundOfSong();
  let voice = sound && new MediaStream(sound);
  if (!sound && own.voice) {
    // Tanpa penghilang gema, supaya lagu dari pengeras suara ikut terekam dengan jelas
    try { voice = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false } }); } catch { tell(t('Mikrofon tidak diizinkan, jadi videonya tanpa suara', 'The microphone is not allowed, so the video has no sound')); }
  }
  const tracks = [...canvas.captureStream(30).getVideoTracks(), ...voice?.getAudioTracks() ?? []];
  const type = KINDS.find(kind => MediaRecorder.isTypeSupported(kind));
  let recorder;
  try {
    recorder = new MediaRecorder(new MediaStream(tracks), { mimeType: type, videoBitsPerSecond: own.full ? 14e6 : 8e6, audioBitsPerSecond: 192000 });
  } catch {
    voice?.getTracks().forEach(track => track.stop());
    return tell(t('HP ini tidak bisa merekam video dari aplikasi', 'This phone cannot record video from the app'));
  }
  const plain = recorder.mimeType.split(';')[0] || 'video/webm';
  const file = new File(stamp() + (plain === 'video/mp4' ? '.mp4' : '.webm'), plain);
  if (!file.good) { voice?.getTracks().forEach(track => track.stop()); return tell(FULL()); }
  film = { recorder, since: performance.now(), good: true };
  recorder.ondataavailable = ({ data }) => { if (data.size) file.write(data); if (!file.good) stopFilm(); };
  recorder.onerror = () => stopFilm();
  recorder.onstop = async () => {
    tracks.forEach(track => track.stop());
    const { good } = film;
    film = null;
    if (edit.on) play(false);
    if (!good) file.good = false;
    phone?.turn(own.turn);
    labels();
    showUpdate();
    if (phone) tell(t('Menyimpan video', 'Saving the video'));
    if (!good) return file.close(true);
    report(await file.close(), t('Video tersimpan di Galeri', 'Video saved to your gallery'));
  };
  // Di aplikasi Android videonya ditulis sedikit demi sedikit. Di iPhone satu berkas utuh lebih mudah dibaca aplikasi Foto.
  phone ? recorder.start(1000) : recorder.start();
  labels();
  showUpdate();
  tick();
}

export function stopFilm() {
  if (film?.recorder.state === 'recording') { if (!edit.on) thumb(); film.recorder.stop(); }
}

function tick() {
  $('clock').hidden = !film;
  if (!film) return;
  const time = Math.floor((performance.now() - film.since) / 1000);
  if (edit.on) $('clock').textContent = Math.round(Math.max(0, Math.min(1, (clock() - edit.start) / (edit.end - edit.start))) * 100) + '%';
  else $('clock').textContent = `${Math.floor(time / 60)}:${String(time % 60).padStart(2, '0')}`;
  setTimeout(tick, 250);
}

/** Gambar kecil dari hasil terakhir di tombol kiri bawah. */
function thumb() {
  render(performance.now(), 0.001);
  const little = Object.assign(document.createElement('canvas'), { width: 96, height: 96 }), side = Math.min(canvas.width, canvas.height);
  little.getContext('2d').drawImage(canvas, (canvas.width - side) / 2, (canvas.height - side) / 3, side, side, 0, 0, 96, 96);
  $('last').style.backgroundImage = `url(${little.toDataURL('image/jpeg', 0.8)})`;
}

const pause = seconds => new Promise(done => setTimeout(done, seconds * 1000));
/** Hitung mundur di layar. Hasilnya salah kalau dibatalkan. */
async function countdown(seconds) {
  const turn = counting = Date.now();
  for (let left = seconds; left > 0; left--) {
    $('count').textContent = left;
    await pause(1);
    if (counting !== turn) return false;
  }
  $('count').textContent = '';
  return true;
}

async function shoot() {
  if (film) return stopFilm();
  if (counting) { counting = 0; $('count').textContent = ''; return; }
  if (!stream || stream.getVideoTracks()[0].readyState === 'ended') return openCamera();
  if (!await countdown(own.timer)) return;
  if (!own.movie && own.collage !== 'off') return shootCollage();
  counting = 0;
  await (own.movie ? startFilm() : takePicture());
}

/** Beberapa foto bergantian, lalu langsung disusun di mode edit. */
async function shootCollage() {
  const count = menu.collage.find(([key]) => key === own.collage)[2].length, shots = [];
  phone?.turn('hold');
  while (shots.length < count) {
    if (shots.length && !await countdown(Math.max(3, own.timer))) return phone?.turn(own.turn);
    render(performance.now(), 0.001, true);
    const shot = Object.assign(document.createElement('canvas'), { width: canvas.width, height: canvas.height });
    shot.getContext('2d').drawImage(canvas, 0, 0);
    shots.push(shot);
    $('flash').className = '';
    requestAnimationFrame(() => $('flash').className = 'on');
    phone?.click();
    if (shots.length < count) tell(`${shots.length} / ${count}`);
  }
  counting = 0;
  phone?.turn(own.turn);
  const look = { frame: settings.frame, tone: settings.tone }, items = layer.items.map(item => ({ ...item }));
  startEdit();
  addShots(shots, own.collage);
  layer.setItems(items);
  change(look);
  writeAll();
}

// ---------- Mode edit ----------
const LOOK = ['filter', 'filterAmount', ...['exposure', 'contrast', 'highlights', 'shadows', 'warmth', 'tint', 'saturation', 'vignette', 'shadowHue', 'shadowColor', 'middleHue', 'middleColor', 'lightHue', 'lightColor'], 'backdrop', 'blur', 'dim', 'hat', 'glasses', 'extra', 'frame', 'tone', 'scraps'];
let before = null, target = 0, origin = 'camera';

export function startEdit() {
  if (edit.on) return;
  before = { look: Object.fromEntries(LOOK.map(name => [name, settings[name]])), items: layer.items };
  keep('settings', settings);
  edit.on = true;
  origin = isHome() ? 'home' : 'camera';
  hideHome();
  closeCamera();
  if (current) select(current);
  core.raw.place_lyrics(true);
  Object.assign(layer.lyric, { x: 0.5, y: 0.78, size: 1, turn: 0 });
  key = '';
  setSong({ title: '', artist: '', duration: 0, lines: [], status: 'Idle', playing: false, demo: 0, own: null });
  core.music(null);
  // Fotonya mulai dari keadaan asli, bukan memakai filter kamera
  change(Object.fromEntries(LOOK.map(name => [name, menu.settings[name]])));
  layer.setItems([]);
  writeAll();
}
export function leaveEdit() {
  if (film) return cancelFilm();
  play(false);
  clear();
  edit.on = false;
  core.raw.place_lyrics(false);
  canvas.style.visibility = '';
  if (current) select(current);
  setSong({ title: '', artist: '', duration: 0, lines: [], status: 'Idle', playing: false, demo: 0, own: null });
  change(before.look);
  layer.setItems(before.items);
  writeAll();
  askMusic();
  if (origin === 'home') showHome(); else openCamera();
}
/** Tombol hapus di kotak lirik. */
export function dropLyrics() { playDemo(false); touchLayer(); refreshPanel(current); }
function cancelFilm() { film.good = false; stopFilm(); }

/** Membuka galeri. `at` = tempat di kolase yang akan diisi. */
export function pickFiles(at = 0, many = true) {
  target = at;
  $('files').multiple = many;
  $('files').value = '';
  $('files').click();
}
$('files').onchange = async () => {
  const files = [...$('files').files].slice(0, 9);
  if (!files.length) return;
  tell(t('Membuka', 'Opening'));
  const failed = await addFiles(files, target);
  if (failed) tell(t('Sebagian berkas tidak bisa dibuka di HP ini', 'Some files could not be opened on this phone'));
  still = 14;
  writeAll();
  refreshPanel(current);
};

function showReel() {
  const movie = isMovie(), reel = $('reel');
  $('pick').hidden = !isEmpty();
  canvas.style.visibility = isEmpty() ? 'hidden' : '';
  reel.hidden = !movie || !!film;
  if (!movie) return;
  const [button, slider, text] = reel.children, state = edit.playing ? 'M8 5v14M16 5v14' : 'M8 5l11 7-11 7z';
  if (button.dataset.state !== state) { button.dataset.state = state; button.innerHTML = `<svg viewBox="0 0 24 24"><path d="${state}"/></svg>`; button.setAttribute('aria-label', edit.playing ? t('Jeda', 'Pause') : t('Putar', 'Play')); }
  if (document.activeElement !== slider || edit.playing) { const place = (clock() - edit.start) / (edit.end - edit.start) * 1000; slider.value = place; slider.style.setProperty('--long', Math.max(0, Math.min(100, place / 10)) + '%'); }
  const time = seconds => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, '0')}`;
  text.textContent = `${time(Math.max(0, clock() - edit.start))} / ${time(edit.end - edit.start)}`;
}
$('reel').children[0].onclick = () => play(!edit.playing);
$('reel').children[1].oninput = event => { if (edit.playing) play(false); event.target.style.setProperty('--long', event.target.value / 10 + '%'); seek(edit.start + event.target.value / 1000 * (edit.end - edit.start)); };
$('pick').onclick = () => pickFiles(0);

// ---------- Tombol dan tulisan ----------
let toastTime = 0;
export function tell(text) {
  $('toast').innerHTML = '<span></span>';
  $('toast').firstChild.textContent = text;
  $('toast').className = 'on';
  clearTimeout(toastTime);
  toastTime = setTimeout(() => $('toast').className = '', 2600);
}

const TABS = {
  saved: ['Favorit', 'Favorites', () => false],
  crop: ['Potong', 'Crop', () => edit.ratio > 0, true],
  collage: ['Kolase', 'Collage', () => (edit.on ? edit.collage : own.collage) !== 'off', true],
  move: ['Gerakan', 'Moves', () => settings.cameraMove !== 'off'],
  filter: ['Filter', 'Filter', () => settings.filter !== 'off'],
  light: ['Cahaya', 'Light', () => LIGHT.some(name => settings[name])],
  grade: ['Warna', 'Color', () => settings.shadowColor + settings.middleColor + settings.lightColor > 0],
  back: ['Latar', 'Backdrop', () => settings.backdrop !== 'plain' || settings.dim > 0],
  gear: ['Aksesori', 'Wear', () => wantsFaces()],
  frame: ['Bingkai', 'Frame', () => settings.frame !== 'off'],
  sticker: ['Stiker', 'Stickers', () => layer.items.length > 0],
  lyrics: ['Lirik', 'Lyrics', () => false],
};
/** Kolase paling depan di mode edit, dan paling belakang di kamera. */
const tabs = () => edit.on ? Object.keys(TABS).filter(name => name !== 'saved') : [...Object.keys(TABS).filter(name => !TABS[name][3]), 'collage'];
export const LIGHT = ['exposure', 'contrast', 'highlights', 'shadows', 'warmth', 'tint', 'saturation', 'vignette'];

/** Mengecilkan aplikasi menjadi jendela kecil yang tetap di atas aplikasi lain. */
export function floatNow() {
  if (!phone.shrink()) tell(t('Izinkan "Gambar dalam gambar" untuk Utakaze di pengaturan HP', 'Allow "Picture-in-picture" for Utakaze in the phone settings'));
}
/** Dipanggil Android saat jendelanya menjadi kecil, atau kembali besar. */
let floating = false;
window.floating = on => {
  floating = on;
  if (on && current) select(current);
  if (on) layer.choose(null);
  document.body.classList.toggle('floating', on);
  if (!on && !edit.on && !document.hidden && stream?.getVideoTracks()[0].readyState === 'ended') openCamera();
};

let current = '';
export function select(name) {
  current = current === name ? '' : name;
  openPanel(current);
  $('scrim').hidden = !current || !isHome();
  markTabs();
}
/** Di mode edit pilihannya dikelompokkan, supaya semuanya terlihat tanpa digeser. */
export const GROUPS = {
  crop: ['Potong', 'Crop', ['crop'], 'M7 3v14h14M3 7h14v14'],
  collage: ['Kolase', 'Collage', ['collage'], 'M4 4h16v16H4zM12 4v16M12 12h8'],
  look: ['Warna', 'Color', ['filter', 'light', 'grade', 'move'], 'M12 3.500c-3.500 4.200-6 7-6 10.200a6 6 0 0 0 12 0c0-3.200-2.500-6-6-10.200zM12 16.700a3 3 0 0 1-3-3'],
  person: ['Aksesori', 'Wear', ['gear', 'back'], 'M4 17c0-1 1-1.500 2.500-1.500M20 17c0-1-1-1.500-2.500-1.500M4 17c0 1.700 3.600 2.500 8 2.500s8-.8 8-2.500M6.500 16v-4.500a5.500 5.500 0 0 1 11 0V16c-3 1.200-8 1.200-11 0z'],
  extra: ['Hiasan', 'Decorate', ['sticker', 'text', 'frame'], 'M12 4l2.300 5 5.200.6-3.900 3.600 1.100 5.300-4.700-2.700-4.700 2.700 1.100-5.300L4.500 9.600 9.700 9z'],
  words: ['Lirik', 'Lyrics', ['music', 'lyrics'], 'M9 17.500V6l10-2v11.500M9 17.500a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0zM19 15.500a2.500 2.500 0 1 1-5 0 2.500 2.500 0 0 1 5 0z'],
};
export const PAGE_NAMES = { move: ['Gerakan', 'Moves'], filter: ['Filter', 'Filter'], light: ['Cahaya', 'Light'], grade: ['Color grading', 'Color grading'], gear: ['Aksesori', 'Accessories'], back: ['Latar', 'Backdrop'], sticker: ['Stiker', 'Stickers'], text: ['Teks', 'Text'], frame: ['Bingkai', 'Frame'], music: ['Lagu', 'Song'], library: ['Koleksi', 'Library'], lyrics: ['Gaya dan letak', 'Style and place'] };
const lastPage = {};
export const groupOf = page => Object.values(GROUPS).find(group => group[2].includes(page));
function editTabs() {
  for (const [name, [id, en, pages, icon]] of Object.entries(GROUPS)) {
    const button = Object.assign(document.createElement('button'), { innerHTML: `<svg viewBox="0 0 24 24"><path d="${icon}"/></svg>`, onclick: () => pages.includes(current) ? select(current) : select(lastPage[name] ?? pages[0]) });
    button.append(t(id, en));
    button.dataset.group = name;
    $('tabs').append(button);
  }
}
/** Pindah ke halaman lain di kelompok yang sama. */
export function turnTo(page) {
  current = page;
  openPanel(page);
  markTabs();
}
const used = page => page === 'music' ? !!song.lines.length : page === 'text' ? layer.items.some(item => item.text) : page === 'sticker' ? layer.items.some(item => item.key) : page === 'lyrics' ? false : !!TABS[page]?.[2]();
function markTabs() {
  for (const button of document.querySelectorAll('#tabs [data-group]')) {
    const [,, pages] = GROUPS[button.dataset.group];
    if (pages.includes(current)) lastPage[button.dataset.group] = current;
    button.setAttribute('aria-expanded', pages.includes(current));
    button.classList.toggle('used', pages.some(used));
  }
  for (const [name, [,, filled]] of Object.entries(TABS)) {
    const button = document.querySelector(`#tabs [data-name=${name}]`);
    button?.setAttribute('aria-expanded', current === name);
    button?.classList.toggle('used', filled());
  }
}

const STATUS = {
  Idle: () => !phone || edit.on ? t('Ketuk untuk memilih lagu', 'Tap to choose a song') : allowed ? t('Putar lagu di Spotify atau YouTube Music', 'Play a song on Spotify or YouTube Music') : t('Ketuk untuk menghubungkan musik', 'Tap to connect your music'),
  Loading: () => t('Mencari lirik', 'Looking for lyrics'),
  Synced: () => song.own && !song.own.player && !song.playing ? t('Ketuk untuk mencocokkan waktunya', 'Tap to match the timing') : song.artist, Near: () => song.own && !song.own.player && !song.playing ? t('Ketuk untuk mencocokkan waktunya', 'Tap to match the timing') : song.artist,
  Own: () => song.artist || t('Lirik Anda sendiri', 'Your own lyrics'),
  Plain: () => t('Lirik lagu ini belum ada waktunya', 'These lyrics have no timing yet'),
  Instrumental: () => t('Instrumental', 'Instrumental'),
  Missing: () => t('Lirik belum ditemukan', 'No lyrics found'),
  Error: () => t('Tidak ada internet. Dicoba lagi sebentar lagi', 'No internet. Trying again soon'),
};
export function labels() {
  const write = (id, text) => { if ($(id).textContent !== text) $(id).textContent = text; };
  write('title', song.demo ? t('Lagu contoh', 'Sample song') : song.title || t('Belum ada lagu', 'No song yet'));
  write('status', STATUS[song.status]?.() ?? '');
  $('timer').dataset.time = own.timer ? own.timer + t(' dtk', 's') : '';
  $('shutter').className = (own.movie ? 'video' : '') + (film ? ' recording' : '');
  $('kind').style.visibility = $('flip').style.visibility = film ? 'hidden' : '';
  document.querySelectorAll('#kind button').forEach((b, i) => b.setAttribute('aria-checked', i > 0 && (i === 2) === own.movie));
  $('keep').children[1].textContent = film ? t('Batal', 'Cancel') : t('Simpan', 'Save');
}

export function writeAll() {
  document.documentElement.lang = settings.language;
  $('tabs').innerHTML = $('kind').innerHTML = '';
  if (edit.on) editTabs(); else for (const name of tabs()) {
    const [id, en] = TABS[name];
    const button = Object.assign(document.createElement('button'), { textContent: t(id, en), onclick: () => select(name) });
    button.dataset.name = name;
    $('tabs').append(button);
  }
  document.body.classList.toggle('editing', edit.on);
  document.body.classList.toggle('movie', edit.on && isMovie());
  $('float').hidden = !phone?.canFloat();
  tellShape();
  $('controls').hidden = edit.on;
  $('keep').hidden = !edit.on;
  $('pick').hidden = !edit.on || !isEmpty();
  $('reel').hidden = true;
  showUpdate();
  $('pick').textContent = t('Pilih foto atau video', 'Choose photos or videos');
  const [back, save, swap] = $('keep').children;
  back.setAttribute('aria-label', t('Kembali ke kamera', 'Back to the camera'));
  swap.setAttribute('aria-label', t('Pilih foto lain', 'Choose other photos'));
  save.disabled = isEmpty();
  $('kind').append(Object.assign(document.createElement('button'), { textContent: t('Edit', 'Edit'), onclick: () => { if (film || counting) return; startEdit(); pickFiles(0); } }));
  [[t('Foto', 'Photo'), false], [t('Video', 'Video'), true]].forEach(([text, movie]) => {
    const button = Object.assign(document.createElement('button'), { textContent: text, onclick: () => changeOwn({ movie }) });
    button.setAttribute('role', 'radio');
    $('kind').append(button);
  });
  for (const [id, text] of [['menu', t('Menu utama', 'Main menu')], ['timer', t('Hitung mundur', 'Countdown')], ['more', t('Pengaturan', 'Settings')], ['zoom', t('Zoom kamera', 'Camera zoom')], ['float', t('Tampilkan di atas aplikasi lain', 'Show on top of other apps')], ['last', t('Buka Galeri', 'Open the gallery')], ['flip', t('Ganti kamera', 'Switch camera')], ['shutter', t('Ambil', 'Capture')]]) $(id).setAttribute('aria-label', text);
  drawHome();
  labels();
  markTabs();
}

$('shutter').onclick = shoot;
$('flip').onclick = () => { if (!film) { zoomTo(1); changeOwn({ front: !own.front }); openCamera(); } };
$('timer').onclick = () => changeOwn({ timer: { 0: 3, 3: 10, 10: 0 }[own.timer] });
$('zoom').onclick = () => zoomTo(wanted < 1.9 ? 2 : wanted < 2.9 ? 3 : 1);
$('float').onclick = floatNow;
$('menu').onclick = () => { if (!film) showHome(); };
$('scrim').onclick = () => { if (current) select(current); };
$('music').onclick = () => select(song.own?.player ? 'library' : 'music');
$('more').onclick = () => select('more');
$('last').onclick = () => { if (phone) phone.gallery(); else if (made) showResult(made); };
{
  const [back, save, swap] = $('keep').children;
  back.onclick = leaveEdit;
  save.onclick = () => { if (film) return cancelFilm(); if (current) select(current); layer.choose(null); if (isMovie()) startFilm(); else if (!isEmpty()) takePicture(); };
  swap.onclick = () => { if (!film) pickFiles(0); };
}
// Tahan gambarnya untuk melihat aslinya, ketuk untuk menutup panel, geser untuk mengganti filter
listen({
  compare(on) { [compare, redraw] = [on ? -1 : 1, true]; },
  tap(cell) {
    if (edit.on && cell >= 0 && !edit.cells[cell] && !isEmpty()) return pickFiles(cell);
    if (edit.on && cell >= 0 && edit.cells[cell] && !current && edit.collage !== 'off') { edit.chosen = cell; return select('collage'); }
    if (edit.on && cell >= 0 && edit.collage !== 'off' && current === 'collage') { edit.chosen = cell; return refreshPanel('collage'); }
    if (current) select(current);
  },
  zoom(times, dx, dy) { zoomTo(wanted * times, dx, dy); },
  swipe(way) {
    const all = menu.filter, at = all.findIndex(([name]) => name === settings.filter), next = all[(at + way + all.length) % all.length];
    change({ filter: next[0] });
    tell(next[1][settings.language === 'en' ? 1 : 0]);
    refreshPanel('filter');
  },
  settled: saveItems,
});
/** Stiker di kamera diingat. Di mode edit hanya untuk foto itu. */
export function saveItems() {
  markTabs();
  if (!edit.on) { own.items = layer.items; keep('own', own); }
}
document.addEventListener('visibilitychange', () => {
  if (document.hidden) {
    if (edit.on) play(false);
    stopFilm();
    closeCamera();
  } else { askMusic(); openCamera(); }
});
/** Kameranya ikut berputar bersama layar. Kalau di HP tertentu tidak, kameranya dibuka ulang. */
let turning = 0;
matchMedia('(orientation: landscape)').addEventListener('change', ({ matches }) => {
  refreshPanel(current);
  layer.showBox();
  clearTimeout(turning);
  turning = setTimeout(() => { if (stream && !film && !floating && video.videoWidth > video.videoHeight !== matches) openCamera(); }, 900);
});
/** Tombol kembali di HP: menutup panel dulu. Benar kalau ada yang ditutup. */
window.goBack = () => {
  if (isTouring()) { endTour(); return true; }
  if (!$('result').hidden) { $('result').hidden = true; return true; }
  if (film) { edit.on ? cancelFilm() : stopFilm(); return true; }
  if (current) { select(current); return true; }
  if (edit.on) { leaveEdit(); return true; }
  if (!isHome()) { showHome(); return true; }
  return false;
};
window.utakaze = { songs, showHome, hideHome, openCamera, edit, layer, zoomTo, get near() { return near; }, addFiles, startEdit, leaveEdit, isMovie, settings, own, song, change, select, render, painter, core, get heads() { return heads; }, get filming() { return !!film; }, faces, people };

window.started = true;
phone?.turn(own.turn);
layer.setItems(own.items);
change();
startHome();
if (location.hash === '#edit') startEdit();
writeAll();
askMusic();
addEventListener('resize', layer.showBox);
new ResizeObserver(layer.showBox).observe(canvas);
openCamera();
requestAnimationFrame(frame);
startUpdates();
// Lirik lama dulu disimpan di tempat yang sempit
Object.keys(localStorage).filter(name => name.startsWith('lyrics:')).forEach(name => localStorage.removeItem(name));
setTimeout(songs.fetchLyrics, 8000);

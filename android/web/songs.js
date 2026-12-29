// Koleksi lagu milik pengguna: berkasnya disimpan di HP ini, jadi bisa diputar tanpa internet.
// Juga lirik buatan sendiri, geseran waktu setiap lagu, dan setelan favorit.
import { keep, read } from './core.js';
import { core, findOffline, labels, own, phone, settings, song, startOwn, tell, t } from './app.js';
import { refreshPanel } from './panel.js';

// ---------- Penyimpanan ----------
const STORES = ['files', 'memo', 'lyrics', 'found'];
const opened = new Promise((done, fail) => {
  const asked = indexedDB.open('utakaze', 1);
  asked.onupgradeneeded = () => STORES.forEach(name => asked.result.createObjectStore(name));
  asked.onsuccess = () => done(asked.result);
  asked.onerror = () => fail(asked.error);
});
opened.catch(() => {}); // Mode penyamaran di sebagian browser tidak punya penyimpanan
async function work(store, write, order) {
  const base = await opened;
  return new Promise((done, fail) => {
    const job = base.transaction(store, write ? 'readwrite' : 'readonly'), answer = order(job.objectStore(store));
    job.oncomplete = () => done(answer.result);
    job.onerror = job.onabort = () => fail(job.error);
  });
}
export const get = (store, key) => work(store, false, all => all.get(key)).catch(() => undefined);
export const put = (store, key, value) => work(store, true, all => all.put(value, key));
export const drop = (store, key) => work(store, true, all => all.delete(key)).catch(() => {});

export let library = { songs: [], lists: [] };
get('memo', 'library').then(saved => { if (saved) { library = saved; refreshPanel('library'); } });
async function saveLibrary() {
  library.songs.sort((a, b) => a.title.localeCompare(b.title) || a.artist.localeCompare(b.artist));
  await put('memo', 'library', library);
}
/** Isi satu playlist, atau semua lagu kalau `list` kosong. Lagu yang belum dimiliki tidak punya `file`. */
export const songsOf = list => list === null ? library.songs : core.openList(library, list);

// ---------- Menambah lagu, playlist, dan lirik ----------
const KINDS = { mp3: 'audio/mpeg', m4a: 'audio/mp4', aac: 'audio/aac', flac: 'audio/flac', wav: 'audio/wav', ogg: 'audio/ogg', opus: 'audio/ogg' };
const ending = name => name.split('.').pop().toLowerCase();
const plainName = name => name.replace(/\.[^.]*$/, '').trim().toLowerCase();

export async function textOf(file) {
  const bytes = new Uint8Array(await file.arrayBuffer());
  return new TextDecoder(bytes[0] === 0xff && bytes[1] === 0xfe ? 'utf-16le' : 'utf-8').decode(bytes);
}

export async function addSongs(files) {
  const groups = { songs: [], lyrics: [], lists: [], other: [] };
  for (const file of files) {
    const kind = ending(file.name);
    (KINDS[kind] || file.type.startsWith('audio/') ? groups.songs : kind === 'lrc' ? groups.lyrics : ['json', 'csv', 'txt', 'm3u', 'm3u8'].includes(kind) ? groups.lists : groups.other).push(file);
  }
  navigator.storage?.persist?.().catch(() => {}); // Supaya tidak dihapus saat ruangnya menipis
  const ids = new Map();
  let [added, full] = [0, false];
  for (const [i, file] of groups.songs.entries()) {
    if (groups.songs.length > 1) tell(`${i + 1} / ${groups.songs.length}`);
    try {
      const tune = await core.tags(file), id = core.nameSong(tune.title, tune.artist);
      if (!tune.duration) tune.duration = await measure(file);
      ids.set(plainName(file.name), id);
      const same = library.songs.find(other => core.nameSong(other.title, other.artist) === id && Math.abs(other.duration - tune.duration) < 2);
      tune.file = same?.file ?? Date.now().toString(36) + '-' + i;
      // Disalin utuh, karena berkas aslinya bisa dipindahkan atau dihapus
      if (!same) {
        const data = await file.arrayBuffer(), type = KINDS[ending(file.name)] ?? file.type;
        // Sebagian Safari menolak Blob di penyimpanannya, tapi menerima isinya
        await put('files', tune.file, new Blob([data], { type })).catch(error => { if (error?.name === 'QuotaExceededError') throw error; return put('files', tune.file, { data, type }); });
      }
      if (same) Object.assign(same, tune); else { library.songs.push(tune); added++; }
      await put('memo', 'library', library);
    } catch (error) {
      console.warn(file.name, error);
      if (error?.name === 'QuotaExceededError') { full = true; break; }
      groups.other.push(file);
    }
  }
  let words = 0;
  for (const file of groups.lyrics) {
    const guess = core.nameSong(...Object.values(await core.tags(new File([], file.name))).slice(0, 2)), known = library.songs.map(tune => core.nameSong(tune.title, tune.artist));
    const id = ids.get(plainName(file.name)) ?? known.find(id => id === guess) ?? (files.length === 1 ? song.id : '');
    if (id && await saveLyrics(id, await textOf(file))) words++; else groups.other.push(file);
  }
  let lists = 0;
  for (const file of groups.lists) {
    const found = core.lists(file.name, await textOf(file));
    for (const list of found.reverse()) { library.lists = [list, ...library.lists.filter(old => old.name !== list.name)]; lists++; }
    if (!found.length) groups.other.push(file);
  }
  await saveLibrary().catch(() => { full = true; });
  const parts = [added && t(`${added} lagu`, added === 1 ? '1 song' : `${added} songs`), lists && t(`${lists} playlist`, lists === 1 ? '1 playlist' : `${lists} playlists`), words && t(`${words} lirik`, `lyrics for ${words}`)].filter(Boolean).join(', ');
  tell(full ? t('Ruang di HP sudah penuh. Sebagian lagu tidak disimpan.', 'Your phone is full. Some songs were not saved.')
    : parts ? parts + t(' ditambahkan', ' added') + (groups.other.length ? t(`, ${groups.other.length} berkas tidak dikenali`, `, ${groups.other.length} files not recognised`) : '')
    : groups.other.length ? t('Berkasnya tidak dikenali', 'These files were not recognised') : t('Lagunya sudah ada di koleksi', 'Already in your library'));
  refreshPanel('library');
  refreshPanel('music');
  fetchLyrics();
}
/** Panjang lagu dari pemutarnya, untuk berkas yang tidak mencantumkannya. */
const measure = file => new Promise(done => {
  const player = new Audio(), address = URL.createObjectURL(file), end = value => { clearTimeout(late); URL.revokeObjectURL(address); done(Number.isFinite(value) ? value : 0); };
  const late = setTimeout(end, 4000, 0);
  player.onloadedmetadata = () => end(player.duration);
  player.onerror = () => end(0);
  player.src = address;
});

/** Lirik untuk lagu di koleksi diambil selagi ada internet, supaya nanti tetap muncul tanpa internet. */
let fetching = false;
export async function fetchLyrics() {
  if (fetching || !navigator.onLine) return;
  fetching = true;
  for (const tune of [...library.songs]) {
    if (tune.asked || !library.songs.includes(tune)) continue;
    const answer = await findOffline(tune);
    if (answer === null) break; // Internetnya putus
    tune.asked = true;
    await put('memo', 'library', library).catch(() => {});
    await new Promise(done => setTimeout(done, 600));
  }
  fetching = false;
}
addEventListener('online', fetchLyrics);

export async function removeSong(tune) {
  if (now()?.file === tune.file) closePlayer();
  queue.songs = queue.songs.filter(other => other.file !== tune.file);
  library.songs = library.songs.filter(other => other.file !== tune.file);
  await drop('files', tune.file);
  await saveLibrary();
}
export async function removeList(at) {
  library.lists.splice(at, 1);
  await saveLibrary();
}

// ---------- Pemutar ----------
export const audio = new Audio();
audio.preload = 'auto';
let queue = { songs: [], at: 0, order: [] }, address = '', unlocked = false, turn = 0, broken = 0;
export const now = () => queue.songs[queue.at];
export const place = () => audio.currentTime || 0;

/** `songs` = seluruh daftarnya, `at` = lagu yang diketuk. */
export function playSongs(songs, tune) {
  // Safari hanya mengizinkan suara yang dimulai tepat saat layarnya disentuh. Sesudah itu bebas.
  if (!unlocked) { unlocked = true; audio.src = 'data:audio/wav;base64,UklGRiQAAABXQVZFZm10IBAAAAABAAEAQB8AAEAfAAABAAgAZGF0YQAAAAA='; audio.play().catch(() => {}); }
  songs = songs.filter(other => other.file);
  queue = { songs, at: Math.max(0, songs.indexOf(tune)), order: [] };
  broken = 0;
  return start();
}
async function start(wait = false) {
  const mine = ++turn, tune = now();
  if (!tune) return closePlayer();
  const saved = await get('files', tune.file), blob = saved?.data ? new Blob([saved.data], { type: saved.type }) : saved;
  if (mine !== turn) return;
  if (!blob) { tell(t('Berkas lagunya hilang. Tambahkan lagi.', 'The song file is missing. Add it again.')); return skipBroken(); }
  if (address) URL.revokeObjectURL(address);
  audio.src = address = URL.createObjectURL(blob);
  startOwn(tune);
  if (!wait) await audio.play().catch(error => { if (error.name === 'NotAllowedError') update(); });
  update();
}
function skipBroken() {
  if (++broken < queue.songs.length) step(true); else closePlayer();
}
export function step(forward, ended = false) {
  const { songs, at } = queue, count = songs.length;
  if (!count) return;
  if (ended && own.repeat === 'one') { audio.currentTime = 0; return audio.play(); }
  // Tombol mundur di tengah lagu kembali ke awal lagunya, seperti pemutar lain
  if (!forward && audio.currentTime > 4) { audio.currentTime = 0; return; }
  if (own.shuffle && queue.order.length !== count) mix();
  const order = own.shuffle ? queue.order : songs.map((_, i) => i), next = order.indexOf(at) + (forward ? 1 : -1);
  const over = next >= count && ended && own.repeat === 'off';
  if (next >= count && own.shuffle) mix();
  queue.at = (own.shuffle ? queue.order : order)[(next + count) % count];
  start(over);
}
function mix() {
  const order = queue.songs.map((_, i) => i);
  for (let i = order.length - 1; i > 0; i--) { const k = Math.floor(Math.random() * (i + 1)); [order[i], order[k]] = [order[k], order[i]]; }
  const first = order.indexOf(queue.at);
  [order[0], order[first]] = [order[first], order[0]];
  queue.order = order;
}
export const newOrder = () => { queue.order = []; };
export const toggle = () => audio.paused ? audio.play().catch(() => {}) : audio.pause();
export function closePlayer(tellSong = true) {
  turn++;
  audio.pause();
  audio.removeAttribute('src');
  audio.load();
  if (address) URL.revokeObjectURL(address);
  address = '';
  queue = { songs: [], at: 0, order: [] };
  phone?.playing('', '', false);
  if (navigator.mediaSession) navigator.mediaSession.metadata = null;
  if (tellSong) startOwn(null);
}
/** Memberi tahu layar kunci, notifikasi, dan panel tentang keadaan pemutarnya. */
function update() {
  if (!song.own?.player || !now()) return;
  song.playing = !audio.paused && !audio.ended;
  const { title, artist, album } = now();
  phone?.playing(title, artist, song.playing);
  if (!phone && navigator.mediaSession) {
    navigator.mediaSession.metadata = new MediaMetadata({ title, artist, album, artwork: [{ src: 'icon-512.png', sizes: '512x512', type: 'image/png' }] });
    navigator.mediaSession.playbackState = song.playing ? 'playing' : 'paused';
  }
  labels();
  refreshPanel('library');
}
audio.onplay = audio.onpause = update;
audio.onplaying = () => { broken = 0; update(); };
audio.onended = () => step(true, true);
audio.onerror = () => {
  if (!address || !audio.getAttribute('src')?.startsWith('blob:')) return;
  tell(t('HP ini tidak bisa memutar ', 'This phone cannot play ') + (now()?.title ?? ''));
  skipBroken();
};
window.playerButton = name => ({ next: () => step(true), previous: () => step(false), play: () => audio.play().catch(() => {}), pause: () => audio.pause(), close: () => closePlayer() })[name]?.();
if (!window.Android && navigator.mediaSession) for (const [name, act] of [['nexttrack', 'next'], ['previoustrack', 'previous'], ['play', 'play'], ['pause', 'pause']]) navigator.mediaSession.setActionHandler(name, () => window.playerButton(act));

/** Lagu dari koleksi bisa masuk ke video langsung dari berkasnya, tanpa lewat mikrofon. */
export const canMix = () => !!audio.captureStream && !!song.own?.player;
function tapInto(desk, out) {
  const stream = audio.captureStream();
  let last = null;
  const join = () => {
    last?.disconnect();
    const tracks = stream.getAudioTracks().filter(track => track.readyState === 'live');
    last = tracks.length ? desk.createMediaStreamSource(new MediaStream(tracks.slice(-1))) : null;
    last?.connect(out);
  };
  stream.addEventListener('addtrack', join); // Lagunya berganti di tengah jalan
  join();
}

/** Mencari beat dari lagu koleksi, untuk gerakan kamera. */
let ear = null;
export function feelBeat(now) {
  if (settings.cameraMove === 'off' || !canMix()) {
    ear?.desk.close();
    ear = null;
    return;
  }
  if (!song.playing) return;
  if (!ear) {
    const desk = new AudioContext(), meter = desk.createAnalyser();
    [meter.fftSize, meter.smoothingTimeConstant] = [1024, 0];
    ear = { desk, meter, bins: new Float32Array(512) };
    tapInto(desk, meter);
  }
  ear.meter.getFloatFrequencyData(ear.bins);
  // Tiga pita pertama kira-kira 40 sampai 160 Hz
  let sum = 0;
  for (let i = 1; i <= 3; i++) sum += 10 ** (Math.max(-120, ear.bins[i]) / 10);
  core.raw.bass(Math.sqrt(sum), now);
}

export function soundOfSong() {
  const desk = new AudioContext(), out = desk.createMediaStreamDestination();
  tapInto(desk, out);
  const [track] = out.stream.getAudioTracks(), stop = track.stop.bind(track);
  track.stop = () => { stop(); desk.close(); };
  return [track];
}

// ---------- Lirik buatan sendiri dan geseran waktu ----------
export async function saveLyrics(id, text) {
  if (!core.timed(text, 0).length) return false;
  await put('lyrics', id, text);
  if (id === song.id) findOffline(null);
  return true;
}
export async function removeLyrics(id) {
  await drop('lyrics', id);
  if (id === song.id) findOffline(null);
}

const shifts = read('shifts', {});
export const shift = () => shifts[song.id] ?? 0;
export function setShift(value) {
  if (!song.id) return;
  if (Math.abs(value) < 0.05) delete shifts[song.id]; else shifts[song.id] = value;
  keep('shifts', shifts);
}

/** Romaji memerlukan kamus 1,2 MB. Diambil sekali, hanya kalau ada lagu Jepang. */
let book = false;
export async function bringBook() {
  if (book || !settings.romaji || !song.lines.some(line => /[\u3040-\u30ff]/.test(line.text))) return;
  book = true;
  try { core.book(new Uint8Array(await (await fetch('reading.bin')).arrayBuffer())); } catch { book = false; }
}

// ---------- Setelan favorit ----------
/** Yang bukan bagian dari tampilan, sama seperti PERSONAL di src/settings.rs. */
const PERSONAL = ['language', 'guided', 'updates', 'source', 'timing', 'romaji', 'volume', 'shuffle', 'repeat', 'alwaysOnTop', 'performance', 'offsetX', 'offsetY', 'camera', 'mirror', 'cameraZoom', 'cameraOnTop', 'quality', 'shape', 'timer', 'sound', 'cutout'];
export const favorites = read('favorites', []);
export const saveFavorites = () => keep('favorites', favorites);
export const lookNow = () => Object.fromEntries(Object.entries(settings).filter(([name]) => !PERSONAL.includes(name)));
export const isActive = look => Object.entries(look).every(([name, value]) => settings[name] === value);

// Mode edit: foto dan video dari galeri disusun di sebuah papan, lalu papannya melewati
// jalur gambar yang sama dengan kamera. Satu foto diperlakukan sebagai kolase berisi satu tempat.
import { menu, own, settings } from './app.js';

const cap = (value, low, high) => Math.max(low, Math.min(high, value));
export const board = document.createElement('canvas');
const brush = board.getContext('2d', { alpha: false });

export const edit = { on: false, cells: [], collage: 'off', ratio: 0, gap: 25, round: 18, chosen: 0, start: 0, end: 0, dirty: true, playing: false };

const newCell = (media, movie = false) => ({ media, movie, zoom: 1, x: 0, y: 0, fresh: true, turn: 0, flip: false });
export const layout = () => menu.collage.find(([key]) => key === edit.collage);
/** Tempat yang benar-benar tampil. */
export const shown = () => edit.cells.slice(0, layout()[2].length);
export const movies = () => shown().filter(cell => cell?.movie).map(cell => cell.media);
export const isMovie = () => movies().length > 0;
export const isEmpty = () => !edit.cells.some(Boolean);

async function open(file) {
  const address = URL.createObjectURL(file), movie = file.type.startsWith('video') || /\.(mp4|mov|webm|m4v|3gp)$/i.test(file.name);
  if (!movie) {
    const image = new Image();
    image.src = address;
    await image.decode();
    // Foto besar diperkecil sekali saja, supaya menggesernya tetap ringan
    const zoom = Math.min(1, 2560 / Math.max(image.naturalWidth, image.naturalHeight));
    const copy = Object.assign(document.createElement('canvas'), { width: Math.round(image.naturalWidth * zoom), height: Math.round(image.naturalHeight * zoom) });
    copy.getContext('2d').drawImage(image, 0, 0, copy.width, copy.height);
    URL.revokeObjectURL(address);
    return newCell(copy);
  }
  const video = Object.assign(document.createElement('video'), { src: address, playsInline: true, muted: true, preload: 'auto' });
  await new Promise((done, failed) => { video.onloadeddata = done; video.onerror = () => failed(new Error('video')); setTimeout(() => failed(new Error('video')), 15000); video.load(); });
  // Rekaman dari browser kadang baru tahu panjangnya setelah digulir ke ujung
  if (!Number.isFinite(video.duration)) await new Promise(done => { video.ondurationchange = () => Number.isFinite(video.duration) && done(); video.currentTime = 1e7; setTimeout(done, 3000); });
  video.currentTime = 0;
  video.onseeked = () => edit.dirty = true;
  return newCell(video, true);
}

/** Mengisi papan. `at` = mulai dari tempat ke berapa. Hasilnya berapa berkas yang tidak bisa dibuka. */
export async function addFiles(files, at = 0) {
  let failed = 0;
  for (const file of files) {
    try { const cell = await open(file); drop(at); edit.cells[at++] = cell; } catch { failed++; }
  }
  if (at > 1 && layout()[2].length < at) edit.collage = menu.collage.find(([,, cells]) => cells.length >= Math.min(at, 9))[0];
  whole();
  return failed;
}
export function addShots(shots, collage) {
  edit.cells = shots.map(shot => newCell(shot));
  edit.collage = collage;
  whole();
}
function drop(at) {
  const cell = edit.cells[at];
  if (cell?.movie) { cell.media.pause(); URL.revokeObjectURL(cell.media.src); cell.media.removeAttribute('src'); }
  delete edit.cells[at];
}
export function remove(at) { drop(at); edit.dirty = true; whole(); }
export function clear() {
  edit.cells.forEach((_, at) => drop(at));
  Object.assign(edit, { cells: [], collage: 'off', ratio: 0, gap: 25, round: 18, chosen: 0, start: 0, end: 0, dirty: true, playing: false });
}
/** Memakai seluruh panjang videonya. */
function whole() {
  edit.dirty = true;
  edit.chosen = Math.min(edit.chosen, layout()[2].length - 1);
  [edit.start, edit.end] = [0, Math.max(0, ...movies().map(movie => movie.duration || 0))];
}

// ---------- Ukuran dan gambar papan ----------
const natural = cell => { const [w, h] = cell.movie ? [cell.media.videoWidth, cell.media.videoHeight] : [cell.media.width, cell.media.height]; return cell.turn % 2 ? [h, w] : [w, h]; };

export function boardSize() {
  const first = shown().find(Boolean), [w, h] = first ? natural(first) : [3, 4];
  const ratio = edit.ratio || layout()[3] || w / h;
  // Video disusun saat diputar, jadi ukurannya mengikuti pilihan kualitas
  const long = isMovie() ? (own.full ? 1920 : 1280) : edit.collage === 'off' && first ? cap(Math.max(w, h), 720, 2048) : 2048;
  const even = value => Math.max(64, Math.round(value / 2) * 2);
  return ratio >= 1 ? [even(long), even(long / ratio)] : [even(long * ratio), even(long)];
}

/** Letak setiap tempat di papan, dalam piksel. */
export function places() {
  const [width, height] = boardSize(), one = edit.collage === 'off', gap = one ? 0 : Math.min(width, height) * edit.gap / 1000;
  // Kolase disusun di dalam bingkainya, supaya tidak ada foto yang tertutup
  const frame = menu.frame.find(([key]) => key === settings.frame), [l, t, r, b] = one ? [0, 0, 0, 0] : frame[height >= width ? 2 : 3].map(part => part * Math.min(width, height) / 100);
  const [wide, tall] = [width - gap - l - r, height - gap - t - b];
  return layout()[2].map(([x, y, w, h]) => ({ x: x * wide + gap + l, y: y * tall + gap + t, w: w * wide - gap, h: h * tall - gap }));
}
/** Seberapa jauh fotonya boleh digeser sebelum pinggirnya terlihat. */
function room(cell, place) {
  const [w, h] = natural(cell), fit = Math.max(place.w / w, place.h / h) * cell.zoom;
  return { fit, x: Math.max(0, (w * fit - place.w) / 2), y: Math.max(0, (h * fit - place.h) / 2) };
}
/** Kertas kolase dengan lubang untuk fotonya. Dipasang paling akhir, jadi filter dan kabur tidak mengenainya. */
export function paper(brush, width, height) {
  brush.fillStyle = menu.tone.find(([key]) => key === settings.tone)[2];
  brush.fillRect(0, 0, width, height);
  brush.globalCompositeOperation = 'destination-out';
  const round = Math.min(width, height) * edit.round / 1000;
  for (const place of places()) {
    brush.beginPath();
    if (brush.roundRect) brush.roundRect(place.x, place.y, place.w, place.h, round); else brush.rect(place.x, place.y, place.w, place.h);
    brush.fill();
  }
  brush.globalCompositeOperation = 'source-over';
}
export const paperName = () => edit.on && edit.collage !== 'off' ? [edit.collage, edit.gap, edit.round, settings.tone, settings.frame, ...boardSize()].join() : '';
export function shift(at, dx, dy, zoom = 1) {
  const cell = edit.cells[at], place = places()[at];
  if (!cell || !place) return;
  cell.zoom = cap(cell.zoom * zoom, 1, 6);
  const free = room(cell, place);
  // Disimpan sebagai bagian dari tempatnya, supaya tetap sama kalau ukuran papannya berubah
  cell.x = cap(cell.x + dx / place.w, -free.x / place.w, free.x / place.w);
  cell.y = cap(cell.y + dy / place.h, -free.y / place.h, free.y / place.h);
  edit.dirty = true;
}

let seen = '';
/** Menggambar ulang papannya kalau ada yang berubah. */
export function compose() {
  const now = movies().map(movie => movie.currentTime).join();
  if (!edit.dirty && now === seen) return false;
  [edit.dirty, seen] = [false, now];
  const [width, height] = boardSize();
  if (board.width !== width || board.height !== height) [board.width, board.height] = [width, height];
  const one = edit.collage === 'off', round = one ? 0 : Math.min(width, height) * edit.round / 1000;
  brush.setTransform(1, 0, 0, 1, 0, 0);
  brush.fillStyle = menu.tone.find(([key]) => key === settings.tone)[2];
  brush.fillRect(0, 0, width, height);
  places().forEach((place, at) => {
    const cell = edit.cells[at];
    brush.save();
    brush.beginPath();
    if (brush.roundRect) brush.roundRect(place.x, place.y, place.w, place.h, round); else brush.rect(place.x, place.y, place.w, place.h);
    brush.clip();
    if (!cell) {
      brush.fillStyle = '#7f8b8f55';
      brush.fillRect(place.x, place.y, place.w, place.h);
      const [x, y, r] = [place.x + place.w / 2, place.y + place.h / 2, Math.min(place.w, place.h) * 0.09];
      brush.strokeStyle = '#ffffffcc';
      brush.lineWidth = r * 0.22;
      brush.lineCap = 'round';
      brush.beginPath();
      brush.moveTo(x - r, y); brush.lineTo(x + r, y); brush.moveTo(x, y - r); brush.lineTo(x, y + r);
      brush.stroke();
    } else {
      const { fit } = room(cell, place), { media } = cell, [w, h] = cell.movie ? [media.videoWidth, media.videoHeight] : [media.width, media.height];
      shiftInside(cell, place);
      brush.translate(place.x + place.w * (0.5 + cell.x), place.y + place.h * (0.5 + cell.y));
      brush.scale(cell.flip ? -fit : fit, fit);
      brush.rotate(cell.turn * Math.PI / 2);
      brush.imageSmoothingQuality = 'high';
      brush.drawImage(media, -w / 2, -h / 2, w, h);
    }
    brush.restore();
  });
  return true;
}
function shiftInside(cell, place) {
  const free = room(cell, place);
  // Wajah biasanya sedikit di atas tengah foto, jadi bagian bawahnya yang lebih dulu terpotong
  if (cell.fresh) [cell.fresh, cell.y] = [false, natural(cell)[1] * free.fit * 0.1 / place.h];
  cell.x = cap(cell.x, -free.x / place.w, free.x / place.w);
  cell.y = cap(cell.y, -free.y / place.h, free.y / place.h);
}

// ---------- Memutar video ----------
/** Detik ke berapa sekarang, dihitung dari video yang paling panjang. */
export const clock = () => { const all = movies(); return all.length ? all.reduce((a, b) => (b.duration > a.duration ? b : a)).currentTime : 0; };
export async function seek(time) {
  await Promise.all(movies().map(movie => new Promise(done => {
    const target = Math.min(time, Math.max(0, movie.duration - 0.05));
    if (Math.abs(movie.currentTime - target) < 0.01) return done();
    movie.addEventListener('seeked', done, { once: true });
    setTimeout(done, 2000);
    movie.currentTime = target;
  })));
  edit.dirty = true;
}
export async function play(on, sound = true) {
  edit.playing = on;
  const all = movies();
  if (!on) return all.forEach(movie => movie.pause());
  if (clock() >= edit.end - 0.05 || clock() < edit.start - 0.05) await seek(edit.start);
  all.forEach((movie, i) => { movie.muted = !sound || i > 0; });
  await Promise.all(all.map(movie => movie.play().catch(() => { movie.muted = true; return movie.play().catch(() => {}); })));
}
/** Benar kalau videonya baru saja sampai di ujung potongannya. */
export const isOver = () => edit.playing && isMovie() && (clock() >= edit.end - 0.02 || movies().every(movie => movie.ended || movie.paused));

let context = null;
const wired = new Map();
/** Suara video untuk direkam. Tetap terdengar dari pengeras suara. */
export function soundTracks() {
  try {
    context ??= new (window.AudioContext ?? window.webkitAudioContext)();
    context.resume();
    const out = context.createMediaStreamDestination(), movie = movies()[0];
    if (!wired.has(movie)) { const node = context.createMediaElementSource(movie); node.connect(context.destination); wired.set(movie, node); }
    wired.get(movie).connect(out);
    return out.stream.getAudioTracks();
  } catch { return []; } // Videonya tetap disimpan, hanya tanpa suara
}

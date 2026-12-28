// Lapisan hiasan di atas gambar: bingkai, stiker, dan teks. Digambar ulang hanya kalau berubah,
// lalu ditempel sebagai satu gambar oleh kartu grafis.
import { canvas, core, painter, settings, touchLayer } from './app.js';
import { paper, paperName } from './edit.js';

const layer = document.createElement('canvas'), brush = layer.getContext('2d');
/** { key } untuk stiker atau { text, font, color, paper } untuk teks. x dan y dari 0 sampai 1, size dibanding sisi yang pendek. */
export let items = [];
export let chosen = null;
let dirty = true, papered = '';

export function setItems(list) { items = list; chosen = null; redraw(); }
export function choose(item) { chosen = item; showBox(); }
export function redraw() { dirty = true; touchLayer(); showBox(); }

export const FONTS = [['Kaku', 'Zen Kaku'], ['Anton', 'Anton'], ['Pacifico', 'Pacifico'], ['Caveat', 'Caveat'], ['Bangers', 'Bangers'], ['Marker', 'Marker'], ['Pixel', 'Pixel']];

export function add(item) {
  // Yang baru tidak persis menumpuk yang lama
  const spread = items.length % 5 * 0.05;
  const made = { x: 0.5 + spread - 0.1, y: (item.text ? 0.72 : 0.42) + spread, size: item.text ? 0.09 : 0.26, turn: 0, ...item };
  items.push(made);
  chosen = made;
  redraw();
  return made;
}
export function remove(item) { items = items.filter(other => other !== item); if (chosen === item) chosen = null; redraw(); }
/** Pindah ke paling depan. */
export function raise(item) { items = [...items.filter(other => other !== item), item]; }

const pictures = new Map();
export function stickerPicture(key, size = 420) {
  const name = key + size;
  if (!pictures.has(name)) {
    const made = Object.assign(document.createElement('canvas'), { width: size, height: size });
    made.getContext('2d').putImageData(core.sticker(key, size), 0, 0);
    pictures.set(name, made);
  }
  return pictures.get(name);
}

let framed = ['', null];
function framePicture(width, height) {
  const name = [settings.frame, settings.tone, width, height].join();
  if (framed[0] !== name) {
    const made = Object.assign(document.createElement('canvas'), { width, height });
    made.getContext('2d').putImageData(core.frame(width, height), 0, 0);
    framed = [name, made];
  }
  return framed[1];
}

const fontOf = (item, size) => `${item.font === 'Kaku' ? 700 : 400} ${size}px ${item.font}, sans-serif`;
/** Lebar dan tinggi sebuah hiasan dalam piksel. */
function measure(item, side) {
  const size = item.size * side;
  if (item.key) return [size, size];
  brush.font = fontOf(item, size);
  const lines = item.text.split('\n');
  return [Math.max(...lines.map(line => brush.measureText(line).width)) + size * 0.7, lines.length * size * 1.22 + size * 0.35];
}

function drawItem(item, width, height) {
  const side = Math.min(width, height), size = item.size * side;
  brush.save();
  brush.translate(item.x * width, item.y * height);
  brush.rotate(item.turn);
  if (item.key) brush.drawImage(stickerPicture(item.key), -size / 2, -size / 2, size, size);
  else {
    const [w, h] = measure(item, side), lines = item.text.split('\n');
    if (item.paper) {
      brush.fillStyle = item.paper;
      brush.beginPath();
      if (brush.roundRect) brush.roundRect(-w / 2, -h / 2, w, h, size * 0.28); else brush.rect(-w / 2, -h / 2, w, h);
      brush.fill();
    } else [brush.shadowColor, brush.shadowBlur, brush.shadowOffsetY] = ['#0009', size * 0.14, size * 0.03];
    [brush.font, brush.textAlign, brush.textBaseline, brush.fillStyle] = [fontOf(item, size), 'center', 'middle', item.color];
    lines.forEach((line, i) => brush.fillText(line, 0, (i - (lines.length - 1) / 2) * size * 1.22));
  }
  brush.restore();
}

/** Dipanggil sebelum setiap gambar. Hampir selalu tidak mengerjakan apa-apa. */
export function update() {
  const { width, height } = canvas;
  const name = paperName();
  if (!dirty && name === papered && layer.width === width && layer.height === height) return;
  [dirty, papered] = [false, name];
  if (settings.frame === 'off' && !items.length && !name) return painter.setLayer(null);
  [layer.width, layer.height] = [width, height];
  if (name) paper(brush, width, height);
  if (settings.frame !== 'off') brush.drawImage(framePicture(width, height), 0, 0);
  items.forEach(item => drawItem(item, width, height));
  painter.setLayer(layer);
  showBox();
}

/** Hiasan paling depan di titik ini (0 sampai 1). */
export function itemAt(x, y) {
  const { width, height } = canvas, side = Math.min(width, height);
  return items.findLast(item => {
    const [w, h] = measure(item, side), dx = (x - item.x) * width, dy = (y - item.y) * height;
    const [c, s] = [Math.cos(-item.turn), Math.sin(-item.turn)], pad = side * 0.02;
    return Math.abs(dx * c - dy * s) < w / 2 + pad && Math.abs(dx * s + dy * c) < h / 2 + pad;
  });
}

// ---------- Kotak pilihan ----------
const box = document.getElementById('box'), [bin, corner] = box.children;
export function showBox() {
  box.hidden = !chosen;
  if (!chosen) return;
  const area = canvas.getBoundingClientRect(), side = Math.min(canvas.width, canvas.height), zoom = area.width / canvas.width;
  const [w, h] = measure(chosen, side).map(v => v * zoom + 12);
  Object.assign(box.style, { width: w + 'px', height: h + 'px', left: area.left + chosen.x * area.width - w / 2 + 'px', top: area.top + chosen.y * area.height - h / 2 + 'px', transform: `rotate(${chosen.turn}rad)` });
}
bin.onclick = () => remove(chosen);
corner.onpointerdown = event => {
  event.preventDefault();
  corner.setPointerCapture(event.pointerId);
  const item = chosen, area = canvas.getBoundingClientRect(), [cx, cy] = [area.left + item.x * area.width, area.top + item.y * area.height];
  const reach = e => [Math.hypot(e.clientX - cx, e.clientY - cy), Math.atan2(e.clientY - cy, e.clientX - cx)];
  const [far, angle] = reach(event), { size, turn } = item;
  corner.onpointermove = e => {
    const [now, way] = reach(e);
    item.size = Math.max(0.03, Math.min(1.6, size * now / Math.max(8, far)));
    item.turn = turn + way - angle;
    redraw();
  };
  corner.onpointerup = corner.onpointercancel = () => { corner.onpointermove = null; };
};

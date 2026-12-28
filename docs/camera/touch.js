// Sentuhan di gambar: menggeser stiker, menggeser foto di kolase, dan jalan pintas lainnya.
import { canvas } from './app.js';
import { edit, places, shift } from './edit.js';
import * as layer from './layer.js';

/** `on` berisi pekerjaan di app.js: compare(benar/salah), tap(tempat), swipe(arah), zoom(kali). */
export function listen(on) {
  const fingers = new Map();
  let mode = '', item = null, cell = -1, start = null, moved = 0, hold = 0;
  const spot = event => { const area = canvas.getBoundingClientRect(); return [(event.clientX - area.left) / area.width, (event.clientY - area.top) / area.height]; };
  const pair = () => { const [a, b] = [...fingers.values()]; return [Math.hypot(a.clientX - b.clientX, a.clientY - b.clientY), Math.atan2(b.clientY - a.clientY, b.clientX - a.clientX), (a.clientX + b.clientX) / 2, (a.clientY + b.clientY) / 2]; };
  const cellAt = (x, y) => places().findIndex(p => x * canvas.width >= p.x && x * canvas.width <= p.x + p.w && y * canvas.height >= p.y && y * canvas.height <= p.y + p.h);

  canvas.onpointerdown = event => {
    canvas.setPointerCapture(event.pointerId);
    fingers.set(event.pointerId, event);
    if (fingers.size === 2) { clearTimeout(hold); on.compare(false); if (!mode && layer.chosen) [mode, item] = ['item', layer.chosen]; if (!edit.on && mode !== 'item') mode = 'zoom'; start = pair(); return; }
    if (fingers.size > 2) return;
    const [x, y] = spot(event);
    [moved, start] = [0, event];
    item = layer.itemAt(x, y) ?? null;
    if (item) { mode = 'item'; layer.raise(item); layer.choose(item); return layer.redraw(); }
    cell = edit.on ? cellAt(x, y) : -1;
    mode = cell >= 0 && edit.cells[cell] ? 'cell' : '';
    hold = setTimeout(() => { mode = 'hold'; on.compare(true); }, 280);
  };
  canvas.onpointermove = event => {
    if (!fingers.has(event.pointerId)) return;
    const old = fingers.get(event.pointerId), area = canvas.getBoundingClientRect();
    fingers.set(event.pointerId, event);
    if (fingers.size === 2) {
      const now = pair(), zoom = now[0] / Math.max(8, start[0]);
      moved += 20;
      if (mode === 'item') { item.size = layer.limit(item, item.size * zoom); item.turn += now[1] - start[1]; item.x += (now[2] - start[2]) / area.width; item.y += (now[3] - start[3]) / area.height; layer.redraw(); }
      else if (mode === 'cell') shift(cell, (now[2] - start[2]) / area.width * canvas.width, (now[3] - start[3]) / area.height * canvas.height, zoom);
      else if (mode === 'zoom') on.zoom(zoom, (now[2] - start[2]) / area.width, (now[3] - start[3]) / area.height);
      start = now;
      return;
    }
    const [dx, dy] = [event.clientX - old.clientX, event.clientY - old.clientY];
    moved += Math.hypot(dx, dy);
    if (moved > 8) clearTimeout(hold);
    if (mode === 'item') { item.x = Math.max(0, Math.min(1, item.x + dx / area.width)); item.y = Math.max(0, Math.min(1, item.y + dy / area.height)); layer.redraw(); }
    else if (mode === 'cell' && moved > 8) shift(cell, dx / area.width * canvas.width, dy / area.height * canvas.height);
  };
  canvas.onwheel = event => { if (!edit.on) { event.preventDefault(); on.zoom(Math.exp(-event.deltaY / 500)); } };
  canvas.onpointerup = canvas.onpointercancel = event => {
    if (!fingers.delete(event.pointerId) || fingers.size) return;
    clearTimeout(hold);
    if (mode === 'hold') on.compare(false);
    else if (mode !== 'item' && start.clientX !== undefined) {
      const across = event.clientX - start.clientX;
      if (moved < 8) { if (layer.chosen) layer.choose(null); else on.tap(cell); }
      else if (!edit.on && Math.abs(across) > 60) on.swipe(across < 0 ? 1 : -1);
    }
    if (mode === 'item') on.settled();
    mode = '';
  };
}

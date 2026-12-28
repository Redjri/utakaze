// Pembaruan otomatis. Di Android APK baru diunduh dari GitHub. Di iPhone dan browser,
// halamannya sendiri yang diperbarui oleh sw.js.
import { edit } from './edit.js';
import { ask, isFilming, phone, settings, t, tell } from './app.js';
import { refreshPanel } from './panel.js';
import { drawNews, isHome } from './home.js';

const bar = document.getElementById('update');
let install = null;
/** Untuk ditampilkan di pengaturan. */
export let state = '';
/** Versi baru yang ditemukan: { version, notes, ready }, atau kosong. */
export let found = null;
export let version = window.Android?.version() ?? '';

const isNewer = (a, b) => {
  const [x, y] = [a, b].map(text => text.replace(/^v/i, '').split('.').map(Number));
  if ([...x, ...y].some(Number.isNaN)) return false;
  for (let i = 0; i < 3; i++) if ((x[i] ?? 0) !== (y[i] ?? 0)) return (x[i] ?? 0) > (y[i] ?? 0);
  return false;
};

export function showUpdate() {
  drawNews();
  // Di menu awal kabarnya tampil sebagai kartu
  bar.hidden = !install || isFilming() || isHome() || edit.on;
  bar.querySelector('span').textContent = t('Versi baru siap', 'A new version is ready');
  bar.querySelector('button').textContent = phone ? t('Pasang', 'Install') : t('Pakai', 'Use it');
}
function ready(work) {
  install = work;
  found = { version: '', notes: '', ...found, ready: true };
  state = t('Versi baru siap dipasang.', 'A new version is ready to install.');
  showUpdate();
  refreshPanel('more');
}
export const useUpdate = () => { bar.hidden = true; install?.(); };
bar.querySelector('button').onclick = useUpdate;

/** Dipanggil Android kalau pemasangannya tidak jadi. */
window.updateFailed = cancelled => {
  showUpdate();
  if (!cancelled) tell(t('Versi baru belum bisa dipasang. Coba lagi nanti.', 'The new version could not be installed. Try again later.'));
};

let busy = false;
export async function checkUpdate() {
  if (install) return showUpdate();
  if (busy) return;
  busy = true;
  try { await (phone ? checkApk() : checkPage()); } finally { busy = false; }
}

async function checkApk() {
  const [code, body] = await ask('latest');
  if (code !== 200 && code !== 404) return state = t('Tidak bisa diperiksa. Dicoba lagi nanti.', 'Could not check. Trying again later.');
  let file = null, release = null;
  try {
    release = code === 200 ? JSON.parse(body) : { tag_name: '0' };
    if (!release.draft && !release.prerelease && isNewer(release.tag_name, version)) file = release.assets.find(asset => asset.name === 'Utakaze-Camera.apk');
  } catch { /* jawabannya rusak: anggap belum ada versi baru */ }
  if (!file?.digest) return state = t('Ini sudah versi terbaru.', 'This is the latest version.');
  state = t('Mengunduh versi baru.', 'Downloading the new version.');
  found = { version: release.tag_name.replace(/^v/i, ''), notes: String(release.body ?? ''), ready: false };
  drawNews();
  const [done] = await ask(id => phone.download(id, file.browser_download_url, file.size, file.digest));
  if (done !== 200) { found = null; drawNews(); }
  if (done !== 200) return state = t('Tidak bisa diunduh. Dicoba lagi nanti.', 'Could not download. Trying again later.');
  ready(() => { if (!phone.install()) window.updateFailed(false); });
}

// ---------- Halaman web ----------
let worker = null;
async function checkPage() {
  if (!worker) return;
  try { await worker.update(); } catch { return state = t('Tidak bisa diperiksa. Dicoba lagi nanti.', 'Could not check. Trying again later.'); }
  if (!install && !worker.installing) state = t('Ini sudah versi terbaru.', 'This is the latest version.');
}

async function startPage() {
  if (!('serviceWorker' in navigator)) return;
  const had = !!navigator.serviceWorker.controller;
  let reloading = false;
  navigator.serviceWorker.addEventListener('controllerchange', () => { if (had && !reloading) { reloading = true; location.reload(); } });
  worker = await navigator.serviceWorker.register('sw.js', { updateViaCache: 'none' }).catch(() => null);
  if (!worker) return;
  const use = next => next.postMessage('pakai');
  // Sudah terunduh saat aplikasinya dibuka sebelumnya: langsung dipakai sekarang
  if (worker.waiting && had && settings.updates) return use(worker.waiting);
  const watch = next => next?.addEventListener('statechange', () => { if (next.state === 'installed' && navigator.serviceWorker.controller) ready(() => use(next)); });
  watch(worker.installing);
  worker.addEventListener('updatefound', () => watch(worker.installing));
  fetch('version.txt').then(reply => reply.ok ? reply.text() : '').then(text => version = text.trim());
}

export async function startUpdates() {
  if (!phone) await startPage();
  const check = () => { if (settings.updates && !document.hidden) checkUpdate(); };
  setTimeout(check, 1500);
  setInterval(check, 6 * 3600 * 1000);
}

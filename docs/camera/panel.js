// Panel di atas tombol: filter, cahaya, warna, latar, aksesori, lirik, lagu, dan pengaturan.
import { canHear, change, changeOwn, chooseSong, core, floatNow, isFilming, LIGHT, menu, openCamera, own, painter, pauseSong, phone, playDemo, searchSongs, settings, song, songPlace, startSong, t, video, writeAll } from './app.js';
import { checkUpdate, state, version } from './update.js';
import { groupOf, PAGE_NAMES, pickFiles, saveItems, turnTo } from './app.js';
import { homePages, isHome } from './home.js';
import { board, edit, isMovie, movies, remove, seek, shift } from './edit.js';
import * as layer from './layer.js';
import { libraryPages } from './library.js';
import { canMix, shift as songShift } from './songs.js';

const panel = document.getElementById('panel');
let current = '';
const label = names => names[settings.language === 'en' ? 1 : 0];

function add(tag, values = {}, parent = panel) {
  const made = Object.assign(document.createElement(tag), values);
  parent.append(made);
  return made;
}
const title = text => add('h3', { textContent: text });
const about = text => add('p', { textContent: text });

/** Sederet pilihan yang bisa digeser. `all` = [nilai, teks]. */
function picks(all, now, choose, draw) {
  const row = add('div', { className: 'row' });
  for (const [value, text] of all) {
    const button = add('button', { className: draw ? 'tile' : 'pick' }, row);
    if (draw) button.append(draw(value));
    button.append(text);
    button.setAttribute('aria-pressed', value === now);
    button.onclick = () => {
      row.querySelectorAll('button').forEach(b => b.setAttribute('aria-pressed', b === button));
      choose(value);
    };
  }
  requestAnimationFrame(() => { const on = row.querySelector('[aria-pressed=true]'); if (on) row.scrollLeft = on.offsetLeft - row.clientWidth / 2 + on.clientWidth / 2; });
}
const options = (name, then) => picks(menu[name].map(([value, names]) => [value, label(names)]), settings[name], value => { change({ [name]: value }); then?.(); });

/** Penggeser angka. Ketuk angkanya untuk kembali ke awal. */
function slide(text, name, min, max, { hue = false, step = 1, unit = '' } = {}) {
  const row = add('label', { className: 'slide' + (hue ? ' hue' : '') }), start = menu.settings[name];
  add('span', { textContent: text }, row);
  const input = add('input', { type: 'range', min, max, step, value: settings[name] }, row), number = add('b', {}, row);
  const paint = () => {
    const place = v => (v - min) / (max - min) * 100, zero = Math.max(min, Math.min(max, min < 0 ? 0 : min));
    const [a, b] = [place(zero), place(+input.value)].sort((x, y) => x - y);
    input.style.setProperty('--long', `${b - a}%`);
    input.style.setProperty('--from', `${b - a > 99.5 ? 0 : a / (100 - (b - a)) * 100}%`);
    number.textContent = (step < 1 ? (+input.value).toFixed(1) : input.value) + unit;
    if (hue) number.style.color = `hsl(${input.value} 60% 65%)`;
    row.classList.toggle('changed', +input.value !== start);
  };
  input.oninput = () => { paint(); change({ [name]: +input.value }); };
  number.onclick = event => { event.preventDefault(); input.value = start; input.oninput(); };
  paint();
}

const clearItems = () => { if (layer.items.length) add('button', { className: 'quiet', textContent: t('Hapus semua stiker dan teks', 'Remove all stickers and text'), onclick: () => { layer.setItems([]); saveItems(); again(); } }); };
const again = () => refreshPanel(current);
// Di mode edit, gambarnya menyesuaikan diri dengan tinggi panel
new ResizeObserver(() => document.body.style.setProperty('--sheet', panel.offsetHeight + 'px')).observe(panel);

// ---------- Gambar kecil di pilihan filter dan aksesori ----------
/** Potongan gambar kamera sekarang, lalu diwarnai memakai tabel dari inti Rust. */
function filterTiles() {
  const size = 140, base = Object.assign(document.createElement('canvas'), { width: size, height: size }), brush = base.getContext('2d', { willReadFrequently: true });
  const [w, h] = [video.videoWidth, video.videoHeight], side = Math.min(w, h);
  if (side && !edit.on) {
    if (own.front) { brush.translate(size, 0); brush.scale(-1, 1); }
    brush.drawImage(video, (w - side) / 2, (h - side) / 3, side, side, 0, 0, size, size);
  }
  if (edit.on) brush.drawImage(board, (board.width - Math.min(board.width, board.height)) / 2, (board.height - Math.min(board.width, board.height)) / 3, Math.min(board.width, board.height), Math.min(board.width, board.height), 0, 0, size, size);
  const plain = brush.getImageData(0, 0, size, size).data;
  return filter => {
    core.settings({ ...settings, filter, filterAmount: 100 });
    const [curves, tone] = [core.curves(), core.tone()], image = new ImageData(size, size), out = image.data;
    for (let i = 0; i < out.length; i += 4) {
      const light = plain[i] * 0.3 + plain[i + 1] * 0.59 + plain[i + 2] * 0.11;
      for (let k = 0; k < 3; k++) out[i + k] = curves[Math.max(0, Math.min(255, Math.round(light + (plain[i + k] - light) * tone[0]))) * 4 + k];
      out[i + 3] = 255;
    }
    const tile = Object.assign(document.createElement('canvas'), { width: size, height: size });
    tile.getContext('2d').putImageData(image, 0, 0);
    return tile;
  };
}

/** Gambar aksesori dibuat dari bentuk 3D-nya, satu kali saja. */
const icons = new Map();
const FACES = { hat: [0.5, 0.72, 0.017], glasses: [0.5, 0.5, 0.034], extra: [0.5, 0.42, 0.04] };
/** Membuang pinggir yang kosong. */
function trim(image) {
  const { width, height, data } = image;
  let [left, top, right, bottom] = [width, height, 0, 0];
  for (let i = 3; i < data.length; i += 4) {
    if (data[i] < 12) continue;
    const x = (i >> 2) % width, y = Math.floor((i >> 2) / width);
    [left, top, right, bottom] = [Math.min(left, x), Math.min(top, y), Math.max(right, x + 1), Math.max(bottom, y + 1)];
  }
  const cut = Object.assign(document.createElement('canvas'), { width: Math.max(1, right - left), height: Math.max(1, bottom - top) });
  cut.getContext('2d').putImageData(image, -left, -top);
  return cut;
}
function gearTile(kind) {
  return value => {
    const name = kind + value, size = 140;
    const tile = Object.assign(document.createElement('canvas'), { width: size, height: size });
    const brush = tile.getContext('2d');
    if (value === 'off') {
      brush.strokeStyle = '#9aa7a9';
      brush.lineWidth = 4;
      brush.arc(70, 70, 22, 0, 7);
      brush.moveTo(54.5, 85.5);
      brush.lineTo(85.5, 54.5);
      brush.stroke();
      return tile;
    }
    if (!icons.has(name)) {
      core.settings({ ...settings, hat: 'off', glasses: 'off', extra: 'off', [kind]: value });
      painter.setGear([0, 1, 2].map(i => core.gear(i)));
      // Menoleh sedikit, supaya bentuknya terlihat
      const [a, b] = [0.45, 0.12], [s, c, u, v] = [Math.sin(a), Math.cos(a), Math.sin(b), Math.cos(b)];
      icons.set(name, trim(painter.icon(420, new Float32Array([...FACES[kind], 1, c, 0, s, u * s, v, -u * c, -v * s, u, v * c]))));
    }
    const icon = icons.get(name), zoom = Math.min(116 / icon.width, 116 / icon.height);
    brush.imageSmoothingQuality = 'high';
    brush.drawImage(icon, (size - icon.width * zoom) / 2, (size - icon.height * zoom) / 2, icon.width * zoom, icon.height * zoom);
    return tile;
  };
}

// ---------- Memilih lagu sendiri ----------
let found = null, words = '', follow = 0;
/** Saat seluruh barisnya sudah dinyanyikan, untuk foto yang diam. */
const endOf = line => { const next = song.lines.find(other => other.time > line.time + 0.01); return Math.max(line.time + 0.4, Math.min((next?.time ?? line.time + 5) - 0.9, line.time + 5)); };
function ownSong() {
  clearInterval(follow);
  if (song.own) {
    title(song.title);
    if (song.status === 'Loading') about(t('Mencari lirik', 'Looking for lyrics'));
    else if (!song.lines.length) about(t('Lirik lagu ini tidak bisa dibuka. Pilih versi lain.', 'These lyrics could not be opened. Choose another version.'));
    else {
      if (edit.on) about(isMovie() ? t('Putar videonya, lalu ketuk baris yang sedang dinyanyikan.', 'Play the video, then tap the line being sung.') : t('Ketuk baris yang ingin ditampilkan di foto.', 'Tap the line you want on the photo.'));
      else about(t('Putar lagunya, lalu ketuk baris yang sedang dinyanyikan. Ketuk lagi kapan saja kalau meleset.', 'Play the song, then tap the line being sung. Tap again any time it drifts.'));
      if (!edit.on) add('button', { className: 'wide', textContent: song.playing ? t('Jeda', 'Pause') : song.own.at ? t('Lanjutkan', 'Continue') : t('Lagunya mulai sekarang', 'The song starts now'), onclick: () => { song.playing ? pauseSong() : startSong(song.own.at); again(); } });
      const rows = song.lines.filter(line => line.text.trim()).map(line => [line, add('button', { className: 'list', textContent: line.text, onclick: () => { startSong(line.time, endOf(line)); again(); } })]);
      const mark = () => {
        const now = songPlace() + settings.timing + songShift(), on = rows.filter(([line]) => line.time <= now).pop();
        rows.forEach(row => row[1].setAttribute('aria-current', song.playing && row === on));
      };
      mark();
      follow = setInterval(() => rows[0]?.[1].isConnected ? mark() : clearInterval(follow), 250);
    }
    add('button', { className: 'quiet', textContent: t('Ganti lagu', 'Change the song'), onclick: () => { playDemo(false); again(); } });
    return;
  }
  title(t('Cari lagu', 'Find a song'));
  const form = add('form'), input = add('input', { type: 'search', value: words, placeholder: t('Judul dan penyanyi', 'Title and artist'), enterKeyHint: 'search', autocomplete: 'off' }, form);
  add('button', { textContent: t('Cari', 'Search') }, form);
  form.onsubmit = async event => {
    event.preventDefault();
    words = input.value.trim();
    if (!words) return;
    input.blur();
    found = 'wait';
    again();
    found = await searchSongs(words) ?? 'failed';
    again();
  };
  if (found === 'wait') about(t('Mencari', 'Searching'));
  else if (found === 'failed') about(t('Tidak bisa mencari. Periksa internet Anda.', 'Could not search. Check your internet.'));
  else if (found && !found.length) about(t('Tidak ada lirik yang punya waktu untuk lagu itu.', 'There are no timed lyrics for that song.'));
  else if (found) for (const record of found) {
    const row = add('button', { className: 'list', textContent: record.trackName, onclick: async () => { const wait = chooseSong(record); again(); await wait; if (edit.on && song.lines.length) { const first = song.lines.find(line => line.text.trim()); startSong(first.time, endOf(first)); layer.choose(layer.lyric); } again(); } });
    const time = Math.round(record.duration);
    add('small', { textContent: `${record.artistName}, ${Math.floor(time / 60)}:${String(time % 60).padStart(2, '0')}` }, row);
  }
  else about(edit.on ? t('Tambahkan sebaris lirik ke foto, atau lirik yang mengikuti video.', 'Add a line of lyrics to a photo, or lyrics that follow a video.') : t('iPhone tidak memberi tahu aplikasi lain lagu apa yang sedang diputar, jadi pilih lagunya di sini.', 'iPhone does not tell other apps which song is playing, so choose it here.'));
}

// ---------- Isi setiap panel ----------
const GRADES = [
  [['Asli', 'Original'], {}],
  [['Teal dan oranye', 'Teal and orange'], { shadowHue: 195, shadowColor: 55, lightHue: 35, lightColor: 50, contrast: 12 }],
  [['Malam kota', 'City night'], { shadowHue: 225, shadowColor: 65, middleHue: 300, middleColor: 18, lightHue: 320, lightColor: 28, contrast: 15 }],
  [['Sore hangat', 'Golden hour'], { shadowHue: 20, shadowColor: 22, middleHue: 35, middleColor: 25, lightHue: 45, lightColor: 45, warmth: 18 }],
  [['Hutan', 'Forest'], { shadowHue: 160, shadowColor: 45, middleHue: 110, middleColor: 15, lightHue: 60, lightColor: 25, saturation: -12 }],
  [['Mimpi ungu', 'Violet dream'], { shadowHue: 265, shadowColor: 50, middleHue: 320, middleColor: 22, lightHue: 25, lightColor: 25, shadows: 25 }],
];
const NAMES = {
  exposure: ['Terang', 'Brightness'], contrast: ['Kontras', 'Contrast'], highlights: ['Sorotan', 'Highlights'], shadows: ['Bayangan', 'Shadows'],
  warmth: ['Suhu', 'Warmth'], tint: ['Hijau ke ungu', 'Tint'], saturation: ['Kepekatan', 'Saturation'], vignette: ['Pinggir gelap', 'Vignette'],
};
const WHEELS = ['shadowHue', 'shadowColor', 'middleHue', 'middleColor', 'lightHue', 'lightColor'];
const original = names => Object.fromEntries(names.map(name => [name, menu.settings[name]]));

/** Lingkaran warna kecil. */
function inks(all, now, choose) {
  const row = add('div', { className: 'row' });
  for (const [value, color, name] of all) {
    const button = add('button', { className: 'ink', style: `background:${color}`, ariaLabel: name }, row);
    button.setAttribute('aria-pressed', value === now);
    button.onclick = () => { row.querySelectorAll('button').forEach(b => b.setAttribute('aria-pressed', b === button)); choose(value); };
  }
}
const papers = () => inks(menu.tone.map(([key, names, paper]) => [key, paper, label(names)]), settings.tone, tone => change({ tone }));

/** Penggeser untuk angka yang bukan pengaturan inti. */
function slideOwn(text, value, min, max, step, show, set) {
  const row = add('label', { className: 'slide' });
  add('span', { textContent: text }, row);
  const input = add('input', { type: 'range', min, max, step, value }, row), number = add('b', {}, row);
  const paint = () => { input.style.setProperty('--long', `${(input.value - min) / (max - min) * 100}%`); number.textContent = show(+input.value); };
  input.oninput = () => { paint(); set(+input.value); };
  input.paint = paint;
  paint();
  return input;
}

const RATIOS = [[0, ['Asli', 'Original']], [1, ['1:1']], [0.8, ['4:5']], [0.75, ['3:4']], [9 / 16, ['9:16']], [4 / 3, ['4:3']], [16 / 9, ['16:9']]];
const ratios = () => picks(RATIOS.map(([ratio, names]) => [ratio, names[1] && ratio === 0 ? label(names) : names[0]]), edit.ratio, ratio => { edit.ratio = ratio; edit.dirty = true; });
const actions = (...all) => { const row = add('div', { className: 'row' }); for (const [text, work] of all) add('button', { className: 'pick', textContent: text, onclick: work }, row); };
/** Putar, balik, dan perbesar untuk satu foto. */
function cellTools(at) {
  const cell = edit.cells[at];
  if (!cell) return actions([t('Isi dengan foto', 'Fill with a photo'), () => pickFiles(at)]);
  const touch = work => () => { work(); edit.dirty = true; };
  actions([t('Putar', 'Rotate'), touch(() => { cell.turn = (cell.turn + 1) % 4; })], [t('Balik', 'Flip'), touch(() => { cell.flip = !cell.flip; })], [t('Ganti foto', 'Replace'), () => pickFiles(at, false)], ...edit.collage === 'off' ? [] : [[t('Hapus', 'Remove'), () => { remove(at); again(); }]]);
  slideOwn(t('Perbesar', 'Zoom'), cell.zoom, 1, 4, 0.01, v => v.toFixed(1) + 'x', v => shift(at, 0, 0, v / cell.zoom));
}

/** Gambar kecil susunan kolase. */
function plan(key) {
  const [,, cells, shape] = menu.collage.find(([name]) => name === key), tile = Object.assign(document.createElement('canvas'), { width: 140, height: 140 }), brush = tile.getContext('2d');
  const ratio = shape || 0.8, [w, h] = ratio >= 1 ? [136, 136 / ratio] : [136 * ratio, 136];
  brush.fillStyle = '#c3cccd';
  for (const [x, y, cw, ch] of cells) brush.fillRect((140 - w) / 2 + x * w + 3, (140 - h) / 2 + y * h + 3, cw * w - 6, ch * h - 6);
  return tile;
}
/** Bingkai di atas foto kecil polos. */
function framePlan(frame) {
  const tile = Object.assign(document.createElement('canvas'), { width: 140, height: 140 }), brush = tile.getContext('2d');
  const paint = brush.createLinearGradient(0, 0, 140, 140);
  paint.addColorStop(0, '#8fa9b5');
  paint.addColorStop(1, '#c9a58f');
  brush.fillStyle = paint;
  brush.fillRect(0, 0, 140, 140);
  if (frame !== 'off') {
    core.settings({ ...settings, frame });
    const image = Object.assign(document.createElement('canvas'), { width: 280, height: 280 });
    image.getContext('2d').putImageData(core.frame(280, 280), 0, 0);
    brush.imageSmoothingQuality = 'high';
    brush.drawImage(image, 0, 0, 140, 140);
  }
  return tile;
}
const stickerTile = key => { const tile = Object.assign(document.createElement('canvas'), { width: 140, height: 140 }); tile.getContext('2d').drawImage(layer.stickerPicture(key), 6, 6, 128, 128); return tile; };
const INKS = ['#ffffff', '#1b1d22', '#e9a877', '#e8566f', '#f6c445', '#7fae84', '#7da7e0', '#b79be0'];

/** Gerakan kamera, sama dengan penjelasan di src/control/mod.rs. */
const MOVES = {
  punch: ['Kamera menerjang ke wajah di setiap beat.', 'The camera punches in on your face with every beat.'],
  shake: ['Kamera terguncang seperti di konser.', 'The camera shakes like at a concert.'],
  swing: ['Kamera miring ke kiri dan kanan bergantian.', 'The camera tilts left and right in turn.'],
  push: ['Kamera mendekat pelan di setiap baris, cocok untuk lagu galau.', 'The camera creeps closer through each line.'],
  spin: ['Gambar berputar penuh saat barisnya berganti.', 'The picture spins all the way round when the line changes.'],
  whip: ['Kamera menyapu ke samping saat barisnya berganti.', 'The camera sweeps sideways when the line changes.'],
  glitch: ['Warna terpisah dan gambar terpotong di setiap beat.', 'Colors split and the picture tears with every beat.'],
  trail: ['Bayangan gambar membesar keluar di setiap beat.', 'A ghost of the picture grows outwards with every beat.'],
};
const library = libraryPages({ add, title, about, picks, slideOwn, actions });
const PAGES = {
  ...homePages({ add, title, about }),
  ...library,
  crop() {
    title(t('Bentuk', 'Shape'));
    ratios();
    if (edit.collage === 'off') cellTools(0);
    if (isMovie()) {
      const longest = Math.max(...movies().map(movie => movie.duration)), time = v => v.toFixed(1) + (settings.language === 'en' ? 's' : 'd');
      title(t('Potong video', 'Trim the video'));
      const first = slideOwn(t('Mulai', 'Start'), edit.start, 0, longest, 0.1, time, v => { edit.start = Math.min(v, edit.end - 0.5); first.value = edit.start; seek(edit.start); });
      const last = slideOwn(t('Selesai', 'End'), edit.end, 0, longest, 0.1, time, v => { edit.end = Math.max(v, edit.start + 0.5); last.value = edit.end; seek(Math.max(edit.start, edit.end - 0.1)); });
    }
    about(t('Geser fotonya dengan satu jari, perbesar dengan dua jari.', 'Move the photo with one finger, zoom with two.'));
  },
  collage() {
    picks(menu.collage.map(([key, names]) => [key, label(names)]), edit.on ? edit.collage : own.collage, collage => {
      if (edit.on) { edit.collage = collage; edit.dirty = true; edit.chosen = 0; } else changeOwn({ collage, movie: false });
      change();
      again();
    }, plan);
    panel.querySelectorAll('.tile').forEach(tile => tile.classList.add('plan'));
    if (!edit.on) {
      if (own.collage !== 'off') about(t('Tekan tombol foto sekali. Fotonya diambil bergantian, lalu bisa langsung ditata.', 'Press the photo button once. The photos are taken one after another, then you can arrange them.'));
      return;
    }
    if (edit.collage === 'off') return;
    title(t('Bentuk kertas', 'Paper shape'));
    ratios();
    title(t('Warna kertas', 'Paper color'));
    papers();
    slideOwn(t('Jarak', 'Spacing'), edit.gap, 0, 80, 1, v => v, v => { edit.gap = v; edit.dirty = true; });
    slideOwn(t('Sudut', 'Corners'), edit.round, 0, 120, 1, v => v, v => { edit.round = v; edit.dirty = true; });
    title(t('Foto', 'Photo') + ' ' + (edit.chosen + 1));
    cellTools(edit.chosen);
    about(t('Ketuk foto di kolase untuk memilihnya.', 'Tap a photo in the collage to choose it.'));
  },
  frame() {
    picks(menu.frame.map(([key, names]) => [key, label(names)]), settings.frame, frame => { change({ frame }); }, framePlan);
    change();
    title(t('Warna', 'Color'));
    papers();
  },
  sticker() {
    title(t('Susunan siap pakai', 'Ready-made sets'));
    picks(menu.scraps.slice(1).map(([key, names]) => [key, label(names)]), null, key => {
      const set = menu.scraps.find(([name]) => name === key)[2];
      layer.setItems([...layer.items.filter(item => !item.set), ...set.map(([sticker, x, y, size, turn]) => ({ key: sticker, x, y, size, turn: turn * Math.PI / 180, set: true }))]);
      saveItems();
    });
    title(t('Stiker', 'Stickers'));
    picks(menu.stickers.map(([key, names]) => [key, label(names)]), null, key => { layer.add({ key }); saveItems(); }, stickerTile);
    if (edit.on) return clearItems();
    title(t('Teks', 'Text'));
    PAGES.text();
  },
  text() {
    const { chosen } = layer;
    const text = add('textarea', { value: chosen?.text ?? '', placeholder: t('Tulis sesuatu', 'Write something'), maxLength: 200 });
    let item = chosen?.text ? chosen : null;
    text.oninput = () => {
      if (!text.value.trim()) return;
      if (item && layer.items.includes(item)) { item.text = text.value; layer.redraw(); } else item = layer.add({ text: text.value, font: 'Kaku', color: '#ffffff', paper: '' });
      saveItems();
    };
    const set = values => { if (item) { Object.assign(item, values); layer.redraw(); saveItems(); } };
    picks(layer.FONTS, item?.font ?? 'Kaku', font => document.fonts.load(`40px ${font}`).then(() => set({ font })));
    inks(INKS.map(color => [color, color, color]), item?.color ?? '#ffffff', color => set({ color }));
    picks([['', t('Tanpa kertas', 'No paper')], ['#182126d9', t('Gelap', 'Dark')], ['#fcf7ec', t('Terang', 'Light')], ['#e9a877', t('Jingga', 'Orange')]], item?.paper ?? '', paper => set({ paper }));
    if (layer.items.length) add('button', { className: 'quiet', textContent: t('Hapus semua stiker dan teks', 'Remove all stickers and text'), onclick: () => { layer.setItems([]); saveItems(); again(); } });
  },
  filter() {
    const draw = filterTiles();
    picks(menu.filter.map(([value, names]) => [value, label(names)]), settings.filter, filter => { change({ filter }); const had = panel.querySelector('.slide'); if (!had !== (filter === 'off')) again(); }, draw);
    change();
    if (settings.filter !== 'off') slide(t('Kekuatan', 'Strength'), 'filterAmount', 0, 100, { unit: '%' });
  },
  light() {
    LIGHT.forEach(name => slide(label(NAMES[name]), name, name === 'vignette' ? 0 : -100, 100));
    add('button', { className: 'quiet', textContent: t('Kembalikan cahaya seperti semula', 'Reset the light'), onclick: () => { change(original(LIGHT)); again(); } });
  },
  grade() {
    const plain = { ...original(WHEELS), contrast: 0, warmth: 0, saturation: 0, shadows: 0 };
    const now = GRADES.find(([, values]) => Object.entries({ ...plain, ...values }).every(([name, value]) => settings[name] === value));
    picks(GRADES.map(grade => [grade, label(grade[0])]), now, grade => { change({ ...plain, ...grade[1] }); again(); });
    for (const [text, name] of [[t('Bagian gelap', 'Shadows'), 'shadow'], [t('Bagian tengah', 'Midtones'), 'middle'], [t('Bagian terang', 'Highlights'), 'light']]) {
      slide(text, name + 'Hue', 0, 360, { hue: true });
      slide(t('Kekuatan', 'Strength'), name + 'Color', 0, 100, { unit: '%' });
    }
  },
  back() {
    options('backdrop', again);
    if (settings.backdrop === 'blur') slide(t('Kekuatan kabur', 'Blur strength'), 'blur', 0, 100, { unit: '%' });
    slide(t('Gelapkan latar', 'Darken it'), 'dim', 0, 80, { unit: '%' });
    about(t('Latarnya dipisahkan dari orangnya di HP ini, tanpa internet.', 'You are separated from the backdrop on this phone, without internet.'));
  },
  gear() {
    title(t('Setelan', 'Outfits'));
    const same = menu.outfits.find(([, outfit]) => Object.entries(outfit).every(([name, value]) => settings[name] === value));
    picks([[null, t('Tanpa', 'None')], ...menu.outfits.map(outfit => [outfit, label(outfit[0])])], same ?? (settings.hat + settings.glasses + settings.extra === 'offoffoff' ? null : 0), outfit => { change(outfit ? outfit[1] : { hat: 'off', glasses: 'off', extra: 'off' }); again(); });
    for (const [name, text] of [['hat', t('Kepala', 'Head')], ['glasses', t('Kacamata', 'Glasses')], ['extra', t('Wajah', 'Face')]]) {
      title(text);
      picks(menu[name].map(([value, names]) => [value, label(names)]), settings[name], value => change({ [name]: value }), gearTile(name));
    }
    // Bentuk yang dipakai dipasang lagi setelah gambar-gambar kecilnya selesai
    core.settings({ ...settings, hat: 'off', glasses: 'off', extra: 'off' });
    painter.setGear([0, 1, 2].map(i => core.gear(i)));
    change();
  },
  move() {
    title(t('Gerakan kamera', 'Camera moves'));
    options('cameraMove', again);
    const kind = settings.cameraMove;
    if (kind === 'off') return about(t('Kameranya bergerak sendiri mengikuti lagu, lengkap dengan liriknya.', 'The camera moves by itself with the song, and the lyrics move along.'));
    about(label(MOVES[kind]));
    slide(t('Kekuatan', 'Strength'), 'movePower', 10, 100, { unit: '%' });
    if (kind === 'spin' || kind === 'whip') about(t('Makin kuat, makin sering.', 'Stronger means more often.'));
    else if (!canMix()) about(t('HP tidak bisa mendengar suara aplikasi lain, jadi gerakannya mengikuti kata di lirik. Untuk mengikuti beat aslinya, putar lagu dari Koleksi.', 'Phones cannot listen to other apps, so the moves follow the words of the lyrics. To follow the real beat, play a song from your Library.'));
  },
  lyrics() {
    if (edit.on) {
      if (!song.lines.length) return about(t('Pilih lagunya dulu di bagian Lagu. Sesudah itu liriknya bisa dipindahkan ke mana saja.', 'Choose a song first under Song. Then you can move the lyrics anywhere.'));
      const move = values => { Object.assign(layer.lyric, values); layer.choose(layer.lyric); layer.redraw(); };
      about(t('Geser liriknya langsung di gambar. Cubit atau tarik pojoknya untuk mengubah ukuran.', 'Drag the lyrics right on the picture. Pinch or pull the corner to resize.'));
      const row = add('div', { className: 'row' });
      for (const [text, values] of [[t('Atas', 'Top'), { x: 0.5, y: 0.2 }], [t('Tengah', 'Middle'), { x: 0.5, y: 0.5 }], [t('Bawah', 'Bottom'), { x: 0.5, y: 0.78 }], [t('Lurus', 'Straight'), { turn: 0 }]]) add('button', { className: 'pick', textContent: text, onclick: () => move(values) }, row);
      slideOwn(t('Ukuran', 'Size'), layer.lyric.size, 0.3, 4, 0.05, v => v.toFixed(1) + 'x', size => move({ size }));
      picks([['front', t('Di depan orang', 'In front of people')], ['behind', t('Di belakang orang', 'Behind people')]], settings.person === 'behind' ? 'behind' : 'front', person => change({ person }));
    }
    title(t('Gerak', 'Motion'));
    const values = change => Object.entries(change).every(([name, value]) => settings[name] === value);
    const now = menu.motions.find(motion => values(motion[1]));
    picks(menu.motions.map(motion => [motion, label(motion[0])]), now, motion => change(motion[1]));
    title(t('Efek mengelilingi orang', 'Effects around you'));
    options('effect', again);
    if (settings.effect === 'off') {
      title(t('Susunan', 'Layout'));
      options('mode');
      if (!edit.on) { title(t('Letak', 'Place')); options('person'); }
    }
    title(t('Warna', 'Color'));
    const row = add('div', { className: 'row' });
    for (const [names, textColor, highlightColor] of menu.colors) {
      const button = add('button', { className: 'color', ariaLabel: label(names) }, row);
      [textColor, highlightColor].forEach(color => add('i', { style: 'background:' + color }, button));
      button.setAttribute('aria-pressed', settings.textColor === textColor && settings.highlightColor === highlightColor);
      button.onclick = () => { row.querySelectorAll('button').forEach(b => b.setAttribute('aria-pressed', b === button)); change({ textColor, highlightColor }); };
    }
    title(t('Font', 'Font'));
    options('font');
    title(t('Elemen', 'Elements'));
    options('decor');
    slide(t('Ukuran huruf', 'Text size'), 'fontSize', 15, 60);
    title('Romaji');
    picks([[true, t('Nyala', 'On')], [false, t('Mati', 'Off')]], settings.romaji, romaji => change({ romaji }));
    about(t('Cara baca lirik Jepang, tampil kecil di bawahnya.', 'How to read Japanese lyrics, shown small below them.'));
    slide(t('Geser semua', 'Shift all songs'), 'timing', -3, 3, { step: 0.1, unit: t(' dtk', ' s') });
  },
  music() {
    if (song.own?.player) return turnTo('library');
    if (phone && !canHear() && !edit.on) {
      title(t('Hubungkan musik', 'Connect your music'));
      about(t('Android hanya memberi tahu lagu yang sedang diputar kepada aplikasi dengan izin akses notifikasi. Utakaze memakainya untuk judul dan posisi lagu saja. Isi notifikasi Anda tidak dibaca atau disimpan.', 'Android only tells apps with notification access which song is playing. Utakaze uses it for the song title and position only. Your notifications are not read or stored.'));
      add('button', { className: 'wide', textContent: t('Buka pengaturan izin', 'Open the permission settings'), onclick: () => phone.allowMusic() });
      about(t('Kalau pilihannya abu-abu atau ditolak: buka info aplikasi, tekan titik tiga di kanan atas, lalu pilih Izinkan setelan terbatas. Android meminta ini untuk aplikasi di luar Play Store.', 'If the switch is grey or refused: open the app info, press the three dots at the top right, then choose Allow restricted settings. Android asks this for apps from outside the Play Store.'));
      add('button', { className: 'quiet', textContent: t('Buka info aplikasi', 'Open the app info'), onclick: () => phone.appInfo() });
    }
    if (!phone || edit.on) ownSong(); else {
    title(t('Ambil lagu dari', 'Read the song from'));
    picks([['auto', t('Otomatis', 'Automatic')], ['spotify', 'Spotify'], ['youtube', 'YouTube Music']], own.source, source => { changeOwn({ source }); if (song.demo) { playDemo(false); again(); } });
    }
    if (!edit.on) library.lyricTools();
    add('button', { className: 'quiet', textContent: song.demo ? t('Hentikan lagu contoh', 'Stop the sample song') : t('Coba dengan lagu contoh', 'Try it with a sample song'), onclick: () => { playDemo(!song.demo); again(); } });
    about(t('Lirik dari LRCLIB. Lagu contoh tidak bersuara.', 'Lyrics from LRCLIB. The sample song is silent.'));
  },
  more() {
    title(t('Kualitas foto dan video', 'Photo and video quality'));
    picks([[true, 'Full HD'], [false, 'HD']], own.full, full => { if (!isFilming()) { changeOwn({ full }); openCamera(); } });
    if (phone) {
      title(t('Arah layar', 'Screen direction'));
      picks([['auto', t('Ikuti HP', 'Follow the phone')], ['tall', t('Tegak', 'Portrait')], ['wide', t('Mendatar', 'Landscape')]], own.turn, turn => { if (!isFilming()) { changeOwn({ turn }); phone.turn(turn); } });
    }
    if (phone?.canFloat()) {
      title(t('Di atas aplikasi lain', 'On top of other apps'));
      add('button', { className: 'wide', textContent: t('Tampilkan sekarang', 'Show it now'), onclick: floatNow });
      picks([[false, t('Hanya lewat tombol', 'Only with the button')], [true, t('Setiap pindah aplikasi', 'Whenever I switch apps')]], own.float, float => changeOwn({ float }));
      about(t('Gambarnya menjadi jendela kecil dan kameranya tetap menyala. Kalau aplikasi lain memakai kamera, misalnya panggilan video, gambar di sini berhenti.', 'The picture becomes a small window and the camera stays on. If another app uses the camera, such as a video call, the picture here stops.'));
    }
    title(t('Suara video', 'Video sound'));
    picks([[true, t('Mikrofon', 'Microphone')], ...canMix() || own.voice === 'song' ? [['song', t('Lagu dari Koleksi', 'Song from Library')]] : [], [false, t('Tanpa suara', 'No sound')]], own.voice, voice => { changeOwn({ voice }); again(); });
    if (own.voice === 'song') about(t('Lagunya masuk ke video langsung dari berkasnya, tanpa suara sekitar. Kalau tidak ada lagu dari Koleksi yang diputar, mikrofon yang dipakai.', 'The song goes into the video straight from its file, without sounds around you. If no song from your Library is playing, the microphone is used.')); else
    about(!phone ? t('iPhone bisa menghentikan lagu saat mikrofon dipakai. Paling aman, putar lagunya dari perangkat lain lewat pengeras suara.', 'iPhone may stop the song while the microphone is in use. It is safest to play it from another device through a speaker.') : t('Android tidak mengizinkan aplikasi merekam suara Spotify langsung. Putar lagunya lewat pengeras suara supaya ikut terekam.', 'Android does not let apps record Spotify directly. Play the song through the speaker so it is recorded too.'));
    title(t('Pembaruan otomatis', 'Automatic updates'));
    picks([[true, t('Nyala', 'On')], [false, t('Mati', 'Off')]], settings.updates, updates => change({ updates }));
    about([version && t('Versi ', 'Version ') + version + '.', state].filter(Boolean).join(' '));
    add('button', { className: 'quiet', textContent: t('Periksa sekarang', 'Check now'), onclick: async event => { event.target.textContent = t('Memeriksa', 'Checking'); await checkUpdate(); refreshPanel('more'); } });
    if (/iPhone|iPad/.test(navigator.userAgent) && !navigator.standalone) {
      title(t('Pasang di layar utama', 'Add to your home screen'));
      about(t('Di Safari, tekan tombol Bagikan, lalu pilih Tambah ke Layar Utama. Sesudah itu Utakaze terbuka seperti aplikasi biasa.', 'In Safari, press the Share button, then choose Add to Home Screen. Utakaze then opens like any other app.'));
    }
    title(t('Bantuan', 'Help'));
    add('button', { className: 'quiet', textContent: t('Buka panduan', 'Open the guide'), onclick: () => turnTo('guide') });
    title(t('Bahasa', 'Language'));
    picks([['id', 'Indonesia'], ['en', 'English']], settings.language, language => { change({ language }); writeAll(); again(); });
  },
};

export function openPanel(name) {
  current = name;
  panel.hidden = !name;
  panel.innerHTML = '';
  panel.scrollTop = 0;
  if (!name) return;
  if (isHome()) add('button', { className: 'done', textContent: t('Tutup', 'Close'), onclick: () => document.getElementById('scrim').click() });
  const pages = edit.on ? groupOf(name)?.[2] ?? [] : !isHome() && !song.own?.player && ['music', 'library'].includes(name) ? ['music', 'library'] : [];
  if (pages.length > 1) {
    const row = add('div', { className: 'pages' });
    for (const page of pages) add('button', { textContent: label(PAGE_NAMES[page]), onclick: () => turnTo(page) }, row).setAttribute('aria-pressed', page === name);
  }
  PAGES[name]?.();
}

/** Membuat ulang panel ini kalau sedang terbuka. */
export function refreshPanel(name) {
  if (name !== current || !name) return;
  const place = panel.scrollTop;
  panel.style.animation = 'none';
  openPanel(name);
  panel.scrollTop = place;
}

// Halaman koleksi lagu, lirik buatan sendiri, dan setelan favorit.
import { change, changeOwn, own, song, songPlace, t, openCamera, tell, turnTo } from './app.js';
import { refreshPanel } from './panel.js';
import { hideHome, isHome } from './home.js';
import * as songs from './songs.js';

const ICONS = { previous: 'M18 6v12L9 12zM6 6v12', next: 'M6 6v12l9-6zM18 6v12', play: 'M8 5l11 7-11 7z', pause: 'M8 5v14M16 5v14', shuffle: 'M4 7h3c5 0 5 10 10 10h3M4 17h3c1.700 0 2.800-1.200 3.700-2.600M13.300 9.600C14.200 8.200 15.300 7 17 7h3M17.500 4.500L20 7l-2.500 2.500M17.500 14.500L20 17l-2.500 2.500', all: 'M5 11V9.500A2.500 2.500 0 0 1 7.500 7H19M16.500 4.500L19 7l-2.500 2.500M19 13v1.500a2.500 2.500 0 0 1-2.500 2.500H5M7.500 19.500L5 17l2.500-2.500' };
ICONS.off = ICONS.all;
ICONS.one = ICONS.all + 'M11 10.800l1.300-.8v4.200';
const icon = name => `<svg viewBox="0 0 24 24"><path d="${ICONS[name]}"/></svg>`;
const time = seconds => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, '0')}`;

let list = null, words = '', erase = false, most = 100, forLyrics = false, renaming = -1;
/** Lirik yang sedang diberi waktu dengan mengetuk. */
let tap = null;

const chooser = document.getElementById('songs');
function choose(lyrics) {
  forLyrics = lyrics;
  chooser.multiple = !lyrics;
  chooser.value = '';
  chooser.click();
}
chooser.onchange = async () => {
  const files = [...chooser.files];
  if (!files.length) return;
  tell(t('Membuka', 'Opening'));
  if (!forLyrics) return songs.addSongs(files);
  const text = await songs.textOf(files[0]);
  if (await songs.saveLyrics(song.id, text)) tell(t('Lirik dipasang', 'Lyrics added'));
  else if (text.trim() && text.length < 20000) { tap = begin(text); turnTo('tap'); }
  else tell(t('Tidak ada lirik di berkas itu', 'There are no lyrics in that file'));
};
const begin = text => ({ lines: text.split('\n').map(line => line.trim()).filter(line => line && !/^\[.*\]$/.test(line)), times: [], id: song.id });

export const libraryPages = ({ add, title, about, picks, slideOwn, actions }) => {
  /** Tombol dan garis waktu untuk lagu yang diputar dari koleksi. */
  function deck() {
    const box = add('div', { className: 'deck' }), tune = songs.now();
    add('b', { textContent: tune.title }, box);
    if (tune.artist) add('small', { textContent: tune.artist }, box);
    const line = slideOwn('', songs.place(), 0, Math.max(1, songs.audio.duration || tune.duration || 1), 0.1, time, value => { songs.audio.currentTime = value; });
    box.append(line.parentElement);
    const row = add('div', {}, box);
    const button = (name, label, work, on) => { const made = add('button', { innerHTML: icon(name), ariaLabel: label, onclick: work, className: name === 'play' || name === 'pause' ? 'main' : '' }, row); if (on !== undefined) made.setAttribute('aria-pressed', on); };
    button('shuffle', t('Acak', 'Shuffle'), () => { changeOwn({ shuffle: !own.shuffle }); songs.newOrder(); refreshPanel('library'); }, own.shuffle);
    button('previous', t('Sebelumnya', 'Previous'), () => songs.step(false));
    song.playing ? button('pause', t('Jeda', 'Pause'), songs.toggle) : button('play', t('Putar', 'Play'), songs.toggle);
    button('next', t('Berikutnya', 'Next'), () => songs.step(true));
    button(own.repeat, { off: t('Tidak diulang', 'No repeat'), all: t('Ulangi semua', 'Repeat all'), one: t('Ulangi satu lagu', 'Repeat one') }[own.repeat], () => { changeOwn({ repeat: { off: 'all', all: 'one', one: 'off' }[own.repeat] }); refreshPanel('library'); }, own.repeat !== 'off');
    const follow = setInterval(() => {
      if (!line.isConnected) return clearInterval(follow);
      if (document.activeElement === line && line.matches(':active')) return;
      line.value = songs.place();
      line.paint();
    }, 500);
  }

  /** Geseran waktu dan lirik buatan sendiri untuk lagu yang sedang tampil. */
  function lyricTools() {
    if (!song.title || song.demo || !song.id) return;
    title(t('Lirik lagu ini', 'Lyrics for this song'));
    if (song.lines.length) slideOwn(t('Geser waktu', 'Shift timing'), songs.shift(), -5, 5, 0.1, value => value.toFixed(1) + t(' dtk', ' s'), songs.setShift);
    if (song.status === 'Plain' && song.plain) add('button', { className: 'wide', textContent: t('Beri waktu dengan mengetuk', 'Time them by tapping'), onclick: () => { tap = begin(song.plain); turnTo('tap'); } });
    actions([t('Tempel teks lirik', 'Paste lyrics'), () => { tap = null; turnTo('tap'); }], [t('Pilih berkas .lrc', 'Choose an .lrc file'), () => choose(true)], ...song.status === 'Own' ? [[t('Hapus lirik sendiri', 'Remove my lyrics'), async () => { await songs.removeLyrics(song.id); refreshPanel('music'); refreshPanel('library'); }]] : []);
  }

  return {
    lyricTools,
    library() {
      if (songs.now()) {
        deck();
        if (isHome()) add('button', { className: 'wide', textContent: t('Tampilkan liriknya di kamera', 'Show the lyrics on the camera'), onclick: () => { hideHome(); openCamera(); } });
        if (!isHome()) lyricTools();
      } else title(t('Koleksi lagu', 'Song library'));
      const { library } = songs;
      if (list !== null && !library.lists[list]) list = null;
      add('button', { className: library.songs.length ? 'quiet' : 'wide', textContent: t('Tambah lagu atau playlist', 'Add songs or playlists'), onclick: () => choose(false) });
      if (!library.songs.length && !library.lists.length) about(t('Pilih berkas musik di HP ini: MP3, M4A, FLAC, dan lainnya. Lagunya disalin ke Utakaze dan bisa diputar tanpa internet, lengkap dengan liriknya.', 'Choose music files on this phone: MP3, M4A, FLAC and more. They are copied into Utakaze and play without internet, lyrics included.'));
      if (library.lists.length) picks([[null, t('Semua lagu', 'All songs')], ...library.lists.map((one, i) => [i, one.name])], list, value => { [list, erase, most] = [value, false, 100]; refreshPanel('library'); });
      const all = songs.songsOf(list);
      if (all.length > 12) {
        const input = add('input', { type: 'search', className: 'find', value: words, placeholder: t('Cari di daftar ini', 'Search this list'), autocomplete: 'off' });
        input.oninput = () => { words = input.value; most = 100; rows(); };
      }
      const box = add('div');
      const rows = () => {
        box.innerHTML = '';
        const wanted = words.toLowerCase(), shown = all.filter(tune => all.length <= 12 || !wanted || (tune.title + ' ' + tune.artist).toLowerCase().includes(wanted));
        for (const tune of shown.slice(0, most)) {
          const row = add('button', { className: 'list' + (tune.file ? '' : ' missing'), textContent: tune.title, disabled: !tune.file }, box);
          add('small', { textContent: erase && tune.file ? t('Ketuk untuk menghapus dari Utakaze', 'Tap to remove from Utakaze') : tune.file ? [tune.artist, tune.duration && time(tune.duration)].filter(Boolean).join(', ') : [tune.artist, t('berkasnya belum ada', 'file not added yet')].filter(Boolean).join(', ') }, row);
          row.setAttribute('aria-current', !!tune.file && songs.now()?.file === tune.file);
          row.onclick = erase ? async () => { await songs.removeSong(tune); refreshPanel('library'); } : () => songs.playSongs(shown, tune);
        }
        if (shown.length > most) add('button', { className: 'quiet', textContent: t('Tampilkan lainnya', 'Show more'), onclick: () => { most += 200; rows(); } }, box);
        if (!shown.length && wanted) add('p', { textContent: t('Tidak ada yang cocok.', 'Nothing matches.') }, box);
      };
      rows();
      const missing = list === null ? 0 : all.filter(tune => !tune.file).length;
      if (missing) about(t(`${missing} lagu di playlist ini belum punya berkas. Tambahkan berkas musiknya, dan lagunya cocok sendiri.`, `${missing} songs in this playlist have no file yet. Add the music files and they match by themselves.`));
      if (library.songs.length || list !== null) actions(...library.songs.length ? [[erase ? t('Selesai menghapus', 'Done removing') : t('Hapus lagu', 'Remove songs'), () => { erase = !erase; refreshPanel('library'); }]] : [], ...list !== null ? [[t('Hapus playlist ini', 'Remove this playlist'), async () => { await songs.removeList(list); list = null; refreshPanel('library'); }]] : [], ...songs.now() ? [[t('Tutup pemutar', 'Close the player'), () => songs.closePlayer()]] : []);
      const help = add('details');
      add('summary', { textContent: t('Memindahkan playlist Spotify', 'Bringing a Spotify playlist') }, help);
      for (const text of [
        t('1. Di spotify.com, buka Akun, lalu Privasi akun, dan minta unduhan data akun Anda. Spotify mengirim emailnya dalam beberapa hari.', '1. On spotify.com, open Account, then Account privacy, and request a download of your account data. Spotify emails it within a few days.'),
        t('2. Buka berkas zip-nya, lalu tambahkan Playlist1.json di sini. Daftar CSV, M3U, dan teks "Penyanyi - Judul" juga bisa.', '2. Open the zip file, then add Playlist1.json here. CSV, M3U and "Artist - Title" text lists work too.'),
        t('3. Yang dipindahkan adalah daftar lagunya. Lagu unduhan Spotify terkunci dan hanya bisa diputar di Spotify, jadi berkas musiknya harus milik Anda sendiri.', '3. The list of songs is what moves over. Songs downloaded in Spotify are locked and only play in Spotify, so the music files must be your own.'),
      ]) add('p', { textContent: text }, help);
    },

    /** Menempel lirik, lalu memberi waktu dengan mengetuk mengikuti lagunya. */
    tap() {
      const back = () => { tap = null; turnTo(song.own?.player ? 'library' : 'music'); };
      if (tap && tap.id !== song.id) tap = null; // Lagunya sudah berganti
      if (!tap) {
        title(t('Tempel teks lirik', 'Paste the lyrics'));
        const text = add('textarea', { className: 'words', placeholder: t('Satu baris lagu di setiap baris', 'One line of the song per line') });
        about(t('Kalau teksnya sudah berisi waktu seperti [00:12.30], liriknya langsung dipasang.', 'If the text already has times like [00:12.30], the lyrics are used right away.'));
        add('button', { className: 'wide', textContent: t('Lanjut', 'Next'), onclick: async () => {
          if (await songs.saveLyrics(song.id, text.value)) { tell(t('Lirik dipasang', 'Lyrics added')); return back(); }
          const next = begin(text.value);
          if (!next.lines.length) return text.focus();
          tap = next;
          refreshPanel('tap');
        } });
        add('button', { className: 'quiet', textContent: t('Batal', 'Cancel'), onclick: back });
        return;
      }
      const at = tap.times.length, done = at === tap.lines.length;
      title(done ? t('Semua baris sudah punya waktu', 'Every line has a time') : t('Ketuk saat baris berwarna mulai dinyanyikan', 'Tap when the colored line starts'));
      const page = add('div', { className: 'taps' });
      tap.lines.slice(Math.max(0, at - 1), Math.max(0, at - 1) + 4).forEach((line, i) => add('p', { textContent: line, className: i + Math.max(0, at - 1) === at ? 'now' : '' }, page));
      if (!done) {
        const button = add('button', { className: 'wide tap', textContent: `${t('Ketuk', 'Tap')}  ${at} / ${tap.lines.length}` });
        // Jari selalu sedikit terlambat dari telinga
        button.onpointerdown = event => { event.preventDefault(); tap.times.push(Math.max(songPlace() - 0.12, (tap.times.at(-1) ?? -0.05) + 0.05)); refreshPanel('tap'); };
      } else add('button', { className: 'wide', textContent: t('Simpan', 'Save'), onclick: async () => {
        const two = value => String(Math.floor(value)).padStart(2, '0');
        await songs.saveLyrics(tap.id, tap.lines.map((line, i) => `[${two(tap.times[i] / 60)}:${(tap.times[i] % 60).toFixed(2).padStart(5, '0')}]${line}`).join('\n'));
        tell(t('Lirik dipasang', 'Lyrics added'));
        back();
      } });
      actions(...song.own?.player ? [[t('Lagu dari awal', 'Song from the start'), () => { tap.times = []; songs.audio.currentTime = 0; songs.audio.play().catch(() => {}); refreshPanel('tap'); }]] : [], ...at ? [[t('Mundur satu', 'Undo one'), () => { tap.times.pop(); refreshPanel('tap'); }]] : [], [t('Batal', 'Cancel'), back]);
      if (!at && !song.own?.player) about(t('Putar lagunya dari awal di pemutar musik Anda, lalu mulai mengetuk.', 'Play the song from the start in your music app, then begin tapping.'));
    },

    saved() {
      const { favorites } = songs, active = favorites.findIndex(one => songs.isActive(one.look));
      if (favorites.length) picks(favorites.map((one, i) => [i, one.name]), active, i => { change(structuredClone(favorites[i].look)); refreshPanel('saved'); });
      else about(t('Simpan filter, warna, lirik, dan aksesori yang sedang dipakai, lalu pasang lagi kapan saja dengan satu ketukan.', 'Save the filter, colors, lyrics and accessories you are using, then put them back any time with one tap.'));
      if (active >= 0) {
        if (renaming === active) {
          const form = add('form'), input = add('input', { value: favorites[active].name, maxLength: 30, enterKeyHint: 'done', autocomplete: 'off' }, form);
          add('button', { textContent: t('Simpan', 'Save') }, form);
          form.onsubmit = event => { event.preventDefault(); favorites[active].name = input.value.trim() || favorites[active].name; renaming = -1; songs.saveFavorites(); refreshPanel('saved'); };
        } else actions([t('Ganti nama', 'Rename'), () => { renaming = active; refreshPanel('saved'); }], [t('Hapus', 'Remove'), () => { favorites.splice(active, 1); songs.saveFavorites(); refreshPanel('saved'); }]);
      } else add('button', { className: 'wide', textContent: t('Simpan tampilan sekarang', 'Save the current look'), onclick: () => {
        let number = favorites.length + 1;
        while (favorites.some(one => one.name === t('Favorit ', 'Favorite ') + number)) number++;
        favorites.push({ name: t('Favorit ', 'Favorite ') + number, look: songs.lookNow() });
        renaming = favorites.length - 1;
        songs.saveFavorites();
        refreshPanel('saved');
      } });
    },
  };
};

// Penghubung ke inti Rust (utakaze.wasm). Data ditulis ke memorinya, lalu hasilnya dibaca.
/** Penyimpanan kecil di HP, untuk pengaturan. */
export const read = (key, other) => { try { return JSON.parse(localStorage.getItem(key)) ?? other; } catch { return other; } };
export const keep = (key, value) => { try { localStorage.setItem(key, JSON.stringify(value)); } catch { /* penyimpanannya penuh atau dimatikan */ } };

const encoder = new TextEncoder(), decoder = new TextDecoder();

export async function load() {
  const module = await WebAssembly.compile(await (await fetch('utakaze.wasm')).arrayBuffer());
  const core = new Core();
  const instance = await WebAssembly.instantiate(module, { env: { piece: (...a) => core.piece(...a) } });
  core.raw = instance.exports;
  return [core, module];
}

export class Core {
  onPiece = null;

  piece(at, x, y, width, height, behind) {
    this.onPiece?.(new Uint8Array(this.raw.memory.buffer, at, width * height * 4), x, y, width, height, behind);
  }

  // Alamatnya diminta dulu, karena memorinya bisa berpindah saat bertambah
  put(bytes) {
    const at = this.raw.space(bytes.length);
    new Uint8Array(this.raw.memory.buffer).set(bytes, at);
    return bytes.length;
  }

  say(value) { return this.put(encoder.encode(JSON.stringify(value))); }

  hear(length) { return JSON.parse(decoder.decode(new Uint8Array(this.raw.memory.buffer, this.raw.output(), length))); }

  menu() { return this.hear(this.raw.menu()); }
  settings(settings) { return this.raw.settings(this.say(settings)); }
  curves() { return new Uint8Array(this.raw.memory.buffer, this.raw.curves(), 1024).slice(); }
  tone() { return new Float32Array(this.raw.memory.buffer, this.raw.tone(), 12).slice(); }

  gear(part) {
    const at = this.raw.gear(part), view = new DataView(this.raw.memory.buffer);
    const [v, vn, t, tn] = [0, 4, 8, 12].map(i => view.getUint32(at + i, true));
    return { vertices: new Float32Array(this.raw.memory.buffer, v, vn), triangles: new Uint32Array(this.raw.memory.buffer, t, tn) };
  }

  image(at, width, height) { return new ImageData(new Uint8ClampedArray(this.raw.memory.buffer, at, width * height * 4).slice(), width, height); }
  frame(width, height) { return this.image(this.raw.frame_image(width, height), width, height); }
  sticker(key, size) { return this.image(this.raw.sticker_image(this.say(key), size), size, size); }

  findLyrics(question) { return this.hear(this.raw.find_lyrics(this.say(question))); }
  song(song) { this.raw.song(song ? this.say(song) : 0); }
  demoSong() { return this.hear(this.raw.demo_song()); }
  music(playing) { this.raw.music(playing ? this.say(playing) : 0, Date.now()); }
  person(numbers) { this.raw.person(this.put(new Uint8Array(numbers.buffer, numbers.byteOffset, numbers.byteLength))); }
  /** Judul dan panjang lagu. Cukup awal dan akhir berkasnya yang dibaca. */
  async tags(file) {
    const most = 3 << 20, name = encoder.encode(file.name), cut = Math.max(most, file.size - most);
    const [head, tail] = await Promise.all([file.slice(0, most), file.slice(cut)].map(part => part.arrayBuffer()));
    const all = new Uint8Array(name.length + head.byteLength + tail.byteLength);
    all.set(name);
    all.set(new Uint8Array(head), name.length);
    all.set(new Uint8Array(tail), name.length + head.byteLength);
    return this.hear(this.raw.read_tags(this.put(all), name.length, head.byteLength, file.size));
  }
  lists(name, text) { return this.hear(this.raw.read_lists(this.say([name, text]))); }
  openList(library, list) { return this.hear(this.raw.open_list(this.say([library, list]))); }
  nameSong(title, artist) { return this.hear(this.raw.name_song(this.say([title, artist]))); }
  timed(text, duration) { return this.hear(this.raw.read_lyrics(this.say([text, duration]))); }
  /** Gerakan kamera untuk gambar ini, atau null kalau diam. */
  camera(now, delta, position, playing) { const at = this.raw.camera(now, delta, position, playing); return at ? new Float32Array(this.raw.memory.buffer, at, 13).slice() : null; }
  book(bytes) { this.put(bytes); this.raw.reading_book(); }

  font(kind, bytes) { this.put(bytes); this.raw.font(kind); }
}

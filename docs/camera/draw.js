// Semua gambar dibuat oleh kartu grafis: warna, latar kabur, aksesori 3D, lalu lirik.
// Urutan dan rumusnya sama dengan versi Windows (src/look.rs dan src/wear/shape.rs).

const QUAD = `#version 300 es
in vec2 corner; uniform vec4 box; uniform float up; uniform vec4 move; uniform float wide; out vec2 uv; out vec2 inside;
void main() { inside = corner; uv = box.xy + corner * box.zw;
  if (move.z > 0.0) { vec2 d = (uv - 0.5) * vec2(wide, 1) * move.z; float s = sin(move.w), c = cos(move.w); uv = move.xy + vec2(d.x * c - d.y * s, d.x * s + d.y * c) / vec2(wide, 1); }
  vec2 p = uv * 2.0 - 1.0; gl_Position = vec4(p.x, up > 0.5 ? -p.y : p.y, 0, 1); }`;

const COVER = `
uniform sampler2D video, edges, gear; uniform float mirror, hasPerson, near; uniform vec2 aim;
vec3 camera(vec2 at) { at = (at - 0.5) / near + aim; return texture(video, vec2(mirror > 0.5 ? 1.0 - at.x : at.x, at.y)).rgb; }
float personAt(vec3 color, vec2 at) {
  if (hasPerson < 0.5) return 0.0;
  vec2 ab = texture(edges, at).rg;
  return clamp((ab.r * dot(color, vec3(0.3008, 0.5859, 0.1133)) + ab.g - 0.08) * 1.19, 0.0, 1.0);
}`;

const HEADER = `#version 300 es
precision highp float; precision highp sampler2D; in vec2 uv; in vec2 inside; out vec4 color;`;

// Mengecilkan gambar kamera untuk pengenal orang dan wajah
const SMALL = HEADER + COVER + `uniform vec2 grain;
void main() { vec3 c = vec3(0); for (int i = 0; i < 4; i++) c += camera(uv + (vec2(i % 2, i / 2) - 0.5) * grain * 0.5); color = vec4(c * 0.25, 1); }`;

// Warna latar tanpa orangnya. Alpha = seberapa banyak latar di titik itu.
const BEHIND = HEADER + COVER + `uniform vec2 grain;
void main() {
  vec4 sum = vec4(0);
  for (int i = 0; i < 16; i++) {
    vec2 at = uv + (vec2(i % 4, i / 4) - 1.5) * grain * 0.25;
    vec3 c = camera(at); vec4 g = texture(gear, at);
    float share = 1.0 - max(personAt(c, at), g.a) + 0.004;
    sum += vec4((c * (1.0 - g.a) + g.rgb) * share, share);
  }
  color = sum / 16.0;
}`;

const BLUR = HEADER + `uniform sampler2D source; uniform vec2 step; uniform float sigma;
void main() {
  vec4 sum = texture(source, uv); float total = 1.0;
  for (float i = 1.0; i < 32.0; i += 2.0) {
    if (i > sigma * 2.6) break;
    // Dua titik dibaca sekaligus di antara keduanya
    float a = exp(-0.5 * i * i / (sigma * sigma)), b = exp(-0.5 * (i + 1.0) * (i + 1.0) / (sigma * sigma)), w = a + b, at = i + b / w;
    sum += (texture(source, uv + step * at) + texture(source, uv - step * at)) * w; total += 2.0 * w;
  }
  color = sum / total;
}`;

const FINAL = HEADER + COVER + `
uniform sampler2D soft, curves; uniform float tone[12]; uniform float time, compare; uniform vec2 size;
float hash(vec2 p) { vec3 q = fract(vec3(p.xyx) * 0.1031); q += dot(q, q.yzx + 33.33); return fract((q.x + q.y) * q.z); }
void main() {
  vec3 c = camera(uv);
  if (uv.x > compare) { color = vec4(c, 1); return; }
  vec4 g = texture(gear, uv);
  float who = max(personAt(c, uv), g.a);
  c = c * (1.0 - g.a) + g.rgb;
  float saturation = tone[0];
  if (hasPerson > 0.5) {
    if (tone[4] == 1.0) { vec4 s = texture(soft, uv); c = mix(s.rgb / max(s.a, 0.0001), c, who); }
    else if (tone[4] == 2.0) saturation *= who;
    else if (tone[4] == 3.0) c = mix(mix(vec3(tone[6], tone[7], tone[8]), vec3(tone[9], tone[10], tone[11]), uv.y), c, who);
  }
  float light = dot(c, vec3(0.3008, 0.5859, 0.1133));
  c = light + (c - light) * saturation;
  if (tone[2] > 0.0) { vec2 p = floor(uv * size) + time; c += (hash(p) + hash(p + 71.7) - 1.0) * tone[2]; }
  c = clamp(c, 0.0, 1.0) * 0.99609 + 0.00195;
  c = vec3(texture(curves, vec2(c.r, 0.5)).r, texture(curves, vec2(c.g, 0.5)).g, texture(curves, vec2(c.b, 0.5)).b);
  float shine = 1.0 - tone[3] * (hasPerson > 0.5 ? 1.0 - who : 1.0);
  vec2 d = uv * 2.0 - 1.0; float far = min(dot(d, d) * 0.5, 1.0);
  color = vec4(c * shine * max(1.0 - tone[1] * far * far * 1.6, 0.0), 1);
}`;

const PIECE = HEADER + COVER + `uniform sampler2D source; uniform float behind;
void main() {
  vec4 c = texture(source, inside).bgra;
  if (behind > 0.5 && c.a > 0.0) c *= 1.0 - max(personAt(camera(uv), uv), texture(gear, uv).a);
  color = c;
}`;

const LAYER = HEADER + `uniform sampler2D source; void main() { color = texture(source, uv); }`;

// Kamera yang bergerak mengikuti beat. Rumusnya sama dengan `film` di src/moves.rs.
const MOTION = HEADER + `uniform sampler2D source; uniform float shot[13]; uniform float wide;
float noise(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
vec3 see(vec2 at) { at = mod(at, 2.0); return texture(source, 1.0 - abs(1.0 - at)).rgb; }
vec2 place(vec4 take) {
  vec2 d = (uv - 0.5) * vec2(wide, 1) / take.z; float s = sin(take.w), c = cos(take.w);
  return take.xy + vec2(d.x * c + d.y * s, d.y * c - d.x * s) / vec2(wide, 1);
}
void main() {
  vec4 from = vec4(shot[0], shot[1], shot[2], shot[3]), to = vec4(shot[4], shot[5], shot[6], shot[7]);
  vec3 c = vec3(0);
  if (from != to) {
    // Setiap titik memakai saat yang sedikit berbeda, supaya kaburnya tidak berundak
    float late = noise(floor(gl_FragCoord.xy));
    for (int i = 0; i < 10; i++) c += see(place(mix(from, to, (float(i) + late) / 10.0)));
    c /= 10.0;
  } else {
    vec2 at = place(to); float band = floor(uv.y * 22.0);
    if (shot[11] > 0.0 && noise(vec2(band, shot[12])) > 0.62) at.x += (noise(vec2(band + 40.0, shot[12])) - 0.5) * shot[11];
    c = shot[8] > 0.0 ? vec3(see(at + vec2(shot[8], 0)).r, see(at).g, see(at - vec2(shot[8], 0)).b) : see(at);
    if (shot[10] > 0.0) c = mix(c, see(place(vec4(to.xy, to.z * shot[9], to.w))), shot[10]);
  }
  color = vec4(c, 1);
}`;

const SOLID = `#version 300 es
layout(location=0) in vec3 at; layout(location=1) in vec3 normal; layout(location=2) in vec3 paint; layout(location=3) in vec3 stuff;
uniform mat3 turn; uniform vec2 center, scale; out vec3 n, base; out vec3 kind;
void main() {
  // Baris matriksnya dari Rust, jadi dikalikan dari kiri
  vec3 p = at * turn; n = normal * turn; base = paint; kind = stuff;
  float away = max(62.0 - p.z, 10.0), w = away / 62.0;
  gl_Position = vec4((center * 2.0 - 1.0) * w + 2.0 * vec2(p.x, -p.y) * scale, (140.0 * away - 2600.0) / 120.0 / 62.0, w);
}`;

const SHADE = `#version 300 es
precision highp float; in vec3 n, base, kind; uniform float light, shown; out vec4 color;
void main() {
  vec3 m = normalize(n); if (m.z < 0.0) m = -m;
  float gloss = kind.x, metalness = kind.y, alpha = clamp(kind.z, 0.0, 1.0);
  float key = max(dot(m, vec3(-0.36, 0.66, 0.66)) * 0.8 + 0.2, 0.0), bright = 0.44 + 0.16 * m.y + 0.66 * key;
  float h = max(dot(m, vec3(-0.197, 0.361, 0.911)), 0.0);
  float sharp = mix(pow(h, 24.0), pow(h, 56.0), gloss), rim = pow(1.0 - m.z, 3.0);
  float shine = gloss * (0.75 * sharp + 0.28 * rim) + (1.0 - gloss) * 0.10 * rim;
  float up = m.y * m.z * 2.0;
  float band = (up > 0.0 ? 0.80 + 0.60 * up : 0.62 - 0.40 * up) + 0.20 * sin(m.x * 6.5 + 0.8);
  vec3 plain = base * bright + shine, metal = base * (band * 0.95 + 0.25 * key) + sharp * 0.8;
  color = vec4(clamp(mix(plain, metal, metalness) * light, 0.0, 1.0) * alpha, alpha) * shown;
}`;

export class Painter {
  constructor(canvas) {
    const gl = this.gl = canvas.getContext('webgl2', { alpha: false, antialias: false, depth: false, powerPreference: 'high-performance', desynchronized: false });
    if (!gl) throw new Error('WebGL 2');
    this.canvas = canvas;
    // Latar kabur butuh warna yang lebih teliti dari 8 bit. Hampir semua HP mendukungnya.
    this.fine = !!(gl.getExtension('EXT_color_buffer_float') || gl.getExtension('EXT_color_buffer_half_float'));
    this.programs = Object.fromEntries(Object.entries({ small: [QUAD, SMALL], behind: [QUAD, BEHIND], blur: [QUAD, BLUR], final: [QUAD, FINAL], piece: [QUAD, PIECE], layer: [QUAD, LAYER], motion: [QUAD, MOTION], solid: [SOLID, SHADE] }).map(([name, code]) => [name, this.program(...code)]));
    this.quad = gl.createVertexArray();
    gl.bindVertexArray(this.quad);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]), gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
    this.empty = this.texture();
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4));
    [this.edges, this.curves, this.word] = [this.texture(), this.texture(), this.texture()];
    this.videos = [this.texture(), this.texture()];
    this.cover = null;
    this.hasPerson = false;
    this.parts = [];
    this.tone = new Float32Array(12);
    this.targets = {};
    this.gearReady = false;
  }

  program(vertex, fragment) {
    const gl = this.gl, program = gl.createProgram();
    for (const [kind, code] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]]) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, code);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader));
      gl.attachShader(program, shader);
    }
    if (vertex === QUAD) gl.bindAttribLocation(program, 0, 'corner');
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program));
    const at = {};
    for (let i = 0; i < gl.getProgramParameter(program, gl.ACTIVE_UNIFORMS); i++) {
      const name = gl.getActiveUniform(program, i).name.replace('[0]', '');
      at[name] = gl.getUniformLocation(program, name);
    }
    return { program, at };
  }

  texture() {
    const gl = this.gl, texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    for (const [name, value] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, name, value);
    return texture;
  }

  /** Tempat menggambar di luar layar, dibuat ulang hanya kalau ukurannya berubah. */
  target(name, width, height, kind = 'plain') {
    const gl = this.gl, old = this.targets[name];
    if (old?.width === width && old.height === height) return old;
    if (old) { gl.deleteFramebuffer(old.frame); gl.deleteTexture(old.texture); old.buffers?.forEach(b => gl.deleteRenderbuffer(b)); }
    const made = { width, height, frame: gl.createFramebuffer() };
    gl.bindFramebuffer(gl.FRAMEBUFFER, made.frame);
    if (kind === 'solid') {
      const samples = Math.min(4, gl.getParameter(gl.MAX_SAMPLES));
      made.buffers = [[gl.RGBA8, gl.COLOR_ATTACHMENT0], [gl.DEPTH_COMPONENT24, gl.DEPTH_ATTACHMENT]].map(([format, place]) => {
        const buffer = gl.createRenderbuffer();
        gl.bindRenderbuffer(gl.RENDERBUFFER, buffer);
        gl.renderbufferStorageMultisample(gl.RENDERBUFFER, samples, format, width, height);
        gl.framebufferRenderbuffer(gl.FRAMEBUFFER, place, gl.RENDERBUFFER, buffer);
        return buffer;
      });
    } else {
      made.texture = this.texture();
      const fine = kind === 'fine' && this.fine;
      gl.texImage2D(gl.TEXTURE_2D, 0, fine ? gl.RGBA16F : gl.RGBA8, width, height, 0, gl.RGBA, fine ? gl.HALF_FLOAT : gl.UNSIGNED_BYTE, null);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, made.texture, 0);
    }
    return this.targets[name] = made;
  }

  /** Memilih program dan tujuannya. `target` kosong = kanvas di layar. */
  use(name, target, values = {}, textures = {}) {
    const gl = this.gl, { program, at } = this.programs[name];
    target ??= this.scene;
    gl.useProgram(program);
    gl.bindFramebuffer(gl.FRAMEBUFFER, target?.frame ?? null);
    gl.viewport(0, 0, target?.width ?? this.canvas.width, target?.height ?? this.canvas.height);
    if (at.up) gl.uniform1f(at.up, target ? 0 : 1);
    if (at.box) gl.uniform4f(at.box, 0, 0, 1, 1);
    if (at.mirror) gl.uniform1f(at.mirror, this.mirror ? 1 : 0);
    if (at.near) gl.uniform1f(at.near, this.zoom ?? 1);
    if (at.aim) gl.uniform2f(at.aim, ...this.aim ?? [0.5, 0.5]);
    if (at.hasPerson) gl.uniform1f(at.hasPerson, this.hasPerson ? 1 : 0);
    const all = { video: this.videos[0], edges: this.edges, gear: this.gearReady ? this.targets.gear.texture : this.empty, ...textures };
    Object.keys(all).filter(key => at[key]).forEach((key, i) => {
      gl.activeTexture(gl.TEXTURE0 + i);
      gl.bindTexture(gl.TEXTURE_2D, all[key]);
      gl.uniform1i(at[key], i);
    });
    for (const [key, value] of Object.entries(values)) {
      if (!at[key]) continue;
      if (key === 'tone' || key === 'shot') gl.uniform1fv(at[key], value);
      else if (typeof value === 'number') gl.uniform1f(at[key], value);
      else gl.uniform2f(at[key], ...value);
    }
    gl.activeTexture(gl.TEXTURE15);
    return at;
  }

  fill() {
    this.gl.bindVertexArray(this.quad);
    this.gl.drawArrays(this.gl.TRIANGLE_STRIP, 0, 4);
  }

  /** Menyalin gambar kamera terbaru ke tempat tunggu. `show` membuatnya tampil. */
  take(video) {
    const gl = this.gl;
    gl.bindTexture(gl.TEXTURE_2D, this.videos[1]);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, video);
  }

  show() { this.videos.reverse(); }

  /** Salinan kecil dari gambar yang sedang menunggu, untuk dikenali. */
  small(width, height, into) {
    const gl = this.gl, target = this.target('small', width, height);
    gl.disable(gl.BLEND);
    this.use('small', target, { grain: [1 / width, 1 / height] }, { video: this.videos[1] });
    this.fill();
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, into);
  }

  /** Bingkai, stiker, dan teks. Kosong = tidak ada. */
  setLayer(canvas) {
    const gl = this.gl;
    if (!canvas) {
      if (this.cover) gl.deleteTexture(this.cover);
      this.cover = null;
      return;
    }
    this.cover ??= this.texture();
    gl.bindTexture(gl.TEXTURE_2D, this.cover);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, canvas);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
  }

  setEdges(edges, width, height) {
    const gl = this.gl;
    this.hasPerson = !!edges;
    if (!edges) return;
    gl.bindTexture(gl.TEXTURE_2D, this.edges);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RG16F, width, height, 0, gl.RG, gl.FLOAT, edges);
  }

  setLook(curves, tone) {
    const gl = this.gl;
    this.tone = tone;
    gl.bindTexture(gl.TEXTURE_2D, this.curves);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 256, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, curves);
  }

  setGear(parts) {
    const gl = this.gl;
    this.parts.forEach(part => { gl.deleteVertexArray(part.array); part.buffers.forEach(b => gl.deleteBuffer(b)); });
    this.parts = parts.map(({ vertices, triangles }) => {
      const array = gl.createVertexArray(), buffers = [gl.createBuffer(), gl.createBuffer()];
      gl.bindVertexArray(array);
      gl.bindBuffer(gl.ARRAY_BUFFER, buffers[0]);
      gl.bufferData(gl.ARRAY_BUFFER, vertices, gl.STATIC_DRAW);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, buffers[1]);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, triangles, gl.STATIC_DRAW);
      for (let i = 0; i < 4; i++) {
        gl.enableVertexAttribArray(i);
        gl.vertexAttribPointer(i, 3, gl.FLOAT, false, 48, i * 12);
      }
      gl.bindVertexArray(null);
      return { array, buffers, count: triangles.length };
    });
  }

  /** Aksesori 3D di setiap kepala. `heads` = 13 angka per kepala dari inti Rust. */
  dress(heads, light, [width, height] = [this.canvas.width, this.canvas.height]) {
    const gl = this.gl;
    this.gearReady = false;
    if (!heads.length || !this.parts.some(part => part.count)) return;
    const target = this.target('solid', width, height, 'solid'), result = this.target('gear', width, height);
    const at = this.use('solid', target, { light });
    gl.clearColor(0, 0, 0, 0);
    gl.enable(gl.DEPTH_TEST);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    for (const head of heads) {
      gl.clear(gl.DEPTH_BUFFER_BIT);
      gl.uniform2f(at.center, head[0], head[1]);
      gl.uniform2f(at.scale, head[2] * height / width, head[2]);
      gl.uniform1f(at.shown, head[3]);
      gl.uniformMatrix3fv(at.turn, false, head.subarray(4, 13));
      this.parts.forEach((part, i) => {
        // Kepalanya tidak digambar, hanya menutupi bagian aksesori di belakangnya
        gl.colorMask(i > 0, i > 0, i > 0, i > 0);
        gl.depthMask(i < 2);
        i === 2 ? gl.enable(gl.BLEND) : gl.disable(gl.BLEND);
        gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
        gl.bindVertexArray(part.array);
        gl.drawElements(gl.TRIANGLES, part.count, gl.UNSIGNED_INT, 0);
      });
      gl.depthMask(true);
    }
    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.BLEND);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, target.frame);
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, result.frame);
    gl.blitFramebuffer(0, 0, width, height, 0, 0, width, height, gl.COLOR_BUFFER_BIT, gl.NEAREST);
    gl.invalidateFramebuffer(gl.READ_FRAMEBUFFER, [gl.COLOR_ATTACHMENT0, gl.DEPTH_ATTACHMENT]);
    this.gearReady = true;
  }

  /** Gambar kamera dengan semua warnanya. `compare` = bagian kiri yang diolah (1 = semuanya). */
  picture(compare = 1, bare = false) {
    const gl = this.gl, { width, height } = this.canvas;
    gl.disable(gl.BLEND);
    let soft = this.empty;
    if (this.tone[4] === 1 && this.hasPerson) {
      const [w, h] = [width, height].map(v => Math.ceil(v / 8));
      const [a, b] = ['softA', 'softB'].map(name => this.target(name, w, h, 'fine'));
      const reach = Math.max(1, Math.round(Math.min(width, height) / 4 * (0.012 + 0.09 * this.tone[5]))), sigma = Math.max(0.7, reach * 0.41);
      this.use('behind', a, { grain: [1 / w, 1 / h] });
      this.fill();
      this.use('blur', b, { step: [1 / w, 0], sigma }, { source: a.texture });
      this.fill();
      this.use('blur', a, { step: [0, 1 / h], sigma }, { source: b.texture });
      this.fill();
      soft = a.texture;
    }
    this.use('final', null, { tone: this.tone, time: Math.random() * 500, compare, size: [width, height] }, { soft, curves: this.curves });
    this.fill();
    if (compare > 0 && !bare && !this.scene) this.trim();
  }

  /** Bingkai dan stiker di atas gambarnya. */
  trim() {
    if (!this.cover) return;
    const gl = this.gl;
    this.use('layer', null, {}, { source: this.cover });
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    this.fill();
  }

  /** Mulai menggambar. Dengan gerakan kamera, gambarnya disusun dulu di luar layar. */
  begin(moving) {
    const { width, height } = this.canvas;
    this.scene = moving ? this.target('scene', width, height) : null;
  }

  /** Memindahkan gambarnya ke layar, dilihat dari kamera yang bergerak. Bingkainya tetap diam. */
  finish(shot, trimmed) {
    const gl = this.gl, { width, height } = this.canvas, source = this.scene.texture;
    this.scene = null;
    gl.disable(gl.BLEND);
    this.use('motion', null, { shot, wide: width / height }, { source });
    this.fill();
    if (trimmed) this.trim();
  }

  /** Bersiap menumpuk lirik. `zoom` = ukuran lirik dibanding kanvas. */
  startPieces(width, height) {
    const gl = this.gl;
    this.pieceSize = [width, height];
    this.pieceAt = this.use('piece', null, {}, { source: this.word });
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.bindVertexArray(this.quad);
  }

  /** `move` = letak, ukuran, dan putaran pilihan pengguna, atau kosong. */
  piece(pixels, x, y, w, h, behind, move) {
    const gl = this.gl, [width, height] = this.pieceSize;
    gl.bindTexture(gl.TEXTURE_2D, this.word);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    gl.uniform4f(this.pieceAt.box, x / width, y / height, w / width, h / height);
    gl.uniform1f(this.pieceAt.behind, behind);
    gl.uniform4f(this.pieceAt.move, ...move ? [move.x, move.y, move.size, move.turn] : [0, 0, 0, 0]);
    gl.uniform1f(this.pieceAt.wide, width / height);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  }

  /** Gambar kecil sebuah aksesori untuk tombol pilihannya. */
  icon(size, head) {
    this.dress([head], 1, [size, size]);
    const gl = this.gl, pixels = new Uint8ClampedArray(size * size * 4);
    if (this.gearReady) {
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.targets.gear.frame);
      gl.readPixels(0, 0, size, size, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    }
    this.gearReady = false;
    for (let i = 0; i < pixels.length; i += 4) {
      const a = pixels[i + 3] / 255 || 1;
      for (let k = 0; k < 3; k++) pixels[i + k] /= a;
    }
    return new ImageData(pixels, size, size);
  }
}

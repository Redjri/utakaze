// Pekerja latar belakang: mengenali orang atau wajah, supaya tampilannya tidak tersendat.
let core = null;

onmessage = async ({ data }) => {
  if (data.module) {
    core = (await WebAssembly.instantiate(data.module, { env: { piece() {} } })).exports;
    postMessage({ ready: true });
    return;
  }
  const started = performance.now();
  const at = core.space(data.pixels.byteLength);
  new Uint8Array(core.memory.buffer).set(new Uint8Array(data.pixels), at);
  const found = core.look(data.width, data.height, data.want);
  const numbers = new Float32Array(core.memory.buffer, found, core.look_length()).slice();
  const size = numbers[8] * numbers[9] * 2;
  const edges = size ? new Float32Array(core.memory.buffer, core.edges(), size).slice() : null;
  postMessage({ numbers, edges, pixels: data.pixels, time: performance.now() - started }, [numbers.buffer, data.pixels, ...edges ? [edges.buffer] : []]);
};

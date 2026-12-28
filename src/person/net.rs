//! Menjalankan jaringan saraf kecil yang mengenali orang dan wajah, tanpa pustaka tambahan.
//!
//! Modelnya MediaPipe Selfie Segmentation, Face Detection, dan Face Mesh (Google, Apache 2.0), diubah menjadi berkas
//! ringkas oleh `tools/export_person_model.py`. Semua data disusun baris, kolom, lalu lapisan.
#[derive(Default, Clone)]
struct Tensor {
    h: usize,
    w: usize,
    c: usize,
    data: Vec<f32>,
}

impl Tensor {
    fn shape(&mut self, h: usize, w: usize, c: usize) {
        (self.h, self.w, self.c) = (h, w, c);
        self.data.clear();
        self.data.resize(h * w * c, 0.0);
    }
}

struct Kernel {
    h: usize,
    w: usize,
    stride: usize,
    out: usize,
    weights: Vec<f32>,
    bias: Vec<f32>,
}

enum Work {
    Conv(Kernel),
    /// Setiap lapisan dihitung sendiri-sendiri.
    Depthwise(Kernel),
    /// Memperbesar gambar dua kali.
    Grow(Kernel),
    Add(usize),
    Multiply(usize),
    Relu,
    /// Setiap lapisan punya kemiringan sendiri untuk angka minus.
    Lean(Vec<f32>),
    /// Seluruh gambar kecil dirangkum menjadi satu titik.
    Whole(Kernel),
    HardSwish,
    Sigmoid,
    Mean,
    Resize(usize, usize),
    /// Menambah lapisan kosong sampai sebanyak ini.
    Widen(usize),
    /// Mengecilkan dua kali: nilai terbesar dari setiap empat titik.
    Shrink,
}

struct Step {
    from: usize,
    to: usize,
    work: Work,
    /// Hasil yang tidak diperlukan lagi setelah langkah ini.
    done: Vec<usize>,
}

pub struct Net {
    /// Tinggi dan lebar gambar masukan.
    size: (usize, usize),
    outputs: Vec<usize>,
    steps: Vec<Step>,
    tensors: Vec<Tensor>,
    /// Memori kosong yang siap dipakai ulang.
    spare: Vec<Vec<f32>>,
}

struct Reader<'a>(&'a [u8], usize);

impl Reader<'_> {
    fn number(&mut self) -> usize {
        self.1 += 2;
        u16::from_le_bytes([self.0[self.1 - 2], self.0[self.1 - 1]]) as usize
    }

    /// Angka 16 bit (half float) diubah menjadi 32 bit.
    fn halves(&mut self, count: usize) -> Vec<f32> {
        (0..count).map(|_| {
            let bits = self.number() as u32;
            let (sign, exponent, fraction) = (bits >> 15, bits >> 10 & 31, bits & 1023);
            let value = match exponent {
                0 => fraction as f32 * 2f32.powi(-24),
                _ => f32::from_bits((exponent + 112) << 23 | fraction << 13),
            };
            if sign == 1 { -value } else { value }
        }).collect()
    }
}

impl Net {
    pub fn new(file: &[u8]) -> Net {
        let mut file = Reader(file, 4);
        let (tensors, count) = (file.number(), file.number());
        let size = (file.number(), file.number());
        let outputs = (0..file.number()).map(|_| file.number()).collect();
        let mut steps: Vec<Step> = (0..count).map(|_| {
            let kind = file.0[file.1];
            file.1 += 1;
            let [from, to, a, b, c, stride, inputs]: [usize; 7] = std::array::from_fn(|_| file.number());
            let mut kernel = |weights: usize, bias: usize| Kernel { h: a, w: b, stride, out: c, weights: file.halves(weights), bias: file.halves(bias) };
            let work = match kind {
                0 | 12 => {
                    let mut kernel = kernel(a * b * c * inputs, c);
                    // Disusun ulang menjadi [masuk][keluar], supaya bisa dihitung banyak sekaligus
                    let old = std::mem::take(&mut kernel.weights);
                    kernel.weights = vec![0.0; old.len()];
                    let taps = a * b * inputs;
                    for o in 0..c {
                        for i in 0..taps {
                            kernel.weights[i * c + o] = old[o * taps + i];
                        }
                    }
                    if kind == 12 { Work::Whole(kernel) } else { Work::Conv(kernel) }
                }
                1 => Work::Depthwise(kernel(a * b * c, c)),
                8 => Work::Grow(kernel(a * b * inputs, 1)),
                2 => Work::Add(a),
                3 => Work::Multiply(a),
                4 => Work::Relu,
                5 => Work::HardSwish,
                6 => Work::Sigmoid,
                7 => Work::Mean,
                10 => Work::Widen(a),
                11 => Work::Shrink,
                13 => Work::Lean(file.halves(a)),
                _ => Work::Resize(a, b),
            };
            Step { from, to, work, done: Vec::new() }
        }).collect();
        // Langkah terakhir yang membaca setiap hasil. Sesudahnya memorinya boleh dipakai lagi.
        for tensor in 0..tensors {
            let reads = |step: &Step| step.from == tensor || matches!(step.work, Work::Add(other) | Work::Multiply(other) if other == tensor);
            if let Some(last) = steps.iter().rposition(reads) {
                steps[last].done.push(tensor);
            }
        }
        Net { size, outputs, steps, tensors: vec![Tensor::default(); tensors], spare: Vec::new() }
    }

    /// Hasil ke-`i` dari `run` terakhir.
    pub fn output(&self, i: usize) -> &[f32] {
        &self.tensors[self.outputs[i]].data
    }

    /// Masukan: warna merah, hijau, biru setiap titik.
    pub fn run(&mut self, input: &[f32]) {
        for output in &self.outputs {
            let old = std::mem::take(&mut self.tensors[*output].data);
            self.spare.push(old);
        }
        self.tensors[0].data = self.spare.pop().unwrap_or_default();
        self.tensors[0].shape(self.size.0, self.size.1, 3);
        self.tensors[0].data.copy_from_slice(input);
        for step in &self.steps {
            // Yang paling besar dulu, supaya jarang perlu memori baru
            let largest = (0..self.spare.len()).max_by_key(|i| self.spare[*i].capacity());
            let mut out = Tensor { data: largest.map(|i| self.spare.swap_remove(i)).unwrap_or_default(), ..Default::default() };
            let from = &self.tensors[step.from];
            #[cfg(target_arch = "x86_64")]
            let fast = std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma");
            #[cfg(not(target_arch = "x86_64"))]
            let fast = false;
            if fast {
                // Aman: kemampuan prosesornya baru saja diperiksa
                #[cfg(target_arch = "x86_64")]
                unsafe { compute_fast(&step.work, from, &self.tensors, &mut out) };
            } else {
                compute(&step.work, from, &self.tensors, &mut out);
            }
            self.tensors[step.to] = out;
            for done in &step.done {
                let data = std::mem::take(&mut self.tensors[*done].data);
                self.spare.push(data);
            }
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn compute_fast(work: &Work, from: &Tensor, all: &[Tensor], out: &mut Tensor) {
    compute(work, from, all, out);
}

/// pixel[o] += jumlah source[i] * weights[i][o]. Bagian yang paling sering dijalankan.
#[inline(always)]
fn add_products(pixel: &mut [f32], source: &[f32], weights: &[f32]) {
    // Hasilnya dijumlah per BLOCK angka di dalam prosesor, tanpa bolak-balik ke memori
    const BLOCK: usize = if cfg!(target_arch = "wasm32") { 16 } else { 32 };
    let count = pixel.len();
    let mut start = 0;
    let mut blocks = pixel.chunks_exact_mut(BLOCK);
    for block in &mut blocks {
        let mut sum: [f32; BLOCK] = (&*block).try_into().unwrap();
        for (v, row) in source.iter().zip(weights.chunks_exact(count)) {
            let row: &[f32; BLOCK] = row[start..start + BLOCK].try_into().unwrap();
            for (sum, weight) in sum.iter_mut().zip(row) {
                *sum += v * weight;
            }
        }
        block.copy_from_slice(&sum);
        start += BLOCK;
    }
    let rest = blocks.into_remainder();
    if !rest.is_empty() {
        for (v, row) in source.iter().zip(weights.chunks_exact(count)) {
            for (o, weight) in rest.iter_mut().zip(&row[start..]) {
                *o += v * weight;
            }
        }
    }
}

/// Ukuran hasil dan jarak pinggir kiri, seperti aturan "SAME" di TensorFlow.
fn same(size: usize, kernel: usize, stride: usize) -> (usize, usize) {
    let out = size.div_ceil(stride);
    (out, ((out - 1) * stride + kernel).saturating_sub(size) / 2)
}

#[inline(always)]
fn compute(work: &Work, from: &Tensor, all: &[Tensor], out: &mut Tensor) {
    match work {
        Work::Conv(k) | Work::Whole(k) => {
            let whole = matches!(work, Work::Whole(_));
            let ((h, top), (w, left)) = if whole { ((1, 0), (1, 0)) } else { (same(from.h, k.h, k.stride), same(from.w, k.w, k.stride)) };
            out.shape(h, w, k.out);
            for (i, pixel) in out.data.chunks_exact_mut(k.out).enumerate() {
                pixel.copy_from_slice(&k.bias);
                let (y, x) = (i / w * k.stride, i % w * k.stride);
                for tap in 0..k.h * k.w {
                    let (sy, sx) = ((y + tap / k.w).wrapping_sub(top), (x + tap % k.w).wrapping_sub(left));
                    if sy >= from.h || sx >= from.w {
                        continue;
                    }
                    let source = &from.data[(sy * from.w + sx) * from.c..][..from.c];
                    let weights = &k.weights[tap * from.c * k.out..][..from.c * k.out];
                    add_products(pixel, source, weights);
                }
            }
        }
        Work::Depthwise(k) => {
            let ((h, top), (w, left)) = (same(from.h, k.h, k.stride), same(from.w, k.w, k.stride));
            out.shape(h, w, k.out);
            for (i, pixel) in out.data.chunks_exact_mut(k.out).enumerate() {
                pixel.copy_from_slice(&k.bias);
                let (y, x) = (i / w * k.stride, i % w * k.stride);
                for (tap, weights) in k.weights.chunks_exact(k.out).enumerate() {
                    let (sy, sx) = ((y + tap / k.w).wrapping_sub(top), (x + tap % k.w).wrapping_sub(left));
                    if sy >= from.h || sx >= from.w {
                        continue;
                    }
                    let source = &from.data[(sy * from.w + sx) * from.c..][..k.out];
                    for ((o, value), weight) in pixel.iter_mut().zip(source).zip(weights) {
                        *o += value * weight;
                    }
                }
            }
        }
        Work::Grow(k) => {
            out.shape(from.h * 2, from.w * 2, 1);
            out.data.fill(k.bias[0]);
            for (i, source) in from.data.chunks_exact(from.c).enumerate() {
                let (y, x) = (i / from.w * 2, i % from.w * 2);
                for (tap, weights) in k.weights.chunks_exact(from.c).enumerate() {
                    let sum: f32 = source.iter().zip(weights).map(|(a, b)| a * b).sum();
                    out.data[(y + tap / 2) * from.w * 2 + x + tap % 2] += sum;
                }
            }
        }
        Work::Add(other) => {
            out.shape(from.h, from.w, from.c);
            for ((o, a), b) in out.data.iter_mut().zip(&from.data).zip(&all[*other].data) {
                *o = a + b;
            }
        }
        Work::Multiply(other) => {
            // Pengalinya hanya satu titik, dipakai untuk seluruh gambar
            out.shape(from.h, from.w, from.c);
            for (o, a) in out.data.chunks_exact_mut(from.c).zip(from.data.chunks_exact(from.c)) {
                for ((o, a), b) in o.iter_mut().zip(a).zip(&all[*other].data) {
                    *o = a * b;
                }
            }
        }
        Work::Lean(slopes) => {
            out.shape(from.h, from.w, from.c);
            for (o, v) in out.data.chunks_exact_mut(from.c).zip(from.data.chunks_exact(from.c)) {
                for ((o, v), slope) in o.iter_mut().zip(v).zip(slopes) {
                    *o = v.max(0.0) + slope * v.min(0.0);
                }
            }
        }
        Work::Relu => each(from, out, |v| v.max(0.0)),
        Work::HardSwish => each(from, out, |v| v * (v + 3.0).clamp(0.0, 6.0) / 6.0),
        Work::Sigmoid => each(from, out, |v| 1.0 / (1.0 + (-v).exp())),
        Work::Mean => {
            out.shape(1, 1, from.c);
            for pixel in from.data.chunks_exact(from.c) {
                for (o, v) in out.data.iter_mut().zip(pixel) {
                    *o += v;
                }
            }
            let count = (from.h * from.w) as f32;
            out.data.iter_mut().for_each(|v| *v /= count);
        }
        Work::Widen(count) => {
            out.shape(from.h, from.w, *count);
            for (o, v) in out.data.chunks_exact_mut(*count).zip(from.data.chunks_exact(from.c)) {
                o[..from.c].copy_from_slice(v);
            }
        }
        Work::Shrink => {
            out.shape(from.h / 2, from.w / 2, from.c);
            for (i, pixel) in out.data.chunks_exact_mut(from.c).enumerate() {
                let (y, x) = (i / (from.w / 2) * 2, i % (from.w / 2) * 2);
                let at = |dy: usize, dx: usize| &from.data[((y + dy) * from.w + x + dx) * from.c..][..from.c];
                let corners = at(0, 0).iter().zip(at(0, 1)).zip(at(1, 0)).zip(at(1, 1));
                for (o, (((a, b), c), d)) in pixel.iter_mut().zip(corners) {
                    *o = a.max(*b).max(c.max(*d));
                }
            }
        }
        Work::Resize(h, w) => {
            out.shape(*h, *w, from.c);
            let place = |i: usize, new: usize, old: usize| {
                let at = ((i as f32 + 0.5) * old as f32 / new as f32 - 0.5).max(0.0);
                let first = (at as usize).min(old - 1);
                (first, (first + 1).min(old - 1), at - first as f32)
            };
            for (i, pixel) in out.data.chunks_exact_mut(from.c).enumerate() {
                let ((y0, y1, fy), (x0, x1, fx)) = (place(i / w, *h, from.h), place(i % w, *w, from.w));
                let at = |y: usize, x: usize| &from.data[(y * from.w + x) * from.c..][..from.c];
                let corners = at(y0, x0).iter().zip(at(y0, x1)).zip(at(y1, x0)).zip(at(y1, x1));
                for (o, (((a, b), c), d)) in pixel.iter_mut().zip(corners) {
                    let (upper, lower) = (a + (b - a) * fx, c + (d - c) * fx);
                    *o = upper + (lower - upper) * fy;
                }
            }
        }
    }
}

#[inline(always)]
fn each(from: &Tensor, out: &mut Tensor, change: impl Fn(f32) -> f32) {
    out.shape(from.h, from.w, from.c);
    for (o, v) in out.data.iter_mut().zip(&from.data) {
        *o = change(*v);
    }
}

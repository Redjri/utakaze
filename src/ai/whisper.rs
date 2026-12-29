//! Mengubah nyanyian menjadi teks dengan model Whisper (OpenAI, MIT), dihitung sepenuhnya di komputer ini.
//!
//! Berkas modelnya berformat ggml dari proyek whisper.cpp. Suaranya diproses per 30 detik: dijadikan
//! gambar nada (mel), dibaca encoder, lalu decoder menulis katanya satu per satu.
use super::math::{dot, multiply, softmax, threads, Matrix, Weights};
use std::{collections::HashMap, f32::consts::PI, thread};

pub const RATE: usize = 16000;
/// Panjang satu potongan suara.
pub const WINDOW: usize = 30 * RATE;
const HOP: usize = 160;
const FFT: usize = 400;
const BINS: usize = FFT / 2 + 1;
const FRAMES: usize = WINDOW / HOP;
/// Satu langkah hasil encoder = 0,02 detik.
const STEP: f64 = 0.02;

/// Kepala perhatian yang paling tahu letak kata di suaranya, untuk model base dan small.
const ALIGN_BASE: &[(usize, usize)] = &[(3, 1), (4, 2), (4, 3), (4, 7), (5, 1), (5, 2), (5, 4), (5, 6)];
const ALIGN_SMALL: &[(usize, usize)] = &[(5, 3), (5, 9), (8, 0), (8, 4), (8, 7), (8, 8), (9, 0), (9, 7), (9, 9), (10, 5)];

struct Linear {
    matrix: Matrix,
    bias: Vec<f32>,
}

struct Norm {
    scale: Vec<f32>,
    bias: Vec<f32>,
}

struct Attention {
    norm: Norm,
    query: Linear,
    key: Linear,
    value: Linear,
    out: Linear,
}

struct Block {
    itself: Attention,
    /// Hanya di decoder: perhatian ke suaranya.
    cross: Option<Attention>,
    norm: Norm,
    grow: Linear,
    shrink: Linear,
}

pub struct Whisper {
    state: usize,
    heads: usize,
    context: usize,
    mel: Vec<f32>,
    words: Vec<Vec<u8>>,
    /// Tanda yang tidak pernah muncul di lirik, misalnya not balok dan kurung.
    banned: Vec<bool>,
    ear_place: Vec<f32>,
    convs: [Linear; 2],
    ear: Vec<Block>,
    ear_norm: Norm,
    mouth_place: Vec<f32>,
    embedding: Matrix,
    mouth: Vec<Block>,
    mouth_norm: Norm,
    align: &'static [(usize, usize)],
    gelu: Vec<f32>,
}

/// Potongan teks beserta waktunya, dalam detik sejak awal suara.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub text: String,
    pub start: f64,
    pub end: f64,
    /// Waktu setiap huruf di `text`.
    pub times: Vec<f64>,
}

pub struct Heard {
    pub pieces: Vec<Piece>,
    /// Sampai detik ke berapa suaranya sudah dipahami. Sisanya didengar lagi bersama potongan berikutnya.
    pub used: f64,
    pub language: usize,
    /// Kemungkinan setiap bahasa, urut seperti `LANGUAGES`. Kosong kalau tidak ada suara.
    pub chances: Vec<f32>,
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(head)
    }
    fn number(&mut self) -> Option<usize> {
        usize::try_from(i32::from_le_bytes(self.take(4)?.try_into().ok()?)).ok().filter(|n| *n < 1 << 28)
    }
}

fn half(bytes: [u8; 2]) -> f32 {
    let bits = u16::from_le_bytes(bytes) as u32;
    let (exponent, fraction) = (bits >> 10 & 31, bits & 1023);
    let value = match exponent {
        0 => fraction as f32 * 2f32.powi(-24),
        _ => f32::from_bits((exponent + 112) << 23 | fraction << 13),
    };
    if bits >> 15 == 1 { -value } else { value }
}

fn weights(kind: usize, data: &[u8]) -> Weights {
    match kind {
        0 => Weights::Full(data.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()),
        1 => Weights::Full(data.chunks_exact(2).map(|b| half([b[0], b[1]])).collect()),
        // Jenis 7 (q5_1): skala, titik nol, bit kelima, lalu empat bit bawah dari 32 angka
        _ => {
            let (mut codes, mut scale) = (Vec::with_capacity(data.len() / 24 * 32), Vec::with_capacity(data.len() / 24));
            for block in data.chunks_exact(24) {
                scale.push((half([block[0], block[1]]), half([block[2], block[3]])));
                let high = u32::from_le_bytes([block[4], block[5], block[6], block[7]]);
                codes.extend((0..32).map(|i| (block[8 + i % 16] >> (i / 16 * 4) & 15) | ((high >> i & 1) << 4) as u8));
            }
            Weights::Small { codes, scale }
        }
    }
}

type Tensors = HashMap<String, Matrix>;

fn vector(all: &mut Tensors, name: &str, size: usize) -> Option<Vec<f32>> {
    match all.remove(name)?.weights {
        Weights::Full(data) if data.len() == size => Some(data),
        _ => None,
    }
}

fn linear(all: &mut Tensors, name: &str, (rows, cols): (usize, usize), bias: bool) -> Option<Linear> {
    let matrix = all.remove(&format!("{name}.weight")).filter(|m| (m.rows, m.cols) == (rows, cols))?;
    Some(Linear { matrix, bias: if bias { vector(all, &format!("{name}.bias"), rows)? } else { Vec::new() } })
}

fn norm(all: &mut Tensors, name: &str, size: usize) -> Option<Norm> {
    Some(Norm { scale: vector(all, &format!("{name}.weight"), size)?, bias: vector(all, &format!("{name}.bias"), size)? })
}

fn attention(all: &mut Tensors, name: &str, size: usize) -> Option<Attention> {
    let square = (size, size);
    Some(Attention {
        norm: norm(all, &format!("{name}_ln"), size)?,
        query: linear(all, &format!("{name}.query"), square, true)?,
        key: linear(all, &format!("{name}.key"), square, false)?,
        value: linear(all, &format!("{name}.value"), square, true)?,
        out: linear(all, &format!("{name}.out"), square, true)?,
    })
}

fn block(all: &mut Tensors, name: &str, size: usize, cross: bool) -> Option<Block> {
    Some(Block {
        itself: attention(all, &format!("{name}.attn"), size)?,
        cross: if cross { Some(attention(all, &format!("{name}.cross_attn"), size)?) } else { None },
        norm: norm(all, &format!("{name}.mlp_ln"), size)?,
        grow: linear(all, &format!("{name}.mlp.0"), (size * 4, size), true)?,
        shrink: linear(all, &format!("{name}.mlp.2"), (size, size * 4), true)?,
    })
}

fn add(to: &mut [f32], from: &[f32]) {
    to.iter_mut().zip(from).for_each(|(a, b)| *a += b);
}

impl Linear {
    fn apply(&self, x: &[f32], out: &mut Vec<f32>) {
        self.matrix.apply(x, out);
        if !self.bias.is_empty() {
            out.chunks_exact_mut(self.bias.len()).for_each(|row| add(row, &self.bias));
        }
    }
}

impl Norm {
    fn apply(&self, x: &[f32], out: &mut Vec<f32>) {
        let size = self.scale.len();
        out.clear();
        out.reserve(x.len());
        for row in x.chunks_exact(size) {
            let mean = row.iter().sum::<f32>() / size as f32;
            let spread = row.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / size as f32;
            let factor = 1.0 / (spread + 1e-5).sqrt();
            out.extend(row.iter().zip(&self.scale).zip(&self.bias).map(|((v, scale), bias)| (v - mean) * factor * scale + bias));
        }
    }
}

/// Ingatan decoder untuk satu urutan kata.
struct Memory {
    /// Kunci dan nilai setiap lapis: dari kata sebelumnya, dan dari suaranya.
    itself: Vec<(Vec<f32>, Vec<f32>)>,
    cross: Vec<(Vec<f32>, Vec<f32>)>,
    count: usize,
    /// Perhatian kepala penunjuk waktu, satu baris per kata.
    looks: Option<Vec<Vec<f32>>>,
}

/// Token khusus, dihitung dari jumlah kata model multibahasa.
const END: usize = 50257;
const START: usize = 50258;
pub const LANGUAGES: std::ops::Range<usize> = 50259..50358;
const WRITE: usize = 50359;
const SILENCE: usize = 50362;
const PLAIN: usize = 50363;
const TIME: usize = 50364;

impl Whisper {
    /// `None` kalau berkasnya rusak atau bukan model yang dikenal.
    pub fn new(file: &[u8]) -> Option<Whisper> {
        let mut file = Reader(file);
        if file.take(4)? != b"lmgg" {
            return None;
        }
        let mut sizes = [0; 11];
        for size in &mut sizes {
            *size = file.number()?;
        }
        let [vocabulary, times, state, heads, ear_layers, context, mouth_state, mouth_heads, mouth_layers, mels, _] = sizes;
        if (vocabulary, times, mels) != (51865, 1500, 80) || (state, heads) != (mouth_state, mouth_heads) || state % 32 != 0 || state > 1280 || heads == 0 || ear_layers > 32 || mouth_layers > 32 {
            return None;
        }
        let align = match (state, mouth_layers) { (512, 6) => ALIGN_BASE, (768, 12) => ALIGN_SMALL, _ => return None };
        if (file.number()?, file.number()?) != (mels, BINS) {
            return None;
        }
        let mel = file.take(mels * BINS * 4)?.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        let count = file.number().filter(|count| *count <= vocabulary)?;
        let mut words = Vec::with_capacity(count);
        for _ in 0..count {
            let size = file.number()?;
            words.push(file.take(size)?.to_vec());
        }
        let mut all = Tensors::new();
        while !file.0.is_empty() {
            let (dims, name, kind) = (file.number()?, file.number()?, file.number()?);
            if dims == 0 || dims > 3 || name > 100 || ![0, 1, 7].contains(&kind) {
                return None;
            }
            let mut shape = [1usize; 3];
            for size in shape.iter_mut().take(dims) {
                *size = file.number().filter(|size| *size > 0 && *size <= 1 << 20)?;
            }
            let name = String::from_utf8(file.take(name)?.to_vec()).ok()?;
            let total = shape.iter().try_fold(1usize, |all, size| all.checked_mul(*size)).filter(|total| *total < 1 << 28)?;
            let bytes = match kind { 0 => total * 4, 1 => total * 2, _ if shape[0] % 32 == 0 => total / 32 * 24, _ => return None };
            let data = weights(kind, file.take(bytes)?);
            // Konvolusi disimpan sebagai matriks: semua ketukannya berjajar
            let (cols, rows) = if dims == 3 { (shape[0] * shape[1], shape[2]) } else { (shape[0], shape[1]) };
            all.insert(name, Matrix { rows, cols, weights: data });
        }
        let blocks = |all: &mut Tensors, side: &str, count: usize, cross: bool| (0..count).map(|i| block(all, &format!("{side}.blocks.{i}"), state, cross)).collect::<Option<Vec<Block>>>();
        let banned = words.iter().map(|word| {
            let text = String::from_utf8_lossy(word);
            text.contains(['♪', '♫', '♩', '♬', '[', ']', '(', ')', '{', '}', '<', '>', '*', '#', '_', '@', '~', '|', '=']) || text.contains("--") || text.contains("...")
        }).collect();
        // GELU yang tepat lewat integral, disimpan sebagai tabel dari -8 sampai 8
        let mut gelu = Vec::with_capacity(4098);
        let mut area = 0f64;
        for i in 0..4098 {
            let x = i as f64 / 256.0 - 8.0;
            gelu.push((x * area) as f32);
            area += (-(x + 1.0 / 512.0).powi(2) / 2.0).exp() / (2.0 * std::f64::consts::PI).sqrt() / 256.0;
        }
        Some(Whisper {
            state, heads, context, mel, words, banned, align, gelu,
            ear_place: vector(&mut all, "encoder.positional_embedding", times * state)?,
            convs: [linear(&mut all, "encoder.conv1", (state, mels * 3), true)?, linear(&mut all, "encoder.conv2", (state, state * 3), true)?],
            ear: blocks(&mut all, "encoder", ear_layers, false)?,
            ear_norm: norm(&mut all, "encoder.ln_post", state)?,
            mouth_place: vector(&mut all, "decoder.positional_embedding", context * state)?,
            embedding: all.remove("decoder.token_embedding.weight").filter(|m| (m.rows, m.cols) == (vocabulary, state))?,
            mouth: blocks(&mut all, "decoder", mouth_layers, true)?,
            mouth_norm: norm(&mut all, "decoder.ln", state)?,
        })
    }

    fn bend(&self, values: &mut [f32]) {
        for v in values {
            let at = (*v + 8.0) * 256.0;
            *v = if at <= 0.0 { 0.0 } else if at >= 4096.0 { *v } else { let i = at as usize; self.gelu[i] + (self.gelu[i + 1] - self.gelu[i]) * (at - i as f32) };
        }
    }

    /// Gambar nada: 3000 kolom waktu, masing-masing 80 nada.
    fn spectrum(&self, sound: &[f32]) -> Vec<f32> {
        let half = FFT / 2;
        let at = |i: isize| -> f32 { let i = i.unsigned_abs(); sound.get(i).copied().unwrap_or(0.0) };
        // Jendela Hann dan gelombangnya digabung menjadi satu tabel
        let table: Vec<(f32, f32)> = (0..FFT).map(|i| (2.0 * PI * i as f32 / FFT as f32).sin_cos()).collect();
        let hann: Vec<f32> = table.iter().map(|(_, cos)| 0.5 - 0.5 * cos).collect();
        let (mut sines, mut cosines) = (vec![0f32; BINS * FFT], vec![0f32; BINS * FFT]);
        for k in 0..BINS {
            for i in 0..FFT {
                let (sin, cos) = table[k * i % FFT];
                (sines[k * FFT + i], cosines[k * FFT + i]) = (sin * hann[i], cos * hann[i]);
            }
        }
        // Setelah suaranya habis isinya hanya nol, jadi tidak perlu dihitung
        let used = (sound.len().min(WINDOW) + half).div_ceil(HOP).min(FRAMES);
        let mut out = vec![-10f32; FRAMES * 80];
        let share = used.div_ceil(threads()).max(1);
        thread::scope(|scope| {
            for (part, out) in out[..used * 80].chunks_mut(share * 80).enumerate() {
                let (sines, cosines, at) = (&sines, &cosines, &at);
                scope.spawn(move || {
                    let (mut wave, mut power) = ([0f32; FFT], [0f32; BINS]);
                    for (n, out) in out.chunks_exact_mut(80).enumerate() {
                        let middle = ((part * share + n) * HOP) as isize;
                        wave.iter_mut().enumerate().for_each(|(i, v)| *v = at(middle + i as isize - half as isize));
                        for (k, power) in power.iter_mut().enumerate() {
                            *power = dot(&cosines[k * FFT..][..FFT], &wave).powi(2) + dot(&sines[k * FFT..][..FFT], &wave).powi(2);
                        }
                        out.iter_mut().enumerate().for_each(|(m, v)| *v = dot(&self.mel[m * BINS..][..BINS], &power).max(1e-10).log10());
                    }
                });
            }
        });
        let top = out.iter().copied().fold(f32::MIN, f32::max) - 8.0;
        out.iter_mut().for_each(|v| *v = (v.max(top) + 4.0) / 4.0);
        out
    }

    /// Konvolusi tiga ketukan: tetangganya dijajarkan dulu, lalu dikali seperti matriks biasa.
    fn convolve(&self, layer: &Linear, x: &[f32], step: usize) -> Vec<f32> {
        let width = layer.matrix.cols / 3;
        let count = x.len() / width;
        let mut wide = vec![0f32; count.div_ceil(step) * width * 3];
        for (n, row) in wide.chunks_exact_mut(width * 3).enumerate() {
            for tap in 0..3 {
                let Some(from) = (n * step + tap).checked_sub(1).filter(|from| *from < count) else { continue };
                x[from * width..][..width].iter().enumerate().for_each(|(i, v)| row[i * 3 + tap] = *v);
            }
        }
        let mut out = Vec::new();
        layer.apply(&wide, &mut out);
        self.bend(&mut out);
        out
    }

    fn think(&self, block: &Block, x: &mut [f32]) {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        block.norm.apply(x, &mut a);
        block.grow.apply(&a, &mut b);
        self.bend(&mut b);
        block.shrink.apply(&b, &mut a);
        add(x, &a);
    }

    fn listen(&self, sound: &[f32]) -> Vec<f32> {
        let first = self.convolve(&self.convs[0], &self.spectrum(sound), 1);
        let mut x = self.convolve(&self.convs[1], &first, 2);
        drop(first);
        add(&mut x, &self.ear_place);
        let (state, size) = (self.state, self.state / self.heads);
        let count = x.len() / state;
        let [mut calm, mut query, mut key, mut value, mut out] = [const { Vec::new() }; 5];
        for block in &self.ear {
            let part = &block.itself;
            part.norm.apply(&x, &mut calm);
            part.query.apply(&calm, &mut query);
            part.key.apply(&calm, &mut key);
            part.value.apply(&calm, &mut value);
            let mut mixed = vec![0f32; x.len()];
            let factor = 1.0 / (size as f32).sqrt();
            for head in 0..self.heads {
                let pick = |from: &[f32], factor: f32| -> Vec<f32> { from.chunks_exact(state).flat_map(|row| row[head * size..][..size].iter().map(move |v| v * factor)).collect() };
                let (q, k, v) = (pick(&query, factor), pick(&key, 1.0), pick(&value, 1.0));
                multiply(&q, size, count, |row, use_it| use_it(&k[row * size..][..size]), &mut out);
                let share = count.div_ceil(threads()) * count;
                thread::scope(|scope| out.chunks_mut(share).for_each(|rows| { scope.spawn(move || rows.chunks_exact_mut(count).for_each(softmax)); }));
                let mut column = vec![0f32; count];
                let column = std::cell::RefCell::new(&mut column);
                let mut result = Vec::new();
                multiply(&out, count, size, |c, use_it| {
                    let mut column = column.borrow_mut();
                    column.iter_mut().enumerate().for_each(|(i, out)| *out = v[i * size + c]);
                    use_it(&column);
                }, &mut result);
                for (row, part) in mixed.chunks_exact_mut(state).zip(result.chunks_exact(size)) {
                    row[head * size..][..size].copy_from_slice(part);
                }
            }
            part.out.apply(&mixed, &mut out);
            add(&mut x, &out);
            self.think(block, &mut x);
        }
        self.ear_norm.apply(&x, &mut out);
        out
    }

    fn remember(&self, heard: &[f32]) -> Vec<(Vec<f32>, Vec<f32>)> {
        self.mouth.iter().filter_map(|block| block.cross.as_ref()).map(|cross| {
            let (mut key, mut value) = (Vec::new(), Vec::new());
            cross.key.apply(heard, &mut key);
            cross.value.apply(heard, &mut value);
            (key, value)
        }).collect()
    }

    /// Satu kata melihat ingatannya. `looks` = tempat mencatat perhatian kepala penunjuk waktu.
    fn look(&self, part: &Attention, x: &mut [f32], (keys, values): (&[f32], &[f32]), query: &mut Vec<f32>, mut looks: impl FnMut(usize, &[f32])) {
        let (state, size) = (self.state, self.state / self.heads);
        let mut calm = Vec::new();
        part.norm.apply(x, &mut calm);
        part.query.apply(&calm, query);
        let mut mixed = vec![0f32; state];
        let factor = 1.0 / (size as f32).sqrt();
        let mut scores = vec![0f32; keys.len() / state];
        for head in 0..self.heads {
            let range = head * size..(head + 1) * size;
            for (score, key) in scores.iter_mut().zip(keys.chunks_exact(state)) {
                *score = dot(&query[range.clone()], &key[range.clone()]) * factor;
            }
            softmax(&mut scores);
            looks(head, &scores);
            for (score, value) in scores.iter().zip(values.chunks_exact(state)) {
                if *score > 1e-7 {
                    mixed[range.clone()].iter_mut().zip(&value[range.clone()]).for_each(|(out, v)| *out += v * score);
                }
            }
        }
        part.out.apply(&mixed, &mut calm);
        add(x, &calm);
    }

    /// Memberi satu kata ke decoder. Hasilnya nilai setiap kemungkinan kata berikutnya.
    fn say(&self, token: usize, memory: &mut Memory, want: bool) -> Vec<f32> {
        let mut x = vec![0f32; self.state];
        self.embedding.expand(token, &mut x);
        add(&mut x, &self.mouth_place[memory.count * self.state..][..self.state]);
        memory.count += 1;
        let (mut calm, mut made, mut query) = (Vec::new(), Vec::new(), Vec::new());
        let mut seen = Vec::new();
        for (layer, block) in self.mouth.iter().enumerate() {
            let part = &block.itself;
            part.norm.apply(&x, &mut calm);
            part.key.apply(&calm, &mut made);
            memory.itself[layer].0.extend_from_slice(&made);
            part.value.apply(&calm, &mut made);
            memory.itself[layer].1.extend_from_slice(&made);
            let (keys, values) = &memory.itself[layer];
            self.look(part, &mut x, (keys, values), &mut query, |_, _| {});
            if let Some(cross) = &block.cross {
                let (keys, values) = &memory.cross[layer];
                let track = memory.looks.is_some();
                self.look(cross, &mut x, (keys, values), &mut query, |head, scores| {
                    if track && self.align.contains(&(layer, head)) {
                        seen.extend_from_slice(scores);
                    }
                });
            }
            self.think(block, &mut x);
        }
        if let Some(looks) = &mut memory.looks {
            looks.push(seen);
        }
        if !want {
            return Vec::new();
        }
        self.mouth_norm.apply(&x, &mut calm);
        self.embedding.apply(&calm, &mut made);
        made
    }

    fn fresh(&self, cross: Vec<(Vec<f32>, Vec<f32>)>, looks: bool) -> Memory {
        Memory { itself: vec![Default::default(); self.mouth.len()], cross, count: 0, looks: looks.then(Vec::new) }
    }

    /// Mendengarkan satu potongan suara, paling lama 30 detik. `last` = tidak ada suara lagi sesudahnya.
    pub fn hear(&self, sound: &[f32], choose: impl FnOnce(&[f32]) -> usize, last: bool) -> Heard {
        let sound = &sound[..sound.len().min(WINDOW)];
        let length = sound.len() as f64 / RATE as f64;
        let nothing = |language, chances| Heard { pieces: Vec::new(), used: length, language, chances };
        let loud = sound.iter().fold(0f32, |most, v| most.max(v.abs()));
        if loud < 0.002 || length < 0.5 {
            return nothing(LANGUAGES.start, Vec::new());
        }
        let mut cross = self.remember(&self.listen(sound));
        let mut memory = self.fresh(std::mem::take(&mut cross), false);
        let mut first = self.say(START, &mut memory, true);
        let mut chances = first[LANGUAGES].to_vec();
        softmax(&mut chances);
        softmax(&mut first);
        let silence = first[SILENCE];
        let language = choose(&chances);
        let mut best: Option<(Vec<usize>, f32)> = None;
        // Kalau hasilnya berputar-putar atau meragukan, dicoba lagi dengan sedikit variasi
        for (attempt, heat) in [0.0f32, 0.3, 0.6].into_iter().enumerate() {
            memory.itself.iter_mut().for_each(|(keys, values)| { keys.truncate(self.state); values.truncate(self.state); });
            memory.count = 1;
            let (tokens, sure) = self.write(&mut memory, language, length, heat, attempt as u32);
            let fine = !is_looping(&tokens) && sure > -1.0;
            if fine || (best.is_none() && !is_looping(&tokens)) {
                best = Some((tokens, sure));
            }
            if fine {
                break;
            }
        }
        let Some((tokens, _)) = best.filter(|(_, sure)| *sure > -1.35 && (silence < 0.6 || *sure > -0.6)) else {
            // Nyanyian yang baru mulai di tengah potongan sering terlewat, jadi majunya sedikit saja
            return Heard { used: if last || length < 20.0 { length } else { 12.0 }, ..nothing(language, chances) };
        };
        let cross = std::mem::take(&mut memory.cross);
        let mut pieces = self.cut(&tokens, length);
        // Beberapa kata dalam waktu hampir nol berarti modelnya hanya mengarang
        pieces.retain(|(start, end, words)| words.len() < 4 || end.is_none_or(|end| end - start > 0.25));
        // Baris terakhir mungkin terpotong, jadi didengar lagi bersama potongan berikutnya
        let mut used = length;
        if !last && length > 20.0 {
            let open = pieces.last().is_some_and(|piece| piece.1.is_none());
            if open && pieces.len() > 1 {
                used = pieces.pop().map_or(length, |piece| piece.0);
            } else if let Some(end) = pieces.last().and_then(|piece| piece.1).filter(|end| *end > 8.0 && *end < length) {
                used = end;
            }
        }
        let spoken: Vec<usize> = pieces.iter().flat_map(|piece| piece.2.iter().copied()).collect();
        if spoken.is_empty() {
            return Heard { pieces: Vec::new(), used: if last || length < 20.0 { length } else { 12.0 }, language, chances };
        }
        let starts = self.align(&spoken, cross, language, length);
        let mut at = 0;
        let pieces = pieces.into_iter().filter_map(|(start, end, tokens)| {
            let (mut bytes, mut when) = (Vec::new(), Vec::new());
            for (token, time) in tokens.iter().zip(&starts[at..]) {
                bytes.extend_from_slice(&self.words[*token]);
                when.resize(bytes.len(), time.clamp(start - 0.3, end.unwrap_or(length)));
            }
            at += tokens.len();
            // Satu huruf bisa terbagi menjadi beberapa token, jadi waktunya diambil dari byte pertamanya
            let text = String::from_utf8_lossy(&bytes).into_owned();
            let times = if text.len() == bytes.len() { text.char_indices().map(|(i, _)| when[i]).collect() } else { vec![start; text.chars().count()] };
            (!text.trim().is_empty()).then(|| Piece { text, start, end: end.unwrap_or(length), times })
        }).collect();
        Heard { pieces, used, language, chances }
    }

    /// Menulis kata demi kata sampai selesai. Hasilnya tokennya, dan rata-rata keyakinannya.
    fn write(&self, memory: &mut Memory, language: usize, length: f64, heat: f32, seed: u32) -> (Vec<usize>, f32) {
        self.say(language, memory, false);
        let mut scores = self.say(WRITE, memory, true);
        let limit = TIME + (length / STEP).ceil() as usize;
        let (mut tokens, mut total) = (Vec::<usize>::new(), 0f32);
        let mut dice = 0x9e37_79b9u32 ^ seed.wrapping_mul(7919);
        while tokens.len() < self.context / 2 - 4 {
            let before = |n: usize| tokens.len().checked_sub(n).map(|i| tokens[i]);
            // Penanda waktu selalu berpasangan: akhir satu baris, lalu awal baris berikutnya
            let (one, two) = (before(1).is_some_and(|t| t >= TIME), before(2).is_none_or(|t| t >= TIME));
            let newest = tokens.iter().rev().find(|t| **t >= TIME).copied().unwrap_or(TIME);
            for (i, score) in scores.iter_mut().enumerate() {
                let bad = match i {
                    _ if tokens.is_empty() => !(TIME..=TIME + 50).contains(&i),
                    END => false,
                    _ if i < END => self.banned[i] || (one && !two),
                    _ if i < TIME => true,
                    _ => i > limit || (one && two) || i < newest || (i == newest && !one),
                };
                if bad {
                    *score = f32::NEG_INFINITY;
                }
            }
            if one && !two {
                // Setelah penutup baris hanya boleh waktu yang sama atau lebih maju, atau selesai
                scores[..END].fill(f32::NEG_INFINITY);
            }
            let mut chances = scores.clone();
            softmax(&mut chances);
            let timing: f32 = chances[TIME..].iter().sum();
            let word = chances[..TIME].iter().copied().fold(0f32, f32::max);
            if timing > word {
                chances[..TIME].fill(0.0);
            }
            let mut choice = (0..chances.len()).max_by(|a, b| chances[*a].total_cmp(&chances[*b])).unwrap_or(END);
            if heat > 0.0 {
                let warm: Vec<f32> = chances.iter().map(|p| if *p > 1e-6 { p.powf(1.0 / heat) } else { 0.0 }).collect();
                dice ^= dice << 13;
                dice ^= dice >> 17;
                dice ^= dice << 5;
                let mut left = dice as f32 / u32::MAX as f32 * warm.iter().sum::<f32>();
                choice = warm.iter().position(|p| { left -= p; left <= 0.0 && *p > 0.0 }).unwrap_or(choice);
            }
            total += chances[choice].max(1e-9).ln();
            if choice == END {
                break;
            }
            tokens.push(choice);
            if is_looping(&tokens) {
                break;
            }
            scores = self.say(choice, memory, true);
        }
        let count = tokens.len() as f32 + 1.0;
        (tokens, total / count)
    }

    /// Memotong token di setiap pasangan penanda waktu: (awal, akhir, katanya).
    fn cut(&self, tokens: &[usize], length: f64) -> Vec<(f64, Option<f64>, Vec<usize>)> {
        let mut pieces: Vec<(f64, Option<f64>, Vec<usize>)> = Vec::new();
        let (mut start, mut words) = (0.0, Vec::new());
        for token in tokens {
            if *token < TIME {
                words.push(*token);
                continue;
            }
            let time = ((*token - TIME) as f64 * STEP).min(length);
            if !words.is_empty() {
                pieces.push((start, Some(time), std::mem::take(&mut words)));
            }
            start = time;
        }
        if !words.is_empty() {
            pieces.push((start, None, words));
        }
        pieces
    }

    /// Kapan setiap token diucapkan: dicari jalur termurah di peta perhatian decoder ke suaranya.
    fn align(&self, words: &[usize], cross: Vec<(Vec<f32>, Vec<f32>)>, language: usize, length: f64) -> Vec<f64> {
        let mut memory = self.fresh(cross, true);
        let head = [START, language, WRITE, PLAIN];
        for token in head.iter().chain(words).chain([&END]).take(self.context) {
            self.say(*token, &mut memory, false);
        }
        let looks = memory.looks.unwrap_or_default();
        let (from, rows) = (head.len(), looks.len().saturating_sub(head.len()));
        let frames = ((length / STEP) as usize).clamp(1, 1500);
        let mut map = vec![0f32; rows * frames];
        for part in 0..self.align.len() {
            let mut one = Vec::with_capacity(rows * frames);
            for look in &looks[from..] {
                let row = &look[part * 1500..][..frames];
                // Nilai tengah dari tujuh tetangga membuang loncatan sesaat
                one.extend((0..frames).map(|i| {
                    let mut near: [f32; 7] = std::array::from_fn(|k| row[(i + k).saturating_sub(3).min(frames - 1)]);
                    near.sort_unstable_by(f32::total_cmp);
                    near[3]
                }));
            }
            // Setiap waktu dinormalkan di antara semua kata
            for t in 0..frames {
                let column = || (0..rows).map(|r| one[r * frames + t]);
                let mean = column().sum::<f32>() / rows as f32;
                let spread = (column().map(|v| (v - mean).powi(2)).sum::<f32>() / rows as f32).sqrt().max(1e-9);
                (0..rows).for_each(|r| map[r * frames + t] += (one[r * frames + t] - mean) / spread);
            }
        }
        let mut cost = vec![f32::INFINITY; (rows + 1) * (frames + 1)];
        let mut way = vec![0u8; (rows + 1) * (frames + 1)];
        cost[0] = 0.0;
        for r in 1..=rows {
            for t in 1..=frames {
                let at = |r: usize, t: usize| cost[r * (frames + 1) + t];
                let options = [at(r - 1, t - 1), at(r - 1, t), at(r, t - 1)];
                let pick = if options[0] <= options[1] && options[0] <= options[2] { 0 } else if options[1] <= options[2] { 1 } else { 2 };
                cost[r * (frames + 1) + t] = options[pick] - map[(r - 1) * frames + t - 1];
                way[r * (frames + 1) + t] = pick as u8;
            }
        }
        let mut starts = vec![0usize; rows];
        let (mut r, mut t) = (rows, frames);
        while r > 0 && t > 0 {
            starts[r - 1] = t - 1;
            match way[r * (frames + 1) + t] { 0 => (r, t) = (r - 1, t - 1), 1 => r -= 1, _ => t -= 1 }
        }
        starts.resize(words.len().max(rows), frames);
        starts.into_iter().take(words.len()).map(|frame| frame as f64 * STEP).collect()
    }
}

/// Model kadang terjebak mengulang hal yang sama. Lagu juga mengulang, tetapi tidak sebanyak itu.
fn is_looping(tokens: &[usize]) -> bool {
    let words: Vec<usize> = tokens.iter().copied().filter(|t| *t < TIME).collect();
    (1..=24).any(|step| {
        let size = (step * 5).max(48);
        words.len() >= size && { let recent = &words[words.len() - size..]; recent.iter().zip(&recent[step..]).all(|(a, b)| a == b) }
    })
}

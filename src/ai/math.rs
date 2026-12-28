//! Perkalian matriks untuk mesin pengenal suara. Dibagi ke beberapa thread, dan memakai AVX2 kalau ada.
use std::thread;

/// Berapa thread yang dipakai. Separuh inti saja, supaya lagu dan aplikasi lain tetap lancar.
pub fn threads() -> usize {
    thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4)
}

/// Bobot yang disimpan ringkas: setiap 32 angka punya skala dan titik nol sendiri.
pub enum Weights {
    Full(Vec<f32>),
    Small { codes: Vec<u8>, scale: Vec<(f32, f32)> },
}

pub struct Matrix {
    pub rows: usize,
    pub cols: usize,
    pub weights: Weights,
}

const BLOCK: usize = 32;
const WIDE: usize = 16;
const TALL: usize = 4;

/// Menjalankan versi AVX2 dari fungsi yang sama kalau prosesornya sanggup.
macro_rules! fast {
    ($name:ident, $plain:ident, $wide:ident, ($($arg:ident: $kind:ty),*) $(-> $out:ty)?, $body:block) => {
        #[inline(always)]
        #[allow(clippy::too_many_arguments)]
        fn $plain($($arg: $kind),*) $(-> $out)? $body
        #[cfg(target_arch = "x86_64")]
        #[target_feature(enable = "avx2,fma")]
        #[allow(clippy::too_many_arguments)]
        unsafe fn $wide($($arg: $kind),*) $(-> $out)? { $plain($($arg),*) }
        #[allow(clippy::too_many_arguments)]
        pub fn $name($($arg: $kind),*) $(-> $out)? {
            #[cfg(target_arch = "x86_64")]
            if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
                return unsafe { $wide($($arg),*) };
            }
            $plain($($arg),*)
        }
    };
}

fast!(band, band_plain, band_wide, (x: &[f32], inner: usize, packed: &[f32], cols: usize, out: &mut [f32]), {
    // `packed` berisi lajur selebar WIDE, dan setiap lajur berisi `inner` x WIDE angka
    for (rows, out) in x.chunks(inner * TALL).zip(out.chunks_mut(cols * TALL)) {
        let count = rows.len() / inner;
        for (n, lane) in packed.chunks_exact(inner * WIDE).enumerate() {
            let mut sums = [[0f32; WIDE]; TALL];
            if count == TALL {
                let (a, rest) = rows.split_at(inner);
                let (b, rest) = rest.split_at(inner);
                let (c, d) = rest.split_at(inner);
                let [s0, s1, s2, s3] = &mut sums;
                for ((((w, a), b), c), d) in lane.chunks_exact(WIDE).zip(a).zip(b).zip(c).zip(d) {
                    for i in 0..WIDE { s0[i] += w[i] * a; }
                    for i in 0..WIDE { s1[i] += w[i] * b; }
                    for i in 0..WIDE { s2[i] += w[i] * c; }
                    for i in 0..WIDE { s3[i] += w[i] * d; }
                }
            } else {
                for (row, sum) in rows.chunks_exact(inner).zip(&mut sums) {
                    for (w, a) in lane.chunks_exact(WIDE).zip(row) {
                        for i in 0..WIDE { sum[i] += w[i] * a; }
                    }
                }
            }
            let (from, wide) = (n * WIDE, WIDE.min(cols - n * WIDE));
            for (row, sum) in sums.iter().enumerate().take(count) {
                out[row * cols + from..][..wide].copy_from_slice(&sum[..wide]);
            }
        }
    }
});

fast!(small_rows, small_rows_plain, small_rows_wide, (codes: &[u8], scale: &[(f32, f32)], cols: usize, x: &[f32], totals: &[f32], out: &mut [f32]), {
    let blocks = cols / BLOCK;
    for ((codes, scale), out) in codes.chunks_exact(cols).zip(scale.chunks_exact(blocks)).zip(out) {
        let mut sum = 0.0;
        for (((codes, (step, low)), x), total) in codes.chunks_exact(BLOCK).zip(scale).zip(x.chunks_exact(BLOCK)).zip(totals) {
            let mut part = [0f32; 8];
            for (codes, x) in codes.chunks_exact(8).zip(x.chunks_exact(8)) {
                for i in 0..8 { part[i] += codes[i] as f32 * x[i]; }
            }
            sum += step * part.iter().sum::<f32>() + low * total;
        }
        *out = sum;
    }
});

fast!(softmax, softmax_plain, softmax_wide, (row: &mut [f32]), {
    let mut most = f32::NEG_INFINITY;
    for v in row.iter() { most = if *v > most { *v } else { most }; }
    for v in row.iter_mut() {
        // 2^x: bagian bulat menjadi pangkat, dan pecahannya didekati dengan polinomial
        let x = ((*v - most).max(-80.0)) * std::f32::consts::LOG2_E;
        let whole = x.floor();
        let f = x - whole;
        let part = 1.0 + f * (0.693_147_2 + f * (0.240_226_5 + f * (0.055_504_1 + f * (0.009_618_1 + f * 0.001_333_4))));
        *v = f32::from_bits(((whole as i32 + 127) << 23) as u32) * part;
    }
    let mut sums = [0f32; 8];
    let mut chunks = row.chunks_exact(8);
    for part in &mut chunks { for i in 0..8 { sums[i] += part[i]; } }
    let total = sums.iter().sum::<f32>() + chunks.remainder().iter().sum::<f32>();
    for v in row.iter_mut() { *v /= total; }
});

fast!(dot, dot_plain, dot_wide, (a: &[f32], b: &[f32]) -> f32, {
    let mut sums = [0f32; 16];
    let (mut x, mut y) = (a.chunks_exact(16), b.chunks_exact(16));
    for (a, b) in (&mut x).zip(&mut y) { for i in 0..16 { sums[i] += a[i] * b[i]; } }
    sums.iter().sum::<f32>() + x.remainder().iter().zip(y.remainder()).map(|(a, b)| a * b).sum::<f32>()
});

/// `x` (banyak baris selebar `inner`) dikali matriks yang barisnya diambil lewat `row`. Hasilnya selebar `cols`.
pub fn multiply(x: &[f32], inner: usize, cols: usize, row: impl Fn(usize, &mut dyn FnMut(&[f32])), out: &mut Vec<f32>) {
    let count = x.len() / inner;
    let mut packed = vec![0f32; inner * cols.div_ceil(WIDE) * WIDE];
    for c in 0..cols {
        let lane = &mut packed[c / WIDE * inner * WIDE..][..inner * WIDE];
        row(c, &mut |values| values.iter().enumerate().for_each(|(i, v)| lane[i * WIDE + c % WIDE] = *v));
    }
    out.clear();
    out.resize(count * cols, 0.0);
    let share = count.div_ceil(threads()).next_multiple_of(TALL);
    if count <= share {
        return band(x, inner, &packed, cols, out);
    }
    let packed = &packed;
    thread::scope(|scope| {
        for (x, out) in x.chunks(share * inner).zip(out.chunks_mut(share * cols)) {
            scope.spawn(move || band(x, inner, packed, cols, out));
        }
    });
}

impl Matrix {
    pub fn expand(&self, row: usize, out: &mut [f32]) {
        match &self.weights {
            Weights::Full(all) => out.copy_from_slice(&all[row * self.cols..][..self.cols]),
            Weights::Small { codes, scale } => {
                let blocks = self.cols / BLOCK;
                for ((codes, (step, low)), out) in codes[row * self.cols..][..self.cols].chunks_exact(BLOCK).zip(&scale[row * blocks..]).zip(out.chunks_exact_mut(BLOCK)) {
                    codes.iter().zip(out).for_each(|(code, out)| *out = *code as f32 * step + low);
                }
            }
        }
    }

    /// Banyak vektor sekaligus.
    pub fn apply(&self, x: &[f32], out: &mut Vec<f32>) {
        if x.len() == self.cols {
            return self.apply_one(x, out);
        }
        let mut line = vec![0f32; self.cols];
        let line = std::cell::RefCell::new(&mut line);
        multiply(x, self.cols, self.rows, |row, use_it| {
            let mut line = line.borrow_mut();
            self.expand(row, &mut line);
            use_it(&line);
        }, out);
    }

    /// Satu vektor. Bobotnya dibaca langsung dari bentuk ringkasnya.
    fn apply_one(&self, x: &[f32], out: &mut Vec<f32>) {
        out.clear();
        out.resize(self.rows, 0.0);
        let totals: Vec<f32> = x.chunks(BLOCK).map(|part| part.iter().sum()).collect();
        let work = |from: usize, out: &mut [f32]| match &self.weights {
            Weights::Full(all) => out.iter_mut().enumerate().for_each(|(i, out)| *out = dot(&all[(from + i) * self.cols..][..self.cols], x)),
            Weights::Small { codes, scale } => small_rows(&codes[from * self.cols..][..out.len() * self.cols], &scale[from * self.cols / BLOCK..][..out.len() * self.cols / BLOCK], self.cols, x, &totals, out),
        };
        // Membuat thread baru butuh waktu, jadi hanya untuk matriks yang besar
        if self.rows < 8192 || threads() == 1 {
            return work(0, out);
        }
        let share = self.rows.div_ceil(threads());
        thread::scope(|scope| {
            for (n, out) in out.chunks_mut(share).enumerate() {
                let work = &work;
                scope.spawn(move || work(n * share, out));
            }
        });
    }
}

//! Bingkai, stiker, dan susunan kolase. Semuanya digambar dari bentuk vektor buatan sendiri,
//! jadi tajam di ukuran berapa pun, dan sama di Windows, Android, dan iPhone.
use crate::{canvas::Canvas, settings::{Collage, Color, Frame, Scraps, Tone}, stage::put};
use resvg::{tiny_skia::{Pixmap, Transform}, usvg::{Options, Tree}};
use std::fmt::Write;

/// Warna kertas dan hiasannya.
pub fn tone(tone: Tone) -> (Color, Color) {
    let (paper, accent) = match tone {
        Tone::Cream => (0xf6efe2, 0xd9826b),
        Tone::White => (0xfcfcfa, 0x6f7f8f),
        Tone::Black => (0x17181c, 0xe6c07a),
        Tone::Pink => (0xf9d9de, 0xd4607c),
        Tone::Blue => (0xd3e4f1, 0x4a7fae),
        Tone::Mint => (0xd5ebdf, 0x4d9a7c),
        Tone::Lilac => (0xe2d9f2, 0x8565b5),
    };
    (Color::hex(paper), Color::hex(accent))
}

fn hex(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

/// Campuran dua warna: 0 = `a`, 1 = `b`.
fn blend(a: Color, b: Color, part: f32) -> Color {
    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * part).round() as u8;
    Color(mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

fn draw(svg: &str, width: u32, height: u32) -> Option<Pixmap> {
    let tree = Tree::from_str(svg, &Options::default()).ok()?;
    let mut image = Pixmap::new(width.max(1), height.max(1))?;
    let size = tree.size();
    resvg::render(&tree, Transform::from_scale(width as f32 / size.width(), height as f32 / size.height()), &mut image.as_mut());
    Some(image)
}

// ---------- Bingkai ----------

/// Kotak penuh dengan lubang di tengahnya. `edge` = tebal kiri, atas, kanan, bawah.
fn hole(w: f32, h: f32, edge: [f32; 4], round: f32) -> String {
    let [l, t, r, b] = edge;
    let (x, y, right, bottom) = (l, t, w - r, h - b);
    let q = round.max(0.01);
    format!("M0 0H{w}V{h}H0ZM{} {y}H{}A{q} {q} 0 0 1 {right} {}V{}A{q} {q} 0 0 1 {} {bottom}H{}A{q} {q} 0 0 1 {x} {}V{}A{q} {q} 0 0 1 {} {y}Z", x + q, right - q, y + q, bottom - q, right - q, x + q, bottom - q, y + q, x + q)
}

/// Bayangan tipis di pinggir lubangnya, supaya fotonya terlihat berada di balik kertas.
fn lip(w: f32, h: f32, edge: [f32; 4], round: f32, u: f32) -> String {
    let [l, t, r, b] = edge;
    (0..4).map(|i| {
        let d = i as f32 * 0.28 * u;
        format!(r##"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="none" stroke="#000" stroke-opacity="{}" stroke-width="{}"/>"##, l + d, t + d, w - l - r - d * 2.0, h - t - b - d * 2.0, round, 0.16 - i as f32 * 0.04, 0.3 * u)
    }).collect()
}

/// Tebal bingkai di kiri, atas, kanan, dan bawah, dalam persen dari sisi yang pendek.
/// Kolase disusun di dalamnya, supaya tidak ada foto yang tertutup.
pub fn inset(frame: Frame, tall: bool) -> [f32; 4] {
    match frame {
        Frame::Off | Frame::Night => [0.0; 4],
        Frame::Polaroid => [5.0, 5.0, 5.0, 19.0],
        Frame::Round => [4.0; 4],
        Frame::Film if tall => [11.0, 2.0, 11.0, 2.0],
        Frame::Film => [2.0, 11.0, 2.0, 11.0],
        Frame::Check | Frame::Neon => [7.0; 4],
        Frame::Notebook => [13.0, 5.0, 5.0, 7.0],
        Frame::Tape => [4.6; 4],
        Frame::Sakura => [3.2; 4],
        Frame::Ribbon => [5.0, 8.0, 5.0, 5.0],
        Frame::Stamp => [5.5; 4],
        Frame::Window => [2.4, 10.0, 2.4, 2.4],
    }
}

/// Isi gambar SVG seukuran `w` x `h` untuk satu bingkai.
fn frame_body(frame: Frame, look: Tone, w: f32, h: f32) -> String {
    let u = w.min(h) / 100.0;
    let (paper, accent) = tone(look);
    let dark = look == Tone::Black;
    let (paper_text, accent_text) = (hex(paper), hex(accent));
    let deep = hex(blend(paper, if dark { Color(255, 255, 255) } else { accent }, if dark { 0.16 } else { 0.28 }));
    let sheet = |edge: [f32; 4], round: f32| format!(r##"<path fill-rule="evenodd" fill="{paper_text}" d="{}"/>{}"##, hole(w, h, edge, round), lip(w, h, edge, round, u));
    let mut out = String::new();
    let edge = inset(frame, h >= w).map(|part| part * u);
    let e = edge[0];
    match frame {
        Frame::Off => {}
        Frame::Polaroid => {
            out = sheet(edge, 0.6 * u);
        }
        Frame::Round => {
            out = sheet(edge, 7.0 * u);
            let _ = write!(out, r##"<rect x="{0}" y="{0}" width="{1}" height="{2}" rx="{3}" fill="none" stroke="{accent_text}" stroke-width="{4}"/>"##, 2.4 * u, w - 4.8 * u, h - 4.8 * u, 8.2 * u, 0.5 * u);
        }
        Frame::Film => {
            // Lubang rol film di kedua sisi yang panjang
            let tall = h >= w;
            let long = if tall { h } else { w };
            let count = (long / (9.0 * u)).round().max(4.0);
            let step = long / count;
            let mut holes = String::new();
            for i in 0..count as usize {
                let at = (i as f32 + 0.5) * step;
                for side in [5.4 * u, if tall { w } else { h } - 5.4 * u] {
                    let (x, y, hw, hh) = if tall { (side, at, 2.3 * u, 1.7 * u) } else { (at, side, 1.7 * u, 2.3 * u) };
                    let _ = write!(holes, "M{} {}h{}v{}h-{}Z", x - hw, y - hh, hw * 2.0, hh * 2.0, hw * 2.0);
                }
            }
            let base = if look == Tone::Black || look == Tone::Cream { "#15130f".to_string() } else { hex(blend(accent, Color(16, 14, 20), 0.72)) };
            let _ = write!(out, r##"<path fill-rule="evenodd" fill="{base}" d="{}{holes}"/>{}"##, hole(w, h, edge, 1.2 * u), lip(w, h, edge, 1.2 * u, u));
            for i in 0..count as usize / 3 {
                let at = (i as f32 * 3.0 + 1.0) * step;
                let mark = |x: f32, y: f32| format!(r##"<path d="M{x} {y}l{} {}v{}Z" fill="#e8a33d" fill-opacity=".85"/>"##, 1.8 * u, 0.9 * u, -1.8 * u);
                out += &if tall { mark(1.0 * u, at) } else { mark(at, 1.6 * u) };
            }
        }
        Frame::Check => {
            let (columns, rows) = ((w / (3.5 * u)).round(), (h / (3.5 * u)).round());
            let (cw, ch) = (w / columns, h / rows);
            let mut squares = String::new();
            for y in 0..rows as usize {
                for x in 0..columns as usize {
                    let edge = x < 2 || y < 2 || x + 2 >= columns as usize || y + 2 >= rows as usize;
                    if edge && (x + y) % 2 == 0 {
                        let _ = write!(squares, "M{} {}h{cw}v{ch}h-{cw}Z", x as f32 * cw, y as f32 * ch);
                    }
                }
            }
            let edge = [cw * 2.0, ch * 2.0, cw * 2.0, ch * 2.0];
            out = format!(r##"<path fill-rule="evenodd" fill="{paper_text}" d="{}"/><path fill="{accent_text}" d="{squares}"/>{}"##, hole(w, h, edge, 0.0), lip(w, h, edge, 0.0, u));
        }
        Frame::Notebook => {
            out = format!(r##"<path fill-rule="evenodd" fill="{paper_text}" d="{}"/>"##, hole(w, h, edge, 1.0 * u));
            // Garis buku tulis hanya di bagian kertasnya
            let mut lines = String::new();
            let mut y = 3.0 * u;
            while y < h {
                let inside = y > edge[1] && y < h - edge[3];
                let _ = if inside { write!(lines, "M{} {y}H{}M{} {y}H{w}", 8.6 * u, edge[0], w - edge[2]) } else { write!(lines, "M{} {y}H{w}", 8.6 * u) };
                y += 4.0 * u;
            }
            let _ = write!(out, r##"<path d="{lines}" stroke="{deep}" stroke-width="{}" fill="none"/><path d="M{x} 0V{h}" stroke="{accent_text}" stroke-opacity=".6" stroke-width="{}"/>{}"##, 0.3 * u, 0.35 * u, lip(w, h, edge, 1.0 * u, u), x = 10.6 * u);
            let count = (h / (8.0 * u)).round();
            for i in 0..count as usize {
                let y = (i as f32 + 0.5) * h / count;
                let _ = write!(out, r##"<circle cx="{}" cy="{y}" r="{}" fill="#22242a"/><path d="M{} {}C{} {} {} {} {} {y}" fill="none" stroke="#b9bcc4" stroke-width="{}" stroke-linecap="round"/><path d="M{} {}C{} {} {} {} {} {}" fill="none" stroke="#f4f5f8" stroke-width="{}" stroke-linecap="round"/>"##,
                    5.4 * u, 1.25 * u, -1.0 * u, y - 1.8 * u, 0.5 * u, y - 4.2 * u, 5.8 * u, y - 3.4 * u, 5.4 * u, 1.1 * u,
                    -1.0 * u, y - 2.1 * u, 0.5 * u, y - 4.4 * u, 5.2 * u, y - 3.7 * u, 5.4 * u, y - 0.6 * u, 0.35 * u);
            }
        }
        Frame::Tape => {
            out = sheet(edge, 0.4 * u);
            for (x, y, turn, kind) in [(9.0, 7.0, -38.0, 0), (w / u - 9.0, h / u - 7.0, -38.0, 0), (w / u - 9.0, 7.0, 38.0, 1), (9.0, h / u - 7.0, 38.0, 1)] {
                let _ = write!(out, r##"<g transform="translate({} {}) rotate({turn}) scale({}) translate(-50 -50)">{}</g>"##, x * u, y * u, u * 0.30, tape(if kind == 0 { &accent_text } else { &deep }, kind == 1));
            }
        }
        Frame::Sakura => {
            out = sheet(edge, 2.5 * u);
            for (x, y, turn) in [(0.0, 0.0, 0.0), (w, h, 180.0)] {
                let _ = write!(out, r##"<g transform="translate({x} {y}) rotate({turn}) scale({})">{}</g>"##, u * 0.62, branch());
            }
        }
        Frame::Ribbon => {
            out = sheet(edge, 3.0 * u);
            let _ = write!(out, r##"<rect x="{0}" y="{1}" width="{2}" height="{3}" rx="{4}" fill="none" stroke="{accent_text}" stroke-width="{5}" stroke-dasharray="{6} {6}" stroke-linecap="round"/>"##, 2.5 * u, 4.6 * u, w - 5.0 * u, h - 7.1 * u, 4.5 * u, 0.45 * u, 1.5 * u);
            let _ = write!(out, r##"<g transform="translate({} {}) scale({}) translate(-50 -46)">{}</g>"##, w / 2.0, 6.2 * u, u * 0.30, bow(&accent_text, &hex(blend(accent, Color(60, 20, 40), 0.35))));
        }
        Frame::Night => {
            // Pinggir langit malam yang memudar ke arah foto
            for (i, (x1, y1, x2, y2)) in [(0, 0, 1, 0), (1, 0, 0, 0), (0, 0, 0, 1), (0, 1, 0, 0)].into_iter().enumerate() {
                let _ = write!(out, r##"<linearGradient id="n{i}" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}"><stop offset="0" stop-color="#141a3a" stop-opacity=".95"/><stop offset="1" stop-color="#2b2f63" stop-opacity="0"/></linearGradient>"##);
            }
            let d = 17.0 * u;
            let _ = write!(out, r##"<rect width="{d}" height="{h}" fill="url(#n0)"/><rect x="{}" width="{d}" height="{h}" fill="url(#n1)"/><rect width="{w}" height="{d}" fill="url(#n2)"/><rect y="{}" width="{w}" height="{d}" fill="url(#n3)"/>"##, w - d, h - d);
            let mut seed = 7u32;
            let mut next = || { seed = seed.wrapping_mul(1103515245).wrapping_add(12345); (seed >> 16 & 0x7fff) as f32 / 32768.0 };
            let count = ((w + h) / u / 3.2) as usize;
            for i in 0..count {
                let (along, off, size) = (next(), next().powi(2) * 11.0 * u + 1.2 * u, next());
                let (x, y) = match i % 4 { 0 => (along * w, off), 1 => (along * w, h - off), 2 => (off, along * h), _ => (w - off, along * h) };
                let r = (0.25 + size * 0.45) * u;
                out += &if i % 5 == 0 { format!(r##"<path transform="translate({x} {y}) scale({})" fill="#ffe9b8" d="M0-10Q1.3-1.3 10 0Q1.3 1.3 0 10Q-1.3 1.3-10 0Q-1.3-1.3 0-10Z"/>"##, r * 0.45) } else { format!(r##"<circle cx="{x}" cy="{y}" r="{r}" fill="#fff" fill-opacity="{}"/>"##, 0.5 + size * 0.5) };
            }
            let _ = write!(out, r##"<path transform="translate({} {}) scale({})" fill="#ffe3a0" d="M6-14A15 15 0 1 0 13 8A12 12 0 0 1 6-14Z"/>"##, w - 12.0 * u, 12.0 * u, u * 0.42);
        }
        Frame::Stamp => {
            // Pinggir perangko: gerigi setengah lingkaran
            let (columns, rows) = ((w / (5.0 * u)).round(), (h / (5.0 * u)).round());
            let (cw, ch) = (w / columns, h / rows);
            let r = cw.min(ch) * 0.30;
            let mut bites = String::new();
            for i in 0..=columns as usize {
                for y in [0.0, h] { let _ = write!(bites, r##"<circle cx="{}" cy="{y}" r="{r}"/>"##, i as f32 * cw); }
            }
            for i in 0..=rows as usize {
                for x in [0.0, w] { let _ = write!(bites, r##"<circle cx="{x}" cy="{}" r="{r}"/>"##, i as f32 * ch); }
            }
            let _ = write!(out, r##"<path fill-rule="evenodd" fill="{paper_text}" d="{}"/><g fill="{}">{bites}</g><rect x="{e}" y="{e}" width="{}" height="{}" fill="none" stroke="{accent_text}" stroke-width="{}"/>{}"##, hole(w, h, [e; 4], 0.0), hex(blend(accent, Color(20, 20, 24), 0.55)), w - e * 2.0, h - e * 2.0, 0.6 * u, lip(w, h, [e; 4], 0.0, u));
        }
        Frame::Neon => {
            let glow = hex(if dark { Color::hex(0xff5fa2) } else { accent });
            for (wide, alpha) in [(5.0, 0.07), (3.6, 0.10), (2.4, 0.16), (1.5, 0.30)] {
                let _ = write!(out, r##"<rect x="{0}" y="{0}" width="{1}" height="{2}" rx="{3}" fill="none" stroke="{glow}" stroke-opacity="{alpha}" stroke-width="{4}"/>"##, 5.0 * u, w - 10.0 * u, h - 10.0 * u, 6.0 * u, wide * u);
            }
            let _ = write!(out, r##"<rect x="{0}" y="{0}" width="{1}" height="{2}" rx="{3}" fill="none" stroke="#fff" stroke-width="{4}"/>"##, 5.0 * u, w - 10.0 * u, h - 10.0 * u, 6.0 * u, 0.7 * u);
        }
        Frame::Window => {
            // Jendela program komputer lama, bentuk umum
            out = format!(r##"<path fill-rule="evenodd" fill="{paper_text}" d="{}"/><rect x="{1}" y="{1}" width="{2}" height="{3}" rx="{4}" fill="{accent_text}"/>"##, hole(w, h, edge, 0.0), 1.5 * u, w - 3.0 * u, 7.0 * u, 0.8 * u);
            for (i, icon) in ["M-1 .9H1", "M-1-1H1V1H-1Z", "M-1-1L1 1M1-1L-1 1"].into_iter().enumerate() {
                let x = w - (17.4 - i as f32 * 6.2) * u;
                let _ = write!(out, r##"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" fill="{paper_text}"/><path transform="translate({x} {}) scale({})" d="{icon}" fill="none" stroke="{}" stroke-width=".55"/>"##, x - 2.4 * u, 2.6 * u, 4.8 * u, 4.8 * u, 0.6 * u, 5.0 * u, 1.1 * u, if dark { "#f0f0f0" } else { "#33363d" });
            }
            let _ = write!(out, r##"<path transform="translate({} {}) scale({})" fill="{paper_text}" d="{HEART}"/>"##, 3.4 * u, 2.7 * u, u * 0.047);
            out += &lip(w, h, edge, 0.0, u);
        }
    }
    out
}

// ---------- Stiker ----------

const HEART: &str = "M50 88C18 64 8 48 8 32C8 18 18 10 29 10C38 10 46 15 50 24C54 15 62 10 71 10C82 10 92 18 92 32C92 48 82 64 50 88Z";

fn tape(color: &str, grid: bool) -> String {
    let pattern: String = if grid {
        (0..9).map(|i| format!("M{} 34V66", 10 + i * 10)).chain((0..3).map(|i| format!("M2 {}H98", 42 + i * 8))).collect()
    } else {
        (0..13).map(|i| format!("M{} 68L{} 32", i * 9 - 8, i * 9 + 6)).collect()
    };
    format!(r##"<clipPath id="t{grid}"><path d="M2 34L5 38L2 42L5 46L2 50L5 54L2 58L5 62L2 66H98L95 62L98 58L95 54L98 50L95 46L98 42L95 38L98 34Z"/></clipPath><g clip-path="url(#t{grid})"><path d="M0 30H100V70H0Z" fill="{color}" fill-opacity=".82"/><path d="{pattern}" stroke="#fff" stroke-opacity=".5" stroke-width="{}"/></g>"##, if grid { 1.0 } else { 3.4 })
}

fn bow(color: &str, deep: &str) -> String {
    format!(r##"<path d="M46 50L26 92L38 84L46 94L54 56Z" fill="{deep}"/><path d="M54 50L74 92L62 84L54 94L46 56Z" fill="{deep}"/><path d="M50 46C36 22 12 16 6 24C0 34 4 62 14 66C24 68 40 58 50 46Z" fill="{color}"/><path d="M50 46C64 22 88 16 94 24C100 34 96 62 86 66C76 68 60 58 50 46Z" fill="{color}"/><path d="M46 44C34 34 22 32 16 34M46 49C36 50 26 54 20 58M54 44C66 34 78 32 84 34M54 49C64 50 74 54 80 58" fill="none" stroke="{deep}" stroke-width="2.5" stroke-linecap="round"/><rect x="41" y="36" width="18" height="21" rx="7" fill="{color}" stroke="{deep}" stroke-width="2"/>"##)
}

fn blossom(x: f32, y: f32, size: f32, turn: f32, color: &str) -> String {
    let petals: String = (0..5).map(|i| format!(r##"<path transform="rotate({})" d="M0-3C-15-14-14-34-5-42L0-36L5-42C14-34 15-14 0-3Z"/>"##, i * 72)).collect();
    let stamens: String = (0..10).map(|i| { let a = i as f32 * 0.628; format!(r##"<circle cx="{}" cy="{}" r="1.9"/>"##, a.sin() * 13.0, a.cos() * 13.0) }).collect();
    format!(r##"<g transform="translate({x} {y}) scale({size}) rotate({turn})"><g fill="{color}" stroke="#e893a8" stroke-width="1.2">{petals}</g><circle r="6" fill="#d9607e"/><g fill="#f2c14e">{stamens}</g></g>"##)
}

fn branch() -> String {
    format!(r##"<path d="M-4 6C18 8 34 14 52 12C62 11 70 7 80 9M20 9C24 20 22 32 28 44M8 7C8 22 4 36 8 54" fill="none" stroke="#6b4a42" stroke-width="2.6" stroke-linecap="round"/>{}{}{}{}{}{}<g fill="#f3a9ba"><circle cx="82" cy="9" r="3"/><circle cx="29" cy="47" r="3"/><circle cx="8" cy="57" r="3"/></g>"##,
        blossom(12.0, 13.0, 0.30, 10.0, "#fbd3dc"), blossom(34.0, 15.0, 0.24, 40.0, "#fde4ea"), blossom(57.0, 11.0, 0.20, 0.0, "#fbd3dc"), blossom(23.0, 32.0, 0.19, 25.0, "#fde4ea"), blossom(6.0, 38.0, 0.21, 60.0, "#fbd3dc"), blossom(72.0, 9.0, 0.13, 20.0, "#fde4ea"))
}

/// Semua stiker: kunci, nama, apakah diberi pinggir putih seperti stiker yang digunting.
pub const STICKERS: &[(&str, &str, bool)] = &[
    ("tape", "Selotip garis", false), ("grid", "Selotip kotak", false), ("paper", "Kertas sobek", false), ("clip", "Klip kertas", false),
    ("daisy", "Bunga", true), ("sakura", "Sakura", true), ("leaf", "Daun", true), ("butterfly", "Kupu-kupu", true),
    ("heart", "Hati", true), ("star", "Bintang", true), ("bow", "Pita", true), ("cherry", "Ceri", true), ("berry", "Stroberi", true),
    ("moon", "Bulan", true), ("cloud", "Awan", true), ("rainbow", "Pelangi", true), ("sparkle", "Kilau", false),
    ("note", "Not musik", true), ("cassette", "Kaset", true), ("vinyl", "Piringan hitam", true), ("camera", "Kamera", true), ("bubble", "Balon kata", true),
    ("loop", "Coretan lingkaran", false), ("arrow", "Coretan panah", false), ("doodle", "Coretan hati", false), ("line", "Coretan garis", false),
];

fn sticker_body(key: &str) -> String {
    let still = |text: &str| text.to_string();
    match key {
        "tape" => tape("#ef9fae", false),
        "grid" => tape("#e7c36a", true),
        "paper" => still(r##"<path d="M6 14L20 11L34 14L50 10L66 13L82 10L95 14L92 32L95 50L91 68L94 88L78 85L64 90L48 86L33 90L18 86L5 89L9 70L5 52L9 34Z" fill="#f4ead6"/><path d="M14 30H86M14 42H86M14 54H86M14 66H86M14 78H86" stroke="#a9c3cf" stroke-width="1"/><path d="M24 14V87" stroke="#e39a93" stroke-width="1"/>"##),
        "clip" => still(r##"<path d="M38 74V28C38 14 62 14 62 28V78C62 94 28 94 28 76V34" fill="none" stroke="#7f8b99" stroke-width="6.5" stroke-linecap="round"/><path d="M38 74V28C38 14 62 14 62 28V78C62 94 28 94 28 76V34" fill="none" stroke="#cdd5de" stroke-width="2.2" stroke-linecap="round"/>"##),
        "daisy" => {
            let petals: String = (0..12).map(|i| format!(r##"<ellipse transform="rotate({} 50 50)" cx="50" cy="23" rx="8.5" ry="19"/>"##, i * 30)).collect();
            format!(r##"<g fill="#fffdf6" stroke="#d9d3c2" stroke-width="1.2">{petals}</g><circle cx="50" cy="50" r="13" fill="#f0b429"/><circle cx="47" cy="47" r="8" fill="#f8cc5b"/>"##)
        }
        "sakura" => blossom(50.0, 52.0, 1.05, 0.0, "#fbcfda"),
        "leaf" => still(r##"<path d="M50 96C50 66 48 38 54 6" stroke="#4f7a5a" stroke-width="3" fill="none" stroke-linecap="round"/><g fill="#7fae84"><path d="M50 78C30 78 18 66 14 52C32 52 46 60 50 78Z"/><path d="M50 74C68 74 82 62 86 48C68 48 54 56 50 74Z"/><path d="M50 52C34 50 24 40 22 28C38 28 48 36 50 52Z"/><path d="M51 48C66 46 76 36 78 24C64 24 54 32 51 48Z"/><path d="M53 28C44 22 44 10 54 3C62 10 62 22 53 28Z"/></g><path d="M50 78L24 58M50 74L76 54M50 52L30 34M51 48L70 30" stroke="#4f7a5a" stroke-width="1.5" stroke-opacity=".6"/>"##),
        "butterfly" => still(r##"<path d="M48 46C40 18 14 6 6 18C0 32 16 52 46 52Z" fill="#7da7e0"/><path d="M52 46C60 18 86 6 94 18C100 32 84 52 54 52Z" fill="#7da7e0"/><path d="M47 54C26 54 14 66 18 80C24 94 44 82 49 60Z" fill="#a9c7f0"/><path d="M53 54C74 54 86 66 82 80C76 94 56 82 51 60Z" fill="#a9c7f0"/><path d="M42 44C36 30 22 20 14 24M58 44C64 30 78 20 86 24" stroke="#4c74ad" stroke-width="2" fill="none"/><g fill="#fff" fill-opacity=".8"><circle cx="18" cy="28" r="3.5"/><circle cx="82" cy="28" r="3.5"/><circle cx="28" cy="76" r="3"/><circle cx="72" cy="76" r="3"/></g><ellipse cx="50" cy="54" rx="3.5" ry="17" fill="#33405a"/><path d="M49 38C46 28 42 24 38 22M51 38C54 28 58 24 62 22" stroke="#33405a" stroke-width="1.8" fill="none" stroke-linecap="round"/>"##),
        "heart" => format!(r##"<path d="{HEART}" fill="#e8566f"/><path d="M20 34C20 26 24 21 31 20" stroke="#fff" stroke-opacity=".75" stroke-width="6" fill="none" stroke-linecap="round"/><path d="M50 88C82 64 92 48 92 32C90 50 74 66 46 84Z" fill="#c23c58"/>"##),
        "star" => still(r##"<path d="M50 9C53 9 55 11 56 14L64 32L83 34C90 35 92 42 87 47L73 60L77 79C78 86 72 90 66 87L50 77L34 87C28 90 22 86 23 79L27 60L13 47C8 42 10 35 17 34L36 32L44 14C45 11 47 9 50 9Z" fill="#f6c445"/><path d="M50 77L66 87C72 90 78 86 77 79L73 60L87 47C90 44 90 40 88 37C82 56 66 68 40 73Z" fill="#e3a52c"/><path d="M39 40L46 24" stroke="#fff" stroke-opacity=".8" stroke-width="5" stroke-linecap="round"/>"##),
        "bow" => bow("#e97f98", "#c0566f"),
        "cherry" => still(r##"<path d="M34 62C36 40 46 22 62 12M66 66C66 46 64 28 62 12" stroke="#5d7d3a" stroke-width="3.5" fill="none" stroke-linecap="round"/><path d="M62 12C74 4 90 8 94 18C82 26 68 24 62 12Z" fill="#7da552"/><circle cx="32" cy="74" r="18" fill="#d63a4a"/><circle cx="68" cy="77" r="17" fill="#c22e40"/><circle cx="26" cy="67" r="4.5" fill="#fff" fill-opacity=".75"/><circle cx="62" cy="70" r="4" fill="#fff" fill-opacity=".7"/>"##),
        "berry" => {
            let seeds: String = [(34, 46), (50, 44), (66, 46), (28, 58), (42, 58), (58, 58), (72, 57), (36, 70), (50, 71), (64, 69), (50, 82)].iter().map(|(x, y)| format!(r##"<ellipse cx="{x}" cy="{y}" rx="1.8" ry="2.8"/>"##)).collect();
            format!(r##"<path d="M50 94C28 86 12 62 16 44C19 32 34 30 50 34C66 30 81 32 84 44C88 62 72 86 50 94Z" fill="#e2485a"/><g fill="#fbdc8a">{seeds}</g><path d="M50 34C42 40 32 42 24 36C30 32 34 28 36 22C42 24 47 28 50 34C53 28 58 24 64 22C66 28 70 32 76 36C68 42 58 40 50 34Z" fill="#6f9e4c"/><path d="M50 32C49 22 50 14 54 8" stroke="#5d7d3a" stroke-width="4" fill="none" stroke-linecap="round"/>"##)
        }
        "moon" => still(r##"<path d="M62 8A43 43 0 1 0 92 66A35 35 0 0 1 62 8Z" fill="#f7d774"/><g fill="#e5b94e"><circle cx="30" cy="48" r="6"/><circle cx="44" cy="70" r="4.5"/><circle cx="26" cy="66" r="3"/></g>"##),
        "cloud" => still(r##"<path d="M24 78C10 78 4 68 6 58C8 48 17 43 26 45C28 30 40 22 52 24C62 25 70 32 72 42C84 39 95 47 95 60C95 70 88 78 76 78Z" fill="#dcebf7"/><path d="M24 78C10 78 4 68 6 58C12 68 30 70 46 68C64 66 82 68 95 58C96 70 88 78 76 78Z" fill="#b9d3ea"/>"##),
        "rainbow" => still(r##"<g fill="none" stroke-width="8"><path d="M12 74A38 38 0 0 1 88 74" stroke="#e8707a"/><path d="M20 74A30 30 0 0 1 80 74" stroke="#f3b562"/><path d="M28 74A22 22 0 0 1 72 74" stroke="#8cc295"/><path d="M36 74A14 14 0 0 1 64 74" stroke="#7fa8dc"/></g><g fill="#fff"><path d="M6 82C2 74 8 67 15 69C18 62 29 62 31 69C38 68 42 76 38 82Z"/><path d="M62 82C58 74 64 67 71 69C74 62 85 62 87 69C94 68 98 76 94 82Z"/></g>"##),
        "sparkle" => still(r##"<g fill="#fff"><path d="M42 12Q47 47 80 52Q47 57 42 92Q37 57 4 52Q37 47 42 12Z"/><path d="M80 8Q82 21 95 24Q82 27 80 40Q78 27 65 24Q78 21 80 8Z"/><path d="M80 68Q81 77 90 79Q81 81 80 90Q79 81 70 79Q79 77 80 68Z"/></g>"##),
        "note" => still(r##"<path d="M36 74V22L82 12V64" stroke="#4a4f8f" stroke-width="7" fill="none" stroke-linejoin="round"/><path d="M36 22L82 12V26L36 36Z" fill="#4a4f8f"/><ellipse transform="rotate(-18 26 76)" cx="26" cy="76" rx="14" ry="10.5" fill="#6b72c4"/><ellipse transform="rotate(-18 72 66)" cx="72" cy="66" rx="14" ry="10.5" fill="#6b72c4"/>"##),
        "cassette" => still(r##"<rect x="6" y="22" width="88" height="57" rx="6" fill="#40475a"/><rect x="13" y="28" width="74" height="34" rx="3" fill="#f3e6cf"/><path d="M13 34H87V41H13Z" fill="#e07a5f"/><path d="M13 41H87V45H13Z" fill="#f2b872"/><rect x="28" y="46" width="44" height="14" rx="7" fill="#40475a"/><g fill="#f3e6cf"><circle cx="37" cy="53" r="5"/><circle cx="63" cy="53" r="5"/></g><g fill="#40475a"><circle cx="37" cy="53" r="2"/><circle cx="63" cy="53" r="2"/></g><path d="M24 79L29 66H71L76 79Z" fill="#5a6379"/>"##),
        "vinyl" => still(r##"<circle cx="50" cy="50" r="44" fill="#1d1e24"/><g fill="none" stroke="#3a3c46" stroke-width="1.2"><circle cx="50" cy="50" r="38"/><circle cx="50" cy="50" r="33"/><circle cx="50" cy="50" r="28"/><circle cx="50" cy="50" r="23"/></g><path d="M50 50L22 16A44 44 0 0 1 50 6ZM50 50L78 84A44 44 0 0 1 50 94Z" fill="#fff" fill-opacity=".09"/><circle cx="50" cy="50" r="17" fill="#e07a5f"/><circle cx="50" cy="50" r="11" fill="#f2b872"/><circle cx="50" cy="50" r="2.8" fill="#1d1e24"/>"##),
        "camera" => still(r##"<path d="M34 28L39 17H61L66 28Z" fill="#5c6f7d"/><rect x="7" y="27" width="86" height="54" rx="8" fill="#7d97a8"/><path d="M7 42H93V66H7Z" fill="#46545f"/><circle cx="50" cy="54" r="20" fill="#e9eef1"/><circle cx="50" cy="54" r="15" fill="#263038"/><circle cx="50" cy="54" r="8" fill="#4d7391"/><circle cx="45" cy="49" r="3.5" fill="#fff" fill-opacity=".85"/><rect x="74" y="32" width="12" height="6" rx="2" fill="#f6d98a"/><circle cx="18" cy="35" r="3" fill="#e2485a"/>"##),
        "bubble" => still(r##"<path d="M20 14H80C89 14 94 20 94 28V56C94 65 89 70 80 70H48L28 88V70H20C11 70 6 65 6 56V28C6 20 11 14 20 14Z" fill="#fdf6e6" stroke="#3c3f4a" stroke-width="3.5" stroke-linejoin="round"/><g transform="translate(35 27) scale(.3)"><path d="M50 88C18 64 8 48 8 32C8 18 18 10 29 10C38 10 46 15 50 24C54 15 62 10 71 10C82 10 92 18 92 32C92 48 82 64 50 88Z" fill="#e8566f"/></g>"##),
        "loop" => still(r##"<path d="M60 12C30 6 6 26 7 52C8 78 36 92 62 86C86 80 98 58 90 38C82 18 54 8 30 20" fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round"/>"##),
        "arrow" => still(r##"<path d="M10 24C22 58 48 74 84 70M84 70C76 64 70 58 67 50M84 70C76 74 70 80 68 88" fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round"/>"##),
        "doodle" => still(r##"<path d="M52 86C26 68 10 50 13 32C16 16 38 14 48 32C54 12 80 10 87 28C92 46 74 68 48 88" fill="none" stroke="#fff" stroke-width="4.5" stroke-linecap="round" stroke-linejoin="round"/>"##),
        "line" => still(r##"<path d="M6 48C30 40 66 38 94 42M12 60C36 54 62 52 84 56" fill="none" stroke="#fff" stroke-width="4.5" stroke-linecap="round"/>"##),
        _ => String::new(),
    }
}

/// Satu stiker seukuran `size` piksel, dengan pinggir putih dan bayangan tipis.
pub fn sticker(key: &str, size: u32) -> Option<Pixmap> {
    let cut = STICKERS.iter().find(|s| s.0 == key)?.2;
    let size = size.clamp(8, 2048);
    // Sisakan tempat untuk pinggir dan bayangannya
    let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-9 -9 118 118" width="118" height="118">{}</svg>"##, sticker_body(key));
    let art = draw(&svg, size, size)?;
    let n = size as i32;
    let alpha: Vec<u8> = art.pixels().iter().map(|p| p.alpha()).collect();
    let near = |reach: f32, dx: f32, dy: f32| -> Vec<u8> {
        let around: Vec<(i32, i32)> = (0..20).map(|i| { let a = i as f32 * std::f32::consts::TAU / 20.0; ((a.cos() * reach + dx).round() as i32, (a.sin() * reach + dy).round() as i32) }).chain([(dx as i32, dy as i32)]).collect();
        (0..n * n).map(|i| {
            let (x, y) = (i % n, i / n);
            around.iter().map(|(ax, ay)| { let (x, y) = (x - ax, y - ay); if x >= 0 && y >= 0 && x < n && y < n { alpha[(y * n + x) as usize] } else { 0 } }).max().unwrap_or(0)
        }).collect()
    };
    let unit = size as f32 / 118.0;
    let edge = if cut { near(3.4 * unit, 0.0, 0.0) } else { alpha.clone() };
    let shade = near(if cut { 3.8 } else { 0.6 } * unit, 0.8 * unit, 1.6 * unit);
    let mut out = Pixmap::new(size, size)?;
    for (((out, art), edge), shade) in out.data_mut().chunks_exact_mut(4).zip(art.pixels()).zip(edge).zip(shade) {
        // Dari bawah: bayangan, pinggir putih, lalu gambarnya
        let layer = if cut { edge as f32 / 255.0 } else { 0.0 };
        let color = [layer, layer, layer, layer + shade as f32 / 255.0 * 0.20 * (1.0 - layer)];
        let top = [art.red(), art.green(), art.blue(), art.alpha()].map(|v| v as f32 / 255.0);
        for i in 0..4 {
            out[i] = ((top[i] + color[i] * (1.0 - top[3])) * 255.0 + 0.5) as u8;
        }
    }
    Some(out)
}

/// Satu stiker di gambar. Letak dan ukurannya dibanding gambarnya, `turn` dalam derajat.
pub struct Piece {
    pub key: &'static str,
    pub x: f32,
    pub y: f32,
    /// Lebarnya dibanding sisi gambar yang pendek.
    pub size: f32,
    pub turn: f32,
}

/// Susunan stiker siap pakai. Semuanya di pinggir, supaya wajahnya tidak tertutup.
pub fn pieces(scraps: Scraps) -> Vec<Piece> {
    let list: &[(&'static str, f32, f32, f32, f32)] = match scraps {
        Scraps::Off => &[],
        Scraps::Scrapbook => &[("paper", 0.10, 0.88, 0.34, -12.0), ("tape", 0.10, 0.73, 0.24, -8.0), ("daisy", 0.20, 0.93, 0.17, 10.0), ("grid", 0.90, 0.07, 0.26, 28.0), ("butterfly", 0.89, 0.19, 0.16, 18.0), ("leaf", 0.93, 0.86, 0.26, 20.0), ("clip", 0.08, 0.06, 0.15, -14.0)],
        Scraps::Garden => &[("sakura", 0.08, 0.08, 0.20, 0.0), ("daisy", 0.21, 0.05, 0.13, 20.0), ("leaf", 0.05, 0.22, 0.18, 150.0), ("butterfly", 0.90, 0.12, 0.18, 16.0), ("daisy", 0.92, 0.93, 0.21, -10.0), ("sakura", 0.78, 0.96, 0.15, 30.0), ("leaf", 0.94, 0.78, 0.20, 12.0), ("daisy", 0.07, 0.94, 0.14, 40.0)],
        Scraps::Dream => &[("moon", 0.89, 0.10, 0.23, 8.0), ("cloud", 0.12, 0.10, 0.25, -4.0), ("sparkle", 0.27, 0.06, 0.12, 0.0), ("star", 0.07, 0.24, 0.12, -16.0), ("cloud", 0.90, 0.91, 0.27, 4.0), ("star", 0.74, 0.95, 0.12, 14.0), ("sparkle", 0.09, 0.90, 0.17, 0.0)],
        Scraps::Sweet => &[("bow", 0.11, 0.09, 0.25, -14.0), ("heart", 0.91, 0.08, 0.17, 14.0), ("cherry", 0.91, 0.91, 0.22, 8.0), ("berry", 0.09, 0.91, 0.20, -12.0), ("heart", 0.24, 0.95, 0.10, 16.0), ("sparkle", 0.78, 0.06, 0.11, 0.0)],
        Scraps::Music => &[("vinyl", 0.08, 0.90, 0.30, 0.0), ("cassette", 0.89, 0.92, 0.27, -10.0), ("note", 0.90, 0.10, 0.18, 10.0), ("note", 0.08, 0.12, 0.13, -14.0), ("sparkle", 0.77, 0.06, 0.11, 0.0)],
        Scraps::Doodle => &[("doodle", 0.10, 0.09, 0.18, -12.0), ("arrow", 0.88, 0.14, 0.19, 160.0), ("line", 0.14, 0.93, 0.26, -4.0), ("sparkle", 0.91, 0.90, 0.17, 0.0), ("loop", 0.74, 0.95, 0.11, 0.0), ("star", 0.06, 0.78, 0.10, -14.0)],
    };
    list.iter().map(|&(key, x, y, size, turn)| Piece { key, x, y, size, turn }).collect()
}

/// Menggambar bingkainya saja, transparan di bagian fotonya.
pub fn frame(frame: Frame, look: Tone, width: u32, height: u32) -> Option<Pixmap> {
    let (w, h) = (width as f32, height as f32);
    draw(&format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">{}</svg>"##, frame_body(frame, look, w, h)), width, height)
}

/// Bingkai dan stiker menjadi satu gambar, siap ditumpuk di atas foto.
pub fn trim(border: Frame, look: Tone, scraps: Scraps, width: usize, height: usize) -> Canvas {
    let mut canvas = Canvas::default();
    canvas.reset(0, 0, width, height);
    let Some(mut image) = frame(border, look, width as u32, height as u32) else { return canvas };
    let side = width.min(height) as f32;
    for piece in pieces(scraps) {
        let size = (piece.size * side) as u32;
        let Some(art) = sticker(piece.key, size) else { continue };
        let half = art.width() as f32 / 2.0;
        let place = Transform::from_translate(piece.x * width as f32, piece.y * height as f32).pre_concat(Transform::from_rotate(piece.turn)).pre_translate(-half, -half);
        let paint = resvg::tiny_skia::PixmapPaint { quality: resvg::tiny_skia::FilterQuality::Bilinear, ..Default::default() };
        image.draw_pixmap(0, 0, art.as_ref(), &paint, place, None);
    }
    for (out, p) in canvas.pixels.iter_mut().zip(image.pixels()) {
        *out = (p.alpha() as u32) << 24 | (p.red() as u32) << 16 | (p.green() as u32) << 8 | p.blue() as u32;
    }
    canvas
}

// ---------- Kolase ----------

/// Letak setiap foto (kiri, atas, lebar, tinggi) dari 0 sampai 1, dan bentuk kertasnya (lebar : tinggi).
pub fn layout(collage: Collage) -> (&'static [[f32; 4]], f32) {
    const T: f32 = 1.0 / 3.0;
    match collage {
        Collage::Off => (&[[0.0, 0.0, 1.0, 1.0]], 0.0),
        Collage::Stack => (&[[0.0, 0.0, 1.0, 0.5], [0.0, 0.5, 1.0, 0.5]], 0.8),
        Collage::Side => (&[[0.0, 0.0, 0.5, 1.0], [0.5, 0.0, 0.5, 1.0]], 1.0),
        Collage::Trio => (&[[0.0, 0.0, 1.0, 0.58], [0.0, 0.58, 0.5, 0.42], [0.5, 0.58, 0.5, 0.42]], 0.8),
        Collage::Rows => (&[[0.0, 0.0, 1.0, T], [0.0, T, 1.0, T], [0.0, 2.0 * T, 1.0, T]], 0.65),
        Collage::Four => (&[[0.0, 0.0, 0.5, 0.5], [0.5, 0.0, 0.5, 0.5], [0.0, 0.5, 0.5, 0.5], [0.5, 0.5, 0.5, 0.5]], 1.0),
        Collage::Strip => (&[[0.0, 0.0, 1.0, 0.25], [0.0, 0.25, 1.0, 0.25], [0.0, 0.5, 1.0, 0.25], [0.0, 0.75, 1.0, 0.25]], 0.36),
        Collage::Mosaic => (&[[0.0, 0.0, 0.6, 0.6], [0.6, 0.0, 0.4, 0.3], [0.6, 0.3, 0.4, 0.3], [0.0, 0.6, 0.4, 0.4], [0.4, 0.6, 0.6, 0.4]], 0.8),
        Collage::Six => (&[[0.0, 0.0, 0.5, T], [0.5, 0.0, 0.5, T], [0.0, T, 0.5, T], [0.5, T, 0.5, T], [0.0, 2.0 * T, 0.5, T], [0.5, 2.0 * T, 0.5, T]], 0.7),
        Collage::Nine => (&[[0.0, 0.0, T, T], [T, 0.0, T, T], [2.0 * T, 0.0, T, T], [0.0, T, T, T], [T, T, T, T], [2.0 * T, T, T, T], [0.0, 2.0 * T, T, T], [T, 2.0 * T, T, T], [2.0 * T, 2.0 * T, T, T]], 1.0),
    }
}

/// Satu foto untuk kolase: pikselnya, lebar, dan tinggi.
pub type Shot = (Vec<u32>, usize, usize);

/// Menyusun foto-foto ke selembar kertas. Setiap foto dipotong dari tengah supaya memenuhi tempatnya.
pub fn compose(shots: &[Shot], collage: Collage, border: Frame, look: Tone, long: usize) -> Shot {
    let (cells, shape) = layout(collage);
    let shape = if shape > 0.0 { shape } else { 1.0 };
    let (width, height) = if shape >= 1.0 { (long, (long as f32 / shape) as usize) } else { ((long as f32 * shape) as usize, long) };
    let paper = tone(look).0;
    let mut out = vec![0xff000000 | (paper.0 as u32) << 16 | (paper.1 as u32) << 8 | paper.2 as u32; width * height];
    let gap = width.min(height) as f32 * 0.025;
    let [l, t, r, b] = inset(border, height >= width).map(|part| part * width.min(height) as f32 / 100.0);
    let (inner_w, inner_h) = (width as f32 - gap - l - r, height as f32 - gap - t - b);
    for (cell, (pixels, w, h)) in cells.iter().zip(shots) {
        let (left, top) = (cell[0] * inner_w + gap + l, cell[1] * inner_h + gap + t);
        let (cw, ch) = (cell[2] * inner_w - gap, cell[3] * inner_h - gap);
        let zoom = (cw / *w as f32).max(ch / *h as f32);
        let round = gap * 0.7;
        // Wajah biasanya sedikit di atas tengah foto
        let focus = (*h as f32 * 0.4).max(ch / zoom / 2.0);
        // Rata-rata beberapa titik, supaya foto yang mengecil tidak bergerigi
        let steps = (1.0 / zoom).ceil().clamp(1.0, 4.0) as i32;
        for y in 0..ch as usize {
            for x in 0..cw as usize {
                let (dx, dy) = ((round - x as f32 - 0.5).max(x as f32 + 0.5 - cw + round).max(0.0), (round - y as f32 - 0.5).max(y as f32 + 0.5 - ch + round).max(0.0));
                let shown = (round - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
                if shown <= 0.0 {
                    continue;
                }
                let mut sum = [0u32; 3];
                for sy in 0..steps {
                    for sx in 0..steps {
                        let at = |i: usize, s: i32, cell: f32, size: usize, middle: f32| ((((i as f32 + (s as f32 + 0.5) / steps as f32) - cell / 2.0) / zoom + middle) as usize).min(size - 1);
                        let pixel = pixels[at(y, sy, ch, *h, focus) * w + at(x, sx, cw, *w, *w as f32 / 2.0)];
                        sum[0] += pixel >> 16 & 255;
                        sum[1] += pixel >> 8 & 255;
                        sum[2] += pixel & 255;
                    }
                }
                let share = shown / (steps * steps) as f32;
                let [r, g, b] = sum.map(|v| (v as f32 * share + 0.5) as u32);
                put(&mut out[(top as usize + y) * width + left as usize + x], ((shown * 255.0) as u32) << 24 | r << 16 | g << 8 | b);
            }
        }
    }
    (out, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_frame_leaves_the_face_free() {
        for border in Frame::ALL {
            for look in Tone::ALL {
                for (w, h) in [(320, 180), (180, 320), (200, 200)] {
                    let image = frame(*border, *look, w, h).unwrap();
                    let center = |x: f32, y: f32| image.pixel((w as f32 * x) as u32, (h as f32 * y) as u32).unwrap().alpha();
                    assert!([(0.5, 0.5), (0.35, 0.35), (0.65, 0.6)].iter().all(|(x, y)| center(*x, *y) == 0), "{border:?}");
                    let drawn = image.pixels().iter().filter(|p| p.alpha() > 0).count();
                    assert_eq!(drawn > 0, *border != Frame::Off, "{border:?} {look:?}");
                }
            }
        }
    }

    #[test]
    fn every_sticker_is_drawn_inside_its_picture() {
        for (key, _, _) in STICKERS {
            let image = sticker(key, 118).unwrap();
            let seen = image.pixels().iter().filter(|p| p.alpha() > 100).count();
            assert!(seen > 250, "{key} kosong: {seen}");
            let edge = (0..118).any(|i| [(i, 0), (0, i), (i, 117), (117, i)].iter().any(|(x, y)| image.pixel(*x, *y).unwrap().alpha() > 100));
            assert!(!edge, "{key} terpotong");
        }
        for scraps in Scraps::ALL {
            assert!(pieces(*scraps).iter().all(|piece| sticker(piece.key, 20).is_some()), "{scraps:?}");
        }
    }

    #[test]
    fn collages_fill_the_paper_without_overlap() {
        for collage in Collage::ALL {
            let (cells, _) = layout(*collage);
            let area: f32 = cells.iter().map(|c| c[2] * c[3]).sum();
            assert!((area - 1.0).abs() < 1e-4, "{collage:?}");
            for (i, a) in cells.iter().enumerate() {
                assert!(a[0] + a[2] < 1.0001 && a[1] + a[3] < 1.0001);
                assert!(cells[..i].iter().all(|b| a[0] + a[2] <= b[0] + 1e-4 || b[0] + b[2] <= a[0] + 1e-4 || a[1] + a[3] <= b[1] + 1e-4 || b[1] + b[3] <= a[1] + 1e-4), "{collage:?}");
            }
            let shots: Vec<Shot> = (0..cells.len()).map(|i| (vec![0xff000000 | (i as u32 + 1) * 20; 64 * 36], 64, 36)).collect();
            let (pixels, width, height) = compose(&shots, *collage, Frame::Off, Tone::Cream, 300);
            assert_eq!(pixels.len(), width * height);
            for (i, c) in cells.iter().enumerate() {
                let at = ((c[1] + c[3] / 2.0) * height as f32) as usize * width + ((c[0] + c[2] / 2.0) * width as f32) as usize;
                assert_eq!(pixels[at] & 0xffffff, (i as u32 + 1) * 20, "{collage:?} foto {i}");
            }
        }
    }
}

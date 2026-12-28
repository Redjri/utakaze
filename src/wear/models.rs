//! Bentuk setiap aksesori. Semuanya dibuat dari rumus, jadi tidak ada berkas 3D terpisah.
use super::shape::*;
use crate::{person::head::{add, model, unit, times, V3}, settings::{Extra, Glasses, Hat}};
use std::f32::consts::{PI, TAU};

/// Tengah kepala, dan setengah lebar, tinggi, dan dalamnya. Sedikit lebih besar, untuk rambut.
const SKULL: V3 = [0.0, 3.6, -3.4];
const HALF: V3 = [8.3, 10.4, 10.0];

/// Titik di permukaan kepala: `around` 0 = depan, `up` 0 = setinggi tengah kepala, 1 = puncak.
fn skull(around: f32, up: f32, out: f32) -> V3 {
    let ((s, c), (us, uc)) = ((around * TAU).sin_cos(), (up * PI / 2.0).sin_cos());
    [(HALF[0] + out) * uc * s, SKULL[1] + (HALF[1] + out) * us, SKULL[2] + (HALF[2] + out) * uc * c]
}

fn ease(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    v * v * (3.0 - 2.0 * v)
}

/// Kepala yang tidak terlihat: menutupi bagian aksesori yang ada di belakangnya.
pub fn blocker() -> Shape {
    let mut shape = Shape::default();
    let plain = stuff(0, 0.0);
    shape.sheet((32, 18), true, |u, v| {
        let p = skull(u, v * 1.9 - 0.9, -0.55);
        // Bagian depannya lebih datar, supaya tetap di balik wajah
        [p[0], p[1], if p[2] > SKULL[2] { SKULL[2] + (p[2] - SKULL[2]) * 0.68 } else { p[2] }]
    }, |_, _| plain);
    face(&mut shape, |_| plain, -0.1);
    shape
}

/// Lapisan tipis yang menempel di wajah.
fn face(shape: &mut Shape, paint: impl Fn(V3) -> Stuff, out: f32) {
    let first = shape.vertices.len() as u32;
    let model = model();
    let mut normals = vec![[0.0f32; 3]; model.points.len()];
    for t in &model.triangles {
        let [a, b, c] = t.map(|i| model.points[i as usize]);
        let n = crate::person::head::cross(crate::person::head::sub(b, a), crate::person::head::sub(c, a));
        t.iter().for_each(|i| normals[*i as usize] = add(normals[*i as usize], n));
    }
    for (p, n) in model.points.iter().zip(normals) {
        let n = unit(n);
        let n = if n[2] < 0.0 { times(n, -1.0) } else { n };
        shape.vertices.push(Vertex { at: add(*p, times(n, out)), normal: n, stuff: paint(*p) });
    }
    shape.triangles.extend(model.triangles.iter().map(|t| t.map(|i| first + i as u32)));
}

/// Bayangan lembut di dahi, supaya topinya terlihat benar-benar dipakai.
fn shadow(shape: &mut Shape, from: f32, dark: f32) {
    face(shape, |p| stuff(0x1a0e08, 0.0).alpha(dark * ease((p[1] - from) / (8.4 - from))), 0.06);
}

pub fn hat(hat: Hat) -> Shape {
    let mut s = plain_hat(hat);
    // Rambut membuat kepala lebih besar dari tengkoraknya
    let (k, down) = match hat {
        Hat::Headphones => (1.03, 0.0),
        Hat::Party => (1.05, 0.0),
        _ => (1.11, 0.7),
    };
    for v in s.vertices.iter_mut().filter(|v| v.stuff.alpha >= 1.0) {
        v.at = [0, 1, 2].map(|i| SKULL[i] + (v.at[i] - SKULL[i]) * k - if i == 1 { down } else { 0.0 });
    }
    s
}

fn plain_hat(hat: Hat) -> Shape {
    let mut s = Shape::default();
    match hat {
        Hat::Off => {}
        Hat::Cap => {
            shadow(&mut s, 4.2, 0.42);
            let (cloth, dark, brim) = (stuff(0x35507f, 0.08), stuff(0x26395c, 0.05), stuff(0xe8b765, 0.12));
            let low = |u: f32| 0.30 + 0.07 * (u * TAU).cos();
            s.sheet((96, 26), true, |u, v| {
                let up = low(u) + (1.0 - low(u)) * v;
                // Enam panel yang sedikit menggembung
                let seam = 1.0 - (u * 6.0 * PI).sin().abs().powf(0.35);
                skull(u, up, 0.75 - 0.16 * seam * (1.0 - v))
            }, |u, _| if (u * 6.0 * PI).sin().abs() < 0.07 { dark } else { cloth });
            s.ball([0.0, SKULL[1] + HALF[1] + 0.85, SKULL[2]], [0.75, 0.42, 0.75], dark);
            // Lidah topi melengkung ke bawah di kiri dan kanan
            for (depth, paint) in [(0.0, brim), (-0.38, brim.lit(0.55))] {
                s.sheet((44, 12), false, |u, v| {
                    let side = u * 2.0 - 1.0;
                    let base = skull(side * 0.2, low(side * 0.2), 0.6);
                    let long = 8.4 * (1.0 - side.abs().powf(2.6)).max(0.0).powf(0.55) * v;
                    let bend = 1.5 * side * side * v + 0.10 * long * v;
                    [base[0] * (1.0 + 0.06 * v), base[1] + 0.25 - bend + depth * (1.0 - (2.0 * v - 1.0).powi(8)), base[2] + long]
                }, |_, v| if depth == 0.0 && (v - 0.86).abs() < 0.03 { paint.lit(0.8) } else { paint });
            }
            s.tube((48, 8), false, |t| {
                let side = t * 2.0 - 1.0;
                let base = skull(side * 0.2, low(side * 0.2), 0.6);
                let long = 8.4 * (1.0 - side.abs().powf(2.6)).max(0.0).powf(0.55);
                [base[0] * 1.06, base[1] + 0.06 - 1.5 * side * side - 0.10 * long, base[2] + long]
            }, |_| 0.22, brim.lit(0.85));
        }
        Hat::Beanie => {
            shadow(&mut s, 5.0, 0.36);
            let (wool, cuff, puff) = (stuff(0xc9604f, 0.0), stuff(0xeadfcb, 0.0), stuff(0xf4ecdc, 0.0));
            let rib = |u: f32| (u * 44.0 * TAU).cos();
            s.sheet((352, 24), true, |u, v| {
                let up = 0.34 + 0.05 * (u * TAU).cos() + 0.68 * v;
                let mut p = skull(u, up.min(1.0), 1.0 + 0.16 * rib(u) * (1.0 - v));
                p[1] += 1.5 * v * v;
                p
            }, |u, _| wool.lit(0.86 + 0.14 * rib(u)));
            s.sheet((352, 10), true, |u, v| {
                let bulge = (v * PI).sin().max(0.0).powf(0.45);
                skull(u, 0.24 + 0.05 * (u * TAU).cos() + 0.22 * v, 0.9 + 0.75 * bulge + 0.14 * rib(u))
            }, |u, _| cuff.lit(0.88 + 0.12 * rib(u)));
            let top = [0.0, SKULL[1] + HALF[1] + 4.0, SKULL[2]];
            s.sheet((60, 32), true, |u, v| {
                let ((a, b), (c, d)) = ((u * TAU).sin_cos(), (v * PI).sin_cos());
                let fur = 2.35 + 0.22 * ((u * 29.0 * TAU).sin() * (v * 47.0).sin()) + 0.12 * ((u * 13.0 * TAU + v * 31.0).cos());
                add(top, [fur * c * a, fur * d, fur * c * b])
            }, |u, v| puff.lit(0.93 + 0.07 * (u * 29.0 * TAU).sin() * (v * 47.0).sin()));
        }
        Hat::Straw => {
            shadow(&mut s, 3.6, 0.46);
            let (straw, ribbon) = (stuff(0xe3bd74, 0.10), stuff(0xb8493f, 0.18));
            let weave = |u: f32, v: f32, rows: f32| straw.lit(0.93 + 0.07 * (v * rows * TAU).cos() + 0.05 * (u * 90.0 * TAU).sin() * (v * rows * PI).sin());
            let base = 0.42;
            for depth in [0.0, -0.3] {
                s.sheet((180, 26), true, |u, v| {
                    let a = u * TAU;
                    let inner = skull(u, base, 0.35);
                    let out = 8.6 * v;
                    let wave = 0.55 * v * v * (3.0 * a + 0.6).sin() - 1.5 * v * v + 0.05 * (v * 9.0 * TAU).cos();
                    [inner[0] + a.sin() * out, inner[1] + wave + depth * (1.0 - v.powi(12)), inner[2] + a.cos() * out]
                }, |u, v| if depth == 0.0 { weave(u, v, 9.0) } else { weave(u, v, 9.0).lit(0.6) });
            }
            s.sheet((180, 34), true, |u, v| {
                // Badan topi lurus ke atas, lalu puncaknya datar
                let (rise, close) = ((v / 0.62).min(1.0), ((v - 0.62) / 0.38).max(0.0));
                let inner = skull(u, base, 0.35);
                let round = (1.0 - close * close).max(0.0).sqrt();
                let k = (1.0 - 0.10 * rise) * if close > 0.0 { round * 0.25 + 0.75 * (1.0 - close.powi(4)) } else { 1.0 };
                [inner[0] * k, inner[1] + 6.4 * rise + 1.1 * (close * PI / 2.0).sin(), SKULL[2] + (inner[2] - SKULL[2]) * k]
            }, |u, v| weave(u, v, 11.0));
            s.sheet((120, 6), true, |u, v| {
                let inner = skull(u, base, 0.62);
                let k = 1.0 - 0.04 * v;
                [inner[0] * k, inner[1] + 0.25 + 2.1 * v, SKULL[2] + (inner[2] - SKULL[2]) * k]
            }, |_, _| ribbon);
        }
        Hat::Party => {
            let colors = [0xf2c14e, 0xe4657f, 0x5fb3a8, 0x7a6fc0].map(|c| stuff(c, 0.3));
            let foot = [0.0, SKULL[1] + HALF[1] - 1.1, SKULL[2] + 1.6];
            let lean = |p: V3| add(foot, turn(p, 0.10, 0.0, -0.14));
            s.sheet((96, 48), true, |u, v| {
                let ((a, b), r) = ((u * TAU).sin_cos(), 5.0 * (1.0 - v) + 0.05);
                lean([r * a, 13.5 * v, r * b])
            }, |u, v| colors[((u * 4.0 + v * 3.0) * 1.0).rem_euclid(1.0).mul_add(4.0, 0.0) as usize % 4]);
            s.tube((64, 8), true, |t| { let (a, b) = (t * TAU).sin_cos(); lean([5.05 * a, 0.0, 5.05 * b]) }, |t| 0.42 + 0.14 * (t * 40.0 * TAU).sin(), stuff(0xfdf6e8, 0.1));
            for i in 0..26 {
                let (a, y) = (i as f32 * 2.399, 1.0 - 2.0 * (i as f32 + 0.5) / 26.0);
                let r = (1.0 - y * y).sqrt();
                s.ball(lean([1.15 * r * a.sin(), 13.7 + 1.15 * y, 1.15 * r * a.cos()]), [0.55; 3], colors[i % 4].lit(1.06));
            }
        }
        Hat::Crown => {
            shadow(&mut s, 6.2, 0.26);
            let gold = stuff(0xf4bf4a, 0.75).metal(0.8);
            let (rx, rz, foot) = (7.6, 9.0, SKULL[1] + 6.6);
            let points = 8.0;
            for (inset, tint) in [(0.0, gold), (0.42, gold.lit(0.7))] {
                s.sheet((192, 14), true, |u, v| {
                    let peak = 1.0 - ((u * points).rem_euclid(1.0) * 2.0 - 1.0).abs();
                    let high = 2.6 + 4.2 * peak.powf(1.25);
                    let flare = 1.0 + 0.09 * v * v;
                    let (a, b) = (u * TAU).sin_cos();
                    [(rx - inset) * flare * a, foot + high * v, SKULL[2] + (rz - inset) * flare * b]
                }, |_, _| tint);
            }
            for (y, r) in [(0.15, 0.42), (2.0, 0.26)] {
                s.tube((120, 10), true, |t| { let (a, b) = (t * TAU).sin_cos(); [(rx + 0.1) * a, foot + y, SKULL[2] + (rz + 0.1) * b] }, |_| r, gold);
            }
            for i in 0..8 {
                let (a, b) = ((i as f32 + 0.5) / points * TAU).sin_cos();
                s.ball([rx * 1.10 * a, foot + 7.1, SKULL[2] + rz * 1.10 * b], [0.62; 3], gold.lit(1.1));
                let gem = [0xd8445a, 0x3f8fd0][i % 2];
                s.ball([(rx + 0.12) * a, foot + 1.08, SKULL[2] + (rz + 0.12) * b], [0.62, 0.72, 0.62], stuff(gem, 1.0));
            }
        }
        Hat::Flowers => {
            shadow(&mut s, 6.6, 0.2);
            s.tube((90, 7), true, |t| skull(t, 0.44 + 0.06 * (t * TAU).cos(), 0.5), |_| 0.32, stuff(0x5f7d4c, 0.1));
            let colors = [0xf6b9c4, 0xfdf3e6, 0xf5d06f, 0xe58a96, 0xc9b6ea];
            for i in 0..18 {
                let at = i as f32 / 18.0;
                let middle = skull(at, 0.44 + 0.06 * (at * TAU).cos() + 0.02 * (i as f32 * 2.4).sin(), 0.95);
                let out = unit([middle[0] / HALF[0], 0.45, (middle[2] - SKULL[2]) / HALF[2]]);
                let (yaw, pitch) = (out[0].atan2(out[2]), -out[1].asin());
                let place = |p: V3| add(middle, turn(p, pitch, yaw, 0.0));
                let size = 1.05 + 0.4 * ((i * 7 % 5) as f32 / 4.0);
                let paint = stuff(colors[i * 3 % 5], 0.12);
                for k in 0..5 {
                    let (sin, cos) = (k as f32 / 5.0 * TAU + i as f32).sin_cos();
                    let first = s.vertices.len();
                    s.ball([0.0; 3], [0.62 * size, 0.62 * size, 0.24 * size], paint);
                    for v in &mut s.vertices[first..] {
                        // Kelopaknya sedikit menguncup
                        let far = [v.at[0] + sin * 0.62 * size, v.at[1] + cos * 0.62 * size, v.at[2] + 0.16 * size];
                        (v.at, v.normal) = (place(far), turn(v.normal, pitch, yaw, 0.0));
                    }
                }
                s.ball(place([0.0, 0.0, 0.34 * size]), [0.34 * size; 3], stuff(0xe0a13d, 0.1));
                for side in [-1.0, 1.0] {
                    let leaf = |p: V3| place(turn(add(p, [0.0, 1.05 * size, 0.0]), 0.3, 0.0, side * 1.9 + 0.4));
                    s.puffy(24, |t| { let (a, b) = (t * TAU).sin_cos(); (0.34 * size * a * (1.0 - 0.35 * b), 0.75 * size * b) }, 0.1, leaf, stuff(0x6f9258, 0.15));
                }
            }
        }
        Hat::Cat | Hat::Bunny => {
            let cat = hat == Hat::Cat;
            let (fur, inner) = if cat { (stuff(0x3b3440, 0.12), stuff(0xf0a5ad, 0.1)) } else { (stuff(0xf6f0ea, 0.05), stuff(0xf2b3bb, 0.08)) };
            // Bando dari telinga ke telinga
            s.tube((60, 10), false, |t| {
                let (a, b) = ((t - 0.5) * PI * 0.98).sin_cos();
                [(HALF[0] + 0.35) * a, SKULL[1] + (HALF[1] + 0.35) * b, SKULL[2] + 2.4]
            }, |_| 0.42, fur.lit(if cat { 0.8 } else { 0.92 }));
            for side in [-1.0f32, 1.0] {
                let foot = [side * if cat { 5.2 } else { 3.1 }, SKULL[1] + HALF[1] * if cat { 0.80 } else { 0.93 }, SKULL[2] + 2.4];
                if cat {
                    let place = |p: V3| add(foot, turn(p, -0.12, side * 0.30, -side * 0.36));
                    // Segitiga membulat yang cekung di depan
                    for (k, paint, lift) in [(1.0, fur, 0.0), (0.66, inner, 0.34)] {
                        for back in [false, true] {
                            if back && lift > 0.0 { continue; }
                            s.sheet((40, 14), false, |u, v| {
                                let wide = 3.1 * k * (1.0 - v.powf(1.35)).max(0.0).powf(0.8) + 0.05;
                                let x = (u * 2.0 - 1.0) * wide;
                                let deep = 1.15 * k * (1.0 - v) * ((u * 2.0 - 1.0).powi(2) - 0.55);
                                let round = 0.55 * (1.0 - (u * 2.0 - 1.0).powi(4)).max(0.0) * (1.0 - v * 0.7);
                                place([x, (5.6 * v) * k + (1.0 - k) * 0.9, if back { deep.min(0.0) - round - 0.7 * (1.0 - v) } else { deep + lift }])
                            }, |_, _| paint);
                        }
                        s.tube((40, 8), false, |t| {
                            let v = 1.0 - (t * 2.0 - 1.0).abs();
                            let wide = 3.1 * k * (1.0 - v.powf(1.35)).max(0.0).powf(0.8) + 0.05;
                            place([(t * 2.0 - 1.0).signum() * wide, 5.6 * v * k + (1.0 - k) * 0.9, 0.5 * k * (1.0 - v) + lift * 0.6])
                        }, |_| if lift > 0.0 { 0.10 } else { 0.30 }, if lift > 0.0 { paint.lit(0.92) } else { fur });
                    }
                } else {
                    // Telinga kiri tegak, telinga kanan terlipat manis
                    let fold = if side > 0.0 { 1.0 } else { 0.0 };
                    let bend = move |p: V3| {
                        let over = (p[1] - 6.6).max(0.0) * fold;
                        let angle = (over / 2.6).min(2.2);
                        let (sin, cos) = angle.sin_cos();
                        let rest = (over - 2.6 * angle).max(0.0);
                        let y = p[1].min(6.6 + if fold > 0.0 { 0.0 } else { 99.0 });
                        let (r, z) = (2.6, p[2]);
                        if over > 0.0 { [p[0], y + (r + z) * sin + rest * cos, z * cos + r * (1.0 - cos) + rest * sin] } else { p }
                    };
                    let place = move |p: V3| add(foot, turn(bend(p), -0.06, side * 0.16, -side * 0.13));
                    let edge = |k: f32| move |t: f32| { let (a, b) = (t * TAU).sin_cos(); (1.75 * k * a * (1.0 - 0.22 * b), 6.3 * k * b) };
                    s.puffy(48, edge(1.0), 0.85, |p| place([p[0], p[1] + 5.9, p[2]]), fur);
                    s.puffy(48, edge(0.72), 0.5, |p| place([p[0], p[1] + 5.9, p[2] + 0.62]), inner);
                }
            }
        }
        Hat::Headphones => {
            let (body, soft, accent) = (stuff(0x2f3440, 0.55), stuff(0x4a4f5e, 0.05), stuff(0xe9a877, 0.5));
            let arc = |out: f32, t: f32| {
                let (a, b) = ((t - 0.5) * PI * 1.06).sin_cos();
                [(HALF[0] + out) * a, SKULL[1] - 0.6 + (HALF[1] + out + 0.6) * b, SKULL[2] + 1.4]
            };
            for (out, flat, paint) in [(1.15, 1.55, body), (0.55, 1.2, soft)] {
                s.sheet((24, 72), true, |u, v| {
                    let ((sin, cos), p) = ((u * TAU).sin_cos(), arc(out + 0.32 * (u * TAU).sin(), v));
                    let _ = sin;
                    add(p, [0.0, 0.0, flat * cos.signum() * cos.abs().powf(0.6)])
                }, |_, _| paint);
            }
            for side in [-1.0f32, 1.0] {
                let middle = [side * (HALF[0] + 0.5), 0.9, SKULL[2] + 1.4];
                let place = move |p: V3| add(middle, [side * p[2], p[1], p[0]]);
                let ring = |r: f32, deep: f32| move |t: f32| { let (a, b) = (t * TAU).sin_cos(); place([r * a, r * 1.16 * b, deep]) };
                s.tube((56, 14), true, ring(2.9, 0.2), |_| 1.05, soft);
                s.puffy(56, |t| { let (a, b) = (t * TAU).sin_cos(); (3.7 * a, 4.3 * b) }, 1.5, move |p| place([p[0], p[1], p[2].max(-0.2) + 1.0]), body);
                s.tube((56, 8), true, ring(2.6, 2.28), |_| 0.2, accent);
                s.puffy(40, |t| { let (a, b) = (t * TAU).sin_cos(); (1.3 * a, 1.5 * b) }, 0.35, move |p| place([p[0], p[1], p[2] + 2.42]), accent.lit(0.95));
            }
        }
    }
    s
}

/// Tengah lensa.
const EYE: V3 = [3.35, 2.75, 5.5];

/// Bidang lensa: sedikit melengkung mengikuti wajah.
fn lens(side: f32, p: V3) -> V3 {
    let x = EYE[0] + p[0];
    [side * x, EYE[1] + p[1], EYE[2] + 0.75 - 0.030 * x * x + p[2]]
}

fn temples(s: &mut Shape, y: f32, thick: f32, paint: Stuff) {
    for side in [-1.0f32, 1.0] {
        s.tube((30, 10), false, |t| {
            let from = lens(side, [3.35, y, -0.1]);
            [side * (from[0].abs() + 0.40 * (t * 5.0).min(1.0) + 0.1 * t), from[1] - 0.2 * t, from[2] - 10.0 * t]
        }, |_| thick, paint);
    }
}

pub fn glasses(glasses: Glasses) -> Shape {
    let mut s = Shape::default();
    let rim = |s: &mut Shape, edge: &dyn Fn(f32) -> (f32, f32), thick: f32, paint: Stuff| {
        for side in [-1.0, 1.0] {
            s.tube((84, 10), true, |t| { let (x, y) = edge(t); lens(side, [x, y, 0.0]) }, |_| thick, paint);
        }
    };
    let glass = |s: &mut Shape, edge: &dyn Fn(f32) -> (f32, f32), paint: &dyn Fn(f32, f32) -> Stuff| {
        for side in [-1.0, 1.0] {
            s.sheet((84, 6), true, |u, v| { let (x, y) = edge(u); lens(side, [x * v, y * v, 0.32 * (1.0 - v * v)]) }, |u, v| { let (x, y) = edge(u); paint(x * v, y * v) });
        }
    };
    let bridge = |s: &mut Shape, x: f32, y: f32, thick: f32, paint: Stuff| {
        s.tube((24, 10), false, |t| {
            let k = t * 2.0 - 1.0;
            let at = lens(1.0, [x * k - EYE[0], y + 0.45 * (1.0 - k * k), 0.0]);
            [at[0], at[1], at[2] + 0.35 * (1.0 - k * k)]
        }, |_| thick, paint);
    };
    match glasses {
        Glasses::Off => {}
        Glasses::Round => {
            let gold = stuff(0xd9a860, 0.8).metal(0.85);
            let edge = |t: f32| { let (a, b) = (t * TAU).sin_cos(); (2.62 * a, 2.55 * b) };
            rim(&mut s, &edge, 0.17, gold);
            bridge(&mut s, 0.85, 0.35, 0.15, gold);
            temples(&mut s, 0.5, 0.15, gold);
            glass(&mut s, &edge, &|x, y| stuff(0xffffff, 1.0).alpha(0.07 + 0.20 * ease(1.0 - ((x * 0.7 + y * 0.7) - 1.0).abs() / 0.55)));
        }
        Glasses::Dark => {
            let frame = stuff(0x1b1a20, 0.75);
            // Kotak membulat yang melebar ke atas
            let edge = |t: f32| {
                let (a, b) = (t * TAU).sin_cos();
                let (x, y) = (a.signum() * a.abs().powf(0.62), b.signum() * b.abs().powf(0.62));
                (2.75 * x * (1.0 + 0.10 * y) + 0.12 * y, 2.15 * y + 0.18 * x)
            };
            rim(&mut s, &edge, 0.36, frame);
            bridge(&mut s, 0.7, 0.75, 0.33, frame);
            temples(&mut s, 1.0, 0.36, frame);
            glass(&mut s, &edge, &|_, y| stuff(if y > 0.0 { 0x17161c } else { 0x2c2a35 }, 1.0).alpha(0.93 - 0.05 * (1.0 - y)));
        }
        Glasses::Hearts | Glasses::Stars => {
            let hearts = glasses == Glasses::Hearts;
            let paint = if hearts { stuff(0xe0435f, 0.8) } else { stuff(0xf3bd3f, 0.8).metal(0.25) };
            let edge = move |t: f32| if hearts { let (x, y) = heart(t); (2.95 * x, 2.7 * y - 0.1) } else { let (x, y) = star(t); (3.05 * x, 3.05 * y) };
            rim(&mut s, &edge, 0.34, paint);
            bridge(&mut s, if hearts { 0.85 } else { 0.95 }, 0.55, 0.27, paint);
            temples(&mut s, 0.6, 0.27, paint);
            glass(&mut s, &edge, &|x, y| paint.lit(0.85).metal(0.0).alpha(0.46 + 0.22 * ease(1.0 - ((x * 0.7 + y * 0.7) - 0.9).abs() / 0.5)));
        }
        Glasses::Pixel => {
            let (black, white) = (stuff(0x17161b, 0.35), stuff(0xf7f5f0, 0.3));
            let size = 0.72;
            // Setiap angka = satu baris kotak di lensa: dari kolom, sampai kolom
            for side in [-1.0f32, 1.0] {
                for (row, (from, to)) in [(0, 8), (0, 8), (1, 7), (2, 6)].into_iter().enumerate() {
                    let half = (to - from) as f32 * size / 2.0;
                    let x = (from as f32 * size + half) - 4.0 * size;
                    s.block([x + 0.1, 1.2 - row as f32 * size, 0.1], [half, size / 2.0, 0.32], |p| lens(side, p), black);
                }
                for (column, row) in [(1, 1), (2, 2), (3, 1), (2, 0), (1, 0)] {
                    if (column, row) != (2, 0) && (column + row) % 2 == 0 || (column, row) == (2, 2) {
                        // Kilau dimulai dari kiri di kedua lensa
                        let x = ((column as f32 + 0.5) * size - 4.0 * size) * side;
                        s.block([x + 0.1, 1.2 - row as f32 * size, 0.42], [size / 2.0, size / 2.0, 0.04], |p| lens(side, p), white);
                    }
                }
            }
            s.block([0.0, EYE[1] + 1.2, EYE[2] + 0.85], [1.0, size / 2.0, 0.3], |p| p, black);
            temples(&mut s, 1.2, 0.34, black);
        }
    }
    s
}

pub fn extra(extra: Extra) -> Shape {
    let mut s = Shape::default();
    let on_face = |x: f32, y: f32, out: f32| [x, y, surface(x, y) + out];
    match extra {
        Extra::Off => {}
        Extra::Blush => face(&mut s, |p| {
            let far = ((p[0].abs() - 4.5) / 2.3).powi(2) + ((p[1] + 0.9) / 1.7).powi(2);
            let nose = (p[0] / 1.5).powi(2) + ((p[1] + 0.6) / 0.9).powi(2);
            stuff(0xf0566c, 0.0).alpha(0.46 * (-far * 0.9).exp() + 0.12 * (-nose).exp())
        }, 0.05),
        Extra::Sparkle => {
            for (x, y, size, tint) in [(3.2, 0.1, 0.80, 0xf6cf6a), (4.9, 0.55, 0.56, 0xf9e6b0), (6.0, 1.6, 0.66, 0xf2a9b8), (4.2, -1.1, 0.46, 0xf2a9b8)] {
                for side in [-1.0f32, 1.0] {
                    let at = on_face(side * x, y, 0.12);
                    let lean = side * x * 0.11;
                    s.puffy(50, |t| { let (a, b) = star(t); (a * size, b * size) }, 0.2, move |p| add(at, turn(p, 0.0, lean, side * 0.25)), stuff(tint, 0.85).metal(0.2));
                }
            }
        }
        Extra::Bandage => {
            let (cloth, pad) = (stuff(0xe9b98f, 0.12), stuff(0xf3d2b0, 0.05));
            for (half, high, out, paint) in [(3.3, 0.95, 0.20, cloth), (1.1, 0.72, 0.30, pad)] {
                let heights: Vec<f32> = (0..=24).map(|i| surface((i as f32 / 12.0 - 1.0) * half, 0.75)).collect();
                s.sheet((24, 8), false, |u, v| {
                    let (x, y) = ((u * 2.0 - 1.0) * half, (v * 2.0 - 1.0) * high);
                    // Ujungnya membulat, dan tepinya menempel di kulit
                    let end = (1.0 - ((x.abs() - half + high).max(0.0) / high).powi(2)).max(0.0).sqrt();
                    let edge = 1.0 - (v * 2.0 - 1.0).powi(6);
                    let z = heights[(u * 24.0).round() as usize];
                    [x, 0.75 + y * end.max(0.05), z + 0.06 + out * edge * end.powf(0.3)]
                }, |_, _| paint);
            }
            for i in 0..14 {
                let x = if i < 7 { -2.5 + 0.19 * i as f32 } else { 1.35 + 0.19 * (i - 7) as f32 };
                let y = 0.75 + if i % 2 == 0 { 0.32 } else { -0.32 };
                s.ball(add(on_face(x, 0.75, 0.24), [0.0, y - 0.75, 0.0]), [0.06, 0.06, 0.03], cloth.lit(0.62));
            }
        }
        Extra::Whiskers => {
            let nose = on_face(0.0, -1.1, 0.0);
            s.puffy(40, |t| { let (x, y) = heart(t); (1.0 * x, -0.78 * y) }, 0.55, move |p| add(nose, [p[0], p[1] + 0.05, p[2] + 0.12]), stuff(0xe88894, 0.6));
            for side in [-1.0f32, 1.0] {
                for (i, (y, rise)) in [(-1.6, 0.9), (-2.25, 0.1), (-2.9, -0.8)].into_iter().enumerate() {
                    let from = on_face(side * 2.6, y, 0.05);
                    s.tube((24, 6), false, move |t| {
                        let far = (5.6 - 0.3 * i as f32) * t;
                        [from[0] + side * far, from[1] + rise * t + 0.5 * (t * PI).sin(), from[2] + 0.5 * t - 1.6 * t * t]
                    }, |t| 0.085 * (1.0 - 0.75 * t), stuff(0x35303a, 0.35));
                }
                for (x, y) in [(1.7, -2.1), (2.1, -2.75), (1.45, -2.85)] {
                    s.ball(on_face(side * x, y, 0.02), [0.1, 0.1, 0.06], stuff(0x35303a, 0.2));
                }
            }
        }
        Extra::Mustache => {
            let hair = stuff(0x3a261c, 0.38);
            // Beberapa helai tebal yang dirapatkan, dan ujungnya melengkung ke atas
            for side in [-1.0f32, 1.0] {
                for strand in 0..7 {
                    let k = strand as f32 / 6.0;
                    let heights: Vec<f32> = (0..=16).map(|i| surface(side * (0.12 + 3.4 * i as f32 / 16.0), -2.75)).collect();
                    s.tube((40, 8), false, move |t| {
                        let x = 0.12 + (4.3 + 0.25 * k) * t;
                        let curl = ((t - 0.62) / 0.38).max(0.0);
                        let y = -2.52 - 0.62 * k * (1.0 - t * t) - 0.75 * (t * PI * 0.9).sin() + 1.9 * curl * curl;
                        let at = (t * 16.0 * 1.25).min(16.0);
                        let (i, part) = ((at as usize).min(15), at - (at as usize).min(15) as f32);
                        [side * x, y, heights[i] + (heights[i + 1] - heights[i]) * part + 0.28 + 0.22 * (k * PI).sin() - 0.25 * curl]
                    }, |t| 0.30 * (1.0 - t.powi(3)).max(0.04) * (0.75 + 0.25 * (t * 6.0).min(1.0)), hair.lit(0.85 + 0.3 * ((strand * 3 % 7) as f32 / 6.0)));
                }
            }
        }
    }
    s
}

//! Menggambar beberapa contoh frame ke file PNG, untuk memeriksa tampilan tanpa Windows.
use utakaze::{canvas::Canvas, music::demo, overlay::{Frame, Overlay, Song}, settings::*};
use resvg::tiny_skia::{ColorU8, Pixmap};
use std::time::Instant;

fn main() {
    let folder = std::env::args().nth(1).unwrap_or_else(|| "preview".into());
    let background = std::env::args().nth(2).map(|file| Pixmap::load_png(file).unwrap());
    std::fs::create_dir_all(&folder).unwrap();
    let base = Settings { theme: Theme::Bebek, text_color: Color::hex(0xecebf2), highlight_color: Color::hex(0xb7a2e0), ..Default::default() };
    let shots: Vec<(&str, f64, f64, Settings)> = vec![
        ("scatter", 17.0, 21.0, base.clone()),
        ("scatter-mist", 34.0, 40.0, Settings { animation: Animation::Mist, ..base.clone() }),
        ("scatter-random", 34.0, 38.6, Settings { animation: Animation::Random, ..base.clone() }),
        ("intro", 0.0, 3.0, base.clone()),
        ("intro-leave", 0.0, 7.1, Settings { theme: Theme::Bulan, ..base.clone() }),
        ("floating", 20.0, 24.5, Settings { mode: Mode::Floating, font_size: 34.0, ..base.clone() }),
        ("floating-change", 20.0, 26.95, Settings { mode: Mode::Floating, font_size: 34.0, ..base.clone() }),
        ("cinematic", 33.0, 36.4, Settings { mode: Mode::Cinematic, font_size: 40.0, ..base.clone() }),
        ("single-a", 20.0, 24.5, Settings { mode: Mode::Single, ..base.clone() }),
        ("single-b", 20.0, 24.62, Settings { mode: Mode::Single, ..base.clone() }),
        ("single-first", 0.0, 9.4, Settings { mode: Mode::Single, ..base.clone() }),
        ("compact", 20.0, 24.5, Settings { mode: Mode::Compact, ..base.clone() }),
    ];
    for (name, start, end, settings) in shots {
        let touches = Default::default();
        let mut overlay = Overlay::default();
        overlay.set_song(Song { title: "Sore di Tepi Kolam".into(), artist: "Penyanyi Contoh".into(), duration: demo::DURATION, lines: demo::lines() });
        let mut image = Pixmap::new(1920, 1080).unwrap();
        if let Some(background) = &background {
            image = background.clone();
        }
        let steps = ((end - start) * 60.0) as usize;
        let (mut time, mut pixels, mut most) = (0.0, 0, 0);
        for i in 0..=steps {
            let now = i as f64 / 60.0;
            let frame = Frame { now, delta: 1.0 / 60.0, position: start + now, playing: true, settings: &settings, screen: (1920.0, 1080.0), scale: 1.0, opacity: 1.0, touches: &touches, turn: None, avoid: None, body: None, outline: None };
            if i % 30 == 0 {
                overlay.hit(0.8);
            }
            let started = Instant::now();
            let mut layers: Vec<(i32, i32, usize, usize, Vec<u32>)> = Vec::new();
            let mut area = 0;
            overlay.draw(&frame, &mut |_, c: &Canvas| {
                area += c.pixels.len();
                if i == steps {
                    layers.push((c.x, c.y, c.width, c.height, c.pixels.clone()));
                }
            });
            time += started.elapsed().as_secs_f64();
            pixels += area;
            most = most.max(area);
            for (x, y, w, h, data) in layers {
                for (j, p) in data.iter().enumerate() {
                    let (px, py) = (x + (j % w) as i32, y + (j / w) as i32);
                    if px < 0 || py < 0 || px >= 1920 || py >= 1080 || h == 0 {
                        continue;
                    }
                    let target = &mut image.pixels_mut()[(py * 1920 + px) as usize];
                    let keep = 255 - (p >> 24);
                    let c = |shift: u32, under: u8| (((p >> shift) & 255) + under as u32 * keep / 255).min(255) as u8;
                    *target = ColorU8::from_rgba(c(16, target.red()), c(8, target.green()), c(0, target.blue()), 255).premultiply();
                }
            }
        }
        let frames = (steps + 1) as f64;
        println!("{name:16} {:.2} ms/frame, {:.0} KB piksel rata-rata, {} KB puncak", time / frames * 1000.0, pixels as f64 / frames * 4.0 / 1024.0, most * 4 / 1024);
        image.save_png(format!("{folder}/{name}.png")).unwrap();
    }
}

//! Mengeluarkan video mentah (rgb24, 720x405) untuk gambar bergerak di README.
//! cargo run --release --example demo | ffmpeg -f rawvideo -pix_fmt rgb24 -s 720x405 -r 25 -i - demo.gif
use utakaze::{art::Scene, canvas::Canvas, music::demo, overlay::{Frame, Overlay, Song}, presets::THEMES, settings::*};
use std::io::Write;

fn main() {
    let every: usize = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(1);
    let (width, height) = (720usize, 405usize);
    let mut out = std::io::stdout().lock();
    let shots = [
        (Mode::Scatter, Animation::Slide, Decor::Petals, 3, 17.0),
        (Mode::Scatter, Animation::Tunnel, Decor::Fireflies, 2, 29.0),
        (Mode::Single, Animation::Splash, Decor::Splash, 1, 22.0),
        (Mode::Single, Animation::Refract, Decor::Prism, 0, 35.0),
    ];
    for (mode, animation, decor, theme, from) in shots {
        let theme = &THEMES[theme];
        let mut scene = Scene::new(theme.theme, width as u32, height as u32);
        let back = scene.at(0.6).data().to_vec();
        let settings = Settings { mode, animation, decor, font_size: 22.0, depth: if animation == Animation::Tunnel { 80.0 } else { 0.0 }, spread: 85.0, intro: false, text_color: theme.text, highlight_color: theme.highlight, ..Default::default() };
        let touches = Default::default();
        let mut overlay = Overlay::default();
        overlay.set_song(Song { title: demo::TITLE.into(), artist: "Utakaze".into(), duration: demo::DURATION, lines: demo::lines() });
        // Beberapa saat pertama hanya untuk memulai geraknya, tidak ikut direkam
        for i in -100..200i32 {
            let now = (i + 100) as f64 / 50.0;
            if i % 30 == 0 { overlay.hit(0.7); }
            if i < 0 {
                let frame = Frame { now, delta: 0.02, position: from + now - 2.0, playing: true, settings: &settings, screen: (width as f32, height as f32), scale: 1.0, opacity: 1.0, touches: &touches, turn: None, avoid: None, body: None, outline: None };
                overlay.draw(&frame, &mut |_, _| {});
                continue;
            }
            let mut image: Vec<u8> = back.chunks_exact(4).flat_map(|p| [p[0] / 5 * 3, p[1] / 5 * 3, p[2] / 5 * 3]).collect();
            let frame = Frame { now, delta: 0.02, position: from + now - 2.0, playing: true, settings: &settings, screen: (width as f32, height as f32), scale: 1.0, opacity: 1.0, touches: &touches, turn: None, avoid: None, body: None, outline: None };
            overlay.draw(&frame, &mut |_, c: &Canvas| for (j, p) in c.pixels.iter().enumerate() {
                let (x, y) = (c.x as usize + j % c.width, c.y as usize + j / c.width);
                if x >= width || y >= height { continue; }
                let keep = 255 - (p >> 24);
                for (n, shift) in [16, 8, 0].into_iter().enumerate() {
                    let under = &mut image[(y * width + x) * 3 + n];
                    *under = ((p >> shift & 255) + *under as u32 * keep / 255).min(255) as u8;
                }
            });
            if i >= 0 && i as usize % (2 * every) == 0 { out.write_all(&image).unwrap(); }
        }
    }
}

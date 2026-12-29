//! Melihat gerakan kamera di atas sebuah foto PNG, sebagai deretan gambar.
//! cargo run --release --example moves -- foto.png folder-hasil [gerakan]
use resvg::tiny_skia::Pixmap;
use std::time::Instant;
use utakaze::{moves::{Moves, Reel, Score}, music::demo, overlay::{Frame, Overlay, Song, BACK, FRONT}, person::{Follow, Seat}, presets::THEMES, settings::*, stage::{fit, Stage}, studio::{Darkroom, Order}};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let photo = Pixmap::load_png(&args[1]).expect("foto PNG");
    let source: Vec<u32> = photo.pixels().iter().map(|p| 0xff000000 | (p.red() as u32) << 16 | (p.green() as u32) << 8 | p.blue() as u32).collect();
    let row = |y: usize| &source[y * photo.width() as usize..][..photo.width() as usize];
    let from = (photo.width() as usize, photo.height() as usize);
    let size = fit(from, (640, 640));
    let photo = Darkroom::default().process(row, from, &Order { size, detect: true, ..Default::default() });
    let person = photo.person.as_ref();
    let (screen, scale) = ((size.0 as f32, size.1 as f32), size.1 as f32 / 800.0);
    std::fs::create_dir_all(&args[2]).unwrap();
    for kind in &Move::ALL[1..] {
        if args.get(3).is_some_and(|wanted| wanted != &format!("{kind:?}")) {
            continue;
        }
        let theme = &THEMES[3];
        let settings = Settings { effect: Effect::Ring, theme: theme.theme, text_color: theme.text, highlight_color: theme.highlight, font_size: 38.0, intro: false, decor: Decor::Off, ..Default::default() };
        let (mut overlay, mut seat, mut follow, mut stage, mut moves, mut reel, touches) = (Overlay::default(), Seat::default(), Follow::default(), Stage::default(), Moves::default(), Reel::default(), Default::default());
        overlay.set_song(Song { title: "x".into(), artist: "y".into(), duration: demo::DURATION, lines: demo::lines() });
        let mut worst = 0.0f64;
        for i in 0..420 {
            let now = i as f64 / 60.0;
            let position = 6.0 + now;
            if i % 30 == 0 {
                moves.hit(0.9, now);
            }
            let mut drawn = settings.clone();
            seat.arrange(person, now, 1.0 / 60.0, &mut drawn, screen, scale);
            let body = follow.step(person, 1.0 / 60.0);
            stage.begin(Some(&photo), (0, 0), theme.text);
            let frame = Frame { now, delta: 1.0 / 60.0, position, playing: true, settings: &drawn, screen, scale, opacity: 1.0, touches: &touches, turn: None, avoid: None, body: Some(body), outline: None };
            overlay.draw(&frame, &mut |key, canvas| stage.add(canvas, Some(&photo), key & BACK != 0 || key & FRONT == 0));
            let started = Instant::now();
            if let Some(shot) = moves.step(now, 1.0 / 60.0, &Score { position, playing: true, lines: overlay.lines() }, *kind, 0.8, Some(body.head)) {
                reel.film(&shot, &mut stage.pixels, size.0, size.1);
            }
            worst = worst.max(started.elapsed().as_secs_f64() * 1000.0);
            if i >= 180 && i % 3 == 0 {
                let mut image = Pixmap::new(size.0 as u32, size.1 as u32).unwrap();
                image.data_mut().chunks_exact_mut(4).zip(&stage.pixels).for_each(|(out, p)| out.copy_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]));
                image.save_png(format!("{}/{kind:?}-{:03}.png", args[2], (i - 180) / 3)).unwrap();
            }
        }
        println!("{kind:?}: paling lama {worst:.1} ms");
    }
}

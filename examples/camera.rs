//! Menguji Utakaze Camera tanpa kamera: lirik di atas sebuah foto PNG.
//! cargo run --release --example camera -- foto.png folder-hasil
use utakaze::{music::demo, overlay::{Frame, Overlay, Song, BACK, FRONT}, look::Style, person::{Follow, Seat}, presets::THEMES, settings::*, stage::{fit, Stage}, studio::{Darkroom, Order}};
use resvg::tiny_skia::Pixmap;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let photo = Pixmap::load_png(&args[1]).expect("foto PNG");
    let source: Vec<u32> = photo.pixels().iter().map(|p| 0xff000000 | (p.red() as u32) << 16 | (p.green() as u32) << 8 | p.blue() as u32).collect();
    let source_size = (photo.width() as usize, photo.height() as usize);
    let size = fit(source_size, (1280, 720));
    let order = Order { size, detect: true, green: std::env::var_os("HIJAU").is_some(), style: if std::env::var_os("HIJAU").is_some() { Style { backdrop: utakaze::settings::Backdrop::Theme, wall: (0xff1d1a28, 0xff5a4a66), ..Default::default() } } else { Style { dim: 0.25, ..Default::default() } }, ..Default::default() };
    let mut darkroom = Darkroom::default();
    let row = |y: usize| &source[y * source_size.0..][..source_size.0];
    darkroom.process(row, source_size, &order);
    let started = Instant::now();
    let photo = darkroom.process(row, source_size, &order);
    println!("mengolah gambar kamera: {:?}", started.elapsed());
    let (width, height) = size;
    std::fs::create_dir_all(&args[2]).unwrap();
    for (mode, person, animation, effect) in Effect::ALL[1..].iter().map(|effect| (Mode::Scatter, Person::Around, Animation::Slide, *effect)).chain([
        (Mode::Scatter, Person::Around, Animation::Slide), (Mode::Scatter, Person::Behind, Animation::Slide),
        (Mode::Single, Person::Around, Animation::Tunnel), (Mode::Single, Person::Behind, Animation::Slam),
        (Mode::Cinematic, Person::Around, Animation::Fade), (Mode::Floating, Person::Front, Animation::Fade),
    ].map(|(a, b, c)| (a, b, c, Effect::Off))) {
        let theme = &THEMES[3];
        let settings = Settings { mode, person, animation, effect, theme: theme.theme, text_color: theme.text, highlight_color: theme.highlight, font_size: 34.0, intro: false, ..Default::default() };
        let mut follow = Follow::default();
        let (mut overlay, mut seat, mut stage, touches) = (Overlay::default(), Seat::default(), Stage::default(), Default::default());
        overlay.set_song(Song { title: "x".into(), artist: "y".into(), duration: demo::DURATION, lines: demo::lines() });
        let (screen, scale) = ((width as f32, height as f32), height as f32 / 800.0);
        let mut spent = 0.0;
        let steps = std::env::var("LANGKAH").ok().and_then(|n| n.parse().ok()).unwrap_or(420);
        for i in 0..steps {
            let now = i as f64 / 60.0;
            let around = person == Person::Around;
            let mut drawn = settings.clone();
            seat.arrange(photo.person.as_ref(), now, 1.0 / 60.0, &mut drawn, screen, scale);
            let started = Instant::now();
            stage.begin(Some(&photo), (0, 0), theme.text);
            let frame = Frame { now, delta: 1.0 / 60.0, position: 8.0 + now, playing: true, settings: &drawn, screen, scale, opacity: 1.0, touches: &touches, turn: None, avoid: photo.person.as_ref().filter(|p| around && p.found).map(|p| &p.grid), body: Some(follow.step(photo.person.as_ref(), 1.0 / 60.0)), outline: photo.person.as_ref().map(|p| &p.grid) };
            overlay.draw(&frame, &mut |key, canvas| stage.add(canvas, Some(&photo), key & BACK != 0 || (key & FRONT == 0 && person != Person::Front)));
            spent += started.elapsed().as_secs_f64();
        }
        let name = if effect == Effect::Off { format!("{}-{}", mode.label(), person.label()) } else { format!("Efek-{}", effect.label()) };
        println!("{name}: {:.1} ms per gambar", spent / 420.0 * 1000.0);
        let mut image = Pixmap::new(width as u32, height as u32).unwrap();
        for (out, pixel) in image.data_mut().chunks_exact_mut(4).zip(&stage.pixels) {
            out.copy_from_slice(&[(pixel >> 16) as u8, (pixel >> 8) as u8, *pixel as u8, 255]);
        }
        image.save_png(format!("{}/{name}.png", args[2])).unwrap();
    }
}

//! Menggambar jendela kontrol setiap tema ke file PNG.
use utakaze::{control::{Control, Player, View, HEIGHT, WIDTH}, lyrics::Status, presets::THEMES, settings::*};

fn main() {
    let folder = std::env::args().nth(1).unwrap_or_else(|| "preview".into());
    std::fs::create_dir_all(&folder).unwrap();
    let view = View { title: "Sore di Tepi Pantai".into(), artist: "Penyanyi Contoh".into(), status: Status::Synced, word_sync: true, player: Player::Spotify, position: 27.0, duration: 60.0, playing: true, ..Default::default() };
    let save = |name: String, settings: Settings, page: usize, step: usize| {
        let mut control = Control::new(WIDTH as u32, HEIGHT as u32, 1.0);
        control.open_page(page);
        control.open_step(step);
        control.draw(&view, &settings);
        control.image().save_png(format!("{folder}/{name}.png")).unwrap();
    };
    // Beberapa saat dari layar pembuka
    for (i, theme) in THEMES.iter().enumerate() {
        let settings = Settings { theme: theme.theme, ..Default::default() };
        let mut control = Control::new(WIDTH as u32, HEIGHT as u32, 1.0);
        control.start_opening();
        for frame in 0..20 {
            control.draw(&view, &settings);
            if frame % 5 == 0 {
                control.image().save_png(format!("{folder}/opening-{i}-{frame:02}.png")).unwrap();
            }
            control.glide(0.099);
        }
    }
    for (i, theme) in THEMES.iter().enumerate() {
        for language in Language::ALL {
            let base = Settings { language: *language, theme: theme.theme, mode: Mode::ALL[i], text_color: theme.text, highlight_color: theme.highlight, ..Default::default() };
            for step in 5..7 {
                save(format!("{}-{i}-step{step}", language.label()), Settings { guided: false, ..base.clone() }, 0, step);
            }
            for page in 0..5 {
                save(format!("{}-{i}-page{page}", language.label()), base.clone(), page, 0);
                save(format!("{}-{i}-step{page}", language.label()), Settings { guided: false, ..base.clone() }, 0, page);
            }
        }
    }
    // Halaman Kamera di Utakaze Camera
    for language in Language::ALL {
        let mut control = Control::new(WIDTH as u32, HEIGHT as u32, 1.0);
        control.camera = true;
        control.draw(&view, &Settings { language: *language, theme: Theme::Bulan, ..Default::default() });
        control.image().save_png(format!("{folder}/{}-camera.png", language.label())).unwrap();
    }
}

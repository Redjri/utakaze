//! Menggambar pemandangan setiap tema pada tiga posisi lagu.
use utakaze::{art::{Emblem, Scene}, settings::Theme};

fn main() {
    let folder = std::env::args().nth(1).unwrap_or_else(|| "preview".into());
    std::fs::create_dir_all(&folder).unwrap();
    for (i, theme) in Theme::ALL.iter().enumerate() {
        let mut scene = Scene::new(*theme, 300, 360);
        for (j, progress) in [0.1, 0.5, 0.92].into_iter().enumerate() {
            scene.at(progress).save_png(format!("{folder}/scene-{i}-{j}.png")).unwrap();
        }
        Emblem::new(*theme, 100).image(1.0).0.save_png(format!("{folder}/emblem-{i}.png")).unwrap();
    }
}

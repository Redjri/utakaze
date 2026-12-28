//! Bentuk gerakan: kurva percepatan dan animasi masuk setiap gaya.
use crate::settings::Animation;

pub fn mix(from: f32, to: f32, amount: f32) -> f32 {
    from + (to - from) * amount
}

pub fn progress(time: f64, duration: f64) -> f32 {
    (time / duration.max(0.001)).clamp(0.0, 1.0) as f32
}

/// Sama seperti cubic-bezier() di CSS.
pub fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    if x <= 0.0 || x >= 1.0 {
        return x.clamp(0.0, 1.0);
    }
    let curve = |a: f32, b: f32, t: f32| 3.0 * (1.0 - t) * (1.0 - t) * t * a + 3.0 * (1.0 - t) * t * t * b + t * t * t;
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..18 {
        let middle = (low + high) / 2.0;
        if curve(x1, x2, middle) < x { low = middle } else { high = middle }
    }
    curve(y1, y2, (low + high) / 2.0)
}

pub fn ease_in_out(x: f32) -> f32 {
    bezier(0.42, 0.0, 0.58, 1.0, x)
}
/// Melambat halus sampai berhenti.
pub fn settle(x: f32) -> f32 {
    bezier(0.25, 0.6, 0.3, 1.0, x)
}

/// Keadaan satu kata atau huruf. Jarak memakai satuan em (1 = ukuran font).
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub x: f32,
    pub y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub skew: f32,
    pub turn: f32,
    pub alpha: f32,
    pub blur: f32,
    pub ghost: f32,
    /// Cahaya tambahan di sekitar huruf.
    pub glow: f32,
    /// Renggang antarhuruf: 0 = normal, 1 = dua kali lebih lebar.
    pub spread: f32,
    pub solid: Solid,
}

/// Bagian 3D dari sebuah pose. Semua sudut dalam radian, jarak dalam em.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Solid {
    /// Putaran kata pada sumbu tegak dan sumbu mendatar.
    pub yaw: f32,
    pub pitch: f32,
    /// Jarak menjauh dari penonton.
    pub away: f32,
    /// Lengkungan kata seperti menempel di tabung: 0 = datar, 1 = setengah lingkaran.
    pub curl: f32,
    /// Letak sumbu putar di belakang kata, dibanding setengah lebar katanya.
    pub pivot: f32,
    /// Putaran huruf pada sumbunya sendiri.
    pub flip: f32,
}

/// Hasil proyeksi satu huruf ke layar.
#[derive(Clone, Copy, Debug)]
pub struct Projected {
    pub x: f32,
    pub y: f32,
    pub scale_x: f32,
    pub scale_y: f32,
    pub alpha: f32,
}

/// Jarak mata ke teks. Makin kecil, perspektifnya makin kuat.
const EYE: f32 = 5.5;

impl Solid {
    /// `x` = letak huruf dari tengah kata, `half` = setengah lebar kata, dalam em.
    pub fn project(&self, x: f32, half: f32) -> Projected {
        if *self == Solid::default() {
            return Projected { x, y: 0.0, scale_x: 1.0, scale_y: 1.0, alpha: 1.0 };
        }
        // Lengkungkan dulu, lalu putar pada sumbu tegaknya
        let bend = self.curl * std::f32::consts::FRAC_PI_2 / half.max(0.2);
        let (flat, back) = if bend.abs() > 0.001 { ((bend * x).sin() / bend, (1.0 - (bend * x).cos()) / bend) } else { (x, 0.0) };
        let pivot = self.pivot * half;
        let (sin, cos) = self.yaw.sin_cos();
        let across = flat * cos - (back - pivot) * sin;
        let deep = flat * sin + (back - pivot) * cos + pivot;
        let facing = (bend * x + self.yaw + self.flip).cos();
        // Putaran mendatar memakai sumbu sedikit di belakang teks, seperti sisi kubus
        let (rise, lean) = (0.6 * self.pitch.sin(), 0.6 * (1.0 - self.pitch.cos()));
        let distance = (EYE + deep + lean + self.away).max(EYE * 0.3);
        let near = EYE / distance;
        // Sisi belakang dan yang jauh meredup, jadi hurufnya tidak tampak terbalik
        let seen = |value: f32| ease_in_out(((value + 0.05) / 0.4).clamp(0.0, 1.0));
        let tall = self.pitch.cos();
        Projected {
            x: across * near,
            y: rise * near,
            scale_x: facing.abs().max(0.03) * near,
            scale_y: tall.max(0.03) * near,
            alpha: seen(facing) * seen(tall) * (0.35 + 0.75 * near).min(1.0),
        }
    }
}

impl Default for Pose {
    fn default() -> Self {
        Pose { x: 0.0, y: 0.0, scale_x: 1.0, scale_y: 1.0, skew: 0.0, turn: 0.0, alpha: 1.0, blur: 0.0, ghost: 0.0, glow: 0.0, spread: 0.0, solid: Solid::default() }
    }
}

/// Pilihan untuk gaya Acak. Glitch tidak ikut karena sengaja patah-patah.
pub const RANDOM: &[Animation] = &[
    Animation::Slide, Animation::Mist, Animation::Bounce, Animation::Flip,
    Animation::Wave, Animation::Typewriter, Animation::Slam, Animation::Spin, Animation::Stretch,
    Animation::Splash, Animation::Neon, Animation::Assemble, Animation::Pop,
    Animation::Domino, Animation::Fall, Animation::Swing,
    Animation::Tracking, Animation::Vortex, Animation::Roll, Animation::Breeze, Animation::Refract,
    Animation::Tunnel, Animation::Card, Animation::Cube, Animation::Carousel, Animation::Helix,
    Animation::Alternate, Animation::Rubber, Animation::Focus,
    Animation::Cloud, Animation::Comic, Animation::Dash, Animation::Hop, Animation::Balloon, Animation::Doodle, Animation::Pancake,
];

/// Gaya yang bergerak per huruf, bukan per kata.
pub fn moves_letters(style: Animation) -> bool {
    matches!(style, Animation::Typewriter | Animation::Wave | Animation::Splash | Animation::Assemble | Animation::Pop | Animation::Domino | Animation::Fall
        | Animation::Tracking | Animation::Vortex | Animation::Roll | Animation::Breeze
        | Animation::Tunnel | Animation::Card | Animation::Carousel | Animation::Helix | Animation::Alternate
        | Animation::Hop | Animation::Balloon | Animation::Doodle)
}

/// Angka 0-1 yang selalu sama untuk huruf yang sama.
fn scatter(letter: usize, salt: usize) -> f32 {
    let value = ((letter * 37 + salt * 11) as f64 * 12.9898).sin() * 43758.5453;
    (value - value.floor()) as f32
}

fn keyframes(x: f32, frames: &[(f32, f32)], ease: impl Fn(usize, f32) -> f32) -> f32 {
    for (i, pair) in frames.windows(2).enumerate() {
        if x < pair[1].0 {
            let local = ((x - pair[0].0) / (pair[1].0 - pair[0].0)).clamp(0.0, 1.0);
            return mix(pair[0].1, pair[1].1, ease(i, local));
        }
    }
    frames.last().unwrap().1
}

/// Animasi masuk. `time` = detik sejak kata mulai muncul, `duration` dari pengaturan,
/// `letter` = urutan huruf di dalam kata.
pub fn enter(style: Animation, time: f64, duration: f64, letter: usize) -> Pose {
    let mut pose = Pose::default();
    if time < 0.0 {
        pose.alpha = 0.0;
        return pose;
    }
    let fade = bezier(0.35, 0.0, 0.35, 1.0, progress(time, duration));
    pose.alpha = fade;
    match style {
        Animation::Slide | Animation::Random => {
            let p = settle(progress(time, duration * 1.5));
            let grow = mix(1.4, 1.0, p);
            (pose.x, pose.y) = (mix(0.25, 0.0, p), mix(-0.45, 0.0, p));
            (pose.scale_x, pose.scale_y) = (grow, grow);
            pose.blur = 0.7 * (1.0 - fade);
        }
        Animation::Fade => {}
        Animation::Mist => pose.blur = 1.0 - fade,
        Animation::Bounce => {
            let p = progress(time, duration * 1.3);
            let ease = |i: usize, x: f32| if i % 2 == 0 { x * x } else { 1.0 - (1.0 - x) * (1.0 - x) };
            pose.y = keyframes(p, &[(0.0, -1.3), (0.36, 0.0), (0.56, -0.32), (0.74, 0.0), (0.86, -0.07), (1.0, 0.0)], ease);
            let squash = keyframes(p, &[(0.0, 0.0), (0.30, 0.0), (0.36, 0.10), (0.56, -0.03), (0.74, 0.03), (1.0, 0.0)], |_, x| x);
            (pose.scale_x, pose.scale_y) = (1.0 + squash, 1.0 - squash);
            pose.alpha = (p / 0.36).min(1.0);
        }
        Animation::Flip => {
            let p = settle(progress(time, duration * 1.4));
            let angle = mix(-100.0, 0.0, p).to_radians();
            pose.scale_y = angle.cos().max(0.02);
            pose.y = mix(0.4, 0.0, p);
        }
        Animation::Glitch => {
            let p = progress(time, duration * 0.75);
            let frame = |values: [f32; 6]| match p {
                p if p < 0.12 => values[0],
                p if p < 0.28 => values[1],
                p if p < 0.46 => values[2],
                p if p < 0.64 => values[3],
                p if p < 0.82 => values[4],
                _ => values[5],
            };
            pose.x = frame([-0.5, -0.18, 0.28, -0.12, 0.06, 0.0]);
            pose.skew = frame([0.44, 0.1, -0.25, 0.0, 0.09, 0.0]);
            pose.ghost = frame([0.0, 0.16, -0.2, 0.1, -0.05, 0.0]);
            pose.alpha = frame([0.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
        }
        // Datang besar dan kabur dari depan, lalu menancap
        Animation::Slam => {
            let p = progress(time, duration * 0.9);
            let grow = mix(2.3, 1.0, bezier(0.2, 0.9, 0.3, 1.06, p));
            (pose.scale_x, pose.scale_y) = (grow, grow);
            pose.alpha = ease_in_out(progress(time, duration * 0.5));
            pose.blur = 0.9 * (1.0 - ease_in_out(progress(time, duration * 0.6)));
        }
        // Jatuh kental, terpantul seperti jeli, lalu terus beriak pelan
        Animation::Splash => {
            let late = (time - letter as f64 * duration * 0.05).max(0.0);
            let p = progress(late, duration * 0.45);
            let t = (late - duration * 0.3).max(0.0) as f32;
            let jelly = 0.26 * (t * 13.0).sin() * (-t * 4.5).exp();
            let ripple = 0.035 * (time as f32 * 2.7 - letter as f32 * 0.8).sin() * p;
            pose.alpha = ease_in_out(progress(late, duration * 0.3));
            pose.y = -0.55 * (1.0 - p * p * (3.0 - 2.0 * p)) + ripple * 0.8;
            pose.scale_y = mix(1.45, 1.0, ease_in_out(p)) - jelly + ripple;
            pose.scale_x = mix(0.8, 1.0, ease_in_out(p)) + jelly * 0.6 - ripple * 0.5;
        }
        // Lampu neon: berkedip beberapa kali, menyala, lalu berdengung pelan
        Animation::Neon => {
            let p = progress(time, duration * 0.9);
            let light = keyframes(p, &[(0.0, 0.0), (0.08, 0.9), (0.18, 0.15), (0.3, 0.75), (0.4, 0.25), (0.55, 1.0), (0.63, 0.7), (0.75, 1.0), (1.0, 1.0)], |_, x| x * x * (3.0 - 2.0 * x));
            let hum = 0.05 * (time as f32 * 9.0).sin() * p;
            pose.alpha = light * (0.95 + hum);
            pose.glow = light * (0.8 + hum * 3.0);
        }
        // Huruf datang dari segala arah lalu menyatu
        Animation::Assemble => {
            let p = bezier(0.16, 0.9, 0.3, 1.0, progress(time - letter as f64 * duration * 0.03, duration * 1.2));
            let angle = scatter(letter, 1) * std::f32::consts::TAU;
            let far = 1.4 + 1.6 * scatter(letter, 2);
            (pose.x, pose.y) = (angle.cos() * far * (1.0 - p), angle.sin() * far * (1.0 - p));
            pose.turn = (scatter(letter, 3) - 0.5) * 4.0 * (1.0 - p);
            let grow = mix(0.5, 1.0, p);
            (pose.scale_x, pose.scale_y) = (grow, grow);
            pose.alpha = ease_in_out(progress(time - letter as f64 * duration * 0.03, duration * 0.6));
        }
        // Setiap huruf meletup dari titik kecil, sedikit kebesaran, lalu pas
        Animation::Pop => {
            let late = ((time - letter as f64 * duration * 0.06) / duration).max(0.0) as f32;
            let grow = (1.0 - (-late * 7.0).exp() * (late * 11.0).cos()).max(0.0);
            (pose.scale_x, pose.scale_y) = (grow, grow);
            pose.alpha = (late * 8.0).min(1.0);
        }
        // Huruf rebah lalu berdiri satu per satu
        Animation::Domino => {
            let p = bezier(0.3, 0.7, 0.35, 1.2, progress(time - letter as f64 * duration * 0.09, duration * 0.7));
            pose.turn = mix(1.5, 0.0, p);
            (pose.x, pose.y) = (0.25 * (1.0 - p), 0.32 * (1.0 - p));
            pose.alpha = ease_in_out(progress(time - letter as f64 * duration * 0.09, duration * 0.35));
        }
        // Huruf berjatuhan dari atas, tidak bersamaan, lalu memantul kecil
        Animation::Fall => {
            let p = progress(time - scatter(letter, 4) as f64 * duration * 0.25, duration * 0.65);
            pose.y = keyframes(p, &[(0.0, -2.4), (0.55, 0.0), (0.76, -0.16), (1.0, 0.0)], |i, x| if i == 1 { 1.0 - (1.0 - x) * (1.0 - x) } else { x * x });
            pose.turn = (scatter(letter, 5) - 0.5) * 1.6 * (1.0 - (p / 0.6).min(1.0));
            pose.alpha = (p / 0.25).min(1.0);
        }
        // Seperti papan yang digantung dan masih berayun
        Animation::Swing => {
            let t = time as f32;
            let sway = 0.42 * (-t * 1.5).exp() * (t * 5.2).cos() + 0.025 * (t * 1.7).sin();
            pose.turn = sway;
            (pose.x, pose.y) = (-sway * 0.9, 0.0);
        }
        // Huruf datang renggang lalu merapat, seperti judul film
        Animation::Tracking => {
            let p = bezier(0.15, 0.7, 0.2, 1.0, progress(time, duration * 1.6));
            pose.spread = 0.75 * (1.0 - p);
            pose.blur = 0.5 * (1.0 - fade);
        }
        // Huruf berputar masuk ke tempatnya seperti pusaran
        Animation::Vortex => {
            let p = bezier(0.2, 0.7, 0.25, 1.0, progress(time - letter as f64 * duration * 0.04, duration * 1.25));
            let angle = letter as f32 * 0.8 + (1.0 - p) * 4.2;
            let far = 1.7 * (1.0 - p);
            (pose.x, pose.y) = (angle.cos() * far, angle.sin() * far * 0.8);
            pose.turn = -(1.0 - p) * 2.4;
            let grow = mix(0.3, 1.0, p);
            (pose.scale_x, pose.scale_y) = (grow, grow);
            pose.alpha = ease_in_out(progress(time - letter as f64 * duration * 0.04, duration * 0.7));
        }
        // Huruf bergulung naik satu per satu, seperti angka di papan skor
        Animation::Roll => {
            let p = settle(progress(time - letter as f64 * duration * 0.055, duration * 0.95));
            pose.y = 0.95 * (1.0 - p);
            pose.scale_y = ((1.0 - p) * 1.45).cos().max(0.05);
            pose.alpha = ease_in_out((p * 1.6).min(1.0));
        }
        // Huruf terbawa angin dari kiri, lalu tetap bergoyang pelan
        Animation::Breeze => {
            let late = time - letter as f64 * duration * 0.05;
            let p = bezier(0.18, 0.65, 0.25, 1.0, progress(late, duration * 1.4));
            let phase = letter as f32 * 0.55;
            pose.x = -1.9 * (1.0 - p);
            pose.y = 0.55 * (1.0 - p) * (p * 6.0 + phase).sin() + 0.035 * (time as f32 * 1.9 - phase).sin() * p;
            pose.skew = -0.55 * (1.0 - p) + 0.05 * (time as f32 * 1.9 - phase).cos() * p;
            pose.alpha = ease_in_out(progress(late, duration * 0.8));
            pose.blur = 0.55 * (1.0 - pose.alpha);
        }
        // Cahaya terurai jadi beberapa warna, lalu menyatu dan bersinar
        Animation::Refract => {
            let p = bezier(0.2, 0.6, 0.2, 1.0, progress(time, duration * 1.3));
            let grow = mix(1.16, 1.0, p);
            (pose.scale_x, pose.scale_y) = (grow, grow);
            pose.ghost = 0.34 * (1.0 - p);
            pose.blur = 0.75 * (1.0 - p);
            // Mekar sesaat setelah menyatu, lalu mereda
            let bloom = progress(time, duration * 0.8) * (-(time - duration * 0.8).max(0.0) as f32 * 1.1).exp();
            pose.glow = 0.95 * bloom + 0.12;
        }
        // Huruf melesat dari kejauhan, satu per satu
        Animation::Tunnel => {
            let late = time - letter as f64 * duration * 0.045;
            let p = bezier(0.12, 0.8, 0.25, 1.0, progress(late, duration * 1.3));
            pose.solid.away = 46.0 * (1.0 - p);
            pose.solid.yaw = 0.9 * (1.0 - p);
            pose.turn = 0.8 * (1.0 - p) * if letter % 2 == 0 { 1.0 } else { -1.0 };
            pose.alpha = ease_in_out(progress(late, duration * 0.55));
        }
        // Berputar seperti kartu, sedikit kelebihan, lalu diam menghadap depan
        Animation::Card => {
            let p = bezier(0.25, 0.75, 0.3, 1.14, progress(time, duration * 1.35));
            pose.solid.yaw = -1.85 * (1.0 - p);
            pose.solid.away = 3.0 * (1.0 - p.min(1.0));
            pose.alpha = ease_in_out(progress(time, duration * 0.35));
        }
        // Sisi kubus yang berguling naik ke depan
        Animation::Cube => {
            let p = bezier(0.3, 0.7, 0.25, 1.06, progress(time, duration * 1.1));
            pose.solid.pitch = 1.65 * (1.0 - p);
            pose.alpha = ease_in_out(progress(time, duration * 0.4));
        }
        // Kata melingkar mengelilingi tabung, berputar ke depan, lalu terbuka datar
        Animation::Carousel => {
            let p = bezier(0.2, 0.75, 0.2, 1.0, progress(time, duration * 1.6));
            pose.solid.curl = 1.0 - ease_in_out(((p - 0.35) / 0.65).clamp(0.0, 1.0));
            pose.solid.pivot = 1.0;
            pose.solid.yaw = 2.5 * (1.0 - p);
            pose.alpha = ease_in_out(progress(time, duration * 0.5));
        }
        // Huruf berputar pada sumbunya sambil naik turun seperti untaian DNA
        Animation::Helix => {
            let late = time - letter as f64 * duration * 0.03;
            let p = bezier(0.2, 0.75, 0.2, 1.0, progress(late, duration * 1.3));
            let phase = letter as f32 * 0.75 + (1.0 - p) * 5.5;
            pose.y = 0.95 * phase.sin() * (1.0 - p);
            pose.solid.away = (1.6 + 2.2 * phase.cos()) * (1.0 - p);
            pose.solid.flip = 3.1 * (1.0 - p);
            pose.alpha = ease_in_out(progress(late, duration * 0.4));
        }
        // Huruf datang bergantian dari atas dan bawah, seperti ritsleting
        Animation::Alternate => {
            let p = settle(progress(time - letter as f64 * duration * 0.03, duration * 1.1));
            pose.y = if letter % 2 == 0 { -1.15 } else { 1.15 } * (1.0 - p);
            pose.blur = 0.4 * (1.0 - fade);
        }
        // Kenyal seperti karet: melebar dan memendek bergantian sampai tenang
        Animation::Rubber => {
            let t = (time / duration) as f32;
            let wobble = (-t * 3.2).exp() * (t * 12.0).cos();
            let grow = 1.0 - (-t * 9.0).exp();
            pose.scale_x = grow * (1.0 + 0.42 * wobble);
            pose.scale_y = grow * (1.0 - 0.34 * wobble);
            pose.alpha = (t * 6.0).min(1.0);
        }
        // Seperti kamera yang mencari fokus: hampir tajam, kabur sebentar, lalu tajam
        Animation::Focus => {
            let p = progress(time, duration * 1.1);
            pose.blur = keyframes(p, &[(0.0, 1.0), (0.42, 0.08), (0.62, 0.42), (1.0, 0.0)], |_, x| x * x * (3.0 - 2.0 * x));
            let grow = 1.0 + 0.16 * pose.blur;
            (pose.scale_x, pose.scale_y) = (grow, grow);
        }
        // Mengembang pelan lalu mengapung. Awannya digambar di overlay/toon.rs.
        Animation::Cloud => {
            let p = progress(time, duration * 1.3);
            let t = time as f32;
            pose.alpha = ease_in_out(p);
            let grow = 0.6 + 0.4 * bezier(0.3, 0.7, 0.3, 1.25, p);
            (pose.scale_x, pose.scale_y) = (grow, grow);
            pose.y = 0.3 * (1.0 - settle(p)) + 0.05 * (t * 1.5).sin() * p;
            pose.x = 0.04 * (t * 1.1).sin() * p;
            pose.blur = 0.5 * (1.0 - pose.alpha);
        }
        // Meledak keluar seperti tulisan efek suara di komik
        Animation::Comic => {
            let t = (time / duration) as f32;
            let grow = 1.0 - (-t * 7.5).exp() * (t * 13.0).cos();
            (pose.scale_x, pose.scale_y) = (grow.max(0.0), grow.max(0.0));
            pose.turn = -0.07 + 0.3 * (-t * 6.0).exp();
            pose.alpha = (t * 9.0).min(1.0);
        }
        // Lari kencang, mengerem sampai terdorong ke depan, lalu tegak lagi
        Animation::Dash => {
            let p = progress(time, duration * 1.25);
            pose.x = keyframes(p, &[(0.0, -5.2), (0.42, 0.0), (0.58, 0.42), (0.8, -0.06), (1.0, 0.0)], |i, x| if i == 0 { 1.0 - (1.0 - x).powf(1.5) } else { ease_in_out(x) });
            pose.skew = keyframes(p, &[(0.0, -0.6), (0.34, -0.5), (0.56, 0.5), (0.78, -0.12), (1.0, 0.0)], |_, x| ease_in_out(x));
            let long = keyframes(p, &[(0.0, 0.3), (0.34, 0.22), (0.56, -0.2), (0.78, 0.05), (1.0, 0.0)], |_, x| ease_in_out(x));
            (pose.scale_x, pose.scale_y) = (1.0 + long, 1.0 - long * 0.6);
            pose.alpha = ease_in_out(progress(time, duration * 0.2));
        }
        // Huruf melompat bergantian, memanjang di udara dan memendek saat mendarat
        Animation::Hop => {
            let late = time - letter as f64 * duration * 0.07;
            let p = progress(late, duration);
            let ease = |i: usize, x: f32| if i % 2 == 0 { 1.0 - (1.0 - x) * (1.0 - x) } else { x * x };
            pose.y = keyframes(p, &[(0.0, 1.0), (0.36, -0.85), (0.66, 0.0), (0.80, -0.2), (0.92, 0.0), (1.0, 0.0)], ease);
            let mut long = keyframes(p, &[(0.0, 0.35), (0.36, 0.0), (0.62, 0.28), (0.69, -0.36), (0.80, 0.08), (0.92, -0.08), (1.0, 0.0)], |_, x| ease_in_out(x));
            // Sesudahnya lompatan kecil menjalar dari huruf ke huruf
            let turn = ((late - duration * 1.3).max(0.0) % 2.6 / 0.55) as f32;
            if turn < 1.0 {
                let jump = (turn * std::f32::consts::PI).sin();
                pose.y -= 0.24 * jump * jump;
                long += 0.12 * (turn * std::f32::consts::TAU).sin() * jump;
            }
            (pose.scale_x, pose.scale_y) = (1.0 - long * 0.6, 1.0 + long);
            pose.y -= 0.34 * long.min(0.0);
            pose.alpha = ease_in_out(progress(late, duration * 0.2));
        }
        // Ditiup tiga kali sampai penuh, lalu mengapung
        Animation::Balloon => {
            let late = time - scatter(letter, 6) as f64 * duration * 0.25;
            let p = progress(late, duration * 1.15);
            let t = time as f32;
            let grow = keyframes(p, &[(0.0, 0.12), (0.2, 0.5), (0.3, 0.44), (0.48, 0.82), (0.58, 0.75), (0.78, 1.22), (0.9, 0.96), (1.0, 1.0)], |_, x| ease_in_out(x));
            let fat = keyframes(p, &[(0.0, 0.0), (0.78, 0.0), (0.86, 0.1), (0.94, -0.05), (1.0, 0.0)], |_, x| ease_in_out(x));
            (pose.scale_x, pose.scale_y) = (grow * (1.0 + fat), grow * (1.0 - fat));
            let phase = scatter(letter, 7) * 6.0;
            pose.y = 0.09 * (t * 1.9 + phase).sin() * p;
            pose.turn = 0.09 * (t * 1.4 + phase * 1.7).sin() * p;
            pose.alpha = ease_in_out(progress(late, duration * 0.2));
        }
        // Seperti animasi gambar tangan: garisnya sedikit berbeda setiap kali digambar ulang
        Animation::Doodle => {
            let late = time - letter as f64 * duration * 0.05;
            let p = settle(progress(late, duration * 0.6));
            let step = (time * 7.0) as usize;
            let wobble = |salt: usize| scatter(letter * 5 + step, salt) - 0.5;
            (pose.x, pose.y) = (0.045 * wobble(8), 0.07 * wobble(9) + 0.25 * (1.0 - p));
            pose.turn = 0.14 * wobble(10) - 0.5 * (1.0 - p);
            pose.skew = 0.12 * wobble(11);
            let grow = (1.0 + 0.07 * wobble(12)) * mix(0.55, 1.0, p);
            (pose.scale_x, pose.scale_y) = (grow, grow);
            pose.alpha = ease_in_out(progress(late, duration * 0.3));
        }
        // Jatuh sampai gepeng, lalu mengembang lagi seperti pegas
        Animation::Pancake => {
            let p = progress(time, duration * 1.5);
            let drop = (p / 0.22).min(1.0);
            let tall = if p < 0.22 {
                1.0 + 0.3 * drop
            } else {
                let t = (p - 0.22) / 0.78;
                keyframes(t, &[(0.0, 1.3), (0.08, 0.34), (0.18, 0.38), (0.36, 1.28), (0.58, 0.84), (0.74, 1.09), (0.88, 0.97), (1.0, 1.0)], |_, x| ease_in_out(x))
            };
            pose.scale_y = tall;
            pose.scale_x = 1.0 + (1.0 - tall) * if tall < 1.0 { 0.5 } else { 0.35 };
            // Alasnya tetap di lantai
            pose.y = -2.6 * (1.0 - drop * drop) + 0.36 * (1.0 - tall);
            pose.alpha = ease_in_out((p / 0.12).min(1.0));
        }
        Animation::Spin => {
            let p = bezier(0.2, 0.9, 0.3, 1.12, progress(time, duration * 1.2));
            let grow = mix(0.45, 1.0, p);
            (pose.scale_x, pose.scale_y) = (grow, grow);
            pose.turn = mix(-50.0, 0.0, p).to_radians();
        }
        // Melebar tipis seperti karet, lalu kembali ke bentuknya
        Animation::Stretch => {
            let p = bezier(0.2, 0.9, 0.3, 1.1, progress(time, duration * 1.1));
            (pose.scale_x, pose.scale_y) = (mix(2.4, 1.0, p), mix(0.35, 1.0, p));
            pose.blur = 0.6 * (1.0 - fade);
        }
        Animation::Typewriter => {
            let late = time - letter as f64 * duration * 0.07;
            pose.alpha = 1.0 - (1.0 - progress(late, duration * 0.45)).powi(2);
        }
        Animation::Wave => {
            let swing = ((time - letter as f64 * 0.09) / 1.6 * std::f64::consts::TAU).cos() as f32;
            pose.y = -0.04 + 0.13 * swing;
        }
    }
    pose
}

/// Fade out: memudar, sedikit naik, dan mengabur.
fn leave(pose: &mut Pose, time: f64, duration: f64) {
    let p = bezier(0.4, 0.0, 0.6, 1.0, progress(time, duration));
    pose.alpha *= 1.0 - p;
    pose.y -= 0.35 * p;
    pose.blur = (pose.blur + p).min(1.0);
}

/// Cara pergi yang cocok dengan cara datangnya.
pub fn leaving(style: Animation) -> fn(&mut Pose, f64, f64) {
    match style {
        Animation::Splash => melt,
        Animation::Tunnel | Animation::Helix => fly_past,
        Animation::Card | Animation::Carousel => turn_away,
        Animation::Cube => roll_over,
        Animation::Cloud | Animation::Balloon => float_away,
        Animation::Comic | Animation::Hop | Animation::Pancake => pop_out,
        Animation::Dash => run_off,
        _ => leave,
    }
}

/// Melesat ke arah penonton lalu hilang.
fn fly_past(pose: &mut Pose, time: f64, duration: f64) {
    let p = progress(time, duration);
    pose.solid.away -= 3.6 * p * p;
    pose.alpha *= 1.0 - ease_in_out(p);
    pose.blur = (pose.blur + 0.6 * p).min(1.0);
}

fn turn_away(pose: &mut Pose, time: f64, duration: f64) {
    let p = progress(time, duration);
    pose.solid.yaw -= 1.5 * p * p * (3.0 - 2.0 * p);
    pose.solid.away += 2.0 * p * p;
    pose.alpha *= 1.0 - ease_in_out(p);
}

fn roll_over(pose: &mut Pose, time: f64, duration: f64) {
    let p = progress(time, duration);
    pose.solid.pitch -= 1.6 * p * p * (3.0 - 2.0 * p);
    pose.alpha *= 1.0 - ease_in_out(p);
}

/// Terbang ke atas sambil bergoyang.
fn float_away(pose: &mut Pose, time: f64, duration: f64) {
    let p = progress(time, duration);
    pose.y -= 1.5 * p * p;
    pose.x += 0.18 * (p * 5.0).sin();
    pose.alpha *= 1.0 - ease_in_out(p);
}

/// Membesar sebentar, lalu menciut habis.
fn pop_out(pose: &mut Pose, time: f64, duration: f64) {
    let p = progress(time, duration);
    let grow = keyframes(p, &[(0.0, 1.0), (0.35, 1.2), (1.0, 0.05)], |i, x| if i == 0 { ease_in_out(x) } else { x * x });
    pose.scale_x *= grow;
    pose.scale_y *= grow;
    pose.alpha *= 1.0 - progress((p as f64 - 0.7).max(0.0), 0.3);
}

/// Mundur mengambil ancang-ancang, lalu melesat pergi.
fn run_off(pose: &mut Pose, time: f64, duration: f64) {
    let p = progress(time, duration);
    pose.x += keyframes(p, &[(0.0, 0.0), (0.4, -0.45), (1.0, 4.5)], |i, x| if i == 0 { ease_in_out(x) } else { x * x });
    pose.skew += keyframes(p, &[(0.0, 0.0), (0.4, 0.35), (0.7, -0.55), (1.0, -0.6)], |_, x| ease_in_out(x));
    pose.alpha *= 1.0 - ease_in_out(((p - 0.6) / 0.4).max(0.0));
}

/// Putaran pelan terus-menerus di ruang 3D. `amount` 0-1, `phase` membedakan setiap kata.
pub fn drift_in_space(solid: &mut Solid, amount: f32, time: f64, phase: f64) {
    let wave = |speed: f64, shift: f64| (time * speed + phase * shift).sin() as f32;
    solid.yaw += amount * (0.88 * wave(0.8, 0.55) + 0.12 * wave(1.7, 0.9));
    solid.pitch += amount * 0.5 * wave(0.63, 0.4);
    solid.away += amount * 0.9 * wave(0.51, 0.8);
}

/// Fade out untuk gaya Splash: meleleh ke bawah.
fn melt(pose: &mut Pose, time: f64, duration: f64) {
    let p = bezier(0.4, 0.0, 0.6, 1.0, progress(time, duration));
    pose.alpha *= 1.0 - p;
    pose.y += 0.5 * p;
    pose.scale_y *= 1.0 + 0.7 * p;
    pose.scale_x *= 1.0 - 0.12 * p;
    pose.blur = (pose.blur + 0.5 * p).min(1.0);
}

/// Hentakan kata terakhir. Semua nilainya mulai dari 0, jadi tidak ada lompatan.
#[derive(Clone, Copy, Debug)]
pub struct Punch {
    /// Denyut besar lalu denyut kecil, seperti detak jantung.
    pub pulse: f32,
    /// Ukuran yang menetap sesudahnya.
    pub stay: f32,
    pub turn: f32,
    /// Bayangan yang melesat keluar: 0 = baru mulai, 1 = sudah hilang.
    pub echo: f32,
}

pub fn punch(time: f32) -> Punch {
    let beat = |t: f32, length: f32| if t <= 0.0 { 0.0 } else { t / length * (1.0 - t / length).exp() };
    Punch {
        pulse: beat(time, 0.075) + 0.4 * beat(time - 0.3, 0.08),
        stay: 1.0 - (-time.max(0.0) / 0.12).exp(),
        turn: (time * 34.0).sin() * (-time * 7.0).exp(),
        echo: 1.0 - (1.0 - (time / 0.5).clamp(0.0, 1.0)).powi(2),
    }
}

/// Kata menyala lembut saat dinyanyikan, lalu perlahan kembali ke warna teks.
pub fn heat(current: f32, lit: bool, delta: f32) -> f32 {
    let (target, speed) = if lit { (1.0, 0.09) } else { (0.0, 0.5) };
    current + (target - current) * (1.0 - (-delta / speed).exp())
}

/// Fade in butuh waktu, jadi kata mulai muncul lebih awal supaya terbaca tepat waktu.
pub fn enter_lead(duration: f64) -> f64 {
    (duration * 0.5).min(0.7)
}
pub const HIGHLIGHT_LEAD: f64 = 0.09;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_animation_ends_flat_and_never_jumps() {
        for style in Animation::ALL.iter().copied().filter(|style| *style != Animation::Glitch) {
            for letter in 0..6 {
                let mut last: Option<(f32, f32, f32)> = None;
                for frame in 0..=360 {
                    let pose = enter(style, frame as f64 / 60.0, 0.9, letter);
                    let seen = pose.solid.project(1.0, 1.5);
                    let now = (seen.x + pose.x, seen.y + pose.y, (pose.alpha * seen.alpha).clamp(0.0, 1.0));
                    assert!(now.0.is_finite() && now.1.is_finite() && now.2.is_finite());
                    if let Some(before) = last.filter(|before| before.2.min(now.2) > 0.25) {
                        let moved = (now.0 - before.0).hypot(now.1 - before.1);
                        assert!(moved < 0.5, "{style:?} melompat {moved} em di gambar {frame}");
                    }
                    last = Some(now);
                }
                let end = enter(style, 30.0, 0.9, letter);
                let seen = end.solid.project(1.0, 1.5);
                assert!((seen.x - 1.0).abs() < 0.02 && seen.scale_x > 0.98 && seen.alpha > 0.98 && end.alpha > 0.85, "{style:?} tidak selesai datar");
            }
        }
    }
}

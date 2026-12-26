<img src="assets/icon/utakaze.svg" width="96" alt="">

# Utakaze

[Bahasa Indonesia](README.id.md)

Song lyrics right on your computer screen, following the singing word by word. Works with Spotify and YouTube Music on Windows 10 and 11.

![Utakaze lyrics in three different styles](docs/images/demo.gif)

## Start in 3 steps

1. **Download** `Utakaze.exe` from the [Releases](../../releases/latest) page.
2. **Double-click** the file. There is nothing to install.
3. **Play a song** on Spotify or YouTube Music. The lyrics appear on your screen.

A short tutorial guides you the first time you open it. At the end it offers to add a desktop shortcut.

> **Seeing "Windows protected your PC"?** That's because the file isn't digitally signed yet. If you downloaded it from this Releases page, choose **More info**, then **Run anyway**.

Never used an app like this? Read the **[step-by-step guide for beginners](docs/GUIDE.md)**.

## What it can do

- **5 lyric modes:** scattered around the screen, one line, film style, a small panel, or one word in the middle
- **Dozens of animations** and color presets, with zoom and shake that follow the beat
- **3D motion:** text turns, flies in and floats with real perspective
- **Moving elements:** petals, butterflies, lanterns, water drops and more
- **Your own fonts** from `.ttf` or `.otf` files
- **Languages:** Indonesian and English
- **Lightweight:** one small file, no installation

![The Look page in the Utakaze window](docs/images/look-en.png)

## Shortcuts

| Keys | What they do |
|---|---|
| Ctrl + Alt + L | Hide or show the lyrics |
| Ctrl + Alt + M | Move the lyrics, then Esc when done (not in Scattered mode) |
| Ctrl + Alt + period | Lyrics are late: bring them forward by 0.1 s |
| Ctrl + Alt + comma | Lyrics are early: push them back by 0.1 s |

## Privacy

- No account and no sign-in.
- The title, artist, album and length of the song are sent to [LRCLIB](https://lrclib.net) to find lyrics.
- Your computer's sound is only analysed live to find the beat. It is never recorded or sent.
- Settings and saved lyrics stay in `%APPDATA%\Utakaze` on your computer.

## Support Utakaze

Utakaze is free. If you enjoy it, you can support its development on **[Saweria](https://saweria.co/redjri)**, a tipping page that takes Indonesian payment methods.

Can't donate? Starring this repository helps too.

## For developers

<details>
<summary>Building from source and folder layout</summary>

1. Install Rust from https://rustup.rs. Follow its advice to install the Visual Studio Build Tools (choose "Desktop development with C++").
2. Run `cargo run --release` in this folder. The result is `target\release\utakaze.exe`.

Everything outside `src/win/` is independent of Windows, so it can be tested without opening a window:

```
cargo test --release
cargo run --release --example preview
cargo run --release --example control
```

The last two commands draw sample images into the `preview` folder.

To add a color preset, add a line to `COLORS` in `src/presets.rs`, such as `color("Name", 0xffffff, 0xff0088),`. The first number is the text color, the second is the highlight color. Texts are written in Indonesian in the code, with their English versions in `src/language.rs`.

| Location | What it does |
|---|---|
| `src/main.rs` | Entry point, only a few lines |
| `src/settings.rs` | All settings, their limits and how they are saved |
| `src/language.rs` | Indonesian and English texts |
| `src/presets.rs` | Themes, color presets and motion presets |
| `src/lyrics/` | Finds, matches and reads lyrics from LRCLIB |
| `src/music/` | Reads Spotify and browsers, works out the song position, detects beats |
| `src/motion.rs` | The shape of every animation, including the 3D projection |
| `src/text.rs`, `src/canvas.rs` | Turns text into images and combines them |
| `src/overlay/` | Lyric modes, moving elements and the song intro |
| `src/art.rs`, `assets/scenes/` | The picture of each theme |
| `src/control/` | The settings window |
| `src/win/` | Everything that talks to Windows directly |

Code comments are in Indonesian.

</details>

## Credits

- Lyrics come from [LRCLIB](https://lrclib.net), a community-run library.
- The built-in fonts are openly licensed. Their licences are in `assets/fonts`.
- Utakaze is not affiliated with Spotify, YouTube or LRCLIB.

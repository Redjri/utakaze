<img src="assets/icon/utakaze.svg" width="96" alt="">

# Utakaze

[Bahasa Indonesia](README.md)

Song lyrics right on your computer screen, following the singing word by word. Works with Spotify and YouTube Music on Windows 10 and 11.

![Utakaze lyrics in three different styles](docs/images/demo.gif)

## Start in 3 steps

1. **Download** `Utakaze.exe` from the [Releases](../../releases/latest) page.
2. **Double-click** the file. There is nothing to install.
3. **Play a song** on Spotify or YouTube Music. The lyrics appear on your screen.

A short tutorial guides you the first time you open it.

> **Seeing "Windows protected your PC"?** That's because the file isn't digitally signed yet. If you downloaded it from this Releases page, choose **More info**, then **Run anyway**.

Never used an app like this? Read the **[step-by-step guide for beginners](docs/GUIDE.md)**.

## What it can do

- **5 lyric modes:** scattered around the screen, one line, film style, a small panel, or one word in the middle
- **Dozens of animations** and color presets, with zoom and shake that follow the beat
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

## For developers

Install Rust from https://rustup.rs with the Visual Studio Build Tools ("Desktop development with C++"), then run `cargo run --release`. Everything outside `src/win/` is independent of Windows and can be tested with `cargo test --release`. Code comments are in Indonesian.

## Credits

- Lyrics come from [LRCLIB](https://lrclib.net), a community-run library.
- The built-in fonts are openly licensed. Their licences are in `assets/fonts`.
- Utakaze is not affiliated with Spotify, YouTube or LRCLIB.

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

### Lyric modes

| Mode | How it looks |
|---|---|
| **Scattered** | Pieces of the lyrics float around your screen |
| **Floating** | One full line, with the lines before and after it |
| **Cinematic** | Large text that lights up word by word, like in a film |
| **Compact** | A small panel that takes up little space |
| **Word by word** | One word in the middle of the screen, changing with the song |

### Text

- 15 fonts to choose from, plus your own `.ttf` or `.otf` files
- Size, weight, position, alignment and width
- Dozens of color presets, or any text and highlight color you like

### Animations

31 animations, or a ready-made motion preset if you'd rather not adjust anything. Here are eight of them:

![Eight Utakaze text animations with their names](docs/images/animations-en.gif)

- **3D depth** makes the text turn slowly in space with almost any animation
- **Follow beat** adds zoom and shake in time with the music
- **Final punch** gives the last word of each line an extra kick

### Moving elements

15 elements drift around the lyrics and react to the beat. You choose how many and how big.

![The fifteen moving elements with their names](docs/images/elements-en.gif)

### Themes and settings

Four themes change the settings window, its colors and its icon: **Relax**, **Duck**, **Cat** and **Moon**. Every change shows up on your lyrics right away.

![Changing the theme, element, motion and font in Utakaze](docs/images/settings-en.gif)

### And the rest

- An intro with the song title before the lyrics start
- Timing you can shift when lyrics are early or late
- A smoothness setting, from light to smooth, that uses less power while you play games
- Indonesian and English
- One small file with nothing to install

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

## Utakaze on phones

We would love to bring Utakaze to phones too. These versions are still being planned, so there is nothing to download yet.

| Platform | Status | What we have in mind |
|---|---|---|
| **Windows 10 and 11** | Available | Everything on this page |
| **Android** | Planned | Lyrics floating above your other apps, like on Windows |
| **iPhone and iPad** | Being explored | Lyrics inside the Utakaze app, because iOS doesn't let apps draw over one another |

Thank you for your patience. We'll share news on this page as soon as there is something to try.

## Support Utakaze

Utakaze is free for everyone. If it makes your music a little more enjoyable, you're welcome to leave a tip:

### [Donate on Saweria](https://saweria.co/redjri)

Every amount helps with new animations, new elements and the phone versions. Saweria takes Indonesian payment methods, such as QRIS and e-wallets.

Donating is entirely optional. Starring this repository or telling a friend about Utakaze helps just as much. Thank you!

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

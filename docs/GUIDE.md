# Utakaze guide for beginners

[Bahasa Indonesia](PANDUAN.md) | [Back to the main page](../README.md)

This guide is for first-time users. Follow it from top to bottom. It usually takes a few minutes.

**Contents:** [Set up](#1-set-up) | [Spotify](#2-connect-spotify) | [YouTube Music](#3-connect-youtube-music) | [Change the look](#4-change-the-look) | [Move the lyrics](#5-move-the-lyrics) | [Close and quit](#6-close-and-quit) | [Common problems](#common-problems) | [Remove Utakaze](#remove-utakaze)

## 1. Set up

1. Open the [Releases](../../../releases/latest) page.
2. Under **Assets**, click `Utakaze.exe` and wait for the download to finish.
3. Open your **Downloads** folder and double-click `Utakaze.exe`.
4. If a blue "Windows protected your PC" screen appears, click **More info**, then **Run anyway**. Only do this if the file came from that Releases page.

The Utakaze window opens with a tutorial. Pick your language and press **Next**.

To open it easily next time, answer **Yes, add it** at the end of the tutorial. If you skipped that, press **Create a desktop shortcut** on the **Guide** page. Move `Utakaze.exe` to a permanent folder first, because the shortcut points to wherever the file is.

## 2. Connect Spotify

1. Open the **Spotify app** on your computer (not on your phone).
2. Play a song.
3. Look at the bottom left of the Utakaze window. The song title should appear there.

That's it. You never sign in or type a password in Utakaze.

![The step for connecting music in the tutorial](images/tutorial-en.png)

## 3. Connect YouTube Music

1. Open **music.youtube.com** in Chrome, Edge or Firefox.
2. **Pause or close videos in other tabs.** Utakaze reads whatever the browser is playing, including ordinary videos.
3. Play a song.
4. In Utakaze, open the **Music** page and set the source to **YouTube Music**.

**Important:** if YouTube Music offers "Song" and "Video", pick **Song**. Music videos are often longer, so the lyrics don't match.

## 4. Change the look

![The Look page](images/look-en.png)

Every change shows right away and nothing can break, so just try things. To start over, press **Reset all settings** on the **Music** page.

| I want to... | Open the page | Then choose |
|---|---|---|
| Change how lyrics appear | Look | Lyric mode |
| Change the lyric colors | Look | Color preset, press **Change** |
| Add petals, butterflies and more | Look | Elements, press **Change** |
| Make the letters bigger | Text | Size |
| Change the font | Text | Font, press **Change** |
| Change the motion | Motion | Motion preset, press **Change** |
| Make the text turn in 3D | Motion | 3D depth, drag to the right |
| Change the language | Guide | Language |

**The five lyric modes:**

| Mode | Good for |
|---|---|
| Scattered | Lyrics floating around the screen |
| Floating | Reading a full line comfortably |
| Cinematic | Large text, like in a film |
| Compact | A small panel while you work |
| Word by word | One word in the middle, like an edit video |

**Combinations to try:**

| Mood | Mode | Motion preset | Color preset |
|---|---|---|---|
| Relaxed | Scattered | Calm | Dusk |
| Edit video | Word by word | Lyric edit | City |
| Watery | Word by word | Splash | Water |
| Glowing | Scattered | Prism | Prism |
| Three-dimensional | Scattered | 3D space | Galaxy |

## 5. Move the lyrics

This works in every mode except Scattered.

1. Press **Ctrl + Alt + M**. A box appears behind the lyrics.
2. Drag the box where you want it.
3. Press **Esc**.

## 6. Close and quit

- **The X button** only closes the settings window. The lyrics keep running.
- **Open it again:** click the Utakaze icon near the Windows clock. If you can't see it, click the small arrow beside it.
- **Turn it off completely:** press **Quit** at the bottom left of the window.

## Common problems

### The song title doesn't appear
- Make sure the song is playing, not paused.
- On the **Music** page, set the source to **Automatic**.
- For Spotify, use the app on the same computer. Songs playing on your phone can't be read.

### The title appears, but no lyrics
Read the small text under the artist name:

| Text | What it means | What you can do |
|---|---|---|
| No lyrics found on LRCLIB | The lyrics library Utakaze uses doesn't have this song yet | Try another song. You can also contribute the lyrics to [LRCLIB](https://lrclib.net) |
| Lyrics found, but without timing | The words are known, but not when they're sung | Try another version of the song |
| Lyrics from another version, may drift | The song's length is slightly different | On YouTube Music, pick the song, not the video |
| Can't reach LRCLIB | Your internet is down or LRCLIB has a problem | Check your internet and wait. Utakaze tries again by itself |

### Lyrics are late or early
- **Late:** press **Ctrl + Alt + period** a few times.
- **Early:** press **Ctrl + Alt + comma** a few times.

Bluetooth headphones often delay the sound a little, so adjusting this is normal.

### The computer feels slow
1. On the **Look** page, set Smoothness to **Light**.
2. If it's still slow, turn **Elements** to **Off**.
3. Close the settings window with the X. The lyrics keep running.

### Lyrics don't show inside a game
Some games use exclusive full screen, so no other window can appear on top. In the game's settings, choose **Borderless** or **Windowed** mode.

### Zoom and shake don't follow the song
- Make sure **Follow beat** is on, on the **Motion** page.
- Make sure the song's sound comes from this computer, not a phone or another speaker.

## Remove Utakaze

1. Press **Quit** in the Utakaze window.
2. Delete `Utakaze.exe` and its desktop shortcut, if you made one.
3. To delete its settings too, press **Windows + R**, type `%APPDATA%`, press Enter, and delete the **Utakaze** folder.

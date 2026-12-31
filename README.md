<div align="center">

<img src="assets/logo.png" width="96" alt="Glowbar logo">

# Glowbar

**Your taskbar, but glass.**

<img src="https://img.shields.io/badge/Windows-11-0078D6" alt="Windows 11">
<img src="https://img.shields.io/badge/made_with-Rust-B7410E" alt="Made with Rust">
<img src="https://img.shields.io/badge/license-GPL--3.0-2E7D32" alt="GPL-3.0 license">

**[Download](https://github.com/moodeng0/Glowbar/releases/latest)** |
[Report a bug](https://github.com/moodeng0/Glowbar/issues/new)

<img src="docs/glowbar.png" alt="The Glowbar window with the Aurora look: the apps and a big clock on separate pieces of dark glass with a glowing green and blue edge, and the Start menu and quick settings to match">

</div>

## What is Glowbar?

Glowbar gives the Windows 11 taskbar a new look. Make it clear, blurred or a solid color, float it above the edge of the screen, split it in two, move it to any side, and mix in as much of your own color as you like. The clock gets a better look too.

A picture shows your taskbar on your own wallpaper while you try things out. The real one only changes when you click **Apply**.

It's one small file of less than 2 MB. There are no ads, no tracking and nothing to sign up for.

## Features

- **Clear.** See your wallpaper right through the taskbar.
- **Blur.** Soft frosted glass.
- **Solid.** One flat color, any color.
- **Floating bar.** Leave space around the bar and make the corners as round as you like.
- **Split bar.** Your apps and the clock get their own pieces of glass.
- **Glowing edge.** Light up the edge of the taskbar in Glowbar's colors, your own color or a rainbow, as strong as you like. Or keep a thin line, or no edge at all.
- **Any side of the screen.** Put the taskbar on the left, top, right or bottom.
- **Icons left or center.** You choose where your apps sit.
- **Tint.** Pick a color and choose how much of it you want.
- **Better clocks.** Bold, one line or big, with or without seconds and the date. The time can glow in Glowbar's colors.
- **A tidy corner.** Hide the little arrow or the language button.
- **Glass pop-ups.** Start, quick settings, notifications, the calendar and the hidden icons can be clear, blurred or a solid color too.
- **Your own pop-ups.** Choose which ones change, their color, how round they are, and an edge that glows in Glowbar's colors, your color or a rainbow.
- **One-click looks.** Aurora, Crystal, Frost, Smoke, Neon, Ocean, Sunset and Mint.
- **Easy to undo.** Pick Normal, or just exit, and the usual look comes back.
- **Stays out of the way.** It can start with Windows and sit in the tray.

## Install

You need Windows 11 (64-bit), version 22H2 or newer. Windows 10 isn't supported. Moving the taskbar needs the September 2026 update or newer.

1. Close other taskbar apps, like TranslucentTB or TaskbarX.
2. Download **GlowbarSetup.exe** from the [latest release](https://github.com/moodeng0/Glowbar/releases/latest) and open it.
3. Click **Install**.

> [!NOTE]
> Windows may say "Windows protected your PC". That's because Glowbar isn't signed with a paid certificate. If you downloaded it from this page, click **More info**, then **Run anyway**.

To remove it, go to Windows **Settings > Apps**.

Glowbar is new and has only been tested on one PC so far. If something acts up, please [report it](https://github.com/moodeng0/Glowbar/issues/new) and say which version of Windows you have.

## How it works

Windows has no setting for this, so Glowbar loads a small helper into Windows Explorer, the program that draws the taskbar. The helper hides the normal background and draws glass in its place. It does the same with the clock. When Glowbar closes, the helper puts everything back.

If you turn on glass for the pop-ups, the Windows programs behind those (StartMenuExperienceHost, ShellHost and ShellExperienceHost) get the helper too. Search keeps its own look.

Moving the taskbar is a feature of Windows itself. Glowbar only switches it, so the taskbar stays where you put it, even without Glowbar.

## Privacy

Glowbar goes online for one thing: once an hour it asks GitHub if there's a newer version, and it downloads that if you say yes or picked **Automatic**. The question says nothing about you or your PC, but like any website, GitHub can see your IP address. You can switch it off in the settings, under **New versions**.

Your settings and your wallpaper stay on your PC.

## Build from source

You need Windows 11 and [Rust](https://rustup.rs).

```powershell
.\build.ps1            # make Release\GlowbarSetup.exe
cargo run --release    # start the app without installing it, after the first build
cargo test
```

If Glowbar is already running, exit it from the tray first. The app is in `src`, and the part that runs inside Windows Explorer is in `helper`.

## License

Glowbar is free software under the [GPL-3.0 license](LICENSE). You can use, change and share it. If you share your own version, share its code under the same license.

Glowbar isn't affiliated with Microsoft, TranslucentTB or TaskbarX.

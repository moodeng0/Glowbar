<div align="center">

<img src="src/Assets/logo.png" width="96" alt="Glowbar logo">

# Glowbar

**Your taskbar, but glass.**

<img src="https://img.shields.io/badge/Windows-11-0078D6" alt="Windows 11">
<img src="https://img.shields.io/badge/made_with-.NET_10-512BD4" alt="Made with .NET 10">
<img src="https://img.shields.io/badge/license-GPL--3.0-2E7D32" alt="GPL-3.0 license">

**[Download](https://github.com/moodeng0/Glowbar/releases/latest)** |
[Report a bug](https://github.com/moodeng0/Glowbar/issues/new)

<img src="docs/glowbar.png" alt="The Glowbar window with the Ocean look: a blue floating taskbar with round corners">

</div>

## What is Glowbar?

Glowbar gives the Windows 11 taskbar a new look. Make it clear, blurred or a solid color, float it above the edge of the screen, and mix in as much of your own color as you like.

A picture shows your taskbar on your own wallpaper while you try things out. The real one only changes when you click **Apply**.

There are no ads, no tracking and nothing to sign up for.

## Features

- **Clear.** See your wallpaper right through the taskbar.
- **Blur.** Soft frosted glass.
- **Solid.** One flat color, any color.
- **Floating bar.** Leave space around the bar and make the corners as round as you like.
- **Tint.** Pick a color and choose how much of it you want.
- **One-click looks.** Crystal, Frost, Smoke, Ocean, Sunset and Mint.
- **Easy to undo.** Pick Normal, or just exit, and the usual taskbar comes back.
- **Stays out of the way.** It can start with Windows and sit in the tray.

## Install

You need Windows 11 (64-bit), version 22H2 or newer. Windows 10 isn't supported.

1. Close other taskbar apps, like TranslucentTB or TaskbarX.
2. Download **GlowbarSetup.exe** from the [latest release](https://github.com/moodeng0/Glowbar/releases/latest) and open it.
3. Click **Install**.

> [!NOTE]
> Windows may say "Windows protected your PC". That's because Glowbar isn't signed with a paid certificate. If you downloaded it from this page, click **More info**, then **Run anyway**.

To remove it, go to Windows **Settings > Apps**.

Glowbar is new and has only been tested on one PC so far. If something acts up, please [report it](https://github.com/moodeng0/Glowbar/issues/new) and say which version of Windows you have.

## How it works

Windows has no setting for this, so Glowbar loads a small helper into Windows Explorer, the program that draws the taskbar. The helper hides the normal background and draws a glass one in its place. When Glowbar closes, the helper puts the normal one back.

## Privacy

Glowbar never goes online. Your settings and your wallpaper stay on your PC.

## Build from source

You need Windows 11 and the [.NET 10 SDK](https://dotnet.microsoft.com/download).

```powershell
dotnet run --project src        # start the app
dotnet publish src -c Release   # make Release\GlowbarSetup.exe
```

If Glowbar is already running, exit it from the tray first. The helper is included ready-made. To change it, edit `src\Helper\helper.cpp`, then run `src\Helper\build.ps1`.

## License

Glowbar is free software under the [GPL-3.0 license](LICENSE). You can use, change and share it. If you share your own version, share its code under the same license.

Glowbar isn't affiliated with Microsoft, TranslucentTB or TaskbarX.

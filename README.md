# Dimple

<img src="assets/social.png" alt="Dimple: two screens on a desk, lit yellow to their brightness" width="100%">

Change your monitor's settings from the desktop, for when the buttons on the monitor are broken. Windows only.

## Why

I broke the nub: the little joystick on the back of my monitor that opens its menu. Without it I couldn't change anything on the monitor. No brightness, no picture mode, no input. The monitor still worked, but its settings were stuck where they were.

It turns out a monitor doesn't need its buttons to be told what to do. Most monitors also listen through the video cable, over a standard called DDC/CI, and Windows can talk to them that way. Other people have been here before: tools like Twinkle Tray and ControlMyMonitor use the same channel. I wanted one of my own, one that's safe for a monitor you can't rescue by hand. It asks the monitor what it did after every change, lets you take any change back, and refuses the few commands that could leave a screen dark with no buttons to bring it back.

So: Dimple, after the dent a lost nub leaves behind. (It was called Nubless up to 0.1.0.)

## Install

Windows 10 or 11 only.

1. Download `Dimple_<version>_x64-setup.exe` from the [latest release](https://github.com/wajenaqv/dimple/releases/latest).
2. Run it. It installs for your user only, with no admin rights needed, and adds Dimple to the Start menu.

The installer isn't code-signed, so Windows SmartScreen will say "Windows protected your PC". Click **More info**, then **Run anyway**. To remove Dimple, uninstall it from Windows' Installed apps like any other.

Your monitor needs DDC/CI switched on, which it is on most monitors by default. Laptop screens, and some docks and adapters, don't pass it through.

## What's in it

It talks to the monitor through Windows' own `dxva2.dll`. There are two programs:

- **Dimple** (`dimple.exe`): an icon by the clock that opens a quick panel, and the full app.
- **dimple-cli** (`dimple-cli.exe`): the same from the command line.

## The quick panel

<img src="assets/panel.png" alt="The quick panel: two screens, three presets and sliders" width="428">

Click the Dimple icon by the clock. Windows 11 puts new icons behind the **^** arrow; drag it out next to the volume icon to keep it in sight.

- Drag a picture of a screen up or down to change its brightness, or roll the wheel over it. A plain click only picks it.
- Day, Evening and Night set every screen at once.
- Contrast, sharpness and volume are there for the picked screen, and "Undo" takes back the last change.
- It closes when you click elsewhere or press Escape.

Right-click the icon to open the full app, start Dimple with Windows, or quit. Closing the full app leaves the icon running.

## The full app

<img src="assets/full.png" alt="The full app: the desk on the left, the Samsung's settings on the right" width="100%">

- Every setting the picked screen has. Changes show in the panel too, and undo is shared between them.
- "Save" on Day, Evening or Night keeps the brightness your screens have now.
- "Put it all back" returns everything to how it was when Dimple started.
- A change that could lock you out (input, power) asks first and says why.
- After every change Dimple asks the monitor what it has now. If the monitor kept its old value, Dimple says so and marks the setting "Locked by its picture mode", with "Try again".
- A setting from someone else's notes (see the Samsung below) that the monitor refuses moves to a list of things only its own menu can change.
- "Read again" finds the monitors and reads everything afresh.

### When a monitor won't change a setting

Monitors lock some settings while a picture mode is on. The LG FHD here takes brightness, sharpness and volume, but holds contrast, colour temperature and red/green/blue at their values, and it doesn't offer its picture mode over the cable, so Dimple can't unlock them. Set the monitor's picture mode to Custom (or User) in its own menu, or with the maker's app (LG's OnScreen Control, Samsung's Display Manager), and the locked settings will move.

The look is "the desk": yellow and black, with the screens as the controls. Colours are in the `:root` block of `src/style.css` only.

## The command line

```
dimple-cli                                 every monitor and its settings
dimple-cli <monitor>                       one monitor's settings
dimple-cli <monitor> <setting>             read a setting
dimple-cli <monitor> <setting> <value>     change it: 40, +5, -5 or a name (6500k, off)

dimple-cli <monitor> caps                  what the monitor says it supports
dimple-cli <monitor> scan                  every code that answers, listed or not
dimple-cli <monitor> raw <code>            read a code by its hex number (DC)
dimple-cli <monitor> raw <code> <value>    write one
```

`<monitor>` is its number or part of its name: `1`, `samsung`, `lg`.

Settings differ by monitor; `dimple-cli <monitor>` lists the ones it has. A standard monitor gets brightness, contrast, sharpness, colour, red, green, blue, volume, mute, input, power.

Changes that could lock you out need `--yes`: input (a black screen if nothing is plugged into that input), power (may need the monitor's own button to come back), the reset codes, and any code the monitor doesn't list.

## Before you switch inputs

Switching a monitor to an input with nothing plugged in leaves it black, and the command to switch back has to travel down a cable that's plugged into that monitor. With no nub, that black screen can be permanent. Only switch to an input that has a working source on it, ideally a second cable from the same PC, so you can switch back from there.

## Samsung Odyssey OLED G6 (G60SD)

Samsung gives some standard codes its own values and keeps its game settings on codes it doesn't list. For this model (`SAM75CB`) Dimple uses the codes and values from the [odyssey-ctl](https://github.com/deddroid/odyssey-ctl) project's protocol notes, which were checked on the same monitor:

- `colour` (tone): cool, standard, warm1, warm2, natural
- `mode`: entertain, graphic, eco, game, rpg, rts, fps, sports, original, custom
- `equalizer` (black equalizer): 0 to 10
- `eyesaver`: off, low, high

Rules taken from the same notes: codes E0 and EB are never written (not even with `--yes`), a setting that reads FD is switched off by the current mode and is left alone, and a scan skips EE and EF. Never try unlisted codes on this monitor by guessing.

Adaptive sync, the lighting and the aim point are behind a profile switch (EB) that Dimple does not send, so they are out of reach for now.

## Build and run

```
bun install
bun run tauri dev                         the window, reloading as you edit (Vite on localhost:5340)
bun run tauri build --no-bundle           target/release/dimple.exe
cargo build --release -p dimple-cli      target/release/dimple-cli.exe
cargo test -p dimple-core
```

The icon is drawn in `assets/icon.svg`. After changing it: `bun run tauri icon assets/icon.svg`, delete `src-tauri/icons/android` and `ios`, then `bun scripts/icon-ico.js` (Windows wants bitmaps up to 128 px in `icon.ico`, which `tauri icon` doesn't make), and `cargo clean -p dimple --release` so the next build embeds it.

`bun run dev` alone opens the pages (`/` and `/panel.html`) in a browser with two sample monitors standing in for the real ones (`src/backend.js`).

## Tested on

- Samsung Odyssey G60SD over DisplayPort: brightness, contrast, sharpness and red/green/blue change. Its own settings (mode, equalizer, eye saver, colour tone) read correctly, but this unit's firmware refuses writes to them: it keeps the old value. odyssey-ctl's notes say some firmware versions ignore writes to codes the monitor doesn't list and others accept them; this one ignores them.
- LG FHD over HDMI: brightness, sharpness and volume change; contrast, colour temperature and red/green/blue are locked by its current picture mode.

## Layout

```
core/        finding monitors, reading and writing codes, the rules (no dependencies)
  src/ddc.rs       the Windows calls
  src/settings.rs  names for the codes, per model; the capabilities reader
  src/lib.rs       what must never be written; write and read back
cli/         dimple-cli.exe
src-tauri/   dimple.exe: the tray icon, the panel's place, and the commands the pages call
src/         the pages: full.js, panel.js, parts.js (what they share), store.js (changes and undo), backend.js, style.css
docs/ideas/  the mocks for the look and name before 0.2
tools/       serve.js for the mocks
```

## Licence

MIT.

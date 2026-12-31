<div align="center">

<img src="assets/social.png" alt="Dimple: two screens on a desk, lit yellow to their brightness" width="100%">

# Dimple

Your monitor's brightness, picture and input, from the desktop.<br>
Made for a monitor whose buttons are broken, handy on one whose buttons work. Windows only.

[Install](#install) ·
[The quick panel](#the-quick-panel) ·
[The full app](#the-full-app) ·
[Command line](docs/command-line.md) ·
[Monitors](docs/monitors.md) ·
[Brand](assets/README.md)

</div>

---

## Why

I broke the nub: the little joystick on the back of my monitor that opens its menu. Without it I couldn't change anything on the monitor. No brightness, no picture mode, no input. The monitor still worked, but its settings were stuck where they were.

It turns out a monitor doesn't need its buttons to be told what to do. Most monitors also listen through the video cable, over a standard called DDC/CI, and Windows can talk to them that way. Other people have been here before: tools like Twinkle Tray and ControlMyMonitor use the same channel. I wanted one of my own, one that's safe for a monitor you can't rescue by hand. It asks the monitor what it did after every change, lets you take any change back, and refuses the few commands that could leave a screen dark with no buttons to bring it back.

So: Dimple, after the dent a lost nub leaves behind. It was called Nubless up to 0.1.0.

## Install

Windows 10 or 11, 64-bit.

1. Download `Dimple_<version>_x64-setup.exe` from the [latest release](https://github.com/wajenaqv/dimple/releases/latest).
2. Run it. It installs for your user only, with no admin rights needed, and adds Dimple to the Start menu.

The installer isn't code-signed, so Windows SmartScreen will say "Windows protected your PC". Click **More info**, then **Run anyway**.

Your monitor needs DDC/CI switched on, which it is on most monitors by default. Laptop screens, and some docks and adapters, don't pass it through; Dimple shows those as "No answer".

## The quick panel

<img src="assets/panel.png" alt="The quick panel: two screens lit to 60 and 75, the Day, Evening and Night presets, and sliders" width="428" align="right">

Click the yellow icon by the clock.

**Drag a screen** up or down to light it, or roll the wheel over it. A plain click only picks it.

**Day, Evening, Night** set every screen at once.

**Contrast, sharpness and volume** are there for the picked screen.

**Undo** takes back the last change.

It closes when you click elsewhere or press Escape. Right-click the icon to open the full app, start Dimple with Windows, or quit.

Windows 11 puts new icons behind the **^** arrow. Drag Dimple's out next to the volume icon to keep it in sight.

<br clear="right">

## The full app

<img src="assets/full.png" alt="The full app: the two screens on a desk on the left, the Samsung's settings on the right" width="100%">

| | |
| --- | --- |
| **Every setting** | Whatever the picked screen answers for: picture, colour, sound, input, power |
| **Your presets** | "Save" on Day, Evening or Night keeps the brightness your screens have now |
| **Your color** | Yellow to start with. The round button at the top changes it: a few to pick from, any of your own, or the one that stands out in your wallpaper, live wallpapers included |
| **Nothing is final** | Undo is shared with the panel, and "Put it all back" returns to how things were when Dimple started |
| **It checks** | After every change Dimple asks the monitor what it has now, and says so if the monitor kept its old value |
| **It asks first** | Switching input or power can leave a screen black, so those need a yes |

Closing the window leaves the icon running. [Before you switch inputs](docs/monitors.md#before-you-switch-inputs) is worth a read if your monitor's buttons are gone.

## More

- [The command line](docs/command-line.md): the same from a terminal, with `dimple-cli`
- [Monitors](docs/monitors.md): what locks a setting, the Samsung G60SD's own ones, and what it was tested on
- [Building it](docs/building.md): Rust and Tauri, a few plain JavaScript files, no framework

MIT licence.

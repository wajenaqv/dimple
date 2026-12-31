# Monitors

## Before you switch inputs

Switching a monitor to an input with nothing plugged in leaves it black, and the command to switch back has to travel down a cable that's plugged into that monitor. With no nub, that black screen can be permanent. Only switch to an input that has a working source on it, ideally a second cable from the same PC, so you can switch back from there.

## When a monitor won't change a setting

Monitors lock some settings while a picture mode is on. The LG FHD here takes brightness, sharpness and volume, but holds contrast, colour temperature and red/green/blue at their values, and it doesn't offer its picture mode over the cable, so Dimple can't unlock them. Set the monitor's picture mode to Custom (or User) in its own menu, or with the maker's app (LG's OnScreen Control, Samsung's Display Manager), and the locked settings will move.

## When an answer makes no sense

Some monitors answer for settings they don't have, with a number that means nothing. Dimple leaves a setting out when its value has no name and the monitor's own list doesn't include it. When the monitor does list the setting, Dimple offers the choices and says it can't tell which one is on.

## Samsung Odyssey OLED G6 (G60SD)

Samsung gives some standard codes its own values and keeps its game settings on codes it doesn't list. For this model (`SAM75CB`) Dimple uses the codes and values from the [odyssey-ctl](https://github.com/deddroid/odyssey-ctl) project's protocol notes, which were checked on the same monitor:

- `colour` (tone): cool, standard, warm1, warm2, natural
- `mode`: entertain, graphic, eco, game, rpg, rts, fps, sports, original, custom
- `equalizer` (black equalizer): 0 to 10
- `eyesaver`: off, low, high

Rules taken from the same notes: codes E0 and EB are never written (not even with `--yes`), a setting that reads FD is switched off by the current mode and is left alone, and a scan skips EE and EF. Never try unlisted codes on this monitor by guessing.

Adaptive sync, the lighting and the aim point are behind a profile switch (EB) that Dimple does not send, so they are out of reach for now.

## Tested on

- Samsung Odyssey G60SD over DisplayPort: brightness, contrast, sharpness and red/green/blue change. Its own settings (mode, equalizer, eye saver, colour tone) read correctly, but this unit's firmware refuses writes to them: it keeps the old value. odyssey-ctl's notes say some firmware versions ignore writes to codes the monitor doesn't list and others accept them; this one ignores them.
- LG FHD over HDMI: brightness, sharpness and volume change; contrast, colour temperature and red/green/blue are locked by its current picture mode.

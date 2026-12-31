# The command line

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

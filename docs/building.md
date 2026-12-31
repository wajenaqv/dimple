# Building it

```
bun install
bun run tauri dev                         the app, reloading as you edit (Vite on localhost:5340)
bun run tauri build --no-bundle           target/release/dimple.exe
cargo build --release -p dimple-cli      target/release/dimple-cli.exe
cargo test --workspace
bun test
```

The icon is drawn in `assets/icon.svg`. After changing it: `bun run tauri icon assets/icon.svg`, delete `src-tauri/icons/android` and `ios`, then `bun scripts/icon-ico.js` (Windows wants bitmaps up to 128 px in `icon.ico`, which `tauri icon` doesn't make), and `cargo clean -p dimple --release` so the next build embeds it.

`bun run dev` alone opens the pages (`/` and `/panel.html`) in a browser with two sample monitors standing in for the real ones (`src/backend.js`).

The pictures in the README come from those sample monitors, and `assets/social.png` from `assets/social.html`.

## Layout

```
core/        finding monitors, reading and writing codes, the rules (no dependencies).
             Sidelight (another app) is built on it too
  src/ddc.rs       the Windows calls
  src/settings.rs  names for the codes, per model; the capabilities reader
  src/desk.rs      the monitors with their settings, read and changed with care
  src/presets.rs   Day, Evening and Night, in %APPDATA%\com.wajenaqv.dimple\presets.txt
  src/turn.rs      one program talks to the monitors at a time
  src/lib.rs       what must never be written; write and read back
cli/         dimple-cli.exe
src-tauri/   dimple.exe: the tray icon, the panel's place, and the commands the pages call
src/         the pages: full.js, panel.js, parts.js (what they share), store.js (changes and undo), backend.js, style.css
docs/ideas/  the mocks for the look and name before 0.2
tools/       serve.js for the mocks
```

// What the pages ask of the app. Inside it the calls go to Rust
// (src-tauri/src/lib.rs). Opened in a plain browser (bun run dev), a stand-in
// answers with sample monitors, so the pages can be worked on without the app.
import { invoke } from "@tauri-apps/api/core";
import { emit, listen } from "@tauri-apps/api/event";

export const inApp = "__TAURI_INTERNALS__" in window;

/** The monitors and their settings; `fresh` reads them again. */
export function screens(fresh) {
  return inApp ? invoke("screens", { fresh }) : standIn.screens();
}

/** Change one setting; resolves to { value, kept }: what the monitor reports now. */
export function change(number, name, value, confirmed) {
  return inApp ? invoke("change", { number, name, value, confirmed }) : standIn.change(number, name, value, confirmed);
}

/** The brightnesses kept for the presets, { Day: { SAM75CB: 80 } }; saving one gives them all back. */
export const savedPresets = () => (inApp ? invoke("saved_presets") : standIn.savedPresets());
export const savePreset = (name, levels) => (inApp ? invoke("save_preset", { name, levels }) : standIn.savePreset(name, levels));

export const openFull = () => (inApp ? invoke("open_full") : window.open("/index.html"));
export const closePanel = () => inApp && invoke("close_panel");
export const fitPanel = (height) => inApp && invoke("fit_panel", { height });
/** The desktop in small: red, green, blue, red, … */
export const wallpaper = () => (inApp ? invoke("wallpaper_pixels") : Promise.resolve(Array.from({ length: 300 }, (_, i) => (i % 5 ? [6, 8, 20] : [70, 130, 230])).flat()));
/** Runs each time this window is brought up. */
export const onOpened = (run) => inApp && listen("opened", run);

// The two windows tell each other what changed.
const channel = inApp ? null : new BroadcastChannel("dimple");
export const tell = (message) => (inApp ? emit("sync", message) : channel.postMessage(message));
export const onTold = (run) => (inApp ? listen("sync", (event) => run(event.payload)) : (channel.onmessage = (event) => run(event.data)));

const number = (name, title, group, value, max, hint = "") => ({ name, title, group, hint, value, max, choices: [], caution: null, unproven: false });
const choice = (name, title, group, value, names, extra = {}) => ({
  name, title, group, hint: "", value, max: 0,
  choices: names.map(([v, n]) => ({ value: v, name: n })), caution: null, unproven: false, ...extra,
});
const INPUT_CAUTION = "switching to an input with nothing plugged in can leave the screen black, and without the monitor's buttons there may be no way back";

const sample = [
  {
    number: 1, name: "Samsung Odyssey G60SD", id: "SAM75CB", x: 0, y: 0, width: 2560, height: 1440,
    controls: [
      number("brightness", "brightness", "picture", 30, 50),
      number("contrast", "contrast", "picture", 50, 50),
      number("sharpness", "sharpness", "picture", 10, 20),
      { ...number("equalizer", "black equalizer", "picture", 5, 10, "lifts the dark parts in games"), unproven: true },
      choice("mode", "mode", "picture mode", 0, [[0, "entertain"], [1, "graphic"], [2, "eco"], [3, "game"], [4, "rpg"], [5, "rts"], [6, "fps"], [7, "sports"], [8, "original"], [9, "custom"]], { unproven: true }),
      choice("colour", "tone", "colour", 1, [[0, "cool"], [1, "standard"], [2, "warm1"], [3, "warm2"], [4, "natural"]], { unproven: true }),
      number("red", "red", "colour", 50, 100),
      number("green", "green", "colour", 50, 100),
      number("blue", "blue", "colour", 50, 100),
      choice("eyesaver", "eye saver", "comfort", 0, [[0, "off"], [1, "low"], [2, "high"]], { unproven: true, hint: "less blue light" }),
      choice("input", "input", "input", 15, [[15, "dp"], [17, "hdmi1"], [18, "hdmi2"]], { caution: INPUT_CAUTION }),
    ],
  },
  {
    number: 2, name: "LG FHD", id: "GSM5C64", x: 2560, y: -487, width: 1080, height: 1920,
    controls: [
      number("brightness", "brightness", "picture", 75, 100),
      number("contrast", "contrast", "picture", 70, 100),
      number("sharpness", "sharpness", "picture", 50, 100),
      choice("colour", "temperature", "colour", 5, [[5, "6500k"], [6, "7500k"], [8, "9300k"], [11, "user1"]]),
      number("red", "red", "colour", 50, 100),
      number("green", "green", "colour", 50, 100),
      number("blue", "blue", "colour", 50, 100),
      number("volume", "volume", "sound", 50, 255),
      choice("mute", "mute", "sound", 2, [[1, "on"], [2, "off"]]),
      choice("input", "input", "input", 17, [[17, "hdmi1"], [1, "vga1"]], { caution: INPUT_CAUTION }),
      // an answer with no name, as some monitors give
      choice("power", "power", "power", 9, [[1, "on"], [4, "off"]], { caution: "a monitor turned off this way may need its own power button to come back on" }),
    ],
  },
];

const wait = (ms) => new Promise((done) => setTimeout(done, ms));

const kept = () => JSON.parse(localStorage.getItem("stand-in:presets") ?? "{}");
const standIn = {
  savedPresets: async () => kept(),
  async savePreset(name, levels) {
    const all = kept();
    all[name] = { ...all[name], ...levels };
    localStorage.setItem("stand-in:presets", JSON.stringify(all));
    return all;
  },
  async screens() {
    await wait(300);
    return structuredClone(sample);
  },
  async change(screenNumber, name, value, confirmed) {
    await wait(220);
    const control = sample.find((s) => s.number === screenNumber).controls.find((c) => c.name === name);
    if (control.caution && !confirmed) throw `Changing ${control.title} needs a yes first.`;
    // like the real LG in its current picture mode: it takes these changes and keeps the old values
    if (screenNumber === 2 && ["contrast", "colour", "red", "green", "blue"].includes(name)) return { value: control.value, kept: false };
    // like the real Samsung G60SD: its firmware ignores writes to its own (unlisted) codes
    if (screenNumber === 1 && ["equalizer", "mode", "colour", "eyesaver"].includes(name)) return { value: control.value, kept: false };
    control.value = value;
    return { value, kept: true };
  },
};

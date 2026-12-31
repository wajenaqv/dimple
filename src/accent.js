// The accent colour: yellow, one of a few, your own, or the wallpaper's. Kept
// between runs, and the same in both windows.
import * as backend from "./backend.js";
import { standout, usable } from "./color.js";
import { el } from "./parts.js";

const CHOICE = "dimple:accent";
const SEEN = "dimple:accent-from-wallpaper";
const YELLOW = "#ffcf3f";
const COLOURS = { Yellow: YELLOW, Coral: "#ff8f6b", Pink: "#ff8fc0", Violet: "#b9a2ff", Blue: "#74b8ff", Mint: "#6fe0b0", White: "#ece9df" };

const choice = () => localStorage.getItem(CHOICE) ?? YELLOW;
const fromWallpaper = () => choice() === "wallpaper";
let open = false;

function apply() {
  const colour = fromWallpaper() ? (localStorage.getItem(SEEN) ?? YELLOW) : usable(choice());
  document.documentElement.style.setProperty("--light", colour);
}

/** Look at the wallpaper again; a live one changes. */
async function look() {
  if (!fromWallpaper()) return;
  try {
    const found = standout(await backend.wallpaper());
    // black means Windows had nothing to show: keep the last colour
    if (found) localStorage.setItem(SEEN, found);
  } catch {
    // no picture this time: keep the last colour
  }
  apply();
}

export function startAccent() {
  apply();
  look();
  backend.onOpened(look);
  setInterval(() => !document.hidden && look(), 60000);
  addEventListener("storage", (event) => (event.key === CHOICE || event.key === SEEN) && apply());
}

function choose(value) {
  localStorage.setItem(CHOICE, value);
  apply();
  look();
}

/** The round button in the full app, and the colours it opens. */
export function accentPicker(redraw) {
  const again = (value) => {
    choose(value);
    redraw();
  };
  const now = choice();
  const own = !fromWallpaper() && !Object.values(COLOURS).includes(now);
  const button = el("button.accent", { "aria-expanded": open, "aria-label": "Accent color", title: "Accent color", onclick: () => ((open = !open), redraw()) });
  button.dataset.key = "accent";
  if (!open) return el("div.accents", {}, button);

  const swatches = Object.entries(COLOURS).map(([name, hex]) => {
    const swatch = el("button.swatch", { "aria-label": name, title: name, "aria-pressed": now === hex, onclick: () => again(hex) });
    swatch.style.background = hex;
    swatch.dataset.key = `accent-${name}`;
    return swatch;
  });
  const input = el("input", { type: "color", value: own ? now : YELLOW, "aria-label": "Your own color", oninput: () => choose(input.value), onchange: () => again(input.value) });
  const mine = el("label.chip" + (own ? ".picked" : ""), {}, input, "Your own");
  const wall = el("button.chip", { "aria-pressed": fromWallpaper(), onclick: () => again("wallpaper") }, "From wallpaper");
  wall.dataset.key = "accent-wallpaper";
  return el("div.accents", {}, button, el("div.palette", { role: "group", "aria-label": "Accent color" }, el("div.swatches", {}, ...swatches), el("div.chips", {}, wall, mine)));
}

// The quick panel by the clock: brightness, presets and the few sliders worth
// having at hand. Everything else is in the full app (full.js).
import "@fontsource-variable/outfit";
import "./style.css";
import * as backend from "./backend.js";
import { startAccent } from "./accent.js";
import * as store from "./store.js";
import { desk, el, options, paint, silence, slider, tabs } from "./parts.js";
const { state } = store;

const AT_HAND = ["contrast", "sharpness", "volume"];

function draw() {
  const screen = store.picked();
  const card = el("div.card", {},
    el("header", {}, el("h1", {}, state.screens.length ? "Drag a screen to light it" : store.status()),
      state.changes.length > 0 && el("button.link", { disabled: state.busy, onclick: store.undo }, "Undo")),
    state.screens.length > 0 && desk(356, 178, 14),
    state.screens.some((s) => store.control(s, "brightness")) && el("div.presets", {}, ...store.presets().map((p) =>
      el("button.chip", { "aria-pressed": p.on, disabled: state.busy, onclick: () => store.apply(p) }, p.name))),
    screen && el("section", {}, state.screens.length > 1 && tabs(),
      ...(store.answers(screen) ? rows(screen) : [silence(screen)])),
    state.said.wrong && el("p.wrong", { role: "alert" }, state.said.text),
    !state.busy && state.screens.length === 0 && el("div.note", {}, "Check the cable, then ", el("button.link", { onclick: () => store.read() }, "look again")),
    el("button.chip.open", { onclick: backend.openFull }, "Open the full app"));
  paint(card);
  backend.fitPanel(Math.ceil(card.offsetHeight) + 32);
}

function rows(screen) {
  const found = AT_HAND.map((name) => store.control(screen, name)).filter((c) => c && !store.refused(screen, c));
  return found.map((c) => (store.isChoice(c) ? options : slider)(screen, c));
}

addEventListener("keydown", (event) => event.key === "Escape" && backend.closePanel());
document.fonts.ready.then(draw);
backend.onOpened(store.refresh);
startAccent();
store.start(draw);

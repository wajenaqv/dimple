// The full app: the desk on the left, every setting of the picked screen on
// the right, and what was changed at the bottom.
import "@fontsource-variable/outfit";
import "./style.css";
import * as backend from "./backend.js";
import { accentPicker, startAccent } from "./accent.js";
import * as store from "./store.js";
import { ask, averageLight, desk, el, lightChanged, options, paint, silence, slider, tabs } from "./parts.js";
const { state } = store;

const SIDE = 430;     // the settings column, as in style.css

// What belongs together, in the order it is shown. A setting's group comes
// from core/src/settings.rs.
const TOGETHER = [["picture", "picture mode"], ["colour", "comfort"], ["sound"], ["input", "power"]];

let asked = null;
function draw() {
  paint(room(), side());
  // a new question may be below what is showing
  if (state.asking && state.asking !== asked) {
    document.querySelector(".ask")?.scrollIntoView({ block: "nearest" });
    document.querySelector('[data-key="ask-no"]')?.focus({ preventScroll: true });
  }
  asked = state.asking;
  dim();
}

/** The screens light the wall behind them. */
function dim() {
  document.body.style.setProperty("--glow", (averageLight() / 100) * 0.1);
}
lightChanged(dim);

function room() {
  const width = innerWidth - SIDE - 56;
  const height = Math.min(innerHeight - 330, 420);
  return el("div.room", {}, el("div.table"), el("div.glow"), el("h1", {}, "Dimple"), accentPicker(store.redraw),
    state.screens.length > 0 ? desk(width, height, 30) : el("p.nobody", {}, state.busy ? "Looking for your screens" : "No screen found. Check the cable, then look again."),
    el("div.presets", {}, ...store.presets().filter((p) => p.each.length).map(preset)));
}

function preset(p) {
  const detail = p.each.map((e) => `${e.screen.name.split(" ")[0]} ${e.level}`).join(", ");
  const go = el("button.go", { "aria-pressed": p.on, disabled: state.busy, onclick: () => store.apply(p) }, el("b", {}, p.name), el("span", {}, detail));
  const set = el("button.link", { "aria-label": `Save the brightness now as ${p.name}`, title: `Save the brightness now as ${p.name}`, onclick: () => store.save(p) }, "Save");
  return el("div.preset" + (p.on ? ".on" : ""), {}, go, !p.on && set);
}

function side() {
  const screen = store.picked();
  return el("div.side", {}, el("div.scroll", {}, state.screens.length > 0 && tabs(), ...(screen ? settings(screen) : [])),
    el("footer", {}, el("span.said" + (state.said.wrong ? ".wrong" : ""), { role: "status" }, store.status()),
      el("button.link", { disabled: state.busy, onclick: () => store.read() }, "Read again"),
      el("button.link", { disabled: state.busy || !state.changes.length, onclick: store.undo }, "Undo"),
      el("button.link", { disabled: state.busy || !state.changes.length, onclick: store.putAllBack }, "Put it all back")));
}

function settings(screen) {
  if (!store.answers(screen)) return [silence(screen)];
  const reach = screen.controls.filter((c) => !store.refused(screen, c));
  const out = screen.controls.filter((c) => store.refused(screen, c));
  const groups = [...TOGETHER.map((names) => reach.filter((c) => names.includes(c.group))), reach.filter((c) => !TOGETHER.flat().includes(c.group))];
  return [
    ...groups.filter((list) => list.length).map((list) => el("div.rows", {}, ...list.flatMap((c) => [
      (store.isChoice(c) ? options : slider)(screen, c),
      ...(state.asking?.name === c.name ? [ask(screen, c)] : []),
    ]))),
    out.length > 0 && el("div.note", {}, el("b", {}, "Only the monitor's own menu can change"),
      el("p", {}, store.cap(out.map((c) => c.title).join(", ")) + "."),
      el("button.link", { onclick: () => store.forgive(screen) }, "Try them again")),
  ].filter(Boolean);
}

let resized = 0;
addEventListener("resize", () => {
  cancelAnimationFrame(resized);
  resized = requestAnimationFrame(store.redraw);
});
backend.onOpened(store.refresh);
startAccent();
store.start(draw);

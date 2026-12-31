// The pieces both windows are drawn with.
import * as store from "./store.js";
const { state, show, percent, cap } = store;

/** el("button.chip", { onclick }, "text", child…) */
export function el(what, props = {}, ...children) {
  const [tag, ...classes] = what.split(".");
  const node = document.createElement(tag);
  node.className = classes.join(" ");
  for (const [name, value] of Object.entries(props)) {
    if (name.includes("-") || name === "role") node.setAttribute(name, value);
    else node[name] = value;
  }
  node.append(...children.filter((c) => c !== null && c !== undefined && c !== false));
  return node;
}

/** Draw a window again, keeping the keyboard where it was and the scroll. */
export function paint(...nodes) {
  const held = document.activeElement?.dataset?.key;
  const scrolled = document.querySelector(".scroll")?.scrollTop ?? 0;
  document.body.replaceChildren(...nodes);
  const scroller = document.querySelector(".scroll");
  if (scroller) scroller.scrollTop = scrolled;
  if (held) document.querySelector(`[data-key="${CSS.escape(held)}"]`)?.focus({ preventScroll: true });
}
function keyed(node, key) {
  node.dataset.key = key;
  return node;
}

const clamp = (n, low, high) => Math.min(high, Math.max(low, n));

/* ---- the screens on the desk ---- */

/** The screens side by side as they stand, scaled to fit `width` × `height`. */
export function desk(width, height, gap) {
  const screens = [...state.screens].sort((a, b) => a.x - b.x || a.y - b.y);
  const across = screens.reduce((sum, s) => sum + s.width, 0);
  const tallest = Math.max(...screens.map((s) => s.height));
  const scale = Math.min((width - gap * (screens.length - 1)) / across, height / tallest);
  const row = el("div.desk", {}, ...screens.map((s) => picture(s, Math.round(s.width * scale), Math.round(s.height * scale))));
  row.style.gap = gap + "px";
  return row;
}

/** One screen, lit up to its brightness. Dragging up or down moves the light
    by as much as the pointer moves, so a plain click only picks the screen. */
function picture(screen, width, height) {
  const control = store.control(screen, "brightness");
  const on = screen.number === state.picked;
  const box = el("div.glass" + (on ? ".on" : "") + (control ? "" : ".dark"));
  box.style.cssText = `width:${width}px;height:${height}px`;
  const stand = [el("div.neck"), el("div.foot")];
  stand[1].style.maxWidth = Math.round(width * 0.7) + "px"; // never wider than a small screen
  const whole = el("div.screen", {}, box, ...stand);

  if (!control) {
    box.append(el("span.silent", {}, store.answers(screen) ? "No brightness" : "No answer"));
    box.append(keyed(el("button.cover", { "aria-label": `Pick ${screen.name}`, onclick: () => store.pick(screen.number) }), `pic${screen.number}`));
    return whole;
  }

  const number = el("span.level");
  const lit = el("div.lit", {}, el("span.level"));
  const input = keyed(el("input", { type: "range", min: 0, max: 100, "aria-label": `${screen.name} brightness` }), `pic${screen.number}`);
  let shown = control.value; // ahead of the monitor while a change is under way
  const paint = (value) => {
    shown = value;
    const p = percent(control, value);
    number.textContent = lit.firstChild.textContent = p;
    lit.style.height = p + "%";
    input.value = p;
    document.body.style.setProperty(`--lit${screen.number}`, p);
    onLight();
  };
  const toValue = (p) => Math.round((clamp(p, 0, 100) / 100) * control.max);
  box.append(number, lit, input);
  paint(control.value);

  let moving = null;
  const move = (value) => {
    moving ??= store.drag(screen, control);
    paint(value);
    moving.move(value);
  };
  const end = () => {
    moving?.end();
    moving = null;
  };

  box.onpointerdown = (event) => {
    if (event.button !== 0 || state.busy) return;
    box.setPointerCapture(event.pointerId);
    const startY = event.clientY;
    const startP = percent(control, shown);
    box.onpointermove = (e) => {
      if (moving || Math.abs(e.clientY - startY) > 3) move(toValue(startP + ((startY - e.clientY) / height) * 100));
    };
    box.onpointerup = box.onpointercancel = box.onlostpointercapture = () => {
      box.onpointermove = box.onpointerup = box.onpointercancel = box.onlostpointercapture = null;
      state.picked = screen.number;
      state.asking = null;
      if (moving) end();
      else store.redraw();
    };
  };

  // the wheel and the arrow keys come in steps: a pause ends the change
  let rest = 0;
  const step = (value) => {
    if (state.busy) return;
    move(value);
    clearTimeout(rest);
    rest = setTimeout(end, 500);
  };
  let wheeled = null;
  box.onwheel = (event) => {
    event.preventDefault();
    if (!moving) wheeled = percent(control, shown);
    wheeled = clamp(wheeled + (event.deltaY < 0 ? 5 : -5), 0, 100);
    step(toValue(wheeled));
  };
  input.oninput = () => step(toValue(Number(input.value)));
  return whole;
}

/** The full window lights its room as the screens do. */
let onLight = () => {};
export function lightChanged(run) {
  onLight = run;
}
/** How bright the desk is on average, 0 to 100, as drawn now. */
export function averageLight() {
  const levels = state.screens
    .filter((s) => store.control(s, "brightness"))
    .map((s) => Number(document.body.style.getPropertyValue(`--lit${s.number}`)) || 0);
  return levels.length ? levels.reduce((a, b) => a + b, 0) / levels.length : 60;
}

/* ---- settings ---- */

export function tabs() {
  return el("div.tabs", {}, ...state.screens.map((s) =>
    keyed(el("button.tab", { "aria-pressed": s.number === state.picked, onclick: () => store.pick(s.number) }, s.name), `tab${s.number}`)));
}

export function slider(screen, control) {
  const title = cap(control.title);
  const out = el("output", {}, show(control));
  if (control.ignored) {
    return el("div.row", {}, el("span", {}, title),
      el("span.locked", {}, "Locked by its picture mode ", keyed(el("button.link", { onclick: () => store.unlock(control) }, "Try again"), `try-${control.name}`)), out);
  }
  const input = keyed(el("input", { type: "range", min: 0, max: control.max || 100, "aria-label": title, disabled: state.busy }), `row-${control.name}`);
  const bar = el("span.bar", {}, el("i"));
  const paint = (value) => {
    out.textContent = show(control, value);
    bar.firstChild.style.width = percent(control, value) + "%";
    input.value = value;
  };
  paint(control.value);
  let moving = null;
  input.oninput = () => {
    moving ??= store.drag(screen, control);
    const value = Number(input.value);
    paint(value);
    moving.move(value);
  };
  // blur too: the panel can close in the middle of a drag
  input.onchange = input.onblur = () => {
    moving?.end();
    moving = null;
  };
  return el(`div.row.is-${control.name}`, { title: control.hint }, el("span", {}, title), el("span.track", {}, input, bar), out);
}

/** A setting with named options, always one line: a few short ones side by
    side, more of them (or ones that ask first) in a list that opens. */
export function options(screen, control) {
  const title = cap(control.title);
  const names = control.choices.map((option) => store.pretty(option.name));
  const few = names.length <= 3 && names.join("").length <= 16 && !control.caution && store.known(control);
  return el("div.row.pick", { title: control.hint }, el("span", {}, title), (few ? segments : list)(screen, control, title, names));
}
function segments(screen, control, title, names) {
  return el("div.segments", { role: "group", "aria-label": title }, ...control.choices.map((option, i) =>
    keyed(el("button", {
      "aria-pressed": option.value === control.value, disabled: state.busy, onclick: () => store.choose(screen, control, option.value),
    }, names[i]), `${control.name}-${option.value}`)));
}
function list(screen, control, title, names) {
  const select = el("select", { "aria-label": title, disabled: state.busy, onchange: () => store.choose(screen, control, Number(select.value)) },
    !store.known(control) && el("option", { value: "", selected: true, disabled: true, hidden: true }, "Not reported"),
    ...control.choices.map((option, i) => el("option", { value: option.value, selected: option.value === control.value }, names[i])));
  return keyed(select, `row-${control.name}`);
}

export function ask(screen, control) {
  const to = show(control, state.asking.value);
  const question =
    control.name === "input" ? `Switch to ${to}? If nothing is plugged in there, this screen goes black and you may not be able to switch back.`
    : control.name === "power" ? `Turn power to “${to}”? You may need the monitor's own power button to bring it back.`
    : `Change ${control.title} to ${to}? ${cap(control.caution)}.`;
  return el("div.ask", { role: "alert" }, question, el("div.pair", {},
    keyed(el("button.dark", { onclick: () => store.answer(false) }, control.name === "input" ? "Stay here" : "Leave it"), "ask-no"),
    keyed(el("button.edged", { onclick: () => store.answer(true) }, control.name === "input" ? "Switch" : "Change it"), "ask-yes")));
}

/** What to show for a screen that says nothing over its cable. */
export function silence(screen) {
  return el("div.note", {}, el("b", {}, `${screen.name} isn't answering`),
    el("p", {}, "Check that it's on, and that DDC/CI is switched on in its own menu. Laptop screens and some docks can't be reached at all."),
    keyed(el("button.link", { disabled: state.busy, onclick: () => store.read() }, state.busy ? "Looking…" : "Look again"), "again"));
}

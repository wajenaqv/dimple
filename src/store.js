// What both windows know: the screens, what has been changed, and how a change
// is sent, checked, logged and taken back. After anything changes, the window
// it happened in tells the other one.
import * as backend from "./backend.js";

const me = crypto.randomUUID();
const NOTHING = "Nothing changed yet";

export const state = {
  screens: [],         // as the backend gave them; a control also gets .ignored
  picked: null,        // the chosen screen's number (each window has its own)
  changes: [],         // { batch, number, name, title, screen, from, to } since the app started
  said: { text: "", wrong: false },
  asking: null,        // { name, value }: a cautioned change waiting for a yes
  saved: {},           // the brightnesses kept for Day, Evening and Night: by preset, then model id
  busy: false,         // reading, or putting things back
};

let draw = () => {};
let gestures = 0;      // sliders being dragged in this window right now
let touched = 0;       // counts changes, to notice one made during a read

export function start(render) {
  // Drawing makes every slider anew, which would take the one being dragged
  // from under the pointer. Letting go draws, so nothing is missed.
  draw = () => gestures === 0 && render();
  backend.onTold((message) => {
    if (message.from === me || gestures > 0) return;
    touched++;
    Object.assign(state, { screens: message.screens, changes: message.changes, said: message.said, saved: message.saved });
    keepPick();
    draw();
  });
  lookPresets().then(draw);
  read(false);
}

export const redraw = () => draw();
const share = () => backend.tell({ from: me, screens: state.screens, changes: state.changes, said: state.said, saved: state.saved });
function done() {
  share();
  draw();
}

/* ---- words ---- */

export const cap = (text) => text.charAt(0).toUpperCase() + text.slice(1);
const NAMES = {
  dp: "DisplayPort", dp1: "DisplayPort 1", dp2: "DisplayPort 2", srgb: "sRGB", rpg: "RPG", rts: "RTS", fps: "FPS",
  user1: "My own 1", user2: "My own 2", user3: "My own 3", "hard-off": "Off, fully", "usb-c": "USB-C",
};
export function pretty(name) {
  if (NAMES[name]) return NAMES[name];
  if (/^(hdmi|vga|dvi)/.test(name)) return name.toUpperCase().replace(/(\d)/, " $1");
  if (/^\d+k$/.test(name)) return name.toUpperCase();
  return cap(name.replace(/(\d+)$/, " $1"));
}
export const isChoice = (control) => control.choices.length > 0;
/** False when the monitor answers with a value that has no name. */
export const known = (control) => !isChoice(control) || control.choices.some((c) => c.value === control.value);
/** A number's place in its range, 0 to 100. */
export const percent = (control, value = control.value) => Math.round((value / (control.max || 100)) * 100);
/** A value in words. Short ranges (0 to 10) read better as they are. */
export function show(control, value = control.value) {
  if (isChoice(control)) return pretty(control.choices.find((c) => c.value === value)?.name ?? "unknown");
  return String(control.max > 30 ? percent(control, value) : value);
}

/* ---- finding things ---- */

export const picked = () => state.screens.find((s) => s.number === state.picked) ?? null;
export const control = (screen, name) => screen.controls.find((c) => c.name === name);
export const answers = (screen) => screen.controls.length > 0;
function find(number, name) {
  const screen = state.screens.find((s) => s.number === number);
  const found = screen && control(screen, name);
  return found ? { screen, control: found } : null;
}
function keepPick() {
  if (!picked()) state.picked = (state.screens.find(answers) ?? state.screens[0])?.number ?? null;
}
export function pick(number) {
  state.picked = number;
  state.asking = null;
  draw();
}

// A setting taken from someone else's notes counts as tried on this model
// once the monitor has kept a change to it. One the monitor refused (the
// Samsung G60SD's firmware ignores codes it doesn't list) is shown as out of
// reach from then on. Both are remembered between runs.
const key = (what, screen, control) => `dimple:${what}:${screen.id}:${control.name}`;
export const proven = (screen, control) => !control.unproven || localStorage.getItem(key("proven", screen, control)) === "1";
export const refused = (screen, control) => control.unproven && localStorage.getItem(key("refused", screen, control)) === "1";
/** Let refused settings be tried again. */
export function forgive(screen) {
  for (const c of screen.controls) localStorage.removeItem(key("refused", screen, c));
  done();
}
export function unlock(control) {
  control.ignored = false;
  done();
}

/* ---- reading ---- */

let lastRead = 0;
export async function read(fresh = true) {
  if (state.busy) return;
  state.busy = true;
  draw();
  const before = touched;
  try {
    const found = await backend.screens(fresh);
    lastRead = Date.now();
    // a change made meanwhile is newer than what this read saw
    if (touched === before && gestures === 0) {
      for (const s of found) for (const c of s.controls) c.ignored = find(s.number, c.name)?.control.ignored ?? false;
      state.screens = found;
    }
  } catch (error) {
    say(String(error), true);
  }
  state.busy = false;
  keepPick();
  done();
}
/** Read again if it has been a while: the monitor's own menu may have been used. */
export const refresh = () => Date.now() - lastRead > 20000 && read(true);

/* ---- changing ---- */

function say(text, wrong = false) {
  state.said = { text, wrong };
}

/** Take in the monitor's answer to a change. True when it kept it. */
function settle(screen, control, from, wanted, result, batch) {
  touched++;
  control.value = result.value;
  control.ignored = !result.kept;
  const title = cap(control.title);
  if (!result.kept) {
    if (!proven(screen, control)) {
      localStorage.setItem(key("refused", screen, control), "1");
      say(`${screen.name} doesn't take changes to ${control.title} over the cable. Only its own menu can change it.`, true);
    } else {
      // Monitors take the command and keep their old value when something in
      // their own menu locks the setting, usually the picture mode.
      say(`${screen.name} kept ${control.title} at ${show(control)}. Its own menu is locking it, usually its picture mode.`, true);
    }
    return false;
  }
  if (control.unproven) localStorage.setItem(key("proven", screen, control), "1");
  if (batch && wanted !== from) {
    state.changes.push({ batch, number: screen.number, name: control.name, title, screen: screen.name, from, to: wanted });
    say(`${title} ${show(control, from)} to ${show(control, wanted)}`);
  }
  return true;
}

const newBatch = () => crypto.randomUUID();

async function write(screen, control, value, { confirmed = false, batch = null } = {}) {
  const from = control.value;
  try {
    return settle(screen, control, from, value, await backend.change(screen.number, control.name, value, confirmed), batch);
  } catch (error) {
    say(String(error), true);
    return false;
  }
}

/** One drag of a slider. The monitor follows along: one write at a time, and
    when more values arrive meanwhile only the newest is sent next. Letting go
    is the change that is logged and can be undone. */
let lastDrag = Promise.resolve();
export function drag(screen, control) {
  // a drag may start before the last one has settled: it waits its turn
  const ahead = lastDrag;
  let settled;
  lastDrag = new Promise((done) => (settled = done));
  let waiting = null;
  let running = null;
  let last = null;
  let ended = false;
  gestures++;
  const pump = async () => {
    await ahead;
    while (waiting !== null) {
      const next = waiting;
      waiting = null;
      if (last && !last.error && last.wanted === next) continue;
      try {
        last = { wanted: next, result: await backend.change(screen.number, control.name, next, false) };
      } catch (error) {
        last = { wanted: next, error: String(error) };
      }
    }
  };
  return {
    move(value) {
      touched++;
      waiting = value;
      // Cleared from outside the pump. A pump with nothing new to send can be
      // over before `running` is set, and `end` would then wait for ever.
      running ??= pump().finally(() => (running = null));
    },
    async end() {
      if (ended) return;
      ended = true;
      while (running) await running;
      gestures--;
      if (!last) return settled(), draw();
      if (last.error) say(last.error, true);
      else settle(screen, control, control.value, last.wanted, last.result, newBatch());
      settled();
      done();
    },
  };
}

export async function choose(screen, control, value) {
  if (value === control.value) return;
  if (control.caution) {
    state.asking = { name: control.name, value };
    return draw();
  }
  await write(screen, control, value, { batch: newBatch() });
  done();
}
export function answer(yes) {
  const { name, value } = state.asking;
  state.asking = null;
  const screen = picked();
  draw();
  if (!yes) return;
  write(screen, control(screen, name), value, { confirmed: true, batch: newBatch() }).then(() => {
    done();
    // after an input or power change the monitor may come and go: look again
    setTimeout(read, 4000);
  });
}

/** Put back every change in `list`, newest first. */
async function restore(list, message) {
  if (state.busy || list.length === 0) return;
  state.busy = true;
  draw();
  const failed = [];
  for (const c of [...list].reverse()) {
    const found = find(c.number, c.name);
    if (!found || !(found.control.value === c.from || (await write(found.screen, found.control, c.from, { confirmed: true })))) failed.push(c);
  }
  state.changes = state.changes.filter((c) => !list.includes(c) || failed.includes(c));
  if (failed.length === 0) say(message);
  state.busy = false;
  done();
}
export function undo() {
  const last = state.changes.at(-1);
  if (!last) return;
  const list = state.changes.filter((c) => c.batch === last.batch);
  restore(list, list.length > 1 ? "Brightness put back" : `${last.title} put back`);
}
/** Back to how everything was before the first change. */
export function putAllBack() {
  const first = new Map();
  for (const c of state.changes) if (!first.has(`${c.number}/${c.name}`)) first.set(`${c.number}/${c.name}`, c);
  const all = state.changes;
  const keep = [...first.values()];
  state.changes = keep;
  restore(keep, "Everything is back as you found it").then(() => {
    // keep the whole log if something could not be put back
    if (state.changes.length) state.changes = all;
  });
}
export const status = () => (state.busy && state.screens.length === 0 ? "Looking for your screens" : state.said.text || NOTHING);

/* ---- presets: a brightness for each screen ---- */

const PRESETS = { Day: 90, Evening: 60, Night: 20 };
/** They're in a file, which other apps on this PC (Sidelight) read too. Up to
    0.3.1 they were kept here in the page: those move to the file once. */
async function lookPresets() {
  try {
    state.saved = await backend.savedPresets();
    const old = JSON.parse(localStorage.getItem("dimple:presets") ?? "{}");
    for (const [name, levels] of Object.entries(old)) if (name in PRESETS && !state.saved[name]) state.saved = await backend.savePreset(name, levels);
    localStorage.removeItem("dimple:presets");
  } catch (error) {
    say(String(error), true);
  }
}
const bright = () => state.screens.flatMap((s) => (control(s, "brightness") ? [{ screen: s, control: control(s, "brightness") }] : []));

export function presets() {
  return Object.entries(PRESETS).map(([name, usual]) => {
    const each = bright().map(({ screen, control }) => {
      const level = state.saved[name]?.[screen.id] ?? usual;
      return { screen, control, level, value: Math.round((level / 100) * control.max) };
    });
    return { name, each, on: each.length > 0 && each.every((e) => e.control.value === e.value) };
  });
}
export async function apply(preset) {
  if (state.busy) return;
  state.busy = true;
  draw();
  const batch = newBatch();
  let kept = true;
  for (const e of preset.each) if (e.control.value !== e.value) kept = (await write(e.screen, e.control, e.value, { batch })) && kept;
  if (kept) say(`${preset.name} is on`);
  state.busy = false;
  done();
}
/** Make a preset out of how bright the screens are now. */
export async function save(preset) {
  try {
    state.saved = await backend.savePreset(preset.name, Object.fromEntries(bright().map(({ screen, control }) => [screen.id, percent(control)])));
    say(`${preset.name} saved`);
  } catch (error) {
    say(String(error), true);
  }
  done();
}

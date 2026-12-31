import { expect, mock, test } from "bun:test";

// A monitor that takes a moment, and remembers what it was sent.
const sent = [];
let screens;
mock.module("./backend.js", () => ({
  onTold() {}, tell() {},
  screens: async () => screens,
  change: async (number, name, value) => {
    await Bun.sleep(20);
    sent.push(value);
    return { value, kept: true };
  },
}));
globalThis.localStorage = { getItem: () => null, setItem() {}, removeItem() {} };
globalThis.addEventListener ??= () => {};
const store = await import("./store.js");

let draws = 0;
async function fresh(value = 56) {
  const control = { name: "brightness", title: "brightness", value, max: 100, choices: [], caution: null, unproven: false };
  screens = [{ number: 1, name: "LG", id: "GSM5C64", controls: [control] }];
  store.state.changes = [];
  store.state.screens = [];
  store.start(() => draws++);
  await Bun.sleep(5);
  sent.length = 0;
  draws = 0;
  return { screen: screens[0], control };
}

// Every pointer move sends a value, often the one just sent. This froze 0.3.0:
// letting go waited for ever, and never gave the page a turn again.
test("holding a slider still, then letting go, comes to an end", async () => {
  const { screen, control } = await fresh();
  const drag = store.drag(screen, control);
  drag.move(80);
  await Bun.sleep(40);
  drag.move(80);
  await drag.end();
  expect(control.value).toBe(80);
  expect(sent).toEqual([80]);
});

test("a slider still follows after being held still", async () => {
  const { screen, control } = await fresh();
  const drag = store.drag(screen, control);
  drag.move(80);
  await Bun.sleep(40);
  drag.move(80);
  await Bun.sleep(5);
  drag.move(30);
  await Bun.sleep(40);
  expect(sent).toEqual([80, 30]);
  await drag.end();
});

test("a second drag before the first has settled is left alone and logged from where the first ended", async () => {
  const { screen, control } = await fresh();
  const first = store.drag(screen, control);
  first.move(70);
  const ended = first.end();
  const second = store.drag(screen, control);
  second.move(40);
  await ended;
  await Bun.sleep(40);
  expect(draws).toBe(0); // drawing would take the slider from under the pointer
  await second.end();
  expect(draws).toBeGreaterThan(0);
  expect(sent).toEqual([70, 40]);
  expect(store.state.changes.map((c) => [c.from, c.to])).toEqual([[56, 70], [70, 40]]);
});

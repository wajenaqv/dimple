import { expect, test } from "bun:test";
import { standout, toLch, usable } from "./color.js";

const picture = (...parts) => parts.flatMap(([count, ...rgb]) => Array.from({ length: count }, () => rgb).flat());
const hue = (css) => Number(css.match(/([\d.]+)\)$/)[1]);
const near = (a, b) => Math.min(Math.abs(a - b), 360 - Math.abs(a - b));

test("light colours are used as they are, dark ones are lifted", () => {
  expect(usable("#ffcf3f")).toBe("#ffcf3f");
  expect(usable("#102a80")).toStartWith("oklch(0.680");
  expect(near(hue(usable("#102a80")), toLch(16, 42, 128).h)).toBeLessThan(0.2);
});
test("a picture gives its most vivid colour, not its largest dark area", () => {
  const css = standout(picture([900, 5, 5, 8], [60, 230, 60, 110], [20, 60, 90, 200]));
  expect(near(hue(css), toLch(230, 60, 110).h)).toBeLessThan(3);
});
test("reds either side of 0 degrees count together", () => {
  const css = standout(picture([50, 240, 60, 110], [50, 240, 60, 95], [60, 60, 160, 90]));
  expect(near(hue(css), toLch(240, 60, 103).h)).toBeLessThan(6);
});
test("grey gives a warm white, black gives nothing", () => {
  expect(standout(picture([500, 120, 120, 122]))).toBe("#ece9df");
  expect(standout(picture([500, 0, 0, 0]))).toBeNull();
});

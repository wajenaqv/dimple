// Colour sums: which accent to use, and which one a wallpaper suggests.
// They work in OKLCH, where a change in lightness looks the same in any hue.

/** 0 to 255 each, to { l, c, h }. */
export function toLch(red, green, blue) {
  const [r, g, b] = [red, green, blue].map((v) => {
    v /= 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  const x = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const y = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return { l: 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, c: Math.hypot(x, y), h: ((Math.atan2(y, x) * 180) / Math.PI + 360) % 360 };
}

const css = ({ l, c, h }) => `oklch(${l.toFixed(3)} ${c.toFixed(3)} ${h.toFixed(1)})`;

/** A colour as the app can use it: dark ones are lifted, because the accent
    sits on black and carries black words. */
export function usable(hex) {
  const lch = toLch(...[1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)));
  return lch.l >= 0.68 ? hex : css({ ...lch, l: 0.68 });
}

const BINS = 24;

/** The colour that stands out most in a small picture (red, green, blue, red, …):
    the hue with the most vivid light in it, brought up to accent strength.
    Null when the picture is all black, which means there was nothing to see. */
export function standout(pixels) {
  const bins = Array.from({ length: BINS }, () => ({ weight: 0, x: 0, y: 0, c: 0 }));
  let light = 0;
  let vivid = 0;
  for (let i = 0; i + 2 < pixels.length; i += 3) {
    const { l, c, h } = toLch(pixels[i], pixels[i + 1], pixels[i + 2]);
    light = Math.max(light, l);
    if (l < 0.2 || c < 0.04) continue;
    const weight = c * l;
    const bin = bins[Math.floor((h / 360) * BINS) % BINS];
    bin.weight += weight;
    bin.x += Math.cos((h * Math.PI) / 180) * weight;
    bin.y += Math.sin((h * Math.PI) / 180) * weight;
    bin.c += c * weight;
    vivid++;
  }
  if (light < 0.12) return null;
  // hardly any colour in it: a warm white
  if (vivid < pixels.length / 3 / 200) return "#ece9df";
  // a hue near the edge of a bin spills into the next one: judge three at a time
  const around = (i) => [-1, 0, 1].map((d) => bins[(i + d + BINS) % BINS]);
  const sum = (list, key) => list.reduce((total, bin) => total + bin[key], 0);
  let best = 0;
  for (let i = 1; i < BINS; i++) if (sum(around(i), "weight") > sum(around(best), "weight")) best = i;
  const group = around(best);
  const h = ((Math.atan2(sum(group, "y"), sum(group, "x")) * 180) / Math.PI + 360) % 360;
  const c = sum(group, "c") / sum(group, "weight");
  return css({ l: 0.82, c: Math.min(0.16, Math.max(0.1, c * 1.2)), h });
}

/**
 * How the light goes from one page's colours to the next's: round the wheel. Mixed as red, green and blue, green and plum meet
 * in grey, and a ball of lightning would go out half way.
 */
const TURN = 2 * Math.PI;

/** `rgb` as lightness, colour and hue (OKLCH), three numbers for three. */
export function toWheel(rgb: ArrayLike<number>): Float32Array<ArrayBuffer> {
  const out = new Float32Array(rgb.length);
  for (let i = 0; i < rgb.length; i += 3) {
    const [r, g, b] = [0, 1, 2].map((k) => {
      const v = rgb[i + k]!;
      return v > 0.04045 ? ((v + 0.055) / 1.055) ** 2.4 : v / 12.92;
    }) as [number, number, number];
    const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
    const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
    const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
    const [x, y] = [
      1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
      0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
    ];
    out.set([0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s, Math.hypot(x, y), Math.atan2(y, x)], i);
  }
  return out;
}

/** The same the other way, into `out`. */
export function fromWheel(wheel: Float32Array, out: Float32Array): void {
  for (let i = 0; i < wheel.length; i += 3) {
    const [L, c, h] = [wheel[i]!, wheel[i + 1]!, wheel[i + 2]!];
    const [x, y] = [c * Math.cos(h), c * Math.sin(h)];
    const l = (L + 0.3963377774 * x + 0.2158037573 * y) ** 3;
    const m = (L - 0.1055613458 * x - 0.0638541728 * y) ** 3;
    const s = (L - 0.0894841775 * x - 1.291485548 * y) ** 3;
    [
      4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
      -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
      -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
    ].forEach((v, k) => {
      out[i + k] = Math.min(1, Math.max(0, v > 0.0031308 ? 1.055 * v ** (1 / 2.4) - 0.055 : 12.92 * v));
    });
  }
}

/** Turns the hues of `from` until each is the shorter way from its end in `to`; the far ones all go the way `lead` goes. */
export function together(from: Float32Array, to: Float32Array, lead: number): void {
  const way = (i: number) => {
    const by = (to[i + 2]! - from[i + 2]!) % TURN;
    return by > Math.PI ? by - TURN : by < -Math.PI ? by + TURN : by;
  };
  const side = Math.sign(way(lead));
  for (let i = 0; i < from.length; i += 3) {
    let by = way(i);
    if (Math.abs(by) > 1.8 && Math.sign(by) !== side) by += side * TURN;
    from[i + 2] = to[i + 2]! - by;
  }
}

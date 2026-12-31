/**
 * `Math.sin` and `Math.cos` as Rust's `libm` has them (fdlibm, © 1993 Sun Microsystems, freely distributable). V8's own
 * now differ from them in the last bit for one number in a hundred, which is nothing to a player and everything to a
 * comparison of states: a trace that imports this before all else is held to the rules and not to a rounding.
 */
const word = new DataView(new ArrayBuffer(8));
const exponent = (x: number) => (word.setFloat64(0, x), (word.getUint32(0) >>> 20) & 0x7ff);

function sine(x: number, y: number): number {
  const z = x * x;
  const w = z * z;
  const r =
    8.33333333332248946124e-3 +
    z * (-1.98412698298579493134e-4 + z * 2.75573137070700676789e-6) +
    z * w * (-2.50507602534068634195e-8 + z * 1.58969099521155010221e-10);
  const v = z * x;
  return x - (z * (0.5 * y - v * r) - y - v * -1.66666666666666324348e-1);
}

function cosine(x: number, y: number): number {
  const z = x * x;
  const w = z * z;
  const r =
    z * (4.16666666666666019037e-2 + z * (-1.38888888888741095749e-3 + z * 2.48015872894767294178e-5)) +
    w * w * (-2.75573143513906633035e-7 + z * (2.08757232129817482790e-9 + z * -1.13596475577881948265e-11));
  const hz = 0.5 * z;
  const one = 1 - hz;
  return one + (1 - one - hz + (z * r - x * y));
}

/** What is left of `x` after so many quarter turns, in two parts. */
function quarter(x: number): [n: number, y0: number, y1: number] {
  if (Math.abs(x) <= 0.7853981633974483) return [0, x, 0];
  const n = Math.round(x * 6.36619772367581382433e-1);
  let r = x - n * 1.57079632673412561417;
  let w = n * 6.07710050650619224932e-11;
  let y0 = r - w;
  if (exponent(x) - exponent(y0) > 16) {
    let t = r;
    w = n * 6.07710050630396597660e-11;
    r = t - w;
    w = n * 2.02226624879595063154e-21 - (t - r - w);
    y0 = r - w;
    if (exponent(x) - exponent(y0) > 49) {
      t = r;
      w = n * 2.02226624871116645580e-21;
      r = t - w;
      w = n * 8.47842766036889956997e-32 - (t - r - w);
      y0 = r - w;
    }
  }
  return [n & 3, y0, r - y0 - w];
}

Math.sin = (x) => {
  if (Math.abs(x) <= 0.7853981633974483) {
    if (Math.abs(x) < 2 ** -26) return x;
    const [z, v] = [x * x, x * x * x];
    const w = z * z;
    const r =
      8.33333333332248946124e-3 +
      z * (-1.98412698298579493134e-4 + z * 2.75573137070700676789e-6) +
      z * w * (-2.50507602534068634195e-8 + z * 1.58969099521155010221e-10);
    return x + v * (-1.66666666666666324348e-1 + z * r);
  }
  const [n, a, b] = quarter(x);
  return n === 0 ? sine(a, b) : n === 1 ? cosine(a, b) : n === 2 ? -sine(a, b) : -cosine(a, b);
};
Math.cos = (x) => {
  const [n, a, b] = quarter(x);
  return n === 0 ? cosine(a, b) : n === 1 ? -sine(a, b) : n === 2 ? -cosine(a, b) : sine(a, b);
};

export {};

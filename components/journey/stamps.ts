/** A stamp is drawn in a box of this size; its perforations are bites out of the edge. */
export const STAMP = { width: 100, height: 122 } as const;
const BITE = 2.5;

const n = (v: number) => +v.toFixed(1);

/** The torn edge, clockwise from the top left corner, one bite every eight units or so. */
export const STAMP_EDGE = (() => {
  const { width, height } = STAMP;
  const M = 2;
  const corners: Array<[number, number]> = [
    [M, M],
    [width - M, M],
    [width - M, height - M],
    [M, height - M],
  ];
  let d = `M${M} ${M}`;
  corners.forEach(([x, y], side) => {
    const [tx, ty] = corners[(side + 1) % 4]!;
    const length = Math.hypot(tx - x, ty - y);
    const [ux, uy] = [(tx - x) / length, (ty - y) / length];
    const bites = Math.round(length / 8);
    for (let i = 0; i < bites; i++) {
      const mid = ((i + 0.5) / bites) * length;
      d += `L${n(x + ux * (mid - BITE))} ${n(y + uy * (mid - BITE))}A${BITE} ${BITE} 0 0 0 ${n(x + ux * (mid + BITE))} ${n(y + uy * (mid + BITE))}`;
    }
    d += `L${tx} ${ty}`;
  });
  return `${d}Z`;
})();

/** A number from 0 to 1 out of a name, the same one every time, with `salt` to draw several. */
export function chance(name: string, salt: number): number {
  let h = 2166136261 ^ Math.imul(salt + 1, 0x9e3779b9);
  for (let i = 0; i < name.length; i++) h = Math.imul(h ^ name.charCodeAt(i), 16777619);
  h = Math.imul(h ^ (h >>> 15), 2246822507);
  return ((h ^ (h >>> 13)) >>> 0) / 4294967296;
}

const gcd = (a: number, b: number): number => (b ? gcd(b, a % b) : a);

/**
 * One turn of an engraver's lathe: a single line that swings `lobes` times while it goes round `turns` times, and so
 * laces over itself before it closes.
 */
export function lace(radius: number, swing: number, lobes: number, turns: number, turn = 0): string {
  const step = (Math.PI * turns) / lobes;
  const at = (i: number) => {
    const a = i * step + turn;
    const r = radius + (i % 2 ? -swing : swing);
    // The line runs square to the radius where it turns back, so one curve joins each pair of turns.
    const h = r * step * 0.38;
    return { x: r * Math.cos(a), y: r * Math.sin(a), hx: -h * Math.sin(a), hy: h * Math.cos(a) };
  };
  const first = at(0);
  let d = `M${n(first.x)} ${n(first.y)}`;
  for (let i = 0; i < lobes * 2; i++) {
    const [p, q] = [at(i), at(i + 1)];
    d += `C${n(p.x + p.hx)} ${n(p.y + p.hy)} ${n(q.x - q.hx)} ${n(q.y - q.hy)} ${n(q.x)} ${n(q.y)}`;
  }
  return `${d}Z`;
}

const cut = new Map<string, [outer: string, inner: string]>();

/** The rosette of one achievement. No two names give the same one, and a name always gives its own. */
export function rosette(id: string): [outer: string, inner: string] {
  const made = cut.get(id);
  if (made) return made;
  const pick = (salt: number, from: number, to: number) => from + Math.floor(chance(id, salt) * (to - from + 1));
  const coprime = (lobes: number, turns: number) => {
    let l = lobes;
    while (gcd(l, turns) !== 1) l++;
    return l;
  };
  const outerTurns = pick(1, 3, 7);
  const innerTurns = pick(2, 2, 5);
  const swing = 5 + chance(id, 3) * 6;
  const outer = lace(38 - swing, swing, coprime(pick(4, 19, 34), outerTurns), outerTurns);
  const room = 38 - 2 * swing;
  const inner = lace(room - 1 - (room - 18) / 2, Math.max(1.5, (room - 18) / 2), coprime(pick(5, 11, 23), innerTurns), innerTurns, chance(id, 6));
  const both: [string, string] = [outer, inner];
  cut.set(id, both);
  return both;
}

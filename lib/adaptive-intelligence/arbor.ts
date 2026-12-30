/**
 * A dendritic arbor grown from a seeded branching rule: the Careers page's neuron. The tips are given (they are where the
 * six terminals sit); the rule builds the tree that reaches them by halving the list of tips again and again, so every
 * branch point has two children and the tree is as deep as the tips need (three splits for six). Each edge is an S-curve
 * that leaves its parent and arrives at its child horizontally, and each carries a few short side twigs with their own
 * twigs, drawn from the same seed. The same seed gives the same drawing, on the server and in the browser.
 */
import { mulberry32 } from '@/lib/core/rng';

export interface ArborPath {
  d: string;
  /** Branching depth, 0 at the trunk: it drives the stroke width and when the path grows. */
  depth: number;
  /** Stroke width in viewBox units. */
  w: number;
  /** Twigs are decoration; edges lead to a terminal. */
  twig: boolean;
}

export interface Arbor {
  paths: ArborPath[];
  /** Soma outline as a closed path. */
  soma: string;
  /** Where each requested tip ended up (the same as the input, in order). */
  tips: [number, number][];
}

const r1 = (n: number) => Math.round(n * 10) / 10;

export function growArbor(
  seed: number,
  soma: { x: number; y: number; r: number },
  tips: readonly (readonly [number, number])[],
  reach = 0.92,
): Arbor {
  const rand = mulberry32(seed);
  const paths: ArborPath[] = [];
  const tipX = Math.min(...tips.map((t) => t[0]));
  const span = tipX - soma.x;
  const maxDepth = Math.ceil(Math.log2(tips.length));

  const twig = (x: number, y: number, ang: number, len: number, depth: number, w: number, level: number) => {
    const bend = (rand() - 0.5) * 0.9;
    const ex = x + Math.cos(ang) * len;
    const ey = y + Math.sin(ang) * len;
    const cx = x + Math.cos(ang + bend) * len * 0.6;
    const cy = y + Math.sin(ang + bend) * len * 0.6;
    paths.push({
      d: `M${r1(x)} ${r1(y)}Q${r1(cx)} ${r1(cy)} ${r1(ex)} ${r1(ey)}`,
      depth: depth + level + 1,
      w,
      twig: true,
    });
    if (level < 2 && len > 22) {
      const kids = 1 + (rand() < 0.55 ? 1 : 0);
      for (let k = 0; k < kids; k++) {
        const side = rand() < 0.5 ? -1 : 1;
        twig(
          ex,
          ey,
          ang + side * (0.35 + rand() * 0.6),
          len * (0.55 + rand() * 0.2),
          depth,
          Math.max(0.8, w * 0.7),
          level + 1,
        );
      }
    }
  };

  const build = (list: readonly (readonly [number, number])[], px: number, py: number, depth: number): void => {
    if (list.length === 1) {
      const [tx, ty] = list[0]!;
      edge(px, py, tx, ty, depth, true);
      return;
    }
    const mid = Math.ceil(list.length / 2);
    const meanY = list.reduce((s, t) => s + t[1], 0) / list.length;
    const nx = soma.x + span * reach * ((depth + 1) / (maxDepth + 0.6)) * 0.62 + (rand() - 0.5) * 14;
    const ny = meanY + (rand() - 0.5) * 26;
    edge(px, py, nx, ny, depth, false);
    build(list.slice(0, mid), nx, ny, depth + 1);
    build(list.slice(mid), nx, ny, depth + 1);
  };

  const edge = (x0: number, y0: number, x1: number, y1: number, depth: number, leaf: boolean) => {
    const dx = x1 - x0;
    const c0 = [x0 + dx * (0.5 + rand() * 0.12), y0 + (rand() - 0.5) * 10] as const;
    const c1 = [x1 - dx * (0.5 + rand() * 0.12), y1 + (rand() - 0.5) * 10] as const;
    const w = Math.max(1.6, 7.5 - depth * 1.9);
    paths.push({
      d: `M${r1(x0)} ${r1(y0)}C${r1(c0[0])} ${r1(c0[1])} ${r1(c1[0])} ${r1(c1[1])} ${r1(x1)} ${r1(y1)}`,
      depth,
      w,
      twig: false,
    });
    // side twigs along the edge, never at the very tip
    const n = leaf ? 2 : 3;
    for (let k = 0; k < n; k++) {
      const t = 0.2 + ((k + rand() * 0.6) / (n + 0.2)) * 0.62;
      const px = x0 + dx * t;
      const py = y0 + (y1 - y0) * (t * t * (3 - 2 * t));
      const side = k % 2 === 0 ? -1 : 1;
      twig(px, py, side * (0.5 + rand() * 0.7), (leaf ? 34 : 44) + rand() * 26, depth, Math.max(1, w * 0.55), 0);
    }
  };

  build(tips, soma.x + soma.r * 0.6, soma.y, 0);

  // A soma with a slightly uneven outline.
  const pts: [number, number][] = [];
  const n = 14;
  for (let k = 0; k < n; k++) {
    const a = (k / n) * Math.PI * 2;
    const rr = soma.r * (0.9 + rand() * 0.22);
    pts.push([soma.x + Math.cos(a) * rr, soma.y + Math.sin(a) * rr]);
  }
  const somaPath =
    pts
      .map((p, i) => {
        const q = pts[(i + 1) % n]!;
        const mx = (p[0] + q[0]) / 2;
        const my = (p[1] + q[1]) / 2;
        return i === 0 ? `M${r1(mx)} ${r1(my)}` : `Q${r1(p[0])} ${r1(p[1])} ${r1(mx)} ${r1(my)}`;
      })
      .join('') +
    `Q${r1(pts[0]![0])} ${r1(pts[0]![1])} ${r1((pts[0]![0] + pts[1]![0]) / 2)} ${r1((pts[0]![1] + pts[1]![1]) / 2)}Z`;

  return { paths, soma: somaPath, tips: tips.map((t) => [t[0], t[1]] as [number, number]) };
}

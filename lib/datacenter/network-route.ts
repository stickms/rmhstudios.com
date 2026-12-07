/**
 * Trip planning over the backbone matrix: the quickest way between two campuses, and the trunk lines of the diagram.
 *
 * The fifteen round-trip times in `network.ts` are the only input. A route is the path of least total round trip over
 * those pairs (Dijkstra on six nodes); it is usually the direct pair, and where relaying through a third campus is
 * quicker, that is the result and the page says so. The trunks are the minimum spanning tree of the same pairs: the
 * five shortest links that join all six campuses, which is what a transit diagram draws as its lines.
 */
import { rtt, rttPairs } from './network';

export interface Route {
  /** Campus codes from origin to destination, inclusive. */
  path: string[];
  /** Total round trip along the path, milliseconds. */
  ms: number;
  /** The direct pair's round trip, or `null` for a campus to itself. */
  direct: number | null;
  /** True when going through another campus beats the direct pair. */
  relayed: boolean;
}

function codes(): string[] {
  return [...new Set(rttPairs().flatMap((p) => [p.a, p.b]))].sort();
}

/** The quickest path between two campuses by summed round trip. */
export function bestRoute(from: string, to: string): Route {
  if (from === to) return { path: [from], ms: 0, direct: null, relayed: false };
  const nodes = codes();
  const dist = new Map(nodes.map((n) => [n, Infinity]));
  const prev = new Map<string, string>();
  const todo = new Set(nodes);
  dist.set(from, 0);
  while (todo.size) {
    let u = '';
    let best = Infinity;
    for (const n of todo) {
      const d = dist.get(n)!;
      if (d < best) {
        best = d;
        u = n;
      }
    }
    if (!u) break;
    todo.delete(u);
    for (const n of todo) {
      const w = rtt(u, n);
      if (w !== null && best + w < dist.get(n)!) {
        dist.set(n, best + w);
        prev.set(n, u);
      }
    }
  }
  const path = [to];
  while (path[0] !== from) {
    const p = prev.get(path[0]!);
    if (!p) return { path: [from, to], ms: rtt(from, to) ?? 0, direct: rtt(from, to), relayed: false };
    path.unshift(p);
  }
  const direct = rtt(from, to);
  return { path, ms: dist.get(to)!, direct, relayed: path.length > 2 };
}

/** The five trunk links (minimum spanning tree by round trip), shortest first. */
export function trunks(): { a: string; b: string; ms: number }[] {
  const parent = new Map(codes().map((c) => [c, c]));
  const root = (c: string): string => (parent.get(c) === c ? c : root(parent.get(c)!));
  const out: { a: string; b: string; ms: number }[] = [];
  for (const p of [...rttPairs()].sort((x, y) => x.ms - y.ms)) {
    const ra = root(p.a);
    const rb = root(p.b);
    if (ra === rb) continue;
    parent.set(ra, rb);
    out.push(p);
  }
  return out;
}

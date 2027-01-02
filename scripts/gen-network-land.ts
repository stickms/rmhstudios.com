/**
 * Generate `web-rs/crates/pages/company/src/brand_datacenter/land.txt`: the land outline under the Network page's transit diagram.
 *
 *   npm pack world-atlas@2 && tar xzf world-atlas-2.0.2.tgz           # in an empty scratch directory
 *   pnpm exec tsx scripts/gen-network-land.ts <scratch>/package/land-110m.json
 *
 * Reads Natural Earth's 1:110m land (public domain) as packaged by `world-atlas` (ISC), decodes the TopoJSON arcs,
 * projects them equirectangularly onto the same 1000 x 500 plate the campuses use (`plate()` in `network.ts`), drops
 * vertices closer than 1.6 units to the last kept one and writes one SVG path string. The result is a few tens of
 * kilobytes of text; the page paints it at a few percent ink, as a hint of where the stations are, not a map.
 * `public/rmh-datacenter/CREDITS.md` records the source.
 */
/* eslint-disable no-console -- CLI generator: stdout reports what it wrote */
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

interface Topology {
  transform: { scale: [number, number]; translate: [number, number] };
  arcs: number[][][];
  objects: {
    land: { type: string; geometries?: Geometry[]; arcs?: number[][][] };
  };
}
interface Geometry {
  type: string;
  arcs: number[][][];
}

const src = process.argv[2];
if (!src) throw new Error('usage: tsx scripts/gen-network-land.ts <path to land-110m.json>');
const topo = JSON.parse(readFileSync(src, 'utf8')) as Topology;
const { scale, translate } = topo.transform;

/** Decode one quantised, delta-encoded arc to lon/lat. */
function arc(i: number): [number, number][] {
  const raw = topo.arcs[i < 0 ? ~i : i]!;
  let x = 0;
  let y = 0;
  const pts = raw.map(([dx, dy]) => {
    x += dx!;
    y += dy!;
    return [x * scale[0] + translate[0], y * scale[1] + translate[1]] as [number, number];
  });
  return i < 0 ? pts.reverse() : pts;
}

const rings: [number, number][][] = [];
const land = topo.objects.land;
const polys: number[][][][] = [];
if (land.type === 'GeometryCollection')
  for (const g of land.geometries ?? [])
    polys.push(...(g.type === 'MultiPolygon' ? (g.arcs as unknown as number[][][][]) : [g.arcs]));
else polys.push(...((land.arcs as unknown as number[][][][]) ?? []));
for (const poly of polys) {
  for (const ringArcs of poly) {
    const pts: [number, number][] = [];
    for (const a of ringArcs as unknown as number[]) pts.push(...arc(a).slice(pts.length ? 1 : 0));
    rings.push(pts);
  }
}

const project = ([lon, lat]: [number, number]): [number, number] => [
  ((lon + 180) / 360) * 1000,
  ((90 - lat) / 180) * 500,
];
let d = '';
for (const ring of rings) {
  const kept: [number, number][] = [];
  for (const p of ring.map(project)) {
    const last = kept[kept.length - 1];
    if (!last || Math.hypot(p[0] - last[0], p[1] - last[1]) >= 1.6) kept.push(p);
  }
  // Antarctica's ring runs along the bottom edge and is not part of the picture.
  if (kept.length < 4 || kept.every((p) => p[1] > 390)) continue;
  d += `M${kept.map((p) => `${Math.round(p[0])} ${Math.round(p[1])}`).join('L')}Z`;
}

const LAND = 'web-rs/crates/pages/company/src/brand_datacenter/land.txt';
writeFileSync(join(dirname(fileURLToPath(import.meta.url)), '..', LAND), d);
console.log(`wrote ${LAND} (${(d.length / 1024).toFixed(1)} KB, ${rings.length} rings)`);

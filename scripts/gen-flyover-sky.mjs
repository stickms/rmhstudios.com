// Writes the flyover's sky tiles, public/flyover/sky-far.svg and sky-near.svg, and the gate plane,
// public/flyover/gate-plane.webp (docs/flyover.md): a constellation of
// nodes and lines, like the networks on shopify.com/editions, that components/flyover/flyover.css repeats behind a
// flying page's column. Deterministic (FNV-1a from a seed), so a rerun writes the same bytes. The ink is one neutral
// grey with its own opacity, because a background image cannot read the theme's colours; it reads on Day and Night.
//
//   node scripts/gen-flyover-sky.mjs
import { writeFileSync } from 'node:fs';
import sharp from 'sharp';

const INK = '#8b919a';

function hash(text) {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return h >>> 0;
}
const unit = (seed) => (hash(seed) % 10000) / 10000;

/** A jittered grid of nodes, each tied to one or two nearest neighbours, and a few hubs that throw long spokes. */
function tile(seed, w, h, cols, rows, hubCount) {
  const pts = [];
  const cw = w / cols;
  const rh = h / rows;
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const k = `${seed}:${r}:${c}`;
      pts.push([
        Math.round(c * cw + cw * (0.15 + 0.7 * unit(`${k}x`))),
        Math.round(r * rh + rh * (0.15 + 0.7 * unit(`${k}y`))),
      ]);
    }
  }
  const d2 = (a, b) => (a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2;
  const seen = new Set();
  const segs = [];
  const tie = (i, j) => {
    const key = i < j ? `${i}-${j}` : `${j}-${i}`;
    if (i === j || seen.has(key)) return;
    seen.add(key);
    segs.push(`M${pts[i][0]} ${pts[i][1]}L${pts[j][0]} ${pts[j][1]}`);
  };
  const nearest = (i) =>
    pts
      .map((q, j) => [j, d2(pts[i], q)])
      .filter(([j]) => j !== i)
      .sort((a, b) => a[1] - b[1]);
  pts.forEach((_, i) => {
    const near = nearest(i);
    tie(i, near[0][0]);
    if (unit(`${seed}:tie:${i}`) > 0.35) tie(i, near[1][0]);
  });
  const hubs = [];
  for (let n = 0; hubs.length < hubCount && n < 50; n++) {
    const i = hash(`${seed}:hub:${n}`) % pts.length;
    if (!hubs.includes(i)) hubs.push(i);
  }
  for (const i of hubs) for (const [j] of nearest(i).slice(0, 8)) tie(i, j);
  return { pts, segs, hubs };
}

function svg({ pts, segs, hubs }, w, h, { line, node, hub, dot, hubSize }) {
  const sq = ([x, y], s) => `M${x - s / 2} ${y - s / 2}h${s}v${s}h-${s}z`;
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">` +
    `<path d="${segs.join('')}" fill="none" stroke="${INK}" stroke-opacity="${line}"/>` +
    `<path d="${pts.filter((_, i) => !hubs.includes(i)).map((p) => sq(p, dot)).join('')}" fill="${INK}" fill-opacity="${node}"/>` +
    `<path d="${hubs.map((i) => sq(pts[i], hubSize)).join('')}" fill="${INK}" fill-opacity="${hub}"/>` +
    `</svg>\n`
  );
}

const out = new URL('../public/flyover/', import.meta.url);
writeFileSync(
  new URL('sky-far.svg', out),
  svg(tile('far', 600, 840, 6, 8, 3), 600, 840, { line: 0.22, node: 0.5, hub: 0.6, dot: 2, hubSize: 5 }),
);
writeFileSync(
  new URL('sky-near.svg', out),
  svg(tile('near', 1000, 1400, 4, 5, 2), 1000, 1400, { line: 0.5, node: 0.85, hub: 1, dot: 3, hubSize: 8 }),
);

// The gate plane: one constellation of its own over 2000 x 1500 (denser than the tiles, and not a repeat), as a
// transparent bitmap. A gate scales its planes as they rush toward the reader; an <img> is composited as a texture the
// GPU scales, where an SVG background would be rasterized again at every scale (the gates cost a 33 ms scroll frame
// that way).
const plane = svg(tile('gate', 2000, 1500, 11, 8, 7), 2000, 1500, { line: 0.5, node: 0.9, hub: 1, dot: 4, hubSize: 10 });
await sharp(Buffer.from(plane))
  .webp({ quality: 82, alphaQuality: 90, effort: 6 })
  .toFile(new URL('gate-plane.webp', out).pathname);

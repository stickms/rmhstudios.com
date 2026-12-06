#!/usr/bin/env node
/**
 * Generates MJify's library card, banner, logo and icon: the owner-supplied portrait drawn as a Voronoi mosaic that
 * resolves out of scattered cells (the left 40 % of the picture shows the same cells displaced, so the face comes
 * together left to right, as the app's morph does), on the site's dark ground.
 *
 *   public/images/games/mjify.webp          card    1600×2400 (2:3), opaque
 *   public/images/games/banners/mjify.webp  banner  3840×1280 (3:1), opaque
 *   public/images/games/logos/mjify.webp    logo    1024×220, transparent
 *   public/images/games/icons/mjify.webp    icon    1024×1024, opaque
 *
 * Everything is original artwork drawn here. The wordmark is stroked vector paths rather than a font, so the output
 * does not depend on which fonts the machine has. Deterministic: seeded PRNG, no clock, no network. sharp only.
 * See docs/game-art-credits.md.
 *
 *   node scripts/game-art/mjify.mjs                 # all four, into public/
 *   node scripts/game-art/mjify.mjs --only icon     # a subset
 *   node scripts/game-art/mjify.mjs --preview <dir> # also write PNG previews there
 *
 * Then regenerate the image variants: `pnpm images:variants`.
 */
import { mkdirSync, statSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';

const HERE = dirname(fileURLToPath(import.meta.url));
const ROOT = resolve(HERE, '..', '..');
const OUT = join(ROOT, 'public', 'images', 'games');
const PORTRAIT = join(ROOT, 'features', 'mjify', 'assets', 'marlonjack-128.png');

const GROUND = { r: 0x0c, g: 0x0f, b: 0x13 };
const GROUND_HEX = '#0c0f13';
const INK = '#e8edf2';

const GRID = 48;
const JITTER = 0.35; // cells, either way
const SCATTER_SPAN = 0.4; // share of the width where cells start displaced
const SCATTER_MAX = 6; // cells, at the far left edge
const SEED = 7;
// The mosaic is drawn at twice the output size and Lanczos-reduced, so cell edges are not stair-stepped.
const SUPERSAMPLE = 2;

/** mulberry32. A plain script cannot import the TypeScript copy in lib/core/rng. */
function prng(seed) {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** The portrait flattened onto the ground (its background is transparent), as raw RGB. */
async function loadPortrait() {
  const { data, info } = await sharp(PORTRAIT)
    .flatten({ background: GROUND })
    .removeAlpha()
    .raw()
    .toBuffer({ resolveWithObject: true });
  return { data, w: info.width, h: info.height };
}

/** Bilinear colour of the portrait at (u, v) in the unit square. */
function sample(p, u, v) {
  const x = Math.min(p.w - 1, Math.max(0, u * p.w - 0.5));
  const y = Math.min(p.h - 1, Math.max(0, v * p.h - 0.5));
  const x0 = Math.floor(x);
  const y0 = Math.floor(y);
  const x1 = Math.min(p.w - 1, x0 + 1);
  const y1 = Math.min(p.h - 1, y0 + 1);
  const fx = x - x0;
  const fy = y - y0;
  const out = [0, 0, 0];
  for (let c = 0; c < 3; c++) {
    const a = p.data[(y0 * p.w + x0) * 3 + c] * (1 - fx) + p.data[(y0 * p.w + x1) * 3 + c] * fx;
    const b = p.data[(y1 * p.w + x0) * 3 + c] * (1 - fx) + p.data[(y1 * p.w + x1) * 3 + c] * fx;
    out[c] = a * (1 - fy) + b * fy;
  }
  return out;
}

/**
 * The portrait's background is opaque black, which would show as a box on the ground. Mapping black to the ground
 * colour and white to itself keeps the picture seamless and the face's own tones in order.
 */
function lift(rgb) {
  const g = [GROUND.r, GROUND.g, GROUND.b];
  return rgb.map((v, c) => g[c] + (v * (255 - g[c])) / 255);
}

/** GRID×GRID seeds on a jittered grid, each carrying the portrait colour at its home and sitting displaced. */
function makeSeeds(portrait) {
  const rand = prng(SEED);
  const seeds = [];
  for (let j = 0; j < GRID; j++) {
    for (let i = 0; i < GRID; i++) {
      const hx = (i + 0.5 + (rand() * 2 - 1) * JITTER) / GRID;
      const hy = (j + 0.5 + (rand() * 2 - 1) * JITTER) / GRID;
      const angle = rand() * Math.PI * 2;
      const mag = rand();
      const pull = Math.max(0, 1 - hx / SCATTER_SPAN);
      const d = (SCATTER_MAX / GRID) * pull * mag;
      seeds.push({
        x: hx + Math.cos(angle) * d,
        y: hy + Math.sin(angle) * d,
        color: lift(sample(portrait, hx, hy)),
      });
    }
  }
  return seeds;
}

/** A size×size RGB mosaic of the seeds' Voronoi cells, found through a bucket grid over the displaced seeds. */
function renderMosaic(seeds, size) {
  const margin = (SCATTER_MAX + 1) / GRID;
  const lo = -margin;
  const span = 1 + 2 * margin;
  const cell = 1 / GRID;
  const n = Math.ceil(span / cell);
  const buckets = Array.from({ length: n * n }, () => []);
  for (const s of seeds) {
    const bx = Math.min(n - 1, Math.max(0, Math.floor((s.x - lo) / cell)));
    const by = Math.min(n - 1, Math.max(0, Math.floor((s.y - lo) / cell)));
    buckets[by * n + bx].push(s);
  }
  const out = Buffer.alloc(size * size * 3);
  for (let py = 0; py < size; py++) {
    const y = (py + 0.5) / size;
    const by = Math.floor((y - lo) / cell);
    for (let px = 0; px < size; px++) {
      const x = (px + 0.5) / size;
      const bx = Math.floor((x - lo) / cell);
      let best = null;
      let bestD = Infinity;
      for (let r = 0; r < n; r++) {
        // Anything in ring r+1 or further is at least r cells away.
        if (best && Math.sqrt(bestD) <= r * cell) break;
        for (let gy = by - r; gy <= by + r; gy++) {
          if (gy < 0 || gy >= n) continue;
          const edgeRow = gy === by - r || gy === by + r;
          for (let gx = bx - r; gx <= bx + r; gx += edgeRow ? 1 : 2 * r || 1) {
            if (gx < 0 || gx >= n) continue;
            for (const s of buckets[gy * n + gx]) {
              const dx = s.x - x;
              const dy = s.y - y;
              const d = dx * dx + dy * dy;
              if (d < bestD) {
                bestD = d;
                best = s;
              }
            }
          }
        }
      }
      const o = (py * size + px) * 3;
      out[o] = best.color[0];
      out[o + 1] = best.color[1];
      out[o + 2] = best.color[2];
    }
  }
  return out;
}

/** The mosaic as a size×size sharp image. */
async function mosaic(seeds, size) {
  const big = size * SUPERSAMPLE;
  return sharp(renderMosaic(seeds, big), { raw: { width: big, height: big, channels: 3 } }).resize(size, size, {
    kernel: 'lanczos3',
  });
}

// Wordmark geometry: stroked paths in a box 100 units tall to the baseline (x-height 38..100, descender to 125).
const STROKE = 17;
const LETTERS = [
  { x: 0, d: 'M0 100V0L45 62L90 0V100' }, // M
  { x: 118, d: 'M55 0V68Q55 100 27 100Q0 100 0 72' }, // J
  { x: 200, d: 'M0 38V100', dot: [0, 6] }, // i
  { x: 228, d: 'M20 100V26Q20 2 48 2M0 38H46' }, // f
  { x: 304, d: 'M0 38L34 98M62 38L24 125' }, // y
];
const WORD_W = 304 + 62 + STROKE; // 383
const WORD_H = 125 + STROKE; // 142, top of the M's stroke at -STROKE/2

/** The wordmark scaled so the M is `capHeight` tall, its left edge at x and its cap line at y. */
function wordmark(x, y, capHeight, color = INK) {
  const k = capHeight / 100;
  const body = LETTERS.map(
    (l) =>
      `<g transform="translate(${l.x} 0)"><path d="${l.d}"/>${l.dot ? `<circle cx="${l.dot[0]}" cy="${l.dot[1]}" r="${STROKE * 0.75}" fill="${color}" stroke="none"/>` : ''}</g>`,
  ).join('');
  return `<g transform="translate(${x + (STROKE / 2) * k} ${y + (STROKE / 2) * k}) scale(${k})" fill="none" stroke="${color}" stroke-width="${STROKE}" stroke-linecap="round" stroke-linejoin="round">${body}</g>`;
}

/** Width the wordmark takes at this cap height, stroke included. */
const wordWidth = (capHeight) => (WORD_W * capHeight) / 100;

function svgBuffer(w, h, inner, ground) {
  const bg = ground ? `<rect width="${w}" height="${h}" fill="${GROUND_HEX}"/>` : '';
  return Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${w} ${h}">${bg}${inner}</svg>`,
  );
}

async function over(w, h, layers, ground = true) {
  const base = sharp({
    create: { width: w, height: h, channels: 4, background: ground ? { ...GROUND, alpha: 1 } : { r: 0, g: 0, b: 0, alpha: 0 } },
  });
  return base.composite(layers);
}

async function card(seeds) {
  const W = 1600;
  const H = 2400;
  const m = await (await mosaic(seeds, W)).png().toBuffer();
  const cap = 230;
  const wordX = Math.round((W - wordWidth(cap)) / 2);
  const mark = svgBuffer(W, H, wordmark(wordX, 1960, cap), false);
  return over(W, H, [
    { input: m, left: 0, top: 260 },
    { input: mark, left: 0, top: 0 },
  ]);
}

async function banner(seeds) {
  const W = 3840;
  const H = 1280;
  const m = await (await mosaic(seeds, H)).png().toBuffer();
  const cap = 250;
  const mark = svgBuffer(W, H, wordmark(260, H - 260 - cap * 1.25, cap), false);
  return over(W, H, [
    { input: m, left: W - H - 180, top: 0 },
    { input: mark, left: 0, top: 0 },
  ]);
}

async function logo() {
  const W = 1024;
  const H = 220;
  const cap = 110;
  // The y descends 25 units below the baseline: centre the whole ink box, not the cap line.
  const inkH = (WORD_H * cap) / 100;
  const mark = svgBuffer(W, H, wordmark((W - wordWidth(cap)) / 2, (H - inkH) / 2, cap), false);
  return over(W, H, [{ input: mark, left: 0, top: 0 }], false);
}

async function icon(seeds) {
  const S = 1024;
  return sharp(await (await mosaic(seeds, S)).png().toBuffer());
}

const PIECES = {
  card: { make: card, out: 'mjify.webp', q: 84, alpha: false },
  banner: { make: banner, out: 'banners/mjify.webp', q: 84, alpha: false },
  logo: { make: logo, out: 'logos/mjify.webp', q: 90, alpha: true },
  icon: { make: icon, out: 'icons/mjify.webp', q: 86, alpha: false },
};

function arg(name) {
  const i = process.argv.indexOf(name);
  return i >= 0 ? process.argv[i + 1] : undefined;
}

async function main() {
  const only = arg('--only')?.split(',') ?? Object.keys(PIECES);
  const preview = arg('--preview');
  if (preview) mkdirSync(preview, { recursive: true });
  const seeds = makeSeeds(await loadPortrait());
  for (const key of only) {
    const p = PIECES[key];
    if (!p) throw new Error(`unknown piece: ${key}`);
    let img = await p.make(seeds);
    img = p.alpha ? img : img.flatten({ background: GROUND });
    const png = await img.png().toBuffer();
    const meta = await sharp(png).metadata();
    if (preview) await sharp(png).toFile(join(preview, `${key}.png`));
    const out = join(OUT, p.out);
    mkdirSync(dirname(out), { recursive: true });
    await sharp(png).webp({ quality: p.q, ...(p.alpha ? { alphaQuality: 100 } : {}) }).toFile(out);
    process.stdout.write(`${p.out}  ${meta.width}×${meta.height}  ${(statSync(out).size / 1024).toFixed(0)} KB\n`);
  }
}

main().catch((err) => {
  console.error(err);
  process.exit(1);
});

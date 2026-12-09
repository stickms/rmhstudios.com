/**
 * One recipe for every found picture of RMH Cars (docs/superpowers/specs/2026-12-07-cars-site-scheme.md, 2.7).
 * Replaces gen-rmh-cars-door-plates.mjs and gen-rmh-cars-ride-cards.mjs. Rows for every file are in
 * public/images/rmh-cars/CREDITS.md.
 *
 *   1. crop to the subject
 *   2. greyscale, levels stretched 2-98%
 *   3. map through the three-stop albumen ramp: #1a0f0a shadow, #7a5a3c mid, #ebdfc4 highlight (the site's buff)
 *   4. no grain, no vignette, no glow: the Index lantern is a live CSS light over the uniform picture
 *   5. WebP
 *
 * Outputs: door-<slug>.webp (the Index doors, 486 high, sources fetched from the Library of Congress into
 * $TMPDIR/rmhc-doors), ancestor-<slug>.webp (the model pages and heritage, re-toned in place from the committed
 * drawing; the tone map is monotone, so a second run changes almost nothing) and ride-<slug>.webp (the ride app
 * class cards, 360x216, cut from the ancestor).
 *
 * Run: node scripts/gen-rmh-cars-pictures.mjs [doors|rides|ancestors ...]
 */
import sharp from 'sharp';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const out = path.resolve('public/images/rmh-cars');
const P = 'https://tile.loc.gov/storage-services/service/pnp/';
const cache = path.join(process.env.TMPDIR || os.tmpdir(), 'rmhc-doors');
fs.mkdirSync(cache, { recursive: true });

const hex = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const RAMP = ['#1a0f0a', '#7a5a3c', '#ebdfc4'].map(hex);

/** Greyscale input (one byte a pixel) to the albumen ramp (RGB). */
function albumen(grey, n) {
  const rgb = Buffer.alloc(n * 3);
  for (let i = 0; i < n; i++) {
    const k = grey[i] / 255;
    const [a, b, u] = k < 0.5 ? [RAMP[0], RAMP[1], k * 2] : [RAMP[1], RAMP[2], (k - 0.5) * 2];
    for (let c = 0; c < 3; c++) rgb[i * 3 + c] = Math.round(a[c] + (b[c] - a[c]) * u);
  }
  return rgb;
}

async function tone(input, region, w, h, file, quality) {
  let img = sharp(input);
  if (region) {
    const meta = await sharp(input).metadata();
    const [l, t, rw, rh] = region;
    img = img.extract({ left: Math.round(meta.width * l), top: Math.round(meta.height * t), width: Math.round(meta.width * rw), height: Math.round(meta.height * rh) });
  }
  const { data, info } = await img
    .resize(w, h, { fit: 'cover', kernel: 'lanczos3' })
    .greyscale()
    .normalise({ lower: 2, upper: 98 })
    .raw()
    .toBuffer({ resolveWithObject: true });
  await sharp(albumen(data, info.width * info.height), { raw: { width: info.width, height: info.height, channels: 3 } })
    .webp({ quality, effort: 6 })
    .toFile(path.join(out, file));
}

const H = 486;
// slug: Library of Congress source, crop [left, top, width, height] as fractions, door aspect
const doors = {
  x: { src: 'cph/3b20000/3b24000/3b24100/3b24122r.jpg', crop: [0.03, 0.17, 0.94, 0.72], aspect: 1.69 },
  comfort: { src: 'highsm/69900/69901v.jpg', crop: [0.05, 0.14, 0.92, 0.78], aspect: 1.8 },
  black: { src: 'cph/3a20000/3a20000/3a20500/3a20584v.jpg', crop: [0.0, 0.17, 0.95, 0.66], aspect: 1.89 },
  green: { src: 'ds/08100/08198v.jpg', crop: [0.3, 0.38, 0.6, 0.45], aspect: 1.72 },
  xl: { src: 'cph/3c20000/3c20000/3c20000/3c20099v.jpg', crop: [0.13, 0.36, 0.375, 0.26], aspect: 1.92 },
  bike: { src: 'ppem/00400/00456v.jpg', crop: [0.05, 0.05, 0.56, 0.9], aspect: 0.95 },
  heli: { src: 'cph/3a30000/3a36000/3a36300/3a36314r.jpg', crop: [0.0, 0.07, 0.96, 0.535], aspect: 2.29 },
};
// slug: crop of the ancestor picture, as fractions, chosen so the vehicle fills the 360x216 class card
const cards = {
  x: [0.0, 0.17, 1.0, 0.74],
  comfort: [0.04, 0.12, 0.92, 0.78],
  black: [0.04, 0.1, 0.92, 0.8],
  green: [0.0, 0.08, 1.0, 0.84],
  xl: [0.04, 0.12, 0.92, 0.78],
  bike: [0.02, 0.3, 0.55, 0.45],
  heli: [0.2, 0.2, 0.6, 0.31],
};

const want = new Set(process.argv.slice(2));
const run = (k) => want.size === 0 || want.has(k);

if (run('doors')) {
  for (const [slug, p] of Object.entries(doors)) {
    const f = path.join(cache, `${slug}.jpg`);
    if (!fs.existsSync(f)) {
      const res = await fetch(P + p.src);
      if (!res.ok) throw new Error(`${p.src}: HTTP ${res.status}`);
      fs.writeFileSync(f, Buffer.from(await res.arrayBuffer()));
    }
    await tone(f, p.crop, Math.round(H * p.aspect), H, `door-${slug}.webp`, 78);
  }
}
if (run('rides')) {
  // cut from the ancestors BEFORE they are re-toned in the same run, so a full run is stable
  for (const [slug, region] of Object.entries(cards)) await tone(path.join(out, `ancestor-${slug}.webp`), region, 360, 216, `ride-${slug}.webp`, 72);
}
if (run('ancestors')) {
  for (const slug of Object.keys(cards)) {
    const f = path.join(out, `ancestor-${slug}.webp`);
    const buf = fs.readFileSync(f);
    const meta = await sharp(buf).metadata();
    await tone(buf, null, meta.width, meta.height, `ancestor-${slug}.webp`, 80);
  }
}

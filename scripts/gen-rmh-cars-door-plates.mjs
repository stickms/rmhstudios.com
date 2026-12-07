/**
 * Recipe for public/images/rmh-cars/door-*.webp, the photograph behind each coach-house door on the RMH Cars front
 * page. Each is a Library of Congress "no known restrictions" photograph of the real kind of vehicle (rows in
 * public/images/rmh-cars/CREDITS.md), cropped to the door's aspect, taken to greyscale, stretched to full range and
 * mapped onto a three-colour livery ramp (shadow, body, highlight), then lit like a yard at night: a lamp-glow from the
 * top, a vignette, and film grain. Nothing is painted; every pixel is the photograph's.
 *
 * Run: node scripts/gen-rmh-cars-door-plates.mjs   (downloads the sources into $TMPDIR/rmhc-doors on first run)
 */
import sharp from 'sharp';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';

const P = 'https://tile.loc.gov/storage-services/service/pnp/';
const out = path.resolve('public/images/rmh-cars');
const cache = path.join(process.env.TMPDIR || os.tmpdir(), 'rmhc-doors');
fs.mkdirSync(cache, { recursive: true });

const hex = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const H = 486; // door height at 2.4x of the 203px room
// slug: source, crop [left, top, width, height] as fractions of the source, door aspect, ramp [shadow, body, highlight]
const plates = {
  x: { src: 'cph/3b20000/3b24000/3b24100/3b24122r.jpg', crop: [0.03, 0.17, 0.94, 0.72], aspect: 1.69, ramp: ['#1a0807', '#b23a2b', '#f2d9a8'] },
  comfort: { src: 'highsm/69900/69901v.jpg', crop: [0.05, 0.14, 0.92, 0.78], aspect: 1.8, ramp: ['#160610', '#93335b', '#efd2c0'] },
  black: { src: 'cph/3a20000/3a20000/3a20500/3a20584v.jpg', crop: [0.0, 0.17, 0.95, 0.66], aspect: 1.89, ramp: ['#0d0b09', '#8a7f69', '#f0e6cc'] },
  green: { src: 'ds/08100/08198v.jpg', crop: [0.3, 0.38, 0.6, 0.45], aspect: 1.72, ramp: ['#06150e', '#2f7d58', '#dfe9c3'] },
  xl: { src: 'cph/3c20000/3c20000/3c20000/3c20099v.jpg', crop: [0.13, 0.36, 0.375, 0.26], aspect: 1.92, ramp: ['#060d1c', '#3a5ea8', '#dbe3ef'] },
  bike: { src: 'ppem/00400/00456v.jpg', crop: [0.05, 0.05, 0.56, 0.9], aspect: 0.95, ramp: ['#1c1404', '#c0902a', '#f6e7b0'] },
  heli: { src: 'cph/3a30000/3a36000/3a36300/3a36314r.jpg', crop: [0.0, 0.07, 0.96, 0.535], aspect: 2.29, ramp: ['#0a1118', '#4f7a97', '#dbe6ec'] },
};

async function source(slug, rel) {
  const f = path.join(cache, `${slug}.jpg`);
  if (!fs.existsSync(f)) {
    const res = await fetch(P + rel);
    if (!res.ok) throw new Error(`${rel}: HTTP ${res.status}`);
    fs.writeFileSync(f, Buffer.from(await res.arrayBuffer()));
  }
  return f;
}

// seeded noise so the output is reproducible
function grain(w, h, seed) {
  let s = seed >>> 0;
  const b = Buffer.alloc(w * h);
  for (let i = 0; i < b.length; i++) {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    const a = (s >>> 8) & 255;
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0;
    b[i] = Math.round(128 + (((a + ((s >>> 8) & 255)) / 2 - 128) * 0.6));
  }
  return b;
}

let seed = 7;
for (const [slug, p] of Object.entries(plates)) {
  const file = await source(slug, p.src);
  const meta = await sharp(file).metadata();
  const W = Math.round(H * p.aspect);
  const [l, t, w, h] = p.crop;
  const { data } = await sharp(file)
    .extract({ left: Math.round(meta.width * l), top: Math.round(meta.height * t), width: Math.round(meta.width * w), height: Math.round(meta.height * h) })
    .resize(W, H, { fit: 'cover', kernel: 'lanczos3' })
    .greyscale()
    .normalise({ lower: 2, upper: 98 })
    .gamma(1.15)
    .raw()
    .toBuffer({ resolveWithObject: true });
  const [sh, mid, hi] = p.ramp.map(hex);
  const rgb = Buffer.alloc(W * H * 3);
  for (let i = 0; i < W * H; i++) {
    const k = data[i] / 255;
    // two-segment ramp: shadow -> body at 0.5, body -> highlight above
    const [a, b, u] = k < 0.5 ? [sh, mid, k * 2] : [mid, hi, (k - 0.5) * 2];
    for (let c = 0; c < 3; c++) rgb[i * 3 + c] = Math.round(a[c] + (b[c] - a[c]) * u);
  }
  const light = Buffer.from(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}"><defs>
      <radialGradient id="v" cx="50%" cy="46%" r="72%"><stop offset="55%" stop-color="#000" stop-opacity="0"/><stop offset="100%" stop-color="#000" stop-opacity="0.78"/></radialGradient>
      <radialGradient id="g" cx="50%" cy="-8%" r="95%"><stop offset="0%" stop-color="#ffc467" stop-opacity="0.55"/><stop offset="70%" stop-color="#ffc467" stop-opacity="0"/></radialGradient>
    </defs><rect width="100%" height="100%" fill="url(#g)"/><rect width="100%" height="100%" fill="url(#v)"/></svg>`,
  );
  const noise = await sharp(grain(W, H, (seed += 31)), { raw: { width: W, height: H, channels: 1 } }).png().toBuffer();
  await sharp(rgb, { raw: { width: W, height: H, channels: 3 } })
    .composite([
      { input: light, blend: 'over' },
      { input: noise, blend: 'soft-light' },
    ])
    .webp({ quality: 48, effort: 6 })
    .toFile(path.join(out, `door-${slug}.webp`));
}

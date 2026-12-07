/**
 * Re-grade the RMH Datacenter tour pictures to the site's one recipe: graphite duotone (docs/superpowers/specs/
 * 2026-12-07-datacenter-site-scheme.md section 6). The eight `tour-*.webp` were first made as four-to-five tone
 * screen-prints mapped from ink #0e0f10 to concrete #c9cbc9; this reads the tone back (the old ends map to 0 and 1) and
 * maps it to the graphite ground #101214 and a warm white #f3efe6, black point 4%, white point 96%, WebP q50 (a 120 KB first-screen budget; the tones are few, so it holds).
 *
 *   node scripts/regrade-datacenter-pictures.mjs      (run once: it expects the old ink-to-concrete ramp)
 */
import sharp from 'sharp';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const DIR = 'public/rmh-datacenter';
const OLD_LO = [0x0e, 0x0f, 0x10];
const OLD_HI = [0xc9, 0xcb, 0xc9];
const LO = [0x10, 0x12, 0x14];
const HI = [0xf3, 0xef, 0xe6];
const names = ['hall', 'cage', 'meetme', 'lobby', 'mantrap', 'electrical', 'plant', 'noc'];

const lum = (r, g, b) => 0.2126 * r + 0.7152 * g + 0.0722 * b;
const lo = lum(...OLD_LO);
const hi = lum(...OLD_HI);

for (const n of names) {
  const file = join(DIR, `tour-${n}.webp`);
  const { data, info } = await sharp(readFileSync(file)).removeAlpha().raw().toBuffer({ resolveWithObject: true });
  const px = info.width * info.height;
  const out = Buffer.alloc(px * 3);
  for (let i = 0; i < px; i++) {
    let t = (lum(data[i * 3], data[i * 3 + 1], data[i * 3 + 2]) - lo) / (hi - lo);
    t = Math.min(1, Math.max(0, (t - 0.04) / 0.92));
    for (let c = 0; c < 3; c++) out[i * 3 + c] = Math.round(LO[c] + (HI[c] - LO[c]) * t);
  }
  const buf = await sharp(out, { raw: { width: info.width, height: info.height, channels: 3 } })
    .webp({ quality: 50, effort: 6 })
    .toBuffer();
  writeFileSync(file, buf);
  console.log(n, info.width, info.height, buf.length);
}

/**
 * Grade the RMH Datacenter tour pictures to the site's one recipe: graphite duotone, from the photographs themselves
 * (docs/superpowers/specs/2026-12-07-datacenter-site-scheme.md section 2.6). No posterising and no dithering: the tone
 * is the photograph's own luminance, stretched between its 4th and 96th percentile (the black and white points), then
 * mapped to the graphite ground #101214 at the dark end and a warm white #f3efe6 at the light end. Each file is a
 * crop at 8:5, exported at 1440 x 900 (twice the 717px slot at 1280) as WebP q70.
 *
 * It needs the eight source files (named in public/rmh-datacenter/CREDITS.md) in one folder, as `<name>.jpg` or
 * `<name>.tif`:
 *
 *   node scripts/regrade-datacenter-pictures.mjs <folder-with-sources>
 *
 * Crops are fractions of the source frame: [left, top, width] (height follows from 8:5).
 */
import sharp from 'sharp';
import { writeFileSync, existsSync } from 'node:fs';
import { join } from 'node:path';

const SRC = process.argv[2];
if (!SRC) throw new Error('usage: node scripts/regrade-datacenter-pictures.mjs <folder-with-sources>');
const DIR = 'public/rmh-datacenter';
const LO = [0x10, 0x12, 0x14];
const HI = [0xf3, 0xef, 0xe6];
const QUALITY = 70;
const crops = {
  hall: [0, 0.02, 1],
  cage: [0, 0.03, 1],
  meetme: [0, 0.03, 1],
  lobby: [0, 0.135, 1],
  mantrap: [0.05, 0.2, 0.6],
  electrical: [0.045, 0.09, 0.91],
  plant: [0.36, 0.17, 0.64],
  noc: [0.09, 0.15, 0.83],
};

for (const [n, [l, t, w]] of Object.entries(crops)) {
  const f = ['jpg', 'tif'].map((e) => join(SRC, `${n}.${e}`)).find(existsSync);
  const meta = await sharp(f, { limitInputPixels: false }).metadata();
  const cw = Math.round(meta.width * w);
  const ch = Math.round((cw * 5) / 8);
  const { data, info } = await sharp(f, { limitInputPixels: false })
    .rotate()
    .extract({ left: Math.round(meta.width * l), top: Math.round(meta.height * t), width: cw, height: Math.min(ch, meta.height - Math.round(meta.height * t)) })
    .resize(1440, 900, { fit: 'cover' })
    .greyscale()
    .raw()
    .toBuffer({ resolveWithObject: true });
  const px = info.width * info.height;
  const hist = new Uint32Array(256);
  for (let i = 0; i < px; i++) hist[data[i * info.channels]]++;
  const at = (p) => {
    let acc = 0;
    for (let v = 0; v < 256; v++) if ((acc += hist[v]) >= px * p) return v;
    return 255;
  };
  const b = at(0.04);
  const wp = Math.max(b + 1, at(0.96));
  const out = Buffer.alloc(px * 3);
  for (let i = 0; i < px; i++) {
    const t01 = Math.min(1, Math.max(0, (data[i * info.channels] - b) / (wp - b)));
    for (let c = 0; c < 3; c++) out[i * 3 + c] = Math.round(LO[c] + (HI[c] - LO[c]) * t01);
  }
  const buf = await sharp(out, { raw: { width: info.width, height: info.height, channels: 3 } })
    .webp({ quality: QUALITY, effort: 6 })
    .toBuffer();
  writeFileSync(join(DIR, `tour-${n}.webp`), buf);
  console.log(n, `${info.width}x${info.height}`, `black ${b} white ${wp}`, buf.length);
}

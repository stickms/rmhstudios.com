/**
 * Recipe for public/images/rmh-research/rindex-fern.webp, the r-index header picture.
 * Source: Anna Atkins, "Scolopendrium Vulgare" (cyanotype, 1852-54), Cleveland Museum of Art, accession 1995.26, CC0
 * (openaccess-api.clevelandart.org/api/artworks/159058). The tan mount and the pencilled caption are cropped away, the
 * frame is made greyscale and pushed through a two-colour map (page navy for the print's blue, ice for the fern) so it sits on the
 * page's own cyanotype ground #0f4c81, then written as WebP.
 *
 *   node scripts/gen-rmh-research-cyanotype.mjs [path-to-1995.26_print.jpg]
 */
import { mkdirSync, writeFileSync } from 'node:fs';
import sharp from 'sharp';

let src = process.argv[2];
if (!src) {
  const res = await fetch('https://openaccess-cdn.clevelandart.org/1995.26/1995.26_print.jpg');
  src = '/tmp/1995.26_print.jpg';
  writeFileSync(src, Buffer.from(await res.arrayBuffer()));
}
const { width: W, height: H } = await sharp(src).metadata();
const crop = { left: Math.round(W * 0.035), top: Math.round(H * 0.02), width: Math.round(W * 0.935), height: Math.round(H * 0.915) };
const { data, info } = await sharp(src).extract(crop).resize(720).greyscale().normalise({ lower: 1, upper: 99 }).raw().toBuffer({ resolveWithObject: true });
const lo = [10, 52, 94]; // the print's blue, deepened to sit just under the page ground
const hi = [214, 235, 250];
const out = Buffer.alloc(info.width * info.height * 3);
for (let i = 0; i < data.length; i++) {
  const t = Math.pow(data[i] / 255, 1.15);
  for (let c = 0; c < 3; c++) out[i * 3 + c] = Math.round(lo[c] + (hi[c] - lo[c]) * t);
}
mkdirSync('public/images/rmh-research', { recursive: true });
await sharp(out, { raw: { width: info.width, height: info.height, channels: 3 } }).webp({ quality: 68, effort: 6 }).toFile('public/images/rmh-research/rindex-fern.webp');

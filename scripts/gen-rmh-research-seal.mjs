/**
 * Recipe for public/images/rmh-research/seal.webp, the wax seal at the admission stage of the methods page.
 * Source: Wikimedia Commons, "Seal of the Lords de Cantilupe; c.1301. Red Wax", The National Archives (UK), PRO 23-926,
 * public domain. The scan is a relief on black: it is cut to a disc, stretched, and mapped from a deep wax red to a lit
 * wax pink so it reads as red sealing wax, with the black outside the disc made transparent. WebP with alpha.
 *
 *   node scripts/gen-rmh-research-seal.mjs [path-to-the-seal.png]
 */
import { writeFileSync } from 'node:fs';
import sharp from 'sharp';

let src = process.argv[2];
if (!src) {
  const name = 'Seal_of_the_Lords_de_Cantilupe;_c.1301._Red_Wax;_the_National_Archives,_UK._PRO_23-926.png';
  const res = await fetch(`https://commons.wikimedia.org/wiki/Special:FilePath/${name}?width=700`, { headers: { 'user-agent': 'rmh-design-research/1.0' } });
  src = '/tmp/seal-src.png';
  writeFileSync(src, Buffer.from(await res.arrayBuffer()));
}
const SIZE = 360;
const { data } = await sharp(src).extract({ left: 14, top: 14, width: 496, height: 504 }).resize(SIZE, SIZE, { fit: 'fill' }).greyscale().normalise({ lower: 3, upper: 97 }).linear(1.25, -28).raw().toBuffer({ resolveWithObject: true });
const lo = [74, 12, 16];
const hi = [236, 138, 124];
const out = Buffer.alloc(SIZE * SIZE * 4);
const r = SIZE / 2 - 2;
for (let y = 0; y < SIZE; y++) {
  for (let x = 0; x < SIZE; x++) {
    const i = y * SIZE + x;
    const d = Math.hypot(x - SIZE / 2 + 0.5, y - SIZE / 2 + 0.5);
    const t = Math.pow(data[i] / 255, 0.8);
    for (let c = 0; c < 3; c++) out[i * 4 + c] = Math.round(lo[c] + (hi[c] - lo[c]) * t);
    out[i * 4 + 3] = d > r ? 0 : d > r - 2 ? Math.round(255 * (r - d) / 2) : 255;
  }
}
await sharp(out, { raw: { width: SIZE, height: SIZE, channels: 4 } }).webp({ quality: 70, effort: 6, alphaQuality: 80 }).toFile('public/images/rmh-research/seal.webp');

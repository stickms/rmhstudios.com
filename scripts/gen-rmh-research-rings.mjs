/**
 * Recipe for public/images/rmh-research/academy-rings.webp, the academy's band of real growth rings.
 * Source: Wikimedia Commons "Tree.ring.arp.jpg" (a pine stump), Arpingstone, public domain. A wide strip from the
 * middle of the photograph is made greyscale, stretched, and mapped between the page's wine and a pale gilt, then
 * written as WebP.
 *
 *   node scripts/gen-rmh-research-rings.mjs [path-to-Tree.ring.arp.jpg]
 */
import { writeFileSync } from 'node:fs';
import sharp from 'sharp';

let src = process.argv[2];
if (!src) {
  const res = await fetch('https://commons.wikimedia.org/wiki/Special:FilePath/Tree.ring.arp.jpg?width=1800', { headers: { 'user-agent': 'rmh-design-research/1.0' } });
  src = '/tmp/Tree.ring.arp.jpg';
  writeFileSync(src, Buffer.from(await res.arrayBuffer()));
}
const { width: W, height: H } = await sharp(src).metadata();
const { data, info } = await sharp(src)
  .extract({ left: Math.round(W * 0.06), top: Math.round(H * 0.28), width: Math.round(W * 0.9), height: Math.round(H * 0.34) })
  .resize(1400)
  .greyscale()
  .normalise({ lower: 2, upper: 98 })
  .raw()
  .toBuffer({ resolveWithObject: true });
const lo = [38, 12, 22]; // wine, a shade under the page ground #4a1520
const hi = [226, 190, 140]; // gilt
const out = Buffer.alloc(info.width * info.height * 3);
for (let i = 0; i < data.length; i++) {
  const t = Math.pow(data[i] / 255, 1.3);
  for (let c = 0; c < 3; c++) out[i * 3 + c] = Math.round(lo[c] + (hi[c] - lo[c]) * t);
}
await sharp(out, { raw: { width: info.width, height: info.height, channels: 3 } }).webp({ quality: 42, effort: 6 }).toFile('public/images/rmh-research/academy-rings.webp');

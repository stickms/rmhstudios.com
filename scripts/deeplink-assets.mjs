/**
 * Build RMH Deeplink's pictures (public/deeplink/*.webp) from their public-domain and CC0 sources. Our own conversion;
 * the sources are recorded in public/deeplink/CREDITS.md and are not committed.
 *
 *   node scripts/deeplink-assets.mjs <dir holding Gray726.png, Gray727.png and Metal011_1K-JPG_Color.jpg>
 *
 * The two engraved plates of Gray's Anatomy (1918, figs. 726 and 727) become "ink on nothing": the paper is made fully
 * transparent and the ink is kept as alpha, so a page can use the file as a CSS `mask-image` and print the engraving in
 * any colour (dark navy on the atlas chart, pale on the region plates, the region's accent where it is highlighted).
 * The plates are small scans (700 and 500 px wide): they are enlarged 2x with Lanczos and the alpha is run through a
 * smoothstep so the hairlines stay crisp instead of going soft.
 *
 * The aluminium is ambientCG Metal011's colour map, reduced to 512 px greyscale and high-passed: a tileable brushed-metal grain on light grey that a page multiplies
 * over its own colour.
 */
/* eslint-disable no-console -- CLI: stdout reports what it wrote */
import { mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import sharp from 'sharp';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const OUT = join(ROOT, 'public', 'deeplink');
const [, , dir] = process.argv;
if (!dir) {
  console.error('usage: node scripts/deeplink-assets.mjs <source dir>');
  process.exit(1);
}
mkdirSync(OUT, { recursive: true });

const smooth = (a, b, x) => {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)));
  return t * t * (3 - 2 * t);
};

async function plate(src, out) {
  const base = sharp(join(dir, src)).greyscale();
  const meta = await base.metadata();
  const { data, info } = await base
    .resize({ width: meta.width * 2, kernel: 'lanczos3' })
    .raw()
    .toBuffer({ resolveWithObject: true });
  const rgba = Buffer.alloc(info.width * info.height * 4);
  for (let i = 0; i < data.length; i++) {
    // Paper is near 255, ink near 0. Alpha rises from 0 at 215 to full at 110.
    const a = Math.round(255 * smooth(215, 110, data[i]));
    rgba[i * 4] = 255;
    rgba[i * 4 + 1] = 255;
    rgba[i * 4 + 2] = 255;
    rgba[i * 4 + 3] = a;
  }
  const info2 = await sharp(rgba, { raw: { width: info.width, height: info.height, channels: 4 } })
    .webp({ quality: 88, alphaQuality: 90, effort: 6 })
    .toFile(join(OUT, out));
  console.log(out, info.width, 'x', info.height, info2.size, 'bytes');
}

await plate('Gray726.png', 'plate-lateral.webp');
await plate('Gray727.png', 'plate-medial.webp');
// High-pass: subtract a heavy blur so only the brushing remains (the colour map also carries blotchy low frequencies
// that read as dirt once multiplied over a page), then centre on mid grey.
const SIZE = 512;
const src = sharp(join(dir, 'Metal011_1K-JPG_Color.jpg')).resize(SIZE, SIZE).greyscale();
const grey = await src.clone().raw().toBuffer();
const blur = await src.clone().blur(14).raw().toBuffer();
const out = Buffer.alloc(grey.length);
for (let i = 0; i < grey.length; i++) out[i] = Math.max(0, Math.min(255, Math.round(200 + (grey[i] - blur[i]) * 3.2)));
const al = await sharp(out, { raw: { width: SIZE, height: SIZE, channels: 1 } })
  .webp({ quality: 60, effort: 6 })
  .toFile(join(OUT, 'aluminium-512.webp'));
console.log('aluminium-512.webp', al.size, 'bytes');

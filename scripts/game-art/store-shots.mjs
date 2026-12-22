/**
 * Writes the store pages' screenshots (`public/images/screens/`) from a folder of 1280x720 PNG captures.
 *
 *   node scripts/game-art/store-shots.mjs <folder of captures>
 *
 * A capture is named `<catalog id>-<n>.png`. Each becomes `<id>/<n>.webp` at 1280x720, which the viewer shows, and
 * `<id>/<n>-s.webp` at 240x135, which the strip under it shows. Nothing is retouched: they are scaled and compressed,
 * and a blank scrollbar gutter down the right edge is cropped off. After adding one, list it with its description in `lib/games/store-shots.server.ts`, and record it in the folder's
 * CREDITS.md.
 */
import { mkdirSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import sharp from 'sharp';

const from = process.argv[2];
if (!from) {
  console.error('usage: node scripts/game-art/store-shots.mjs <folder of captures>');
  process.exit(1);
}
const out = join(import.meta.dirname, '../../public/images/screens');

/** The width of a flat strip down the right edge, when it is the size of a scrollbar's gutter; otherwise 0. */
async function gutter(file) {
  const { data, info } = await sharp(file).removeAlpha().raw().toBuffer({ resolveWithObject: true });
  const { width: w, height: h } = info;
  const at = (x, y) => (y * w + x) * 3;
  let n = 0;
  strip: for (; n < 40; n++) {
    for (let y = 0; y < h; y += 4) {
      for (let c = 0; c < 3; c++) if (data[at(w - 1 - n, y) + c] !== data[at(w - 1, 0) + c]) break strip;
    }
  }
  return n >= 6 && n <= 20 ? n : 0;
}

let total = 0;
for (const file of readdirSync(from).sort()) {
  const m = /^(.+)-(\d+)\.png$/.exec(file);
  if (!m) continue;
  const [, id, n] = m;
  mkdirSync(join(out, id), { recursive: true });
  const path = join(from, file);
  const cut = await gutter(path);
  const src = cut ? sharp(path).extract({ left: 0, top: 0, width: 1280 - cut, height: 720 }) : sharp(path);
  if (cut) process.stdout.write(`${file}: cropped ${cut}px\n`);
  const full = await src.clone().resize(1280, 720, { fit: 'cover' }).webp({ quality: 78, effort: 5 }).toFile(join(out, id, `${n}.webp`));
  const thumb = await src.clone().resize(240, 135, { fit: 'cover' }).webp({ quality: 74, effort: 5 }).toFile(join(out, id, `${n}-s.webp`));
  total += full.size + thumb.size;
}
process.stdout.write(`${(total / 1024 / 1024).toFixed(1)} MB written\n`);

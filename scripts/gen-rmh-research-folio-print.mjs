/**
 * The recipe for the ten inkblot plates on the Psychology page (the only found pictures RMH Research keeps). Each plate
 * is made greyscale, levelled, and mapped between iron-gall ink `#1d1712` and vellum `#f3ebdb`, cut to a square and
 * written as WebP. The fern, the rings and the wing crops of earlier designs were deleted and are not made here.
 *
 *   node scripts/gen-rmh-research-folio-print.mjs [--blots dir]
 *
 * Source, fetched when no directory is given (nothing is hot-linked by the site): Hermann Rorschach, "Inkblot 1" to
 * "Inkblot 10" (Psychodiagnostik, 1921), Wikimedia Commons, public domain. A given directory holds `ink1.jpg` to `ink10.jpg`.
 */
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import sharp from 'sharp';

const OUT = 'public/images/rmh-research';
const INK = [29, 23, 18]; // --ink #1d1712
const VELLUM = [243, 235, 219]; // --vellum #f3ebdb
const UA = { 'user-agent': 'rmh-design-research/1.0' };

const args = process.argv.slice(2);
const flag = (name) => {
  const i = args.indexOf(`--${name}`);
  return i >= 0 ? args[i + 1] : undefined;
};

/** Greyscale raw pixels, mapped between the two colours with an optional gamma, written as WebP. */
async function print(pipeline, file, { gamma = 1, quality = 60 } = {}) {
  const { data, info } = await pipeline.greyscale().raw().toBuffer({ resolveWithObject: true });
  const out = Buffer.alloc(info.width * info.height * 3);
  for (let i = 0; i < data.length; i++) {
    const t = Math.pow(data[i] / 255, gamma);
    for (let c = 0; c < 3; c++) out[i * 3 + c] = Math.round(INK[c] + (VELLUM[c] - INK[c]) * t);
  }
  await sharp(out, { raw: { width: info.width, height: info.height, channels: 3 } }).webp({ quality, effort: 6 }).toFile(file);
  return info;
}

async function fetchTo(url, file) {
  const res = await fetch(url, { headers: UA });
  if (!res.ok) throw new Error(`${url}: ${res.status}`);
  writeFileSync(file, Buffer.from(await res.arrayBuffer()));
  return file;
}

mkdirSync(join(OUT, 'blots'), { recursive: true });
const tmp = mkdtempSync(join(tmpdir(), 'folio-print-'));

{
  let dir = flag('blots');
  if (!dir) {
    dir = tmp;
    for (let i = 1; i <= 10; i++) {
      await fetchTo(`https://commons.wikimedia.org/wiki/Special:FilePath/Inkblot_${i}.tif?width=1400`, join(dir, `ink${i}.jpg`));
      await new Promise((r) => setTimeout(r, 4000));
    }
  }
  const blot = async (i, size, file) => {
    const src = join(dir, `ink${i}.jpg`);
    const { width: W, height: H } = await sharp(src).metadata();
    await print(
      sharp(src)
        .extract({ left: Math.round((W - H) / 2), top: 0, width: H, height: H })
        .resize(size, size, { fit: 'cover' })
        .greyscale()
        .normalise({ lower: 2, upper: 70 })
        .linear(1.25, -38),
      join(OUT, 'blots', file),
      { gamma: 1, quality: 55 },
    );
  };
  for (let i = 1; i <= 10; i++) await blot(i, 300, `plate-${i}.webp`);
}

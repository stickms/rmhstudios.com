/**
 * "Printed in the folio": the one recipe for every found picture on RMH Research (site scheme, section 2.7).
 * Each source is made greyscale, levelled, and mapped to two colours, iron-gall ink `#1d1712` for the shadows and
 * vellum `#f3ebdb` for the highlights, then written as WebP. The page sets the result in a 1px ink frame with an 8px
 * vellum mat, and a Spectral italic caption beneath. It replaces the three earlier recipes (navy to ice cyanotype,
 * wine to gilt rings, black-on-white blots).
 *
 *   node scripts/gen-rmh-research-folio-print.mjs [fern|rings|blots|all] [--fern file] [--rings file] [--blots dir]
 *
 * Sources, all fetched when no file is given (nothing is hot-linked by the site):
 *  - rindex-fern.webp   Anna Atkins, "Scolopendrium Vulgare" (cyanotype, 1852-54), Cleveland Museum of Art accession
 *                       1995.26, CC0 (openaccess-cdn.clevelandart.org/1995.26/1995.26_print.jpg). Mount cropped away.
 *  - academy-rings.webp Wikimedia Commons "Tree.ring.arp.jpg" (a pine stump), Arpingstone, public domain. A wide strip.
 *  - blots/*.webp       Hermann Rorschach, "Inkblot 1" to "Inkblot 10" (Psychodiagnostik, 1921), Wikimedia Commons,
 *                       public domain. Each plate whole and cropped to one wing; hero is plate 1 larger. The page
 *                       multiplies them over a card, so the paper is vellum and the ink is iron-gall.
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
const what = args.find((a) => ['fern', 'rings', 'blots', 'all'].includes(a)) ?? 'all';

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

if (what === 'fern' || what === 'all') {
  const src = flag('fern') ?? (await fetchTo('https://openaccess-cdn.clevelandart.org/1995.26/1995.26_print.jpg', join(tmp, 'fern.jpg')));
  const { width: W, height: H } = await sharp(src).metadata();
  const crop = { left: Math.round(W * 0.035), top: Math.round(H * 0.02), width: Math.round(W * 0.935), height: Math.round(H * 0.915) };
  await print(sharp(src).extract(crop).resize(720).normalise({ lower: 1, upper: 99 }), join(OUT, 'rindex-fern.webp'), { gamma: 1.15, quality: 64 });
}

if (what === 'rings' || what === 'all') {
  const src = flag('rings') ?? (await fetchTo('https://commons.wikimedia.org/wiki/Special:FilePath/Tree.ring.arp.jpg?width=1800', join(tmp, 'rings.jpg')));
  const { width: W, height: H } = await sharp(src).metadata();
  await print(
    sharp(src)
      .extract({ left: Math.round(W * 0.06), top: Math.round(H * 0.28), width: Math.round(W * 0.9), height: Math.round(H * 0.34) })
      .resize(1400)
      .normalise({ lower: 2, upper: 98 }),
    join(OUT, 'academy-rings.webp'),
    { gamma: 1.3, quality: 36 },
  );
}

if (what === 'blots' || what === 'all') {
  let dir = flag('blots');
  if (!dir) {
    dir = tmp;
    for (let i = 1; i <= 10; i++) {
      await fetchTo(`https://commons.wikimedia.org/wiki/Special:FilePath/Inkblot_${i}.tif?width=1400`, join(dir, `ink${i}.jpg`));
      await new Promise((r) => setTimeout(r, 4000));
    }
  }
  /** Wing crops (left, top, size) as fractions of the 1920 by 1333 plate, one per plate, chosen by eye. */
  const WING = {
    1: [0.12, 0.08, 0.55], 2: [0.15, 0.1, 0.55], 3: [0.3, 0.05, 0.55], 4: [0.22, 0.08, 0.6], 5: [0.2, 0.18, 0.55],
    6: [0.3, 0.3, 0.6], 7: [0.18, 0.12, 0.65], 8: [0.25, 0.3, 0.6], 9: [0.18, 0.18, 0.6], 10: [0.15, 0.2, 0.6],
  };
  const blot = async (i, crop, size, file) => {
    const src = join(dir, `ink${i}.jpg`);
    const { width: W, height: H } = await sharp(src).metadata();
    const s = crop === 'whole' ? H : Math.round(H * WING[i][2]);
    const left = crop === 'whole' ? Math.round((W - s) / 2) : Math.round(W * WING[i][0]);
    const top = crop === 'whole' ? 0 : Math.round(H * WING[i][1]);
    await print(
      sharp(src)
        .extract({ left, top: Math.min(top, H - s), width: Math.min(s, W - left), height: s })
        .resize(size, size, { fit: 'cover' })
        .greyscale()
        .normalise({ lower: 2, upper: 70 })
        .linear(1.25, -38),
      join(OUT, 'blots', file),
      { gamma: 1, quality: 55 },
    );
  };
  for (let i = 1; i <= 10; i++) {
    await blot(i, 'whole', 300, `plate-${i}.webp`);
    await blot(i, 'wing', 300, `wing-${i}.webp`);
  }
  await blot(1, 'whole', 720, 'hero.webp');
}

/**
 * Recipe for public/images/rmh-research/blots/*.webp: the psychology deck's card faces.
 * Source: Hermann Rorschach, "Inkblot 1" to "Inkblot 10" (Psychodiagnostik, 1921), Wikimedia Commons, public domain
 * (author died 1922). Each plate is made grayscale, its paper pushed to white and its ink deepened, then cropped to a
 * square twice (the whole blot, and a tight crop on one wing). The page lays them on the group colour with
 * mix-blend-mode: multiply, so the paper drops out and the card colour shows through.
 *
 *   node scripts/gen-rmh-research-blots.mjs [dir-with-ink1.jpg..ink10.jpg]
 * With no directory, the plates are fetched from Commons (Special:FilePath, width 1400) into a temp folder.
 */
import { mkdirSync, writeFileSync, mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import sharp from 'sharp';

const OUT = 'public/images/rmh-research/blots';
mkdirSync(OUT, { recursive: true });
let dir = process.argv[2];
if (!dir) {
  dir = mkdtempSync(join(tmpdir(), 'blots-'));
  for (let i = 1; i <= 10; i++) {
    const res = await fetch(`https://commons.wikimedia.org/wiki/Special:FilePath/Inkblot_${i}.tif?width=1400`, {
      headers: { 'user-agent': 'rmh-design-research/1.0' },
    });
    writeFileSync(join(dir, `ink${i}.jpg`), Buffer.from(await res.arrayBuffer()));
    await new Promise((r) => setTimeout(r, 4000));
  }
}

/** Wing crops (left, top, size) as fractions of the 1920 by 1333 plate, one per plate, chosen by eye. */
const WING = {
  1: [0.12, 0.08, 0.55], 2: [0.15, 0.1, 0.55], 3: [0.3, 0.05, 0.55], 4: [0.22, 0.08, 0.6], 5: [0.2, 0.18, 0.55],
  6: [0.3, 0.3, 0.6], 7: [0.18, 0.12, 0.65], 8: [0.25, 0.3, 0.6], 9: [0.18, 0.18, 0.6], 10: [0.15, 0.2, 0.6],
};

async function ink(i, crop, size, file) {
  const src = join(dir, `ink${i}.jpg`);
  const { width: W, height: H } = await sharp(src).metadata();
  const s = crop === 'whole' ? H : Math.round(H * WING[i][2]);
  const left = crop === 'whole' ? Math.round((W - s) / 2) : Math.round(W * WING[i][0]);
  const top = crop === 'whole' ? 0 : Math.round(H * WING[i][1]);
  await sharp(src)
    .extract({ left, top: Math.min(top, H - s), width: Math.min(s, W - left), height: s })
    .resize(size, size, { fit: 'cover' })
    .greyscale()
    .normalise({ lower: 2, upper: 70 })
    .linear(1.25, -38)
    .webp({ quality: 55, effort: 6 })
    .toFile(join(OUT, file));
}
for (let i = 1; i <= 10; i++) {
  await ink(i, 'whole', 300, `plate-${i}.webp`);
  await ink(i, 'wing', 300, `wing-${i}.webp`);
}
await ink(1, 'whole', 720, 'hero.webp');

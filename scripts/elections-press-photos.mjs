/* eslint-disable no-console -- CLI: reports what it wrote */
/**
 * The press-photo recipe of RMH Elections (docs/superpowers/specs/2026-12-07-elections-site-scheme.md §2.6):
 * full greyscale by luminance, levels with the black point at 6% and the white point at 94%, WebP q80.
 * Run on the originals' current files; it is idempotent for a file already treated up to rounding.
 *
 *   node scripts/elections-press-photos.mjs
 */
import { readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import sharp from 'sharp';

const DIR = new URL('../public/elections/', import.meta.url).pathname;
const black = 0.06;
const white = 0.94;
const a = 1 / (white - black);
const b = (-black * 255) / (white - black);

for (const name of (await readdir(DIR)).filter((n) => /^briefer-\d\.webp$/.test(n))) {
  const input = await readFile(join(DIR, name));
  const out = await sharp(input).greyscale().linear(a, b).webp({ quality: 80, effort: 6 }).toBuffer();
  await writeFile(join(DIR, name), out);
  console.log(name, input.length, '->', out.length);
}

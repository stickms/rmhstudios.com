/**
 * Pictures on the redesigned venture and service sites ship as WebP (owner, 2026-12-07): the smallest format every
 * supported browser decodes, alpha included, so a cut-out needs no PNG. `pnpm shelf:build` writes WebP only; a picture
 * taken by hand is converted before it is committed (sharp: `.webp({ quality: 80, effort: 6 })`, lower for a texture
 * laid at low opacity). The responsive pipeline (`pnpm images:variants`) takes a WebP master and offers its own sizes.
 *
 * Vector art (`.svg`) is not a picture in this sense. Share cards and icons keep the formats the platforms that read
 * them require (`og*`, `favicon*`, `apple-touch-icon*`, `icon-*`).
 *
 * A new site folder joins ROOTS when its redesign lands.
 */
import { readdirSync, statSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

const ROOT = path.resolve(__dirname, '../..');

const ROOTS = [
  'public/images/adaptive-intelligence',
  'public/rmh-fashion',
  'public/images/fashion',
  'public/deeplink',
  'public/homes',
  'public/images/rebar-rutabaga',
  'public/elections',
  'public/rmh-datacenter',
  'public/rmh-research',
  'public/images/rmh-cars',
  'public/images/rmhladder',
];

const RASTER = /\.(jpe?g|png|avif|gif|bmp|tiff?)$/i;
const EXEMPT = /^(og|favicon|apple-touch-icon|icon-)/i;

function walk(dir: string, out: string[] = []): string[] {
  let names: string[];
  try {
    names = readdirSync(dir);
  } catch {
    return out;
  }
  for (const name of names) {
    const full = path.join(dir, name);
    if (statSync(full).isDirectory()) walk(full, out);
    else out.push(full);
  }
  return out;
}

describe('pictures on the redesigned sites are WebP', () => {
  it('no JPEG, PNG, AVIF or GIF picture sits in a redesigned site folder', () => {
    const offenders = ROOTS.flatMap((r) => walk(path.join(ROOT, r)))
      .filter((f) => RASTER.test(f) && !EXEMPT.test(path.basename(f)))
      .map((f) => path.relative(ROOT, f).split(path.sep).join('/'));
    expect(offenders, 'convert these to .webp and update their references and CREDITS rows').toEqual([]);
  });
});

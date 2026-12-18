// @vitest-environment node
/**
 * The plates are shown without captions, so the credits record is the only place their makers, holders and
 * licences are named (owner, 2026-12-13). The faces and the code are credited on `/rmh-research/sources#credits`. A plate on disk with no entry here is a picture served with no credit; an
 * entry whose file is missing is a credit for nothing, and a broken picture. Both fail here, as does a licence outside
 * what the shelf takes without asking, or an entry with no source to check it against (SR4, SR5 in
 * docs/design-sources.md).
 */
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { CODE, FACES, PLATE_LICENCES, PLATES, type PlatePlacement } from '../credits-data';

const ROOT = path.resolve(__dirname, '../../..');
const PUBLIC = path.join(ROOT, 'public');
const PLATE_DIR = path.join(PUBLIC, 'rmh-research/plates');

const onDisk = (src: string) => path.join(PUBLIC, src.replace(/^\//, ''));
const isHttps = (url: string) => /^https:\/\/[^\s/]+\.[^\s/]+/.test(url);

const PLACES: PlatePlacement[] = ['home', 'search', 'paper', 'r-index', 'register', 'fields', 'reader', 'library', 'error', 'credits'];

describe('RMH Research credits data', () => {
  const files = PLATES.flatMap((p) => p.ink.map((f) => f.src));

  it('every plate on disk has an entry', () => {
    const served = readdirSync(PLATE_DIR)
      .filter((f) => f.endsWith('.webp'))
      .map((f) => `/rmh-research/plates/${f}`);
    expect(served.length).toBeGreaterThan(0);
    expect(served.filter((f) => !files.includes(f))).toEqual([]);
  });

  it("every entry's files exist, at the size it states, under 200 KB", () => {
    for (const src of files) {
      const abs = onDisk(src);
      expect(existsSync(abs), src).toBe(true);
      expect(statSync(abs).size, src).toBeLessThanOrEqual(200 * 1024);
    }
    for (const p of PLATES) {
      for (const f of p.ink) expect(statSync(onDisk(f.src)).size, f.src).toBe(f.bytes);
      expect(p.ink.length, p.id).toBeGreaterThan(0);
      expect(p.ink.map((f) => f.width), p.id).toEqual([...p.ink.map((f) => f.width)].sort((a, b) => a - b));
    }
  });

  it('one plate per place, and every place has one', () => {
    expect(PLATES.map((p) => p.placement).sort()).toEqual([...PLACES].sort());
    expect(new Set(PLATES.map((p) => p.id)).size).toBe(PLATES.length);
  });

  it('every licence is one the shelf takes without asking, with its link', () => {
    for (const p of PLATES) {
      expect(PLATE_LICENCES, p.id).toContain(p.licence.name);
      expect(isHttps(p.licence.url), p.id).toBe(true);
    }
    for (const f of FACES) expect(f.licence.name, f.family).toBe('OFL-1.1');
    const refused = /\b(SA|NC|ND|share-?alike|non-?commercial|no derivatives|GFDL|fair use)\b/i;
    for (const p of PLATES) expect(p.licence.name, p.id).not.toMatch(refused);
  });

  it('no entry is missing a source URL, and each matches its row in the plates record', () => {
    const record = readFileSync(path.join(PLATE_DIR, 'CREDITS.md'), 'utf8');
    for (const p of PLATES) {
      expect(isHttps(p.source.url), p.id).toBe(true);
      expect(record, `${p.id}: CREDITS.md links ${p.source.url}`).toContain(p.source.url);
      for (const text of [p.title, p.creator, p.date, p.holder, p.changed, p.alt]) expect(text.trim(), p.id).not.toBe('');
    }
    for (const f of FACES) expect(isHttps(f.source.url) && isHttps(f.licence.url), f.family).toBe(true);
  });

  it('the words the pages render are the English of this record', () => {
    // Plate.tsx holds alt and changed as i18n defaults; they must not drift from the record the credits page cites.
    const plateSource = readFileSync(path.join(__dirname, '..', 'Plate.tsx'), 'utf8');
    const lit = (text: string) => `'${text.replace(/\\/g, '\\\\').replace(/'/g, "\\'")}'`;
    for (const p of PLATES) {
      for (const field of ['alt', 'changed'] as const) {
        const key = `rr-plate-${p.id}-${field}`;
        const at = plateSource.indexOf(`t('${key}'`);
        expect(at, key).toBeGreaterThan(-1);
        // the default is the next literal after the key
        expect(plateSource.slice(at, at + p[field].length + 200), key).toContain(lit(p[field]));
      }
    }
  });

  it('alt text says what is shown and reads as the site writes', () => {
    for (const p of PLATES) {
      expect(p.alt, p.id).not.toMatch(/^(an? )?(image|picture|photo|illustration) of/i);
      // design.md section 6: no em dashes, no exclamation marks
      expect(p.alt, p.id).not.toMatch(/[—!]/);
    }
  });

  it('the three faces the sheets are set in, and the code they draw with, each carry a maker, a licence and a source', () => {
    expect(FACES.map((f) => f.family)).toEqual(['Literata', 'IBM Plex Mono', 'Noto Naskh Arabic']);
    for (const f of FACES) {
      expect(f.authors.trim(), f.family).not.toBe('');
      expect(f.version.trim(), f.family).not.toBe('');
    }
    expect(CODE.map((c) => c.name)).toEqual(['pdf.js', 'three.js']);
    for (const c of CODE) {
      expect(c.authors.trim(), c.name).not.toBe('');
      expect(isHttps(c.licence.url) && isHttps(c.source.url), c.name).toBe(true);
    }
  });

  it('the faces are the ones the microsite loads: no Formula, which it no longer sets anything in', () => {
    expect(FACES.some((f) => /katex|formula/i.test(f.family))).toBe(false);
  });
});

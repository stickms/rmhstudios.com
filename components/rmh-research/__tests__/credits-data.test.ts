// @vitest-environment node
/**
 * The Sources sheet credits the faces and the code the sheets are set in and drawn with, by maker, licence and
 * source (SR4, SR5 in docs/design-sources.md). An entry with no maker, no https licence link or no source to check it
 * against fails here, and so does a face the microsite no longer sets anything in.
 */
import { describe, expect, it } from 'vitest';
import { CODE, FACES } from '../credits-data';

const isHttps = (url: string) => /^https:\/\/[^\s/]+\.[^\s/]+/.test(url);

describe('RMH Research credits data', () => {
  it('the three faces the sheets are set in, and the code they draw with, each carry a maker, a licence and a source', () => {
    expect(FACES.map((f) => f.family)).toEqual(['Literata', 'IBM Plex Mono', 'Noto Naskh Arabic']);
    for (const f of FACES) {
      expect(f.authors.trim(), f.family).not.toBe('');
      expect(f.version.trim(), f.family).not.toBe('');
      expect(f.licence.name, f.family).toBe('OFL-1.1');
      expect(isHttps(f.source.url) && isHttps(f.licence.url), f.family).toBe(true);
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

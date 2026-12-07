import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { datacenterPictures } from '../pictures';

const publicFile = (path: string) => new URL(`../../../public${path}`, import.meta.url);

describe('RMH Datacenter effect pictures', () => {
  it('the cooling page has both its hall pictures', () => {
    for (const name of ['nave-stone.svg', 'nave-glass.svg'])
      expect(existsSync(publicFile(`/rmh-datacenter/${name}`)), name).toBe(true);
  });

  it('the written files are current (re-run scripts/gen-datacenter-pictures.ts)', () => {
    for (const [name, svg] of Object.entries(datacenterPictures())) {
      expect(readFileSync(publicFile(`/rmh-datacenter/${name}`), 'utf8'), name).toBe(svg);
    }
  });

  it('carries no text, so no picture depends on a font', () => {
    for (const svg of Object.values(datacenterPictures())) expect(svg).not.toMatch(/<text/);
  });
});

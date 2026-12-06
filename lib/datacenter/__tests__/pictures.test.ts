import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { CAMPUS_IDS } from '../campus-ids';
import { datacenterPictures, hallPicturePath } from '../pictures';

const publicFile = (path: string) => new URL(`../../../public${path}`, import.meta.url);

describe('RMH Datacenter effect pictures', () => {
  it('every campus has a hall picture', () => {
    for (const id of CAMPUS_IDS) expect(existsSync(publicFile(hallPicturePath(id))), id).toBe(true);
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

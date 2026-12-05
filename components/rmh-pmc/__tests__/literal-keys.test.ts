// @vitest-environment node
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { MEDIA } from '../media';
import type { PmcMediaId } from '../media';
import { mediaAlt, mediaPosterAlt } from '../media-alt';
import { UMBRELLA_IDS, UMBRELLA_NAMES, umbrellaName } from '../capabilities';
import { INQUIRY_TYPES, inquiryLabel } from '../ContactPage';

// Echo the key with the default so a test sees both.
const t = (key: string, o: { ns?: string; defaultValue: string }) => `${key}|${o.defaultValue}`;

describe('literal i18n keys', () => {
  it('every media alt and poster alt matches the manifest key and English', () => {
    for (const id of Object.keys(MEDIA) as PmcMediaId[]) {
      const m = MEDIA[id];
      expect(mediaAlt(t, id), id).toBe(`${m.alt.key}|${m.alt.default}`);
      expect(mediaPosterAlt(t, id), id).toBe(m.posterAlt ? `${m.posterAlt.key}|${m.posterAlt.default}` : undefined);
    }
  });
  it('umbrella names carry their own key and the English name', () => {
    for (const id of UMBRELLA_IDS) expect(umbrellaName(t, id)).toBe(`umbrella-${id}|${UMBRELLA_NAMES[id].name}`);
  });
  it('inquiry labels carry their own key and the English label', () => {
    for (const x of INQUIRY_TYPES) expect(inquiryLabel(t, x)).toBe(`inquiry-${x.toLowerCase().replace(/ /g, '-')}|${x}`);
  });
});

describe('umbrella to umbrella navigation', () => {
  it('remounts the page per id, so the pinned scene is rebuilt', () => {
    const src = readFileSync(new URL('../../../app/routes/rmh-pmc/capabilities/$id.tsx', import.meta.url), 'utf8');
    expect(src).toMatch(/<UmbrellaPage key=\{id\}/);
  });
  it('PinnedSteps re-runs its setup when step identity changes, not only the count', () => {
    const src = readFileSync(new URL('../motion/PinnedSteps.tsx', import.meta.url), 'utf8');
    expect(src).toMatch(/\[steps\.map\(\(s\) => s\.id\)\.join\('\|'\)\]/);
  });
});

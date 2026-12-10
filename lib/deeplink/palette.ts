/**
 * RMH Deeplink's per-instance colours: one pigment for each capability folio, one accent for each atlas plate. Pure data (no imports), so a page, a test and an Open Graph card can all read it. Every pair is checked in
 * `components/deeplink/__tests__/site.test.ts` and `contrast.test.ts`.
 */
import type { CapabilityId, RegionId } from './site';

/** The one accent of the clinic (`--dlc-acc-ink` in `components/deeplink/deeplink.css`): 7.2:1 on the ground, 7.9:1 on white. */
const ACCENT = '#005f57';

/**
 * The colour each capability's folio numbers its steps in. The clinic has one accent, so every folio takes it; the
 * table stays so a folio can take its own colour again without touching the page. White type on it reads at 7.9:1.
 */
export const CAP_PIGMENT: Readonly<Record<CapabilityId, string>> = {
  'decoder-design': ACCENT,
  'calibration-drift': ACCENT,
  'closed-loop-simulation': ACCENT,
  'signal-quality': ACCENT,
  'dataset-audit': ACCENT,
  'write-up': ACCENT,
};

/** The plate's accent, text on the white ground. One accent for all eight regions, for the same reason. */
export const REGION_ACCENT: Readonly<Record<RegionId, string>> = {
  prefrontal: ACCENT,
  motor: ACCENT,
  somatosensory: ACCENT,
  visual: ACCENT,
  temporal: ACCENT,
  hippocampus: ACCENT,
  thalamus: ACCENT,
  cerebellum: ACCENT,
};

/**
 * RMH Deeplink's per-instance colours: one pigment for each capability folio, one accent for each atlas plate. Pure data (no imports), so a page, a test and an Open Graph card can all read it. Every pair is checked in
 * `components/deeplink/__tests__/site.test.ts` and `contrast.test.ts`.
 */
import type { CapabilityId, RegionId } from './site';

/**
 * The pigment each capability's folio numbers its steps in: the vellum variants of the canonical table
 * (`components/deeplink/palette.ts`, whose test asserts these are the same values). Each reads on vellum at 4.5:1.
 */
export const CAP_PIGMENT: Readonly<Record<CapabilityId, string>> = {
  'decoder-design': '#2d4fa8', // azurite
  'calibration-drift': '#b5370a', // vermilion
  'closed-loop-simulation': '#6b3fa0', // murex
  'signal-quality': '#1e6b66', // verdigris
  'dataset-audit': '#6b5a00', // lead-tin yellow
  'write-up': '#641c26', // oxblood
};

/** The plate's accent, text on the dark ground (mixed 8% toward the accent in the sheet). */
export const REGION_ACCENT: Readonly<Record<RegionId, string>> = {
  prefrontal: '#ff9d7a',
  motor: '#ffb35c',
  somatosensory: '#6fd3c8',
  visual: '#9cc0ff',
  temporal: '#d0a8ff',
  hippocampus: '#ff9fc0',
  thalamus: '#8fdc8a',
  cerebellum: '#f2e27a',
};

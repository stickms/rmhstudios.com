/**
 * RMH Deeplink's per-instance colours: one ground and accent for each capability protocol, one accent for each atlas
 * plate. Pure data (no imports), so a page, a test and an Open Graph card can all read it. Every pair is checked in
 * `components/deeplink/__tests__/site.test.ts`: text on its ground at 4.5:1 or better.
 */
import type { CapabilityId, RegionId } from './site';

export interface CapPalette {
  /** Paper the protocol is printed on. */
  bg: string;
  /** Body ink, shared by all six. */
  ink: string;
  /** Secondary text. */
  mute: string;
  /** Step numerals, critical-step marks and links. */
  accent: string;
}

export const CAP_PALETTE: Readonly<Record<CapabilityId, CapPalette>> = {
  'decoder-design': { bg: '#d7ebdd', ink: '#101214', mute: '#3b4a40', accent: '#14663a' },
  'calibration-drift': { bg: '#f3d6d6', ink: '#101214', mute: '#5a3a3a', accent: '#a3162a' },
  'closed-loop-simulation': { bg: '#e0dcf1', ink: '#101214', mute: '#463f66', accent: '#4b36b0' },
  'signal-quality': { bg: '#d6e6f2', ink: '#101214', mute: '#34506a', accent: '#0b5a9e' },
  'dataset-audit': { bg: '#f6dcc6', ink: '#101214', mute: '#6a4326', accent: '#a8430a' },
  'write-up': { bg: '#e8e6dc', ink: '#101214', mute: '#4d4a3c', accent: '#7a5a00' },
};

/** The plate's accent, text on the dark ground (mixed 8% toward the accent in the sheet). */
export const REGION_ACCENT: Readonly<Record<RegionId, string>> = {
  prefrontal: '#ff9d7a',
  motor: '#ffd166',
  somatosensory: '#8fe3b0',
  visual: '#7fc8ff',
  temporal: '#c9a6ff',
  hippocampus: '#ff8fb8',
  thalamus: '#6fe0d6',
  cerebellum: '#f2e27a',
};

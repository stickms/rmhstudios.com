/**
 * The script registry. Each chapter adds `scripts/ch<N>.ts` exporting `CH<N>_SCRIPTS` and one line
 * here. Ids are unique across all files (checked by `narrative.test.ts`).
 */
import type { DialogueScript } from '../types';
import { CH1_SCRIPTS } from './ch1';
import { CH2_SCRIPTS } from './ch2';
import { CH3_SCRIPTS } from './ch3';
import { CH5_SCRIPTS } from './ch5';
import { CH7_SCRIPTS } from './ch7';
import { CH6_SCRIPTS } from './ch6';
import { DEV_SCRIPTS } from './dev';

export const ALL_SCRIPTS: DialogueScript[] = [
  ...DEV_SCRIPTS,
  ...CH1_SCRIPTS,
  ...CH2_SCRIPTS,
  ...CH3_SCRIPTS,
  ...CH5_SCRIPTS,
  ...CH7_SCRIPTS,
  ...CH6_SCRIPTS,
];

const byId = new Map<string, DialogueScript>(ALL_SCRIPTS.map((s) => [s.id, s]));

export function findScript(id: string): DialogueScript | undefined {
  return byId.get(id.trim());
}

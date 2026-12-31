/** What the engine has as data, written to `data/` by `pnpm games:tables slice-it`. */
import {
  ACCURACY_WEIGHTS,
  DIFFICULTY_MULTIPLIERS,
  GRADE_THRESHOLDS,
  HEALTH_DELTA,
  HIT_POINTS,
  HIT_WINDOWS,
  JUDGEMENT_COLORS,
  JUDGEMENT_ORDER,
  MODIFIER_BONUSES,
  QUANT_COLORS,
} from '@features/slice-it/engine/constants';
import { HIT_SOUND_OPTIONS } from '@features/slice-it/engine/hit-sound-pool';
import { DEFAULT_MODIFIERS } from '@features/slice-it/engine/modifiers';

export default {
  // Compiled in (`build.rs`).
  hit_sounds: HIT_SOUND_OPTIONS,
  // Only read by the tests, which hold `src/engine/constants.rs` to it.
  rules: {
    windows: HIT_WINDOWS,
    points: HIT_POINTS,
    weights: ACCURACY_WEIGHTS,
    health: HEALTH_DELTA,
    difficulties: DIFFICULTY_MULTIPLIERS,
    bonuses: MODIFIER_BONUSES,
    colors: JUDGEMENT_COLORS,
    order: JUDGEMENT_ORDER,
    grades: GRADE_THRESHOLDS,
    quants: QUANT_COLORS,
    modifiers: DEFAULT_MODIFIERS,
  },
};

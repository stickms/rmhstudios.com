/** What Kowloon Knockout in Rust takes from the TypeScript game as data (`pnpm games:tables`). */
import { COMBO_DEFS } from '@/lib/kowloon-knockout/game/combat/combos';
import { PUNCH_COMMIT_FRAMES, PUNCH_DEFS } from '@/lib/kowloon-knockout/game/combat/punches';
import { ALL_FIGHTERS, CLASS_DISPLAY, CLASS_STATS } from '@/lib/kowloon-knockout/game/fighters/stats';
import { AI_MODEL_POOL } from '@/lib/kowloon-knockout/render/fighter/aiPool';
import { FIGHTER_MODELS, modelSources } from '@/lib/kowloon-knockout/render/fighter/models';

export default {
  tables: {
    fighters: ALL_FIGHTERS.map((id) => ({ id, stats: CLASS_STATS[id], ...CLASS_DISPLAY[id] })),
    punches: Object.values(PUNCH_DEFS).map((def) => ({ ...def, commit: PUNCH_COMMIT_FRAMES[def.type] })),
    // In the order they are listed: the game sorts them longest first.
    combos: COMBO_DEFS,
    // `tf2`: the class body R2 must hold. `sources`: else one of these `[game, mdl]`.
    models: FIGHTER_MODELS.map((model) => ({
      id: model.id,
      label: model.label,
      group: model.group,
      tf2: model.tf2Class ? `class_${model.tf2Class}` : null,
      sources: modelSources(model).map((source) => [source.game, source.mdl]),
    })),
    aiModels: AI_MODEL_POOL,
  },
};

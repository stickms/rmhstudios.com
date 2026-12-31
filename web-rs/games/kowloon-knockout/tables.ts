/** What Kowloon Knockout in Rust takes from the TypeScript game as data (`pnpm games:tables`). */
import { COMBO_DEFS } from '@/lib/kowloon-knockout/game/combat/combos';
import { PUNCH_COMMIT_FRAMES, PUNCH_DEFS } from '@/lib/kowloon-knockout/game/combat/punches';
import { ALL_FIGHTERS, CLASS_DISPLAY, CLASS_STATS } from '@/lib/kowloon-knockout/game/fighters/stats';
import { AI_MODEL_POOL } from '@/lib/kowloon-knockout/render/fighter/aiPool';
import { FIGHTER_MODELS, modelSources } from '@/lib/kowloon-knockout/render/fighter/models';
import { CLIP_KEYS, CLIPS } from '@/lib/kowloon-knockout/render/fighter/clips';
import { POSE_CLIPS } from '@/lib/kowloon-knockout/render/fighter/sourcePoses';
import { mergePose } from '@/lib/kowloon-knockout/render/fighter/sourceClips';
import { BEATS } from '@/lib/kowloon-knockout/render/menuDuel';
import { SEGMENTS } from '@/lib/kowloon-knockout/render/previewLoop';
import { GLYPHS } from '@/lib/kowloon-knockout/menu/menu-glyphs';
import { MODEL_BUILDER_VERSION } from '@/lib/tf2-loadout/model-sync';

/** Six places are more than a pose or a clock can show. */
const short = <T>(value: T): T =>
  JSON.parse(JSON.stringify(value, (_, v) => (typeof v === 'number' ? Math.round(v * 1e6) / 1e6 : v))) as T;

export default {
  tables: {
    fighters: ALL_FIGHTERS.map((id) => ({
      id,
      stats: CLASS_STATS[id],
      ...CLASS_DISPLAY[id],
    })),
    punches: Object.values(PUNCH_DEFS).map((def) => ({
      ...def,
      commit: PUNCH_COMMIT_FRAMES[def.type],
    })),
    // In the order they are listed: the game sorts them longest first.
    combos: COMBO_DEFS,
    // `tf2`: the class body R2 must hold. `sources`: else one of these `[game, mdl]`.
    models: FIGHTER_MODELS.map((model) => ({
      id: model.id,
      label: model.label,
      group: model.group,
      family: model.family,
      tf2: model.tf2Class ? `class_${model.tf2Class}` : null,
      sources: modelSources(model).map((source) => [source.game, source.mdl]),
    })),
    aiModels: AI_MODEL_POOL,
  },
  // What the arena and the menus draw with: the boxing clips of the other games' skeletons, the menu's scripts and the
  // street's neon signs.
  scene: short({
    clips: CLIP_KEYS.map((key) => {
      const { duration, base, frames } = POSE_CLIPS[key];
      return {
        key,
        ...CLIPS[key],
        duration,
        frames: frames.map((frame) => ({
          t: frame.t,
          pose: mergePose(base, frame.pose),
        })),
      };
    }),
    glyphs: GLYPHS,
    duel: BEATS,
    preview: SEGMENTS,
    builder: MODEL_BUILDER_VERSION,
  }),
};

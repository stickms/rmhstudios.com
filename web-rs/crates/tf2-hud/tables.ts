/** The lists of lib/tf2-hud that Rust takes as data (`pnpm games:tables tf2-hud`). */
import { CLASS_MAX_HEALTH, FIXTURE_PRESETS, TF2_CLASSES } from '@/lib/tf2-hud/fixtures';
import { DEFAULT_WEAPON, EVENTS, SITUATIONS, WEAPONS } from '@/lib/tf2-hud/game-state';
import { TF_LANGUAGES } from '@/lib/tf2-hud/localisation';
import { PAGE_GROUPS, PAGES } from '@/lib/tf2-hud/pages';
import { CLIP_SIZE, RESERVE_MAX } from '@/lib/tf2-hud/play/ammo';

export default {
  play: {
    classes: TF2_CLASSES.map((id) => ({
      id,
      health: CLASS_MAX_HEALTH[id],
      clip: CLIP_SIZE[id],
      reserve: RESERVE_MAX[id],
      weapon: DEFAULT_WEAPON[id],
    })),
    presets: FIXTURE_PRESETS,
    weapons: WEAPONS,
    events: EVENTS,
    situations: SITUATIONS,
  },
  pages: { groups: PAGE_GROUPS, pages: PAGES },
  languages: TF_LANGUAGES,
};

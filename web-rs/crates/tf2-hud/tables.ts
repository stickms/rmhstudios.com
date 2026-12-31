/** The lists of lib/tf2-hud that Rust takes as data (`pnpm games:tables tf2-hud`). */
import { CLASS_MAX_HEALTH, FIXTURE_PRESETS, TF2_CLASSES } from '@/lib/tf2-hud/fixtures';
import { DEFAULT_WEAPON, EVENTS, SITUATIONS, WEAPONS } from '@/lib/tf2-hud/game-state';
import { ALIGNMENTS, CONTROL_NAMES, PROPERTY_NAMES } from '@/lib/tf2-hud/kv/completions';
import { TF_LANGUAGES } from '@/lib/tf2-hud/localisation';
import { PAGE_GROUPS, PAGES } from '@/lib/tf2-hud/pages';
import { CLIP_SIZE, RESERVE_MAX } from '@/lib/tf2-hud/play/ammo';

/** The first and last character of each run of those that `SHAPED` of scene/paint.ts matches. The browser asks its own. */
function shaped(): number[] {
  const pattern = /\p{M}|\u200d|[\u0590-\u109f\ufb1d-\ufefc]|\p{Extended_Pictographic}/u;
  const edges: number[] = [];
  let inside = false;
  for (let c = 0; c <= 0x110000; c++) {
    const is = c < 0x110000 && (c < 0xd800 || c > 0xdfff) && pattern.test(String.fromCodePoint(c));
    if (is !== inside) edges.push(is ? c : c - 1);
    inside = is;
  }
  return edges;
}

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
  words: { controls: CONTROL_NAMES, properties: PROPERTY_NAMES, alignments: ALIGNMENTS },
  shaped: shaped(),
};

/**
 * What RMHCharacters in Rust takes from the TypeScript app as data (`pnpm games:tables`): the two systems' rules. Two
 * shapes are changed on the way, because a compiled table has one type for each field: a resource's values are all
 * text, and a feat's ability minimums are pairs.
 */
import { DND5E_DATA } from '@features/rmhcharacters/engine/dnd5e/data';
import { PF2E_DATA } from '@features/rmhcharacters/engine/pf2e/data';

export default {
  dnd5e: {
    ...DND5E_DATA,
    classes: DND5E_DATA.classes.map((c) => ({
      ...c,
      ...(c.resources
        ? {
            resources: c.resources.map((r) => ({ ...r, values: r.values.map((v) => (v === 0 ? '' : String(v))) })),
          }
        : {}),
    })),
    feats: DND5E_DATA.feats.map((f) => ({
      ...f,
      ...(f.prereqAbilities ? { prereqAbilities: Object.entries(f.prereqAbilities) } : {}),
    })),
  },
  pf2e: {
    ...PF2E_DATA,
    // The second boost of every background is a free one.
    backgrounds: PF2E_DATA.backgrounds.map((b) => ({ ...b, boosts: b.boosts[0] })),
  },
};

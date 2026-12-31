/**
 * What Temple of Joy in Rust takes from the TypeScript game as data (`pnpm games:tables temple-of-joy`): each entry is
 * written to `data/<name>.json`.
 */
import { BLESSINGS, BLESSING_KINDS } from '@/lib/temple-of-joy/data/blessings';
import { GLOBES } from '@/lib/temple-of-joy/data/globes';
import { HALO_OUTCOMES } from '@/lib/temple-of-joy/data/halos';
import { LEGACY } from '@/lib/temple-of-joy/data/legacy';
import { SOURCES } from '@/lib/temple-of-joy/data/sources';
import { DEVOTION_TROPHIES, JOY_TROPHY_TIERS, OWN_TIERS, TROPHIES } from '@/lib/temple-of-joy/data/trophies';
import { SAINTS, STALL_NAMES, STALL_SHARE } from '@/lib/temple-of-joy/minigames/choir';
import { GOODS } from '@/lib/temple-of-joy/minigames/exchange';
import { SEEDS, SOILS } from '@/lib/temple-of-joy/minigames/garden';
import { PRAYERS } from '@/lib/temple-of-joy/minigames/hours';
import { MANNA_KINDS } from '@/lib/temple-of-joy/minigames/manna';
import { LEGACY_VIGIL } from '@/lib/temple-of-joy/tick';

export default {
  sources: SOURCES,
  blessings: BLESSINGS,
  legacy: LEGACY,
  trophies: TROPHIES.map((t) => ({ ...t, devout: DEVOTION_TROPHIES.has(t.id) })),
  world: {
    globes: GLOBES,
    halos: HALO_OUTCOMES,
    seeds: SEEDS,
    soils: SOILS,
    saints: SAINTS,
    stallShare: STALL_SHARE,
    stallNames: STALL_NAMES,
    goods: GOODS,
    prayers: PRAYERS,
    manna: MANNA_KINDS,
    blessingKinds: BLESSING_KINDS,
    ownTiers: OWN_TIERS,
    joyTiers: JOY_TROPHY_TIERS,
    vigil: LEGACY_VIGIL,
  },
};

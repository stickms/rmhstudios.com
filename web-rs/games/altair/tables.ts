/**
 * What Altair in Rust takes from the TypeScript game as data (`pnpm games:tables`): each entry is written to
 * `data/<name>.json`. What is computed (scaling curves, heat modifiers, spawn budget) is ported by hand in
 * `src/engine/data.rs`.
 */
import { BOSSES } from '@features/altair/engine/data/bosses';
import { CATALYSTS } from '@features/altair/engine/data/catalysts';
import { CLASSES } from '@features/altair/engine/data/classes';
import { CODEX } from '@features/altair/engine/data/codex';
import { ENEMIES } from '@features/altair/engine/data/enemies';
import { HEAT_MAX } from '@features/altair/engine/data/heat';
import { META_UPGRADES } from '@features/altair/engine/data/meta-upgrades';
import { PASSIVES } from '@features/altair/engine/data/passives';
import * as waves from '@features/altair/engine/data/waves';
import { EVOLVED_WEAPONS, WEAPONS } from '@features/altair/engine/data/weapons';
import * as sprites from '@features/altair/engine/engine/sprites/sprite-defs';

export default {
  bosses: BOSSES,
  catalysts: CATALYSTS,
  classes: CLASSES,
  codex: CODEX,
  enemies: ENEMIES,
  metaUpgrades: META_UPGRADES,
  passives: PASSIVES,
  waves: {
    threatCosts: Object.entries(waves.ENEMY_THREAT_COSTS),
    timeline: waves.WAVE_TIMELINE,
    hordeSurges: waves.HORDE_SURGES.map((s) => ({ ...s, composition: Object.entries(s.composition) })),
    maxActiveEnemies: waves.MAX_ACTIVE_ENEMIES,
    hordeSurgeMinRadius: waves.HORDE_SURGE_MIN_RADIUS,
    hordeSurgeMaxRadius: waves.HORDE_SURGE_MAX_RADIUS,
    heatMax: HEAT_MAX,
  },
  weapons: { weapons: WEAPONS, evolved: EVOLVED_WEAPONS },
  sprites: {
    sheets: sprites.getAllSpriteEntries(),
    weaponIcons: sprites.WEAPON_ICON_SRC,
    passiveIcons: sprites.PASSIVE_ICON_SRC,
    catalystIcons: sprites.CATALYST_ICON_SRC,
    pickupFrames: sprites.PICKUP_FRAMES,
    tileFrames: sprites.TILE_FRAMES,
    allTileFrames: sprites.ALL_TILE_FRAMES,
    propFrames: sprites.PROP_FRAMES,
    propDamagedFrames: sprites.PROP_DAMAGED_FRAMES,
    structurePropFrames: sprites.STRUCTURE_PROP_FRAMES,
    structurePropDamagedFrames: sprites.STRUCTURE_PROP_DAMAGED_FRAMES,
    playerScale: sprites.PLAYER_SCALE,
    pickupScale: sprites.PICKUP_SCALE,
    propScale: sprites.PROP_SCALE,
    summonScale: sprites.SUMMON_SCALE,
  },
};

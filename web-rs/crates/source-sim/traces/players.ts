/**
 * Records the TypeScript `GameWorld` running players with stock loadouts (movement, the weapon base,
 * damage, death, healing, afterburn, respawning) for `tests/players_traces.rs`. The weapons that are in Rust are
 * registered (the rest stay `StubWeapon`s). Run with `web-rs/crates/source-sim/traces/run.sh players`; `DEBUG=seed,tick` prints a tick.
 */
import { registerBuildings } from '../../../../lib/tf2-game/sim/buildings';
import { registerWeapon } from '../../../../lib/tf2-game/sim/weapon-api';
import { STOCK_WEAPON_FACTORIES } from '../../../../lib/tf2-game/sim/weapons';
import { run } from './match';
import { writeFixture } from './record';

// The weapons that are in Rust (`game::weapons::stock_kind`); the rest stay `StubWeapon`s in both.
for (const name of [
  'scattergun',
  'shotgun_primary',
  'shotgun_soldier',
  'shotgun_hwg',
  'shotgun_pyro',
  'pistol',
  'pistol_scout',
  'smg',
  'syringegun_medic',
  'rocketlauncher',
  'grenadelauncher',
  'revolver',
  'pipebomblauncher',
  'bat',
  'shovel',
  'fireaxe',
  'club',
  'bonesaw',
  'bottle',
  'fists',
  'knife',
  'wrench',
  'minigun',
  'sniperrifle',
  'medigun',
  'invis',
  'pda_spy',
  'flamethrower',
])
  registerWeapon(`tf_weapon_${name}`, STOCK_WEAPON_FACTORIES[`tf_weapon_${name}`]!);
// The Engineer's PDAs and builder, and the sapper.
registerBuildings();

writeFixture(process.argv[2]!, { runs: Array.from({ length: Number(process.env.RUNS ?? 14) }, (_, i) => run(i + 1)) });

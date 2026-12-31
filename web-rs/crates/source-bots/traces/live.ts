/**
 * Records the TypeScript's bots in the TypeScript's world, with what `source-sim` has of it in Rust, for
 * `tests/live_traces.rs`: there both halves are Rust, and where everybody is must stay the same.
 * `web-rs/crates/source-bots/traces/run.sh live`. `RUNS` and `TICKS` for more.
 */
import { writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { clearNavCache, getBotManager } from '../../../../lib/tf2-game/bots/brain/manager';
import { TFBotBrain } from '../../../../lib/tf2-game/bots/brain/tf-bot-brain';
import { loadMap } from '../../../../lib/tf2-game/sim/map-loader';
import { registerWeapon } from '../../../../lib/tf2-game/sim/weapon-api';
import { STOCK_WEAPON_FACTORIES } from '../../../../lib/tf2-game/sim/weapons';
import { GameWorld } from '../../../../lib/tf2-game/sim/world';
import '../../../../lib/tf2-game/sim/entities/logic';
import '../../../../lib/tf2-game/sim/triggers';
import '../../../../lib/tf2-game/sim/pickups';
import { hashNumbers, rng, writeFixture } from '../../source-sim/traces/record';
import { makeMap } from './maps';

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
Object.assign(globalThis, {
  botSpy: {
    // No buildings in Rust yet.
    build: () => false,
    disguise: (f: (...a: unknown[]) => unknown, ...a: unknown[]) => f(...a),
  },
});

const out = process.argv[2]!;
const TICKS = Number(process.env.TICKS ?? 2000);
const LEVELS = ['easy', 'normal', 'hard', 'expert'] as const;
/** Ticks to a hash. */
const CHUNK = Number(process.env.CHUNK ?? 50);

function run(seed: number) {
  const r = rng(seed * 17 + 3);
  const file = makeMap('live', seed + 200);
  const name = `live${seed}.bsp`;
  writeFileSync(join(dirname(out), name), file);
  clearNavCache();
  const map = loadMap(file, { name });
  const world = new GameWorld({
    map,
    options: { seed: seed + 5, rules: { preroundTime: 1, instantRespawn: seed % 2 === 0, respawnWaveTime: 3 } },
  });
  // `REFLECTS=0`: `source-sim` forgets that a projectile was blown back while it explodes, and gives no mini-crit.
  if (process.env.REFLECTS === '0') world.isDeflected = () => false;
  const bots = Array.from({ length: 10 }, (_, i) => {
    const player = world.addPlayer(`p${i}`, { bot: true });
    const [team, any] = [2 + (i % 2), 1 + Math.floor(r() * 9)];
    // In every other match they keep their classes, with one Medic a team: `source-sim` gives a Medic who heals a
    // Medic who heals somebody faster not the speed of the last.
    const keeps = seed % 2 === 1;
    const cls = !keeps ? any : i < 2 ? 5 : any === 5 ? 8 : any;
    if (keeps) getBotManager(world).fixedClass.set(player.id, cls);
    player.requestTeam(team);
    player.requestClass(cls);
    const level = LEVELS[(i + seed) % 4]!;
    return { player, team, cls, keeps, level, brain: new TFBotBrain(player, { difficulty: level }) };
  });
  const chunks: number[] = [];
  let all: number[] = [];
  for (let tick = 0; tick < TICKS; tick++) {
    for (const { player, brain } of bots) {
      // Who hurt a player last cannot be asked in Rust yet.
      const own = player.recentDamager;
      player.recentDamager = () => null;
      const cmd = brain.think(world, player);
      player.recentDamager = own;
      all.push(cmd.forwardMove, cmd.sideMove, cmd.buttons, cmd.weaponSelect, cmd.viewAngles.x, cmd.viewAngles.y);
      world.queueCommand(player.id, {
        ...cmd,
        viewAngles: { ...cmd.viewAngles },
        commandNumber: tick + 1,
        tickCount: world.tickCount,
        randomSeed: (tick * 31) & 0x7fffffff,
      });
    }
    world.step();
    world.events.length = 0;
    for (const { player: p } of bots) all.push(p.origin.x, p.origin.y, p.origin.z, p.health, p.playerClass);
    if (tick % CHUNK === CHUNK - 1) {
      if (process.env.DEBUG === `${seed},${tick}`) console.error(all.join(' '));
      chunks.push(hashNumbers(all));
      all = [];
    }
  }
  if (process.env.DEBUG)
    console.error(
      name,
      bots
        .map(
          ({ player: p, brain }) =>
            `${p.playerClass}:${p.stats.kills}/${p.stats.deaths}/${Math.round(brain.stats.distanceMoved)}`,
        )
        .join(' '),
    );
  return { map: name, seed, bots: bots.map((b) => [b.team, b.cls, b.level, b.keeps]), chunk: CHUNK, chunks };
}

writeFixture(out, {
  runs: Array.from({ length: Number(process.env.RUNS ?? 2) }, (_, i) => run(i + Number(process.env.FROM ?? 0))),
});

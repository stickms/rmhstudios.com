/**
 * Records matches of the TypeScript's bots in the TypeScript's world for `tests/bots_traces.rs`: every ten ticks a hash
 * of what they pressed and of where they are. `RUNS` and `TICKS` for more; `DEBUG=seed,block` prints the ticks of a block.
 */
import { NAV_HULL_CS, NavGenerator } from '../../../../lib/tf2-game/bots/nav/generate';
import { decodeNavMesh, encodeNavMesh } from '../../../../lib/tf2-game/bots/nav/serialize';
import { getBotManager } from '../../../../lib/tf2-game/bots/brain/manager';
import { boxBrush } from '../../../../lib/tf2-game/sim/__fixtures__/box-world';
import { BoxWorld } from '../../../../lib/tf2-game/sim/__fixtures__/box-world';
import { CsBotBrain } from '../../../../lib/csgo-game/bots/cs-bot-brain';
import type { CsPlayer } from '../../../../lib/csgo-game/player';
import { CsWorld } from '../../../../lib/csgo-game/world';
import {
  asMapCollision,
  csBrushes,
  csEntities,
  csNavBsp,
  setupCs,
} from '../../../../lib/csgo-game/__fixtures__/cs-world';
import { hashNumbers, writeFixture } from '../../source-cs/traces/record';

setupCs();
const RUNS = Number(process.env.RUNS ?? 8);
const TICKS = Number(process.env.TICKS ?? 6000);
const debug = (process.env.DEBUG ?? '').split(',').map(Number);
const LEVELS = ['easy', 'normal', 'hard', 'expert'] as const;
// Two walls more than the tests' map, so that not everybody sees everybody.
const brushes = csBrushes([
  boxBrush({ x: -900, y: -500, z: 0 }, { x: -860, y: 500, z: 200 }),
  boxBrush({ x: 860, y: -500, z: 0 }, { x: 900, y: 500, z: 200 }),
]);
const nav = encodeNavMesh(
  new NavGenerator(csNavBsp(), asMapCollision(new BoxWorld(brushes)), { hull: NAV_HULL_CS }).run(),
);

/** Two matches of the even sides and two in which the Terrorists are far better, so that the bomb is planted. */
const level = (seed: number, i: number) =>
  seed % 4 < 2 ? LEVELS[(i + (i >> 2) + seed) % 4]! : i % 2 ? 'easy' : 'expert';

function run(seed: number) {
  const world = new CsWorld({
    collision: new BoxWorld(brushes),
    entities: csEntities(),
    mode: seed % 3 === 0 ? 'dm' : 'de',
    settings: { freezeTime: 2, roundRestartDelay: 1, startMoney: seed % 2 ? 800 : 8000, c4Timer: 15 },
    options: { seed: seed * 131, isServer: true, lagCompensation: true, friendlyFire: false },
  });
  getBotManager(world).setMesh(decodeNavMesh(nav));
  const bots = Array.from({ length: 10 }, (_, i) => {
    const p = world.addPlayer(`p${i}`, { bot: true }) as CsPlayer;
    p.requestTeam(2 + (i % 2));
    p.requestClass(1);
    return { p, brain: new CsBotBrain(p, { difficulty: level(seed, i) }) };
  });
  const said: Record<string, number> = {};
  const hashes: number[] = [];
  let block: number[] = [];
  for (let t = 0; t < TICKS; t++) {
    for (const { p, brain } of bots) {
      const cmd = brain.think(world, p);
      cmd.commandNumber = t + 1;
      cmd.tickCount = world.tickCount + 1;
      cmd.randomSeed = (((t + 1) * 2654435761 + p.id) >>> 0) >>> 1;
      block.push(cmd.forwardMove, cmd.sideMove, cmd.buttons, cmd.weaponSelect, cmd.viewAngles.x, cmd.viewAngles.y);
      world.queueCommand(p.id, cmd);
    }
    world.step();
    for (const e of world.drainEvents() as { type: string; kind?: string }[])
      if (e.type === 'cs_bomb') said[e.kind!] = (said[e.kind!] ?? 0) + 1;
    for (const { p } of bots) block.push(p.origin.x, p.origin.y, p.origin.z, p.health, p.money, p.activeSlot);
    if (t % 10 === 9) {
      if (debug[0] === seed && debug[1] === (t - 9) / 10) console.error(JSON.stringify(block));
      hashes.push(hashNumbers(block));
      block = [];
    }
  }
  const rounds = world.csRules.roundSerial;
  const stats = bots.map(({ p }) => p.stats);
  console.error(
    seed,
    'rounds',
    rounds,
    'kills',
    stats.reduce((n, s) => n + s.kills, 0),
    said,
  );
  return { seed, hashes };
}

const plain = (b: (typeof brushes)[number]) => {
  const n = b as unknown as {
    mins: { x: number; y: number; z: number };
    maxs: { x: number; y: number; z: number };
    surfaceName?: string;
  };
  return [n.mins.x, n.mins.y, n.mins.z, n.maxs.x, n.maxs.y, n.maxs.z, n.surfaceName ?? ''];
};
writeFixture(process.argv[2]!, {
  brushes: brushes.map(plain),
  entities: csEntities().map((e) => e.props),
  nav: Buffer.from(nav).toString('hex'),
  runs: Array.from({ length: RUNS }, (_, i) => run(i + 1)),
});

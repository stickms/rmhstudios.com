/**
 * Runs of Altair played by the TypeScript `SoloRun`, for the Rust one to replay (`scripts/web-rs/traces.ts`,
 * `tests/traces.rs`). A run is long and its state large, so this is a format of its own, not `kit::trace`'s: each line
 * is one run, with the log the server would be sent and, every `every` steps, a hash of each part of the whole state.
 *
 *   pnpm games:traces altair                                  # the runs the crate's tests keep
 *   pnpm games:traces altair 200                              # that many, played and compared now
 *   ALTAIR_EVERY=1 pnpm games:traces altair 200               # to find the first step that differs
 *   ALTAIR_DUMP=<seed>:<step> pnpm games:traces altair        # to see the fields that differ there
 *
 * The player is scripted: it picks up, flees and circles, takes upgrades toward an evolution, rerolls, banishes and
 * resizes the window. Two seeds in three have a loadout far beyond any that can be bought, so that bosses, evolutions
 * and victory come up; the rest die as players do.
 */
import { CLASSES } from '@features/altair/engine/data/classes';
import { CATALYSTS } from '@features/altair/engine/data/catalysts';
import { WEAPONS } from '@features/altair/engine/data/weapons';
import { createInputState } from '@features/altair/engine/engine/input';
import { getPositionHistoryAccum } from '@features/altair/engine/engine/player-system';
import { createSeededRng } from '@features/altair/engine/engine/rng';
import { SoloRun } from '@features/altair/engine/solo/solo-run';
import type { SoloLoadout } from '@features/altair/engine/solo/solo-log';
import { useAltairGameStore, type UpgradeChoice } from '@features/altair/engine/stores/game-store';

/** mulberry32's step: the state after `n` draws is `seed + n * STEP`, so the next draw says where the stream stands. */
const STEP = 0x6d2b79f5;

/** null, undefined, false and what is not finite are all "not there", on both sides. */
const absent = (v: unknown) => v === undefined || v === null || v === false || (typeof v === 'number' && !isFinite(v));

const scratch = new DataView(new ArrayBuffer(8));

/** FNV-1a over a value: numbers by their bits, keys in order. `tests/traces.rs` walks its values the same way. */
function hash(value: unknown): string {
  let h = 0x811c9dc5;
  const byte = (b: number) => {
    h = Math.imul(h ^ b, 0x01000193);
  };
  const text = (s: string) => {
    for (const b of Buffer.from(s)) byte(b);
    byte(0);
  };
  const walk = (v: unknown) => {
    if (absent(v) && v !== false) byte(0x6e);
    else if (typeof v === 'number') {
      byte(0x64);
      scratch.setFloat64(0, v, true);
      for (let i = 0; i < 8; i++) byte(scratch.getUint8(i));
    } else if (typeof v === 'string') {
      byte(0x73);
      text(v);
    } else if (typeof v === 'boolean') byte(v ? 0x74 : 0x66);
    else if (Array.isArray(v) || v instanceof Set) {
      byte(0x5b);
      for (const item of v) walk(item);
      byte(0x5d);
    } else {
      byte(0x7b);
      const o = v as Record<string, unknown>;
      for (const key of Object.keys(o).sort()) {
        if (key === 'animState' || absent(o[key])) continue;
        text(key);
        walk(o[key]);
      }
      byte(0x7d);
    }
  };
  walk(value);
  return (h >>> 0).toString(16);
}

/** The state whole, as JSON that loses no bit of a number. */
function written(value: unknown): unknown {
  if (typeof value === 'number') return isFinite(value) ? `#${Object.is(value, -0) ? '-0' : value}` : null;
  if (Array.isArray(value) || value instanceof Set) return [...value].map(written);
  if (value === null || typeof value !== 'object') return value;
  return Object.fromEntries(
    Object.entries(value)
      .filter(([k, v]) => k !== 'animState' && !absent(v))
      .map(([k, v]) => [k, written(v)]),
  );
}

const STORE_KEYS = [
  'phase',
  'hp',
  'maxHp',
  'xp',
  'level',
  'kills',
  'totalKills',
  'coins',
  'coinBreakdown',
  'timeSurvived',
  'weapons',
  'passives',
  'catalysts',
  'selectedClassId',
  'effectiveStats',
  'upgradeChoices',
  'rerollsRemaining',
  'banishesRemaining',
  'banishedIds',
  'revivalsRemaining',
  'bossActive',
  'bossesDefeatedThisRun',
  'doubleTime',
  'heat',
  'killMilestonesHit',
] as const;

/** The whole state, in parts, so that a difference says where. */
function parts(run: SoloRun, seed: number, draws: number): Record<string, unknown> {
  const w = run.world;
  const rt = run.rt;
  const s = useAltairGameStore.getState() as unknown as Record<string, unknown>;
  const inner = run as unknown as { simCam: unknown; tileGen: unknown };
  const {
    player,
    enemies,
    projectiles,
    pickups,
    particles,
    meleeHitboxes,
    auras,
    summons,
    pools,
    camera,
    inputState,
    weapons,
    passives,
    catalysts,
    ...world
  } = w;
  const boss = rt.bossState;
  return {
    world: { ...world, tick: run.tick, ended: run.ended },
    rng: createSeededRng((seed + Math.imul(draws, STEP)) >>> 0)(),
    player,
    enemies,
    projectiles,
    pickups,
    particles,
    meleeHitboxes,
    auras,
    summons,
    pools,
    camera,
    simCam: inner.simCam,
    input: inputState,
    inventory: { weapons, passives, catalysts },
    store: Object.fromEntries(STORE_KEYS.map((k) => [k, s[k]])),
    props: run.tileGen.getDamageableProps(),
    ability: rt.abilityState,
    catalystStates: rt.catalystStates,
    wave: rt.waveState,
    boss: boss ? { ...boss, entity: boss.entity } : null,
    historyAccum: getPositionHistoryAccum(),
  };
}

/** Upgrades toward an evolution: the first weapon, then the others, then the catalysts that evolve them. */
function score(choice: UpgradeChoice, held: { weaponId: string }[], roll: number): number {
  const evolves = (id: string) => held.some((w) => CATALYSTS.find((c) => c.id === id)?.evolvesWeaponId === w.weaponId);
  switch (choice.type) {
    case 'upgrade_weapon':
      return 90;
    case 'upgrade_catalyst':
      return evolves(choice.catalystId) ? 80 : 40;
    case 'new_catalyst':
      return evolves(choice.catalystId) ? 70 : 20;
    case 'new_weapon':
      return held.length < 2 && WEAPONS.find((w) => w.id === choice.weaponId)?.evolvedWeaponId ? 60 : 1 + roll * 8;
    case 'upgrade_passive':
      return 30 + roll * 20;
    case 'new_passive':
      return 25 + roll * 20;
    case 'gold':
      return 5;
  }
}

/** The loadouts: what can be bought, and what cannot but passes the server's bounds. */
function loadoutFor(seed: number): SoloLoadout {
  const heat = seed % 4 === 3 ? seed % 11 : 0;
  const strong = seed % 3 !== 0;
  return {
    rerolls: seed % 4,
    banishes: (seed >> 1) % 4,
    revival: strong ? 2 : seed % 2,
    extraChoice: seed % 2 === 0,
    catalystAffinity: seed % 3,
    greed: seed % 6,
    ...(strong
      ? {
          stats: {
            maxHpPercent: seed % 3 === 1 ? 1000 : 300,
            hpRegen: seed % 3 === 1 ? 400 : 8,
            armor: 20,
            mightPercent: seed % 3 === 1 ? 600 : 200,
            growthPercent: 300,
            attackSpeedPercent: 60,
            pickupRange: 200,
            pierce: seed % 2,
            luckPercent: 50,
            moveSpeedPercent: 10,
          },
        }
      : seed % 6 === 3
        ? {
            stats: {
              maxHpPercent: 30,
              mightPercent: 12,
              hpRegen: 0.6,
              growthPercent: 18,
              armor: 2,
            },
          }
        : {}),
    ...(heat ? { heat } : {}),
  };
}

export function line(seed: number): string {
  const every = Number(process.env.ALTAIR_EVERY ?? 60);
  const [dumpSeed, dumpStep] = (process.env.ALTAIR_DUMP ?? '').split(':').map(Number);
  // The crate's own runs are shorter: its tests also run without optimisation.
  const limit = Number(process.env.ALTAIR_STEPS ?? (seed <= 12 ? (seed === 1 || seed === 4 ? 20_000 : 9_000) : 40_000));

  const random = createSeededRng(Math.imul(seed, 2654435761) >>> 0);
  const upTo = (n: number) => Math.floor(random() * n);
  const runSeed = Math.imul(seed, 1597334677) >>> 0;
  const live = createInputState();
  const run = new SoloRun({
    setup: {
      seed: runSeed,
      classId: CLASSES[seed % CLASSES.length]!.id,
      doubleTime: seed % 5 !== 0,
      loadout: loadoutFor(seed),
    },
    viewport: seed % 7 === 0 ? { w: 390, h: 844 } : { w: 1280, h: 720 },
    inputSource: () => live,
  });
  // A stick a hair below the middle is -0 in the browser and 0 in the log the server replays. The replay is what counts.
  const set = run.setInput.bind(run);
  run.setInput = (mdx, mdy, keys) => set(mdx + 0, mdy + 0, keys);
  // Count the draws, so that the stream's place can be said.
  let draws = 0;
  const inner = run as unknown as { rng: () => number };
  const source = inner.rng;
  inner.rng = () => {
    draws++;
    return source();
  };

  const digests: string[] = [];
  let dump: unknown;
  const digest = () => {
    const state = parts(run, runSeed, draws);
    digests.push(`[${run.tick},${JSON.stringify(Object.values(state).map(hash).join(' '))}]`);
    if (seed === dumpSeed && run.tick === dumpStep) dump = written(state);
  };
  digest();

  let heading = 0;
  let turn = 1;
  let hold = 0;
  let crashed: string | undefined;
  while (run.tick < limit && run.ended === null) {
    const store = useAltairGameStore.getState();
    if (store.phase === 'upgrading') {
      if (random() < 0.15) {
        if (run.reroll()) continue;
      }
      if (random() < 0.1 && run.banish(upTo(store.upgradeChoices.length))) continue;
      const choices = useAltairGameStore.getState().upgradeChoices;
      if (!choices.length) break;
      const blind = random() < 0.1;
      let best = upTo(choices.length);
      if (!blind) {
        const scores = choices.map((c) => score(c, run.world.weapons, random()));
        best = scores.indexOf(Math.max(...scores));
      }
      run.pick(best);
      continue;
    }

    if (hold-- <= 0) {
      hold = 10 + upTo(40);
      const { player, enemies, pickups } = run.world;
      let x = 0;
      let y = 0;
      for (const e of enemies) {
        const dx = player.x - e.x;
        const dy = player.y - e.y;
        const d = Math.max(400, dx * dx + dy * dy);
        if (!e.isDead && d < 160 * 160) {
          x += dx / d;
          y += dy / d;
        }
      }
      let near: { x: number; y: number } | undefined;
      let nearest = 900 * 900;
      for (const p of pickups) {
        const d = (p.x - player.x) ** 2 + (p.y - player.y) ** 2;
        if (d < nearest) {
          nearest = d;
          near = p;
        }
      }
      const boss = enemies.find((e) => e.isBoss && !e.isDead);
      if (random() < 0.05) turn = -turn;
      heading += turn * (0.3 + random() * 0.6);
      // A strong player goes round a boss closely, so that its weapons reach.
      if (seed % 3 === 1 && boss && random() < 0.9) {
        const to = Math.atan2(boss.y - player.y, boss.x - player.x);
        heading = Math.hypot(boss.x - player.x, boss.y - player.y) > 60 ? to : to + turn * 1.4;
        hold = Math.min(hold, 6);
      } else if (x || y) heading = Math.atan2(y, x) + turn * 0.9;
      else if (near && random() < 0.8) heading = Math.atan2(near.y - player.y, near.x - player.x);
      live.keys.clear();
      live.dx = 0;
      live.dy = 0;
      const kind = random();
      if (kind < 0.5) {
        live.dx = Math.cos(heading) * (0.3 + random());
        live.dy = Math.sin(heading) * (0.3 + random()) * (random() < 0.05 ? -0.001 : 1);
        const len = Math.hypot(live.dx, live.dy);
        if (len > 1) {
          live.dx /= len;
          live.dy /= len;
        }
      } else if (kind < 0.97) {
        if (Math.cos(heading) > 0.38) live.keys.add(random() < 0.5 ? 'd' : 'arrowright');
        if (Math.cos(heading) < -0.38) live.keys.add(random() < 0.5 ? 'a' : 'arrowleft');
        if (Math.sin(heading) > 0.38) live.keys.add(random() < 0.5 ? 's' : 'arrowdown');
        if (Math.sin(heading) < -0.38) live.keys.add(random() < 0.5 ? 'w' : 'arrowup');
      }
      if (random() < 0.004) run.setViewport(200 + upTo(2400), 200 + upTo(1400));
    }
    try {
      if (!run.step()) break;
    } catch (error) {
      // The TypeScript engine can throw: a revive inside the enemy shots' loop removes entries from under it. The run
      // ends before that step, which leaves a half-made state that is not compared.
      crashed = String(error);
      break;
    }
    if (run.tick % every === 0 || (seed === dumpSeed && run.tick === dumpStep)) digest();
  }
  if (crashed === undefined) digest();

  const head = JSON.stringify({
    seed,
    log: run.toLog(),
    result: run.result(),
    crashed,
    dump,
  });
  return `${head.slice(0, -1)},"digests":[${digests.join(',')}]}\n`;
}

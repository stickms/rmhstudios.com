/**
 * Runs of Neon Driftway played by the TypeScript engine, for the Rust one to repeat (`scripts/web-rs/traces.ts`).
 * `Math.random` is mulberry32 from a state the line carries (`noise`), sine and cosine are taken to single precision,
 * and the road's seed is given. Half the runs begin
 * far along with more HP, so that trucks, weaving barriers and aggressive cars come up; some are online, for the
 * ability pickups; one act in ten is picked blind, so that refusals are compared.
 */
import { NO_NDW_ASSIST, type NdwAssistFlags } from '@/lib/neon-driftway/assist-profile';
import { NeonDriftwayEngine } from '@/lib/neon-driftway/game';
import { SeededRNG } from '@/lib/neon-driftway/rng';
import type { InputState, LevelId } from '@/lib/neon-driftway/types';

/** One draw of mulberry32 from `from.s`, which moves on: `Math.random` and the driver's own choices. */
function draw(from: { s: number }): number {
  const rng = new SeededRNG(from.s);
  const value = rng.next();
  from.s = (rng as unknown as { state: number }).state;
  return value;
}

/** The engine as the Rust one writes itself: its private fields too, the level and the other cars left out. */
function state(game: NeonDriftwayEngine, noise: number) {
  const {
    level: _level,
    rng,
    remotePlayers: _remote,
    obstacles,
    nextObstacleId: _ids,
    ABILITY_SPAWN_MIN_ELAPSED: _a,
    ABILITY_SPAWN_GUARANTEE_INTERVAL: _b,
    MAX_ABILITY_CHARGES: _c,
    ...rest
  } = game as unknown as Record<string, unknown>;
  return structuredClone({
    ...rest,
    obstacles,
    rng: (rng as { state: number }).state,
    noise,
  });
}

const input = (held: Partial<InputState>): InputState => ({
  up: false,
  down: false,
  left: false,
  right: false,
  steer: 0,
  boost: false,
  pause: false,
  restart: false,
  ability: false,
  ...held,
});

export function* trace(seed: number): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const dice = { s: (seed * 7919 + 13) | 0 };
  const noise = { s: (seed * 104729 + 7) | 0 };
  const upTo = (n: number) => Math.floor(draw(dice) * n);
  const { random, sin, cos } = Math;
  const now = () => draw(noise);
  const game = new NeonDriftwayEngine();
  Math.random = now;
  // To single precision, as the Rust engine takes them: their last bits are the machine's library's.
  Math.sin = (x) => Math.fround(sin(x));
  Math.cos = (x) => Math.fround(cos(x));
  try {
    const level = (1 + (seed % 3)) as LevelId;
    const start = (lvl: LevelId, road: number) => {
      game.startLevel(lvl);
      game.seed = road;
      game.rng = new SeededRNG(road);
    };
    // `startLevel` draws a seed of its own, which is then replaced: the noise goes back to where it was.
    const quietly = (run: () => void) => {
      const was = noise.s;
      run();
      noise.s = was;
    };
    quietly(() => start(level, (seed * 2654435761) >>> 0));
    yield [state(game, noise.s)];

    const strong = seed % 2 === 1;
    if (strong) {
      game.distance = 200 + upTo(1200);
      game.car.hp = game.car.maxHp = 40;
      yield [{ skip: { distance: game.distance, hp: 40 } }, state(game, noise.s)];
    }
    if (seed % 4 === 3) {
      game.isMultiplayer = true;
      yield [{ multiplayer: true }, state(game, noise.s)];
    }
    if (seed % 5 === 4) {
      const flags: NdwAssistFlags =
        seed % 2 ? { active: true, speedScale: 0.7, calm: true, colorSafe: false } : { ...NO_NDW_ASSIST };
      game.setAssist(flags);
      yield [{ assist: flags }, state(game, noise.s)];
    }

    let held = input({ up: true });
    for (let step = 0; step < 320; step++) {
      if (upTo(10) === 0) {
        const pick = upTo(5);
        if (pick === 0) yield ['pause', game.pause() ? state(game, noise.s) : null];
        else if (pick === 1) {
          const paused = game.state === 'paused';
          game.resume();
          yield ['resume', paused ? state(game, noise.s) : null];
        } else if (pick === 2) yield ['continue', game.continueEndless() ? state(game, noise.s) : null];
        else if (pick === 3) {
          const slowed = game.isSlowed;
          game.applySlowdown();
          yield ['slowdown', slowed ? null : state(game, noise.s)];
        } else {
          const act = { dt: 1 / 60, input: input({ pause: true }), frames: 1 };
          game.update(act.dt, act.input);
          yield [{ step: act }, state(game, noise.s)];
        }
        continue;
      }
      if (game.state === 'gameOver') break;
      if (game.state === 'levelComplete') {
        if (!game.continueEndless()) break;
        yield ['continue', state(game, noise.s)];
        continue;
      }
      if (upTo(4) === 0) {
        held = input({
          up: draw(dice) < 0.85,
          down: draw(dice) < 0.08,
          left: draw(dice) < 0.25,
          right: draw(dice) < 0.25,
          steer: draw(dice) < 0.1 ? draw(dice) * 2 - 1 : 0,
          boost: draw(dice) < 0.3,
          pause: draw(dice) < 0.02,
        });
      }
      const dt = draw(dice) < 0.05 ? 0.1 : 1 / (30 + upTo(100));
      const frames = 1 + upTo(20);
      for (let i = 0; i < frames; i++) game.update(dt, held);
      yield [{ step: { dt, input: held, frames } }, state(game, noise.s)];
    }
  } finally {
    Object.assign(Math, { random, sin, cos });
  }
}

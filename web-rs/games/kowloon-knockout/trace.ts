/**
 * Matches played by the TypeScript engine, for the Rust one to repeat (`scripts/web-rs/traces.ts`). Every mode and
 * seat count, people's seats moved by dice and the rest by the computer; one match in four begins with little health so
 * that knockouts and the last rounds come up. `Math.random` and `Date.now` are handed to both engines with each tick.
 */
import { decodeSnapshot, encodeInput, encodeSnapshot } from '@/lib/kowloon-knockout/net/protocol';
import { TrainingController } from '@/lib/kowloon-knockout/game/training';
import { createWorld, stepWorld } from '@/lib/kowloon-knockout/game/world';
import type { SeatConfig } from '@/lib/kowloon-knockout/game/config';
import type { InputCommand, PunchType, WorldState } from '@/lib/kowloon-knockout/game/fighters/types';
import { ALL_FIGHTERS } from '@/lib/kowloon-knockout/game/fighters/stats';

/** mulberry32, as `kit::js` has it. */
function dice(seed: number) {
  let a = seed | 0;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t ^= t + Math.imul(t ^ (t >>> 7), 61 | t);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const PUNCHES: PunchType[] = ['jab', 'cross', 'hook', 'uppercut'];
const STEPS = 400;
const ROOM = ['record', 'play', 'stop', 'clear', 'requestReset', 'toggleHitbox'] as const;

export function* trace(seed: number): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const r = dice(seed * 7919 + 13);
  const upTo = (n: number) => Math.floor(r() * n);
  // One in seven is the training room: a player and a dummy.
  const room = seed % 7 === 0;
  const count = room ? 2 : 2 + (seed % 3);
  const mode = count % 2 === 0 && seed % 2 ? 'teams' : 'ffa';
  const people = room ? 1 : seed % 5 === 0 ? 0 : 1 + upTo(count);
  const seats: SeatConfig[] = Array.from({ length: count }, (_, seat) => ({
    seat,
    className: ALL_FIGHTERS[upTo(ALL_FIGHTERS.length)]!,
    team: mode === 'teams' ? seat % 2 : seat,
    kind: room ? (seat ? 'remote' : 'human-local') : seat >= people ? 'ai' : seat === 0 ? 'human-local' : 'remote',
    displayName: `P${seat + 1}`,
  }));
  const world = createWorld({
    mode,
    maxRounds: 1 + upTo(5),
    aiDifficulty: upTo(101) / 100,
    seats,
  });
  if (seed % 4 === 0) {
    world.roundTime = world.maxRoundTime = 200 + upTo(300);
    for (const f of world.fighters) f.health = f.stats.maxHealth = 5 + upTo(30);
  }
  // A match begun in the fight, so that few ticks go on the bell.
  if (seed % 6 !== 0) world.phase = 'fight';
  const training = room ? new TrainingController(0, 1) : null;
  yield [{ world, training: room }];

  const held: InputCommand[] = seats.map(() => ({
    moveX: 0,
    moveZ: 0,
    block: false,
    punch: null,
  }));
  const random = Math.random;
  const clock = Date.now;
  try {
    let now = 1_700_000_000_000 + seed;
    for (let step = 0; step < STEPS && (world.phase as WorldState['phase']) !== 'result'; step++) {
      now += r() < 0.01 ? 900 + upTo(3000) : 17;
      const inputs: [number, InputCommand][] = [];
      for (let seat = 0; seat < people; seat++) {
        const cmd = held[seat]!;
        if (r() < 0.06) {
          // Toward the middle more often than not, so that they meet.
          const f = world.fighters[seat]!;
          const toward = r() < 0.7;
          const other = world.fighters[(seat + 1) % count]!;
          cmd.moveX = toward ? Math.sign(other.x - f.x) * (r() < 0.3 ? 1 : 0.7) : upTo(3) - 1;
          cmd.moveZ = toward ? (other.z - f.z) / 8 : upTo(3) - 1;
          cmd.block = r() < 0.2;
        }
        inputs.push([
          seat,
          {
            ...cmd,
            punch: r() < 0.14 ? PUNCHES[upTo(seed % 3 ? 4 : 2)]! : null,
          },
        ]);
      }
      const roll = (seed * 100_003 + step) | 0;
      Math.random = dice(roll);
      Date.now = () => now;
      const given = new Map(inputs);
      const press = training && r() < 0.05 ? ROOM[upTo(ROOM.length)]! : null;
      if (press) training![press]();
      training?.beforeStep(world, given);
      stepWorld(world, given);
      training?.afterStep(world);
      const wire = step % 9 === 0 ? encodeSnapshot(world, world.events) : undefined;
      yield [
        { inputs, now, dice: roll, press },
        {
          world,
          training: room,
          wire,
          decoded: wire && decodeSnapshot(wire),
          sent: inputs.map(([, cmd]) => encodeInput(cmd)),
          room: training?.view(),
        },
      ];
    }
  } finally {
    Math.random = random;
    Date.now = clock;
  }
}

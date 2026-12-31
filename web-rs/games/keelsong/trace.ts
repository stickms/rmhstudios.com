/**
 * Expeditions of Keelsong played by the TypeScript world, for the Rust one to repeat (`scripts/web-rs/traces.ts`).
 * Three divers wander, cut, fly, sling the rake, set buoys and shop; now and then one is put somewhere else, so that
 * blooms, reefs, the deep and the squall all come up.
 */
// First: pillars and pods are placed by sines as their module loads.
import '../../../scripts/web-rs/sums';
import { BUOY, DIVER, UPGRADE_IDS } from '@features/keelsong/engine/config';
import { DEW, REEFS, heightAt, rng } from '@features/keelsong/engine/terrain';
import type { Action, PoseInput } from '@features/keelsong/engine/types';
import { World } from '@features/keelsong/engine/world';


/** The generator with its state in sight: the world's own is a closure, so its place is found by its next draws. */
function open(world: World, seed: number): { dice: number } {
  const hidden = world as unknown as { rand: () => number };
  const next = [hidden.rand(), hidden.rand()];
  const state = { dice: seed | 0 };
  const draw = () => {
    state.dice = (state.dice + 0x6d2b79f5) | 0;
    let t = Math.imul(state.dice ^ (state.dice >>> 15), 1 | state.dice);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  for (let i = 0; i < 1e5; i++) {
    const before = state.dice;
    if (draw() === next[0] && draw() === next[1]) {
      state.dice = before;
      hidden.rand = draw;
      return state;
    }
    state.dice = (before + 0x6d2b79f5) | 0;
  }
  throw new Error('the generator is not where it was');
}

export function* trace(seed: number): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const world = new World(seed * 7919);
  const state = open(world, seed * 7919);
  const inside = world as unknown as Record<string, never>;
  const whole = () => ({
    time: world.time,
    divers: [...world.divers.values()],
    moths: world.moths,
    rake: world.rake,
    keel: world.keel,
    blooms: world.blooms,
    buoys: world.buoys,
    squall: world.squall,
    dew: world.dew,
    built: [...world.built],
    bank: world.bank,
    total: world.total,
    events: inside.events,
    dice: state.dice,
    nextId: inside.nextId,
    goal: [(inside.goal as { x: number }).x, (inside.goal as { z: number }).z],
    struck: inside.struck,
    warnedSquall: inside.warnedSquall,
  });
  const kept = () => JSON.parse(JSON.stringify(whole())) as unknown;
  yield [kept()];
  const r = rng(seed * 104729 + 3);
  const upTo = (n: number) => Math.floor(r() * n);
  let was = JSON.stringify(whole());
  const said = (act: unknown): [unknown, unknown] => {
    const now = JSON.stringify(whole());
    const same = now === was;
    was = now;
    return [act, same ? null : JSON.parse(now)];
  };
  const names = ['a', 'b', 'c'];
  for (const [i, id] of names.entries()) {
    world.join(id, `Diver ${i}`);
    yield said({ join: [id, `Diver ${i}`] });
  }
  if (seed % 2) world.bank = 0;
  const heads = names.map(() => r() * 6.28);
  // The twelve the crate keeps are short: every pose is a line of numbers.
  const steps = seed <= 12 ? 60 : 700;
  for (let step = 0; step < steps; step++) {
    const dt = seed % 3 ? 1 / 15 : 0.05 + r() * 0.2;
    world.step(dt);
    yield said({ step: dt });
    if (step % 9 === 0) {
      inside.events = [] as never;
      was = JSON.stringify(whole());
      yield ['drain', JSON.parse(was)];
    }
    for (const [i, id] of names.entries()) {
      const d = world.divers.get(id);
      if (!d) {
        if (r() < 0.05) {
          world.join(id, 'Back');
          yield said({ join: [id, 'Back'] });
        }
        continue;
      }
      const chance = r();
      if (chance < 0.012) {
        const reef = REEFS[upTo(REEFS.length)]!;
        const pick = [
          world.blooms[upTo(world.blooms.length)]!,
          world.moths[upTo(3)]!,
          world.rake,
          DEW[upTo(DEW.length)]!,
          reef,
          { x: r() * 900 - 450, z: r() * 900 - 450 },
        ][upTo(6)]!;
        const x = pick.x + r() * 3;
        const z = pick.z + r() * 3;
        Object.assign(d, { x, z, y: heightAt(x, z) });
        yield said({ put: [id, x, z] });
      } else if (chance < 0.075) {
        const acts: Action[] = [
          { a: 'use' },
          { a: 'use' },
          { a: 'use' },
          { a: 'hook' },
          { a: 'hook' },
          { a: 'buoy' },
          { a: 'buyBuoy' },
          { a: 'buy', id: UPGRADE_IDS[upTo(3)]! },
        ];
        const act = acts[upTo(acts.length)]!;
        world.act(id, act);
        yield said({ do: [id, act.a === 'buy' ? { buy: act.id } : act.a] });
      } else if (chance < 0.077) {
        world.leave(id);
        yield said({ leave: id });
      } else if (chance < 0.9) {
        heads[i]! += (r() - 0.5) * 0.4;
        const fly = d.st === 'pilot';
        const pace = (fly ? 50 : [0, DIVER.sneak, DIVER.walk, DIVER.run, 40][upTo(5)]!) * dt * (r() < 0.02 ? 9 : 1);
        const pose: PoseInput = {
          x: d.x + Math.sin(heads[i]!) * pace,
          y: d.y + (fly ? r() * 6 - 2 : r() * 3 - 1),
          z: d.z + Math.cos(heads[i]!) * pace,
          yaw: heads[i]!,
          pitch: r() * 3 - 1.5,
          roll: r() * 3 - 1.5,
          cut: r() < 0.7 && d.salt < DIVER.satchel + BUOY.max,
        };
        world.pose(id, pose);
        yield said({ pose: [id, pose] });
      }
    }
  }
}

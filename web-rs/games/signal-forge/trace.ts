/**
 * Games of Signal Forge played by the TypeScript engine, for the Rust one to repeat (`scripts/web-rs/traces.ts`). Half
 * begin with more HP and with relics and cards from the whole tables, so that every rule comes up; one act in ten is
 * picked blind, so that refusals are compared too.
 */
import { MAX_ASCENSION } from '@features/signal-forge/engine/balance';
import { CARDS } from '@features/signal-forge/engine/data/cards';
import { RELICS } from '@features/signal-forge/engine/data/relics';
import { next, sample, type Rng } from '@features/signal-forge/engine/rng';
import { dispatch, isOver, newRun, type Action } from '@features/signal-forge/engine/run';
import { greedyAgent, randomAgent } from '@features/signal-forge/engine/sim';
import type { RunState } from '@features/signal-forge/engine/types';

const upTo = (r: Rng, n: number) => Math.floor(next(r) * n);

function blind(run: RunState, r: Rng): Action {
  const acts: Action[] = [
    { t: 'play', i: upTo(r, 8), timing: 'perfect', target: upTo(r, 40) },
    { t: 'vent' },
    { t: 'end' },
    { t: 'node', lane: upTo(r, 4) },
    { t: 'reward-gold' },
    { t: 'reward-relic' },
    { t: 'reward-card', id: CARDS[upTo(r, CARDS.length)]!.id },
    { t: 'boss-relic', id: run.reward?.relics?.[upTo(r, 3)] ?? 'forge_core' },
    { t: 'leave' },
    { t: 'buy-card', i: upTo(r, 6) },
    { t: 'buy-relic', i: upTo(r, 4) },
    { t: 'buy-remove' },
    { t: 'rest', choice: 'temper' },
    { t: 'event', choice: 'leave' },
    { t: 'pick', uid: upTo(r, 40) },
    { t: 'treasure' },
  ];
  return acts[upTo(r, acts.length)]!;
}

/** An act as serde writes the enum: `{ play: { i } }`, and `"vent"` for one with nothing in it. */
const written = ({ t, ...rest }: Action) => (Object.keys(rest).length ? { [t]: rest } : t);

export function* trace(seed: number): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const r: Rng = { s: (seed * 7919 + 13) | 0 };
  let run = newRun({
    seed: (seed * 2654435761) >>> 0,
    ascension: seed % (MAX_ASCENSION + 1),
    mode: seed % 3 ? 'timed' : 'steady',
  });
  if (seed % 2) {
    run.hp = run.maxHp = 300;
    run.gold = 900;
    for (const relic of sample(r, RELICS, 4 + upTo(r, 10)))
      if (!run.relics.includes(relic.id)) run.relics.push(relic.id);
    for (const card of sample(r, CARDS, 14))
      run.deck.push({ uid: run.nextUid++, id: card.id, ...(next(r) < 0.4 ? { up: true } : {}) });
  }
  yield [run];
  const options = { seed, ascension: run.ascension, agent: 'greedy', mode: run.mode } as const;
  for (let step = 0; step < 1500 && !isOver(run); step++) {
    const act =
      next(r) < 0.1 ? blind(run, r) : seed % 5 === 0 ? randomAgent(run, r, options) : greedyAgent(run, r, options);
    const after = dispatch(run, act);
    if (after === run) {
      yield [written(act), null];
      if (run.phase === 'shop') run = dispatch(run, { t: 'leave' });
      else continue;
      yield ['leave', run];
    } else {
      run = after;
      yield [written(act), run];
    }
  }
}

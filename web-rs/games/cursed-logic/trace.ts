/**
 * Games of Cursed Logic played by the TypeScript engine, for the Rust one to repeat (`scripts/web-rs/traces.ts`). Two of
 * three begin with more Integrity and fragments, so that the whole ladder comes up; one act in ten is picked blind, so
 * that refusals are compared too. One game in ten is the training duel.
 */
import { PACTS, PROTOCOLS, RUN_UPGRADES, SHOP_PRICES, STANCES } from '@features/cursed-logic/engine/data';
import { createRng, pick, shuffled, type Rng } from '@features/cursed-logic/engine/rng';
import {
  applyDecoder,
  chooseStance,
  commitAction,
  continueRun,
  finishRound,
  newRun,
  pickMilestone,
  type PendingClash,
  type RunState,
} from '@features/cursed-logic/engine/run';
import { buyItem } from '@features/cursed-logic/engine/shopState';
import { decide } from '@features/cursed-logic/engine/sim';
import { newTutorialRun } from '@features/cursed-logic/engine/tutorial';
import { PLAYER_ACTIONS, type PactId, type ShopItemId } from '@features/cursed-logic/engine/types';

type Act =
  | { stance: (typeof STANCES)[number] }
  | 'decode'
  | { commit: { action: (typeof PLAYER_ACTIONS)[number]; reinforce: boolean } }
  | { finish: boolean | null }
  | { milestone: (typeof RUN_UPGRADES)[number] | null }
  | { buy: ShopItemId }
  | 'continue';

const wares = Object.keys(SHOP_PRICES) as ShopItemId[];

function blind(dice: Rng): Act {
  const acts: Act[] = [
    { stance: pick(dice, STANCES) },
    'decode',
    { commit: { action: pick(dice, PLAYER_ACTIONS), reinforce: dice.next() < 0.5 } },
    { finish: pick(dice, [true, false, null]) },
    { milestone: pick(dice, [...RUN_UPGRADES, null]) },
    { buy: pick(dice, wares) },
    'continue',
  ];
  return pick(dice, acts);
}

/** What somebody who plays would do. */
function wise(run: RunState, pending: PendingClash | null, dice: Rng, seed: number): Act {
  if (pending) return { finish: pending.minigame && dice.next() < 0.7 ? dice.next() < 0.6 : null };
  if (run.stage === 'milestone') return { milestone: pick(dice, [...(run.milestoneChoices ?? []), null]) };
  if (run.stage === 'shop' && dice.next() < 0.7) return { buy: pick(dice, run.shelf.length ? run.shelf : wares) };
  if (run.stage !== 'duel') return 'continue';
  const duel = run.duel!;
  if (duel.decoderLeft > 0 && duel.tell && duel.decoderVerdict === null && dice.next() < 0.5) return 'decode';
  const strategy = seed % 4 === 0 ? 'random' : 'reader';
  if (!duel.stance) return { stance: decide(run, dice, { strategy }).stance };
  const { action, reinforce } = decide(run, dice, { strategy, forceStance: duel.stance });
  return { commit: { action, reinforce: reinforce || dice.next() < 0.1 } };
}

export function* trace(seed: number): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const dice = createRng(seed * 7919 + 13);
  let rng = createRng(1);
  let run: RunState;
  let pending: PendingClash | null = null;
  if (seed % 10 === 0) {
    run = newTutorialRun();
    // As the page begins it (`startTutorial`).
    rng = createRng(seed);
  } else {
    const start = Math.imul(seed, 2654435761) >>> 0;
    rng = createRng(start);
    const pacts = shuffled(dice, Object.keys(PACTS) as PactId[]).slice(0, [0, 1, 4, 2, 0, 3][seed % 6]);
    run = newRun(start, pacts, rng);
    if (seed % 3) {
      run = { ...run, integrity: 90, maxIntegrity: seed % 2 ? 90 : 22, fragments: 60, decoders: seed % 5 };
      if (seed % 7 === 0) run.duel = { ...run.duel!, protocolHealth: 200, protocolMax: 200 };
      if (seed % 11 === 0) run.duel = { ...run.duel!, protocolId: pick(dice, Object.values(PROTOCOLS)).id };
    }
  }
  // Rust keeps the trainer's rounds in its tables.
  const state = () => ({ run: { ...run, script: undefined }, rng: rng.state, pending });

  const does = (act: Act): boolean => {
    const before = run;
    if (typeof act === 'object' && 'commit' in act) {
      const now = commitAction(run, rng, act.commit.action, act.commit.reinforce);
      if (now) pending = now;
      return Boolean(now);
    }
    if (typeof act === 'object' && 'finish' in act) {
      if (!pending) return false;
      run = finishRound(run, rng, pending, act.finish);
      if (run !== before) pending = null;
    } else if (act === 'decode') run = applyDecoder(run);
    else if (act === 'continue') run = continueRun(run, rng);
    else if ('stance' in act) run = chooseStance(run, act.stance);
    else if ('milestone' in act) run = pickMilestone(run, rng, act.milestone);
    else run = buyItem(run, act.buy);
    return run !== before;
  };

  yield [state()];
  for (let step = 0; step < 1200 && run.stage !== 'over'; step++) {
    const act = dice.next() < 0.1 ? blind(dice) : wise(run, pending, dice, seed);
    yield [act, does(act) ? state() : null];
  }
}

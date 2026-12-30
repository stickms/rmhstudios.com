/**
 * What the Gabriel's Horn page works out by itself, done by the TypeScript (`scripts/web-rs/traces.ts`): rule sets made
 * of anything at all, seats' claims and calls, and cards. The game itself is the hub's, and is not repeated here.
 */
import {
  effectOf,
  needsTarget,
  type Card,
} from "@features/gabriels-horn/engine/constants";
import { buildDeck } from "@features/gabriels-horn/engine/deck";
import {
  DEFAULT_HOUSE_RULES,
  clampHouseRules,
  diffHouseRules,
  type HouseRules,
} from "@features/gabriels-horn/engine/house-rules";
import {
  emptyAcc,
  recordCall,
  recordClaim,
  summarize,
  tableAverage,
  type ReadAcc,
  type ReadSummary,
} from "@features/gabriels-horn/engine/table-read";

type Act =
  | { Rules: string }
  | "Reset"
  | { Claim: [number, boolean, number] }
  | { Call: [number, boolean] }
  | { Draw: number };

const NUMBERS = [
  "penaltyDraw",
  "playDraw",
  "startingHand",
  "diceCount",
  "actionMs",
  "claimMs",
  "callMs",
  "minTurnsBeforeEnd",
];
const FLAGS = ["hornMustBeStrictlyLowest", "swapEnabled"];
const COLORS = ["azure", "crimson", "verdant", "amber"];

function generator(seed: number) {
  let s = seed | 0;
  const next = () => {
    s = (s + 0x6d2b79f5) | 0;
    let t = Math.imul(s ^ (s >>> 15), 1 | s);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
  const below = (n: number) => Math.floor(next() * n);
  return {
    next,
    below,
    pick: <T>(list: readonly T[]) => list[below(list.length)]!,
  };
}

/** To six places: the check reads a longer fraction back a last digit off. */
const six = (s: ReadSummary) =>
  Object.fromEntries(
    Object.entries(s).map(([k, v]) => [
      k,
      v === null ? null : Math.round(v * 1e6) / 1e6,
    ]),
  );

export function* trace(
  seed: number,
): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const dice = generator(seed * 7919 + 13);
  const anything = (): unknown =>
    dice.pick([
      () => dice.below(20) - 4,
      () => dice.below(200_000) - 20_000,
      () => dice.below(12) + 0.5,
      () => -dice.below(4) - 0.5,
      () => dice.below(100_000) + dice.next(),
      () => 1e21,
      () => dice.next() < 0.5,
      () => "7",
      () => null,
      () => [3],
      () => ({ min: 1 }),
    ])();
  const rulesLike = (): unknown => {
    if (dice.next() < 0.05) return dice.pick([null, 5, "rules", [], true]);
    const out: Record<string, unknown> = {};
    for (const key of NUMBERS) if (dice.next() < 0.3) out[key] = anything();
    for (const key of FLAGS)
      if (dice.next() < 0.2)
        out[key] = dice.next() < 0.7 ? dice.next() < 0.5 : anything();
    if (dice.next() < 0.3) {
      const effects: Record<string, unknown> = {};
      const off = dice.next() < 0.3;
      for (const color of COLORS)
        if (off || dice.next() < 0.5)
          effects[color] = off
            ? false
            : dice.next() < 0.8
              ? dice.next() < 0.5
              : anything();
      out.effects = dice.next() < 0.05 ? dice.pick(["all", 3, null]) : effects;
    }
    if (dice.next() < 0.1) out.extra = { ignored: true };
    return out;
  };

  const seats = 2 + dice.below(5);
  let rules: HouseRules = DEFAULT_HOUSE_RULES;
  const rows: ReadAcc[] = Array.from({ length: seats }, emptyAcc);
  const cards: { card: Card; effect: string; target: boolean }[] = [];
  const state = () => ({
    rules,
    changes: diffHouseRules(DEFAULT_HOUSE_RULES, rules),
    rows,
    summaries: rows.map((row) => six(summarize(row))),
    average: six(tableAverage(rows)),
    cards,
  });
  yield [state()];

  const does = (act: Act): boolean => {
    if (act === "Reset") rules = clampHouseRules(undefined);
    else if ("Rules" in act)
      rules = clampHouseRules(JSON.parse(act.Rules), rules);
    else if ("Claim" in act) {
      const [seat, lie, ms] = act.Claim;
      if (!rows[seat]) return false;
      recordClaim(rows[seat], lie, ms);
    } else if ("Call" in act) {
      const [seat, correct] = act.Call;
      if (!rows[seat]) return false;
      recordCall(rows[seat], correct);
    } else {
      const card = buildDeck()[act.Draw];
      if (!card) return false;
      cards.push({ card, effect: effectOf(card), target: needsTarget(card) });
    }
    return true;
  };

  for (let step = 0; step < 120; step++) {
    const kind = dice.below(20);
    // One seat and one card too many now and then, so that refusals are compared.
    const act: Act =
      kind === 0
        ? "Reset"
        : kind < 6
          ? { Rules: JSON.stringify(rulesLike()) }
          : kind < 12
            ? {
                Claim: [
                  dice.below(seats + 1),
                  dice.next() < 0.4,
                  dice.pick([dice.below(40_000), -50, 500_000, 1234.5]),
                ],
              }
            : kind < 18
              ? { Call: [dice.below(seats + 1), dice.next() < 0.5] }
              : { Draw: dice.below(56) };
    yield [act, does(act) ? state() : null];
  }
}

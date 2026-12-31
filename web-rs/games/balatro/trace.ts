/**
 * Matches, timers, votes and drafts run by the TypeScript rules, for the Rust ones to repeat (`scripts/web-rs/traces.ts`,
 * `tests/traces.rs`). The seed picks the kind of game.
 */
import { rngSeed, Rng, hashString } from '@features/balatro/engine/mp/rng';
import { ADVANCED_LAYERS, LAYER_NAMES } from '@features/balatro/engine/mp/rulesets/layers';
import {
  applyForcedOptions,
  defaultOptionsFor,
  defaultRulesetFor,
  maxPlayersFor,
  sanitizeModifierLayers,
  sanitizeOptions,
  shapeFor,
} from '@features/balatro/engine/mp/rulesets/options';
import {
  layerChain,
  modifierLayersOf,
  mpContentPooled,
  resolveRuleset,
} from '@features/balatro/engine/mp/rulesets/resolve';
import { getRuleset, requiredPacks, RULESET_KEYS } from '@features/balatro/engine/mp/rulesets/rulesets';
import { draftCandidates, draftStep, openDraft, type DraftState } from '@features/balatro/engine/mp/setup/draft';
import { SetupHostDriver } from '@features/balatro/engine/mp/setup/host-driver';
import {
  clampWindow,
  openVote,
  rollFrame,
  setupPlan,
  voteStep,
  type VoteState,
} from '@features/balatro/engine/mp/setup/votes';
import {
  formatTimer,
  timerConfigFrom,
  timerInit,
  timerStep,
  type TimerInput,
  type TimerModelState,
} from '@features/balatro/engine/mp/timer/timer-model';
import { deserializeCheckpoint, serializeCheckpoint } from '@features/balatro/engine/mp/referee/checkpoint';
import { manhuntRound, manhuntTarget } from '@features/balatro/engine/mp/referee/manhunt';
import { computePairing } from '@features/balatro/engine/mp/referee/pairing';
import { blindKeyAnte, blindKeySlot } from '@features/balatro/engine/mp/referee/pending';
import { computePlaces } from '@features/balatro/engine/mp/referee/places';
import {
  refCreate,
  refFromCheckpoint,
  refRebuild,
  refStep,
  type RefState,
} from '@features/balatro/engine/mp/referee/referee';
import { rankAscending, royaleLosers, royaleTargets } from '@features/balatro/engine/mp/referee/royale';
import { compareScores, formatScore, maxScore, parseScore, sumScores } from '@features/balatro/engine/mp/referee/score';
import {
  LOBBY_OPTION_KEYS,
  type GameEvent,
  type LobbyOptions,
  type QueueMode,
  type RefCheckpoint,
  type RefInput,
  type RefStep,
  type StartedMatch,
  type Team,
} from '@features/balatro/engine/mp/types';

type Out = Generator<[act: unknown, state: unknown] | [start: unknown]>;

const T0 = 1_761_800_000_000;
const MODES: QueueMode[] = ['pvp_nemesis', 'pvp_royale', 'pvp_manhunt', 'pvp_teams', 'pvp_smallworld'];
const chance = (d: Rng, p: number) => d.next() < p;
const one = <T>(d: Rng, list: readonly T[]): T => list[d.int(list.length)] as T;
const some = <T>(d: Rng, list: readonly T[], p = 0.5): T[] => list.filter(() => chance(d, p));
const json = <T>(v: T): T => JSON.parse(JSON.stringify(v)) as T;

/* ─── Options and matches ────────────────────────────────────────────────── */

function options(d: Rng, mode: QueueMode): LobbyOptions {
  const o: LobbyOptions = { ...defaultOptionsFor(mode), modifierLayers: [] };
  if (chance(d, 0.6)) o.ruleset = one(d, RULESET_KEYS);
  if (chance(d, 0.3)) o.trapCards = true;
  if (chance(d, 0.4)) o.modifierLayers = some(d, chance(d, 0.7) ? ADVANCED_LAYERS : LAYER_NAMES, one(d, [0.1, 0.4, 1]));
  if (chance(d, 0.6)) o.startingLives = one(d, [1, 1, 2, 3, 4, 20]);
  if (chance(d, 0.3)) o.manhuntHunterLives = d.range(7, 16);
  if (chance(d, 0.2)) o.deathOnRoundLoss = false;
  if (chance(d, 0.4)) o.timerBaseSeconds = one(d, [1, 7, 11, 100, 150, 181, 3600]);
  if (chance(d, 0.3)) o.timerIncrementSeconds = one(d, [0, 1, 60]);
  if (chance(d, 0.3)) o.timerForgiveness = d.int(3);
  if (chance(d, 0.2)) o.timer = false;
  if (chance(d, 0.3)) o.hideScoreUntilPlayed = true;
  if (chance(d, 0.2)) o.theOrder = false;
  if (chance(d, 0.2)) o.multiplayerJokers = false;
  return o;
}

function makeMatch(d: Rng, seed: number): StartedMatch {
  const queueMode = one(d, MODES);
  const practice = chance(d, 0.05);
  const n = practice ? 1 : one(d, [2, 2, 2, 3, 3, 4, 4, 5, 6, 8, 11, 16, 1]);
  const { resolved, options: o } = resolveRuleset({ options: options(d, queueMode), practice });
  const odd = chance(d, 0.1) ? ['10', '2', 'zeta', '\u{1F600}', '\uE000', 'B', 'a', '07', '7'] : [];
  const ids = [...new Set([...odd, ...Array.from({ length: n }, (_, i) => `p${i + 1}`)])].slice(0, n);
  const picks: (Team | undefined)[] =
    queueMode === 'pvp_manhunt' ? [undefined, undefined, 'RUNNER', 'HUNTER'] : [undefined, 'A', 'B'];
  return {
    runId: `run-${seed}`,
    seed: 'ABCD1234',
    stake: 1,
    mpStake: null,
    deck: 'b_red',
    challenge: null,
    queueMode,
    shape: shapeFor(queueMode, practice),
    ruleset: o.ruleset,
    layers: resolved.layers,
    options: o,
    resolved,
    roster: ids.map((id, i) => {
      const team = chance(d, 0.5) ? one(d, picks) : undefined;
      return { id, name: id, blindCol: 1 + (i % 25), avatarJoker: 'j_joker', ...(team ? { team } : {}) };
    }),
    startedAt: T0,
    hostId: ids[0]!,
    contentHash: '0123456789abcdef01234567-v1',
  };
}

/* ─── The referee ────────────────────────────────────────────────────────── */

const SCORES = ['0', '1', '7', '100', '100', '250', '1000', '1e+308', 'inf', '-inf', '12345.5', '2e+20', '-0', '-5'];

function score(d: Rng): string {
  if (chance(d, 0.7)) return one(d, SCORES);
  return one(d, [
    () => formatScore(d.next() * 10 ** d.range(-8, 24)),
    () => formatScore(1 + 2 ** -d.range(1, 52)),
    () => formatScore(d.range(0, 1000) / 10),
    () => formatScore(2 ** d.range(50, 70) + d.int(1000)),
    () => String(d.range(0, 30)),
  ])();
}

function gameEvent(d: Rng, s: RefState, id: string): GameEvent {
  const p = s.cp.players[id];
  const ante = p?.ante ?? 0;
  const inPvp = s.cp.lastOutcome?.t === 'start_blind';
  const blind = () => one(d, ['Small', 'Big', 'Boss'] as const);
  const table: [number, () => GameEvent][] = [
    [
      inPvp ? 40 : 2,
      () => ({
        t: 'play_hand',
        score: score(d),
        hands_left: Math.max(0, (p?.hands ?? 4) - d.int(3)),
        skips: d.int(4),
        lives: d.int(9),
      }),
    ],
    [inPvp ? 6 : 0.5, () => ({ t: 'fail_pvp_timer' })],
    [inPvp ? 2 : 36, () => ({ t: 'ready_blind', starting_hands: chance(d, 0.05) ? 0 : d.range(1, 5) })],
    [6, () => ({ t: 'new_round' })],
    [1.5, () => ({ t: 'unready_blind' })],
    [1, () => ({ t: 'skip', skips: d.int(5), score: '0', hands_left: 4 })],
    [7, () => ({ t: 'set_ante', ante: chance(d, 0.04) ? 999 : Math.min(1000, ante + one(d, [0, 1, 1, 1, 2])) })],
    [
      10,
      () => ({
        t: 'blind_result',
        ante: Math.max(0, ante + one(d, [0, 0, 0, 0, -1, 1])),
        blind: blind(),
        beaten: chance(d, 0.6),
      }),
    ],
    [4, () => ({ t: 'fail_round' })],
    [2, () => ({ t: 'fail_timer' })],
    [0.5, () => ({ t: 'furthest_blind', value: ante * 10 + 1 })],
    [1, () => ({ t: 'redeem_ante_voucher' })],
    [0.4, () => ({ t: 'forfeit' })],
    [1.2, () => ({ t: 'seed_vote' })],
    [1, () => ({ t: 'draw_vote' })],
    [0.5, () => ({ t: 'result_request' })],
  ];
  let x = d.next() * table.reduce((a, [w]) => a + w, 0);
  for (const [w, make] of table) if ((x -= w) <= 0) return make();
  return { t: 'new_round' };
}

const stepped = (r: RefStep<RefState>) => ({
  state: { seed: r.state.match.seed, cp: r.state.cp, away: r.state.away },
  out: r.out,
  checkpoint: r.checkpoint,
  wakeAt: r.wakeAt,
  over: r.over,
});

/** A checkpoint as a peer might send it, mostly broken. */
function mangle(d: Rng, raw: unknown): unknown {
  const value = json(raw) as Record<string, unknown>;
  const spots: [Record<string, unknown> | unknown[], string | number][] = [];
  const walk = (v: unknown) => {
    if (v === null || typeof v !== 'object') return;
    for (const k of Object.keys(v)) {
      spots.push([v as Record<string, unknown>, k]);
      walk((v as Record<string, unknown>)[k]);
    }
  };
  walk(value);
  for (let i = d.range(1, 2); i > 0 && spots.length; i--) {
    const [at, k] = one(d, spots);
    const to = one<unknown>(d, [
      undefined,
      null,
      -1,
      0,
      1,
      2,
      1.5,
      101,
      1001,
      9007199254740991,
      '',
      'x',
      'x'.repeat(70),
      '1',
      'inf',
      'B',
      'HUNTER',
      true,
      [],
      {},
      ['p1'],
      Array(20).fill('p1'),
    ]);
    const target = at as Record<string, unknown>;
    if (to === undefined) {
      if (Array.isArray(at)) at.splice(Number(k), 1);
      else delete target[k];
    }
    else if (chance(d, 0.1) && !Array.isArray(at)) target[`${k}x`] = to;
    else target[k] = to;
  }
  return value;
}

function* referee(d: Rng, seed: number): Out {
  const match = makeMatch(d, seed);
  const ids = match.roster.map((r) => r.id);
  yield [{ kind: 'ref', match }];
  let state: RefState | null = null;
  const saved: RefCheckpoint[] = [];
  let at = T0;
  const present = () => (chance(d, 0.6) ? ids : some(d, ids, 0.7));

  const step = (input: RefInput): unknown => {
    let r: RefStep<RefState>;
    try {
      r = refStep(state, input);
    } catch {
      return null;
    }
    state = r.state;
    if (r.checkpoint) saved.push(r.checkpoint);
    return stepped(r);
  };
  const reset = (): [unknown, unknown] => {
    const input: RefInput = {
      t: 'reset',
      at,
      match,
      rngSeed: chance(d, 0.1) ? one(d, [0, -1, 4294967296]) : d.int(2 ** 31),
    };
    return [{ k: 'in', input }, step(input)];
  };

  yield reset();
  const count = d.range(60, 420);
  for (let i = 0; i < count; i++) {
    at += chance(d, 0.02) ? one(d, [2999, 3000, 8000, 29999, 30001, 59999, 60000, 300001]) : d.range(1, 4000);
    const s = state as unknown as RefState;
    const over = s.cp.lastOutcome?.t === 'win' || s.cp.lastOutcome?.t === 'player_won';
    const roll = d.next();
    if (over && chance(d, 0.08)) {
      yield reset();
      continue;
    }
    if (roll < (over ? 0.3 : 0.04)) {
      const wake = s.cp.votes.openedAt !== undefined && chance(d, 0.3) ? s.cp.votes.openedAt + 60_000 : null;
      const won =
        s.cp.winSentAt[0] !== undefined && chance(d, 0.5) ? s.cp.winSentAt[0] + one(d, [2999, 3000, 8000]) : null;
      at = Math.max(at, won ?? wake ?? at);
      const input: RefInput = { t: 'tick', at };
      yield [{ k: 'in', input }, step(input)];
      continue;
    }
    if (roll < (over ? 0.4 : 0.1)) {
      const status = one(d, [
        'away',
        'back',
        'away',
        'back',
        'rejoined',
        'rejoined',
        'left',
        'grace_expired',
        'catchup_expired',
      ] as const);
      const input: RefInput = { t: 'presence', at, id: one(d, ids), status };
      yield [{ k: 'in', input }, step(input)];
      continue;
    }
    if (chance(d, 0.012)) {
      // A takeover, from any checkpoint so far.
      const index = chance(d, 0.6) ? saved.length - 1 : d.int(saved.length);
      let raw: unknown = saved[index];
      const patch: Record<string, unknown> = {};
      if (chance(d, 0.1)) patch.runId = 'run-other';
      if (chance(d, 0.15)) patch.rngState = one(d, [0, -5, 4294967296, 9007199254740991]);
      if (chance(d, 0.1)) patch.pairing = {};
      if (chance(d, 0.1)) patch.pairingAnte = d.int(5);
      raw = { ...(raw as object), ...patch };
      const cp = deserializeCheckpoint(serializeCheckpoint(raw as RefCheckpoint));
      const here = present();
      const fresh = chance(d, 0.5);
      const act = { k: 'restore', index, patch, present: here, fresh, at };
      if (!cp) {
        yield [act, null];
        continue;
      }
      if (fresh) state = refCreate(match);
      yield [act, step({ t: 'restore', at, checkpoint: cp, present: here })];
      continue;
    }
    if (chance(d, 0.004)) {
      const index = d.int(saved.length);
      const here = present();
      state = refFromCheckpoint(match, deserializeCheckpoint(serializeCheckpoint(saved[index]!))!, here);
      yield [
        { k: 'load', index, present: here },
        { cp: state.cp, away: state.away },
      ];
      continue;
    }
    if (chance(d, 0.005)) {
      const info = {
        at,
        rngSeed: d.int(2 ** 31),
        lives: Object.fromEntries(some(d, ids, 0.7).map((id) => [id, d.int(130)])),
        forfeited: some(d, ids, 0.1),
        ...(chance(d, 0.5) ? { teamLives: { ...(chance(d, 0.8) ? { A: d.int(5) } : {}), B: d.int(5) } } : {}),
        ...(chance(d, 0.5) ? { pairing: { pairing: s.cp.pairing, ante: s.cp.pairingAnte } } : {}),
        ...(chance(d, 0.3) ? { ante: Object.fromEntries(some(d, ids).map((id) => [id, d.int(6)])) } : {}),
        ...(chance(d, 0.3) ? { blindResults: s.cp.blindResults } : {}),
        ...(chance(d, 0.3) ? { pending: s.cp.pending } : {}),
        ...(chance(d, 0.3) && s.cp.teamPending ? { teamPending: s.cp.teamPending } : {}),
        ...(chance(d, 0.3) ? { eliminated: some(d, [...ids, 'zz'], 0.2) } : {}),
      };
      let cp: RefCheckpoint | null = null;
      try {
        cp = refRebuild(match, info);
      } catch {
        cp = null;
      }
      yield [{ k: 'rebuild', info }, cp];
      if (cp) {
        const here = present();
        state = refCreate(match);
        yield [
          { k: 'in', input: { t: 'restore', at, checkpoint: cp, present: here } },
          step({ t: 'restore', at, checkpoint: cp, present: here }),
        ];
      }
      continue;
    }
    if (chance(d, 0.01)) {
      const raw = mangle(d, saved[d.int(saved.length)]);
      yield [{ k: 'parse', raw }, { ok: deserializeCheckpoint(JSON.stringify(raw)) }];
      continue;
    }
    const alive = ids.filter((id) => (s.cp.players[id]?.lives ?? 0) > 0 && s.cp.players[id]?.forfeited === 0);
    const inPvp = s.cp.lastOutcome?.t === 'start_blind';
    const waiting = alive.filter((id) => (inPvp ? (s.cp.players[id]?.hands ?? 0) > 0 : s.cp.players[id]?.ready !== 1));
    const from = chance(d, 0.01)
      ? 'zz'
      : waiting.length && chance(d, 0.6)
        ? one(d, waiting)
        : alive.length && chance(d, 0.85)
          ? one(d, alive)
          : one(d, ids);
    const input: RefInput = { t: 'event', at, from, e: gameEvent(d, s, from) };
    yield [{ k: 'in', input }, step(input)];
  }
  // Everyone but the first leaves, and the re-sends play out.
  if (chance(d, 0.7)) {
    for (const id of ids.slice(1)) {
      at += 100;
      const input: RefInput = { t: 'presence', at, id, status: 'left' };
      yield [{ k: 'in', input }, step(input)];
    }
    for (const dt of [3000, 5000, 70_000]) {
      at += dt;
      const input: RefInput = { t: 'tick', at };
      yield [{ k: 'in', input }, step(input)];
    }
  }
}

/* ─── Timers ─────────────────────────────────────────────────────────────── */

function* timer(d: Rng): Out {
  const o = options(d, one(d, MODES));
  if (chance(d, 0.4))
    o.modifierLayers = some(
      d,
      ['pressure_timer', 'pressure_timer_plus', 'no_animation_timer', 'speedlatro_timer'],
      0.3,
    );
  if (chance(d, 0.6))
    o.ruleset = one(d, [
      'ruleset_mp_balanced',
      'ruleset_mp_majorleague',
      'ruleset_mp_experimental',
      'ruleset_mp_speedlatro',
      'ruleset_mp_chaos',
      'ruleset_mp_minorleague',
    ]);
  if (chance(d, 0.7)) o.timer = true;
  const { resolved } = resolveRuleset({ options: o });
  // Modifier timer layers are not Advanced toggles: put their numbers in by hand.
  if (chance(d, 0.3)) resolved.timer.mode = one(d, ['default', 'pressure', 'no_animation', 'speedlatro'] as const);
  if (chance(d, 0.2)) resolved.timer.pvpBase = one(d, [null, 1, 60]);
  if (chance(d, 0.2)) resolved.flags.timerDisplayThreshold = one(d, [null, 5, 100, 180]);
  if (chance(d, 0.3)) resolved.timer.base = one(d, [1, 4, 12.5, 100]);
  const cue = one(d, ['always', 'once', 'off'] as const);
  const now = chance(d, 0.5) ? null : 1000;
  yield [{ kind: 'timer', resolved, options: o, cue, now }];
  const cfg = timerConfigFrom(resolved, o, cue);
  if (chance(d, 0.1)) cfg.speedup = 3;
  let state: TimerModelState = timerInit(cfg, now);
  yield [{ k: 'cfg', speedup: cfg.speedup }, state];
  let clock = 1000;
  const bit = () => chance(d, 0.5);
  const count = d.range(50, 500);
  for (let i = 0; i < count; i++) {
    const table: [number, () => TimerInput][] = [
      [
        40,
        () => ({
          t: 'tick',
          now: (clock += chance(d, 0.01)
            ? -500
            : chance(d, 0.15)
              ? d.range(2000, 70_000)
              : d.range(0, 700) + (bit() ? 0.25 : 0)),
        }),
      ],
      [
        12,
        () => ({
          t: 'flags',
          flags: {
            ...(chance(d, 0.5) ? { ready: bit() } : {}),
            ...(chance(d, 0.15) ? { countdown: chance(d, 0.2) } : {}),
            ...(chance(d, 0.2) ? { animBusy: bit() } : {}),
            ...(chance(d, 0.1) ? { paused: bit() } : {}),
            ...(chance(d, 0.1) ? { roundEval: chance(d, 0.3) } : {}),
            ...(chance(d, 0.1) ? { newRound: chance(d, 0.3) } : {}),
            ...(chance(d, 0.4) ? { handsLeft: d.int(5) } : {}),
            ...(chance(d, 0.1) ? { state: one(d, ['NEW_ROUND', 'SELECTING_HAND', '']) } : {}),
          },
        }),
      ],
      [8, () => ({ t: 'press' })],
      [
        state.onPvp ? 20 : 7,
        () => ({
          t: 'remote',
          op: one(d, ['start', 'pause'] as const),
          time: one(d, [0, -1, 3, 60, 147, d.next() * 200]),
          isPvP: state.onPvp ? chance(d, 0.9) : chance(d, 0.05),
        }),
      ],
      [2, () => ({ t: 'skip' })],
      [2, () => ({ t: 'opp_skip' })],
      [3, () => ({ t: 'hand_played' })],
      [2, () => ({ t: 'preview' })],
      [3, () => ({ t: 'pvp_start' })],
      [1.5, () => ({ t: 'pvp_end' })],
      [5, () => ({ t: 'score', me: d.int(5), them: d.int(5), first: bit(), ...(bit() ? { gotInfo: bit() } : {}) })],
      [1.5, () => ({ t: 'hand_lost' })],
      [1, () => ({ t: 'suspend', on: chance(d, 0.3) })],
    ];
    let x = d.next() * table.reduce((a, [w]) => a + w, 0);
    const input = table.find(([w]) => (x -= w) <= 0)![1]();
    const step = timerStep(state, input);
    state = step.state;
    yield [input, { state, view: step.view, emits: step.emits, text: formatTimer(step.view.value) }];
  }
}

/* ─── Votes and the draft ────────────────────────────────────────────────── */

const voters = (d: Rng) => Array.from({ length: d.range(1, d.next() < 0.6 ? 3 : 9) }, (_, i) => `v${i}`);

function* vote(d: Rng): Out {
  const ids = voters(d);
  const ruleset = chance(d, 0.6);
  const open = {
    stepId: 'rv1-x',
    kind: ruleset ? ('ruleset_vote' as const) : ('trap_vote' as const),
    options: ruleset
      ? ['ruleset_mp_vanilla', 'ruleset_mp_majorleague', 'ruleset_mp_balanced', 'ruleset_mp_expanded']
      : ['traps_on', 'traps_off'],
    voters: ids,
    ...(chance(d, 0.4) ? { connected: some(d, [...ids, 'zz'], 0.6) } : {}),
    at: T0,
    ...(chance(d, 0.4) ? { windowMs: one(d, [0, 5000, 7000.5, 15000, 1e9]) } : {}),
    rngState: d.int(2 ** 32),
  };
  yield [{ kind: 'vote', open }];
  let state: VoteState = openVote(open);
  let at = T0;
  for (let i = 0; i < 80; i++) {
    at += chance(d, 0.1) ? d.range(1000, 9000) : d.range(0, 600) + (chance(d, 0.2) ? 0.5 : 0);
    const r = d.next();
    if (r < 0.2) {
      yield [{ t: 'frame', at }, { frame: rollFrame(state, at) }];
      continue;
    }
    const input =
      r < 0.55
        ? ({
            t: 'cast',
            at,
            from: one(d, [...ids, ...ids, 'zz']),
            option: chance(d, 0.25) ? 'random' : chance(d, 0.05) ? 'nope' : one(d, open.options),
          } as const)
        : r < 0.65
          ? ({ t: 'presence', at, connected: some(d, [...ids, 'zz'], 0.6) } as const)
          : ({ t: 'tick', at } as const);
    const step = voteStep(state, input);
    state = step.state;
    yield [input, { state, view: step.view, wakeAt: step.wakeAt, result: step.result }];
  }
}

function* draft(d: Rng): Out {
  const players = chance(d, 0.5) ? ['v0', 'v1'] : voters(d);
  const all = draftCandidates(one(d, ['ruleset_mp_expanded', 'ruleset_mp_balanced', 'ruleset_mp_smallworld']));
  const candidates = chance(d, 0.2) ? [...some(d, all, one(d, [0.05, 0.2, 0.5])), 'b_red', 'b_red'] : all;
  const open = {
    stepId: 'dr1-x',
    players,
    candidates,
    at: T0,
    rngState: d.int(2 ** 32),
    ...(chance(d, 0.3) ? { maxStake: one(d, [0, 1, 3.7, 8, 20]) } : {}),
  };
  yield [{ kind: 'draft', open }];
  let state: DraftState = openDraft(open);
  let at = T0;
  yield [{ t: 'tick', at }, draftStep(state, { t: 'tick', at })];
  for (let i = 0; i < 60; i++) {
    at += chance(d, 0.05) ? d.range(29_000, 100_000) : d.range(0, 3000) + (chance(d, 0.2) ? 0.5 : 0);
    const turn = state.turns[state.turnIdx];
    const tiles = state.tiles.filter((t) => t.state === 'open');
    const input = chance(d, 0.75)
      ? ({
          t: 'choose',
          at,
          from: turn && chance(d, 0.85) ? turn.actor : one(d, [...players, 'zz']),
          key: tiles.length && chance(d, 0.9) ? one(d, tiles).deck : one(d, all),
        } as const)
      : ({ t: 'tick', at } as const);
    const step = draftStep(state, input);
    state = step.state;
    yield [input, step];
  }
}

function* driver(d: Rng): Out {
  const players = voters(d);
  const opts = {
    kind: chance(d, 0.9) ? ('casual' as const) : ('private' as const),
    queueMode: one(d, MODES),
    players,
    ...(chance(d, 0.3) ? { connected: some(d, players, 0.7) } : {}),
    ...(chance(d, 0.1) ? { defaultRuleset: 'ruleset_mp_vanilla' } : {}),
    ...(chance(d, 0.3) ? { voteWindowMs: one(d, [5000, 30_000]) } : {}),
    ...(chance(d, 0.2) ? { maxStake: d.range(1, 9) } : {}),
  };
  const ints = Array.from({ length: 12 }, () => d.int(2 ** 32));
  yield [{ kind: 'driver', opts, ints }];
  let now = T0;
  let used = 0;
  let next = 0;
  let timers: { id: number; due: number; fn: () => void }[] = [];
  let log: unknown[] = [];
  const s = new SetupHostDriver(
    {
      now: () => now,
      after: (ms, fn) => {
        const id = next++;
        timers.push({ id, due: now + ms, fn });
        return () => void (timers = timers.filter((t) => t.id !== id));
      },
      randomInt: () => ints[used++ % ints.length]!,
      publish: (view) => void log.push(view),
      done: (result) => void log.push(result),
    },
    opts,
  );
  const obs = () => {
    const out = { log, view: s.view(), done: s.done, result: s.result, timers: timers.map((t) => t.due) };
    log = [];
    return json(out);
  };
  const count = d.range(20, 90);
  for (let i = 0; i < count; i++) {
    const view = s.view();
    const r = i === 0 ? 0 : d.next();
    if (r < 0.02) {
      s.start();
      yield [{ k: 'start' }, obs()];
    } else if (r < 0.6) {
      const isDraft = chance(d, 0.95) ? view?.kind === 'draft' : view?.kind !== 'draft';
      const values = view?.draft
        ? view.draft.tiles.map((t) => t.deck)
        : [...(view?.options.map((o) => o.id) ?? []), 'random'];
      const from = view?.draft?.actor && chance(d, 0.8) ? view.draft.actor : one(d, [...players, 'zz']);
      const input = {
        from,
        kind: isDraft ? ('draft' as const) : ('vote' as const),
        stepId: chance(d, 0.97) ? (view?.stepId ?? '') : 'old',
        value: values.length ? one(d, values) : 'x',
      };
      s.input(input);
      yield [{ k: 'input', ...input }, obs()];
    } else if (r < 0.7) {
      const connected = some(d, players, 0.7);
      s.presence(connected);
      yield [{ k: 'presence', connected }, obs()];
    } else if (r < 0.985) {
      const ms = one(d, [1, 400, 1200, 3000, 4000, 15_000, 31_000]);
      const to = now + ms;
      for (;;) {
        const due = timers.filter((t) => t.due <= to).sort((a, b) => a.due - b.due || a.id - b.id)[0];
        if (!due) break;
        timers = timers.filter((t) => t !== due);
        now = due.due;
        due.fn();
      }
      now = to;
      yield [{ k: 'advance', ms }, obs()];
    } else {
      s.stop();
      yield [{ k: 'stop' }, obs()];
    }
  }
}

/* ─── The pure rules ─────────────────────────────────────────────────────── */

function junk(d: Rng): unknown {
  const value = (): unknown =>
    one<unknown>(d, [
      null,
      true,
      false,
      -1,
      0,
      1,
      1.5,
      7,
      11,
      16,
      17,
      21,
      3600,
      3601,
      600000,
      1e16,
      '',
      'random',
      'ABC',
      'ABCDEFGHI',
      'x',
      'ruleset_mp_vanilla',
      'ruleset_mp_nope',
      'ruleset_',
      'gamemode_mp_attrition',
      [],
      ['eeeee', 'glass_legacy', 'glass_vanilla', 'standard'],
      ['Bad!'],
      Array(33).fill('eeeee'),
      {},
    ]);
  if (chance(d, 0.05)) return value();
  return Object.fromEntries([...some(d, [...LOBBY_OPTION_KEYS, 'other'], 0.25)].map((k) => [k, value()]));
}

function* rules(d: Rng): Out {
  yield [{ kind: 'rules' }];
  for (let i = 0; i < 40; i++) {
    switch (d.int(8)) {
      case 0: {
        const o = options(d, one(d, MODES));
        if (chance(d, 0.03)) o.ruleset = 'ruleset_mp_nope';
        const practice = chance(d, 0.2);
        const act = { k: 'resolve', options: o, practice };
        const rs = getRuleset(o.ruleset);
        if (!rs) {
          yield [act, null];
          break;
        }
        const r = resolveRuleset({ options: o, practice });
        yield [
          act,
          {
            ...r,
            chain: layerChain(rs, o),
            modifierLayers: modifierLayersOf(rs, o),
            pooled: mpContentPooled(r.resolved, r.options),
            forced: applyForcedOptions(o),
            packs: requiredPacks(o.ruleset),
          },
        ];
        break;
      }
      case 1: {
        const base = options(d, one(d, MODES));
        const input = junk(d);
        yield [
          { k: 'sanitize', input, base },
          { out: sanitizeOptions(input, base), layers: sanitizeModifierLayers(base.modifierLayers) },
        ];
        break;
      }
      case 2: {
        const list = Array.from({ length: d.int(6) }, () =>
          chance(d, 0.15)
            ? one(d, [
                '',
                ' 12 ',
                'nan',
                '+inf',
                'Infinity',
                '-Infinity',
                '0x1F',
                '1.',
                '.5',
                '+1',
                '1e5',
                'infinity',
                '1_000',
                '12abc',
                '-0x1',
              ])
            : score(d),
        );
        yield [
          { k: 'scores', list },
          {
            parsed: list.map(parseScore),
            formatted: list.map((s) => formatScore(parseScore(s))),
            sum: sumScores(list),
            cmp: list.map((s) => compareScores(s, list[0]!)),
            max: list.reduce((a, b) => maxScore(a, b), '0'),
          },
        ];
        break;
      }
      case 3: {
        const n = one(d, [
          () => d.next() * 10 ** d.range(-30, 30),
          () => -d.next() * 10 ** d.range(-10, 25),
          () => d.range(1, 99) / 100 + d.int(10),
          () => d.int(40) * 0.25,
          () => 1 + d.int(9) + 2 ** -d.range(1, 40),
          () => 2 ** d.range(40, 90) + d.int(9) * 2 ** 20,
          () => 1e17 - d.int(100),
          () => (10 - 2 ** -49) * 10 ** d.range(-8, 20),
        ])();
        yield [
          { k: 'format', n },
          { s: formatScore(n), t: formatTimer(n), w: clampWindow(n) },
        ];
        break;
      }
      case 4: {
        const entries = Array.from({ length: d.int(9) }, (_, j) => ({
          id: `p${j}`,
          score: chance(d, 0.6) ? d.int(4) : d.next() * 100,
        }));
        const hunters = entries.slice(1);
        yield [
          { k: 'royale', entries },
          {
            ranked: rankAscending(entries),
            losers: royaleLosers(entries),
            targets: royaleTargets(entries),
            round: entries[0] ? manhuntRound(entries[0], hunters) : null,
            target: manhuntTarget(hunters),
          },
        ];
        break;
      }
      case 5: {
        const all = ['p1', 'p2', 'p3', 'p4', 'p5', 'p6', 'p7', 'p8', 'p9', '10', '\u{1F600}', '\uE000'];
        let alive = some(d, all.slice(0, d.range(1, all.length)), 0.85);
        let used: string[] = [];
        let lastBye: string | null = chance(d, 0.3) ? one(d, all) : null;
        const salt = hashString(`run-${d.int(1000)}`);
        const stream = new Rng(rngSeed(d.int(1000)));
        for (let ante = 0; ante < 14; ante++) {
          if (chance(d, 0.15) && alive.length) alive = alive.filter((id) => id !== one(d, alive));
          const act = { k: 'pair', alive, used, lastBye, salt, rng: stream.state };
          const result = computePairing({ alive, usedPairs: used, lastBye, salt }, stream);
          yield [act, { result, rng: stream.state }];
          used = result.usedPairs;
          lastBye = result.lastBye;
        }
        break;
      }
      case 6: {
        const ids = Array.from({ length: d.range(1, 8) }, (_, j) => `p${j}`);
        const pending = Array.from({ length: d.int(4) }, () => ({
          playerId: one(d, ids),
          blindKey: `${d.int(3)}:${one(d, ['Small', 'Big'])}`,
          outBefore: some(d, ids, 0.2),
        }));
        const alive = some(d, ids, 0.5);
        const left = some(d, ids, 0.2);
        const results = Object.fromEntries(
          ids.flatMap((id) =>
            pending.filter(() => chance(d, 0.6)).map((p) => [`${id}|${p.blindKey}`, one(d, ['B', 'F'] as const)]),
          ),
        );
        yield [
          { k: 'places', ids, pending, alive, left, results },
          computePlaces(ids, pending, {
            aliveAndPresent: (id) => alive.includes(id),
            left: (id) => left.includes(id),
            result: (id, key) => results[`${id}|${key}`],
          }),
        ];
        break;
      }
      default: {
        const queueMode = one(d, MODES);
        const kind = one(d, ['private', 'casual', 'party'] as const);
        const practice = chance(d, 0.3);
        const key = one(d, [
          '3:Small',
          '12:Boss',
          '',
          ':',
          'x:Big',
          ' 4:Big',
          '-2:Small',
          '+7',
          '07abc:Boss:x',
          '1e3:Small',
        ]);
        yield [
          { k: 'shape', queueMode, kind, practice, key },
          {
            shape: shapeFor(queueMode, practice),
            ruleset: defaultRulesetFor(queueMode),
            options: defaultOptionsFor(queueMode),
            max: maxPlayersFor(queueMode, kind),
            plan: setupPlan(kind, queueMode),
            decks: draftCandidates(defaultRulesetFor(queueMode)),
            ante: blindKeyAnte(key),
            slot: blindKeySlot(key),
          },
        ];
      }
    }
  }
}

export function* trace(seed: number): Out {
  const d = Rng.fromSeed(seed * 7919 + 13);
  const kind = seed % 12;
  if (kind === 7) yield* timer(d);
  else if (kind === 8) yield* vote(d);
  else if (kind === 9) yield* draft(d);
  else if (kind === 10) yield* driver(d);
  else if (kind === 11) yield* rules(d);
  else yield* referee(d, seed);
}

/**
 * Games of Temple of Joy played by the TypeScript engine, for the Rust one to repeat (`scripts/web-rs/traces.ts`). The
 * acts go through the real store; `Date.now` and `Math.random` are the trace's own. Three games in four open on a save
 * made up to be far along, so that the late rules come up; one act in eight is picked blind, so that refusals are
 * compared too. Saves are taken, damaged and opened again after absences of seconds to weeks, and `look` compares
 * every number a screen reads.
 */
import { doAudit } from '@/lib/temple-of-joy/actions';
import { BLESSINGS } from '@/lib/temple-of-joy/data/blessings';
import { LEGACY } from '@/lib/temple-of-joy/data/legacy';
import { SOURCES } from '@/lib/temple-of-joy/data/sources';
import { TROPHIES } from '@/lib/temple-of-joy/data/trophies';
import * as E from '@/lib/temple-of-joy/engine';
import { nextId } from '@/lib/temple-of-joy/ids';
import { SAINTS } from '@/lib/temple-of-joy/minigames/choir';
import { deskValue, GOODS, priceBand, trendOf } from '@/lib/temple-of-joy/minigames/exchange';
import { freshness, harvestValue, SEEDS, SOILS, sowCost } from '@/lib/temple-of-joy/minigames/garden';
import { backfireChance, prayerCost, PRAYERS } from '@/lib/temple-of-joy/minigames/hours';
import { ripenDuration } from '@/lib/temple-of-joy/minigames/manna';
import * as N from '@/lib/temple-of-joy/numbers';
import {
  exportSave,
  importSave,
  saveToState,
  stateToSave,
  templeCounters,
  templeSave,
} from '@/lib/temple-of-joy/persistence';
import { createInitialState, useTempleStore } from '@/lib/temple-of-joy/store';
import { applyTick, applyVigil, isFervent } from '@/lib/temple-of-joy/tick';
import type { GameState, SaveData } from '@/lib/temple-of-joy/types';
import { computeAlerts } from '@/components/temple-of-joy/panels/alerts';
import { chooseSave } from '@/lib/game-saves/conflict';

type Act = string | Record<string, unknown>;
// The state as JSON has it, and what is damaged in it: anything goes.
// oxlint-disable-next-line typescript/no-explicit-any
type Obj = Record<string, any>;
type Entity = { id: number };

// The real cloud save parses through storage: give it one.
const stored = new Map<string, string>();
Object.assign(globalThis, {
  localStorage: {
    getItem: (k: string) => stored.get(k) ?? null,
    setItem: (k: string, v: string) => void stored.set(k, v),
    removeItem: (k: string) => void stored.delete(k),
  },
});

/** `templeSave.parse`, as the gate reaches it. */
function parse(text: string): SaveData | null {
  stored.clear();
  stored.set('temple_of_joy_save_v2', text);
  return templeSave.readLocal();
}

/** The state without the store's functions, sets as the lists Rust has. */
function plain(state: GameState): Obj {
  const out: Obj = {};
  for (const [key, value] of Object.entries(state)) {
    if (typeof value !== 'function') out[key] = value instanceof Set ? [...value] : value;
  }
  return JSON.parse(JSON.stringify(out));
}

const data = (state: Obj): GameState => state as unknown as GameState;

/** The store's state: taken out, so that the next act's store is a fresh object. */
const held = () => useTempleStore.getState() as unknown as GameState;

function open(save: string | null, now: number): void {
  const store = useTempleStore;
  const parsed = save === null ? null : parse(save);
  const initial = parsed ? saveToState(parsed) : null;
  if (initial) {
    store.setState({ ...initial, lastTick: now, openedAt: now });
    const vigil = applyVigil(store.getState(), now);
    store.setState({
      ...vigil.state,
      openedAt: now,
      touchesAtOpen: vigil.state.totalTouches,
      showVigilDialog: vigil.state.vigil.pending,
    });
  } else {
    store.setState({ lastTick: now, lastSaved: now, openedAt: now });
  }
  store.setState(doAudit(store.getState()));
  store.setState({ initialized: true });
}

function wake(now: number): void {
  const state = useTempleStore.getState();
  if (!state.initialized) return;
  const asleep = (now - state.lastTick) / 1000;
  if (asleep < 120) return;
  const vigil = applyVigil(state, now, state.lastTick);
  useTempleStore.setState({ ...vigil.state, showVigilDialog: asleep > 600 });
}

/** Does the act on the store. False when it is refused. */
function run(act: Act, now: number): boolean {
  const before = useTempleStore.getState();
  const s = before;
  const set = (partial: Partial<GameState>) => useTempleStore.setState(partial);
  const [name, arg] = typeof act === 'string' ? [act, undefined] : Object.entries(act)[0]!;
  // oxlint-disable-next-line typescript/no-explicit-any
  const a = arg as any;
  switch (name) {
    case 'tick':
      s.tick();
      break;
    case 'touch':
      s.touch();
      break;
    case 'buy':
      s.buySource(a);
      break;
    case 'sell':
      s.sellSource(a[0], a[1]);
      break;
    case 'buyGlobe':
      s.buyGlobe();
      break;
    case 'buyBlessing':
      s.buyBlessing(a);
      break;
    case 'level':
      s.levelSource(a);
      break;
    case 'catchHalo':
      s.catchHalo(a);
      break;
    case 'strikeSinner':
      s.strikeSinner(a);
      break;
    case 'strikeAll':
      s.strikeAllSinners();
      break;
    case 'sow':
      s.sow(a);
      break;
    case 'harvest':
      s.harvest(a);
      break;
    case 'harvestAll':
      s.harvestAll();
      break;
    case 'selectSeed':
      s.selectSeed(a);
      break;
    case 'till':
      s.till(a);
      break;
    case 'seatSaint':
      s.seatSaint(a[0], a[1]);
      break;
    case 'buyGood':
      s.buyGood(a[0], a[1]);
      break;
    case 'sellGood':
      s.sellGood(a[0], a[1]);
      break;
    case 'focusGood':
      s.focusGood(a);
      break;
    case 'pray':
      s.pray(a);
      break;
    case 'openBowl':
      s.openBowl();
      break;
    case 'closeBowl':
      s.closeBowl();
      break;
    case 'finishFrame':
      s.finishFrame(a[0], a[1]);
      break;
    case 'buyLegacy':
      s.buyLegacy(a);
      break;
    case 'setKeepsakes':
      s.setKeepsakes(a);
      break;
    case 'ascend':
      s.ascend();
      break;
    case 'setTab':
      s.setTab(a);
      break;
    case 'setBlessingFilter':
      s.setBlessingFilter(a);
      break;
    case 'setBuyQty':
      s.setBuyQty(a);
      break;
    case 'setLevelMode':
      s.setLevelMode(a);
      break;
    case 'setTheme':
      s.setTheme(a);
      break;
    case 'setNumberFormat':
      s.setNumberFormat(a);
      break;
    case 'setSoundEnabled':
      s.setSoundEnabled(a);
      break;
    case 'setMusicVolume':
      s.setMusicVolume(a);
      break;
    case 'setSfxVolume':
      s.setSfxVolume(a);
      break;
    case 'setStewardEnabled':
      s.setStewardEnabled(a);
      break;
    case 'setConfirmAscend':
      s.setConfirmAscend(a);
      break;
    case 'setReducedFlourish':
      s.setReducedFlourish(a);
      break;
    case 'showAscendDialog':
      s.setShowAscendDialog(a);
      break;
    case 'showVigilDialog':
      s.setShowVigilDialog(a);
      break;
    case 'showMannaDialog':
      s.setShowMannaDialog(a);
      break;
    case 'showResetDialog':
      s.setShowResetDialog(a);
      break;
    case 'showBowl':
      s.setShowBowl(a);
      break;
    case 'dismissNotice':
      s.dismissNotice(a);
      break;
    case 'reset':
      s.reset();
      break;
    case 'open':
      open(a, now);
      break;
    case 'wake':
      wake(now);
      break;
    case 'saved':
      set({ lastSaved: now });
      break;
    case 'import': {
      const parsed = importSave(a);
      if (parsed) s.load(parsed);
      break;
    }
    case 'audit':
      set(doAudit(s));
      break;
    default:
      throw new Error(`no act ${name}`);
  }
  return useTempleStore.getState() !== before;
}

/** Every number a screen reads, under the names `tests/traces.rs` uses. */
function look(state: GameState, now: number, earlier: string | null): Obj {
  const format = state.numberFormat;
  const jps = E.computeGrossJps(state);
  const rate = E.computeJps(state);
  const save = JSON.parse(JSON.stringify(stateToSave(state, now))) as SaveData;
  const old = earlier ? parse(earlier) : null;
  const summary = templeSave.summarize(save);
  const choice = chooseSave<SaveData>({
    local: old,
    cloud: save,
    monotonic: templeCounters,
    savedAt: (s) => s.lastSaved,
  });
  const modifiers = E.computeRateModifiers(state);
  const vigil = E.computeVigil(state);
  const gift = E.computeStartingGift(state);
  return {
    jps: rate,
    gross: jps,
    touch: E.computeTouch(state),
    multipliers: Object.values(E.computeMultipliers(state)),
    rates: [
      modifiers.haloFrequency,
      modifiers.haloPotency,
      modifiers.haloPatience,
      modifiers.mannaSpeed,
      modifiers.sinnerYield,
      modifiers.gardenSpeed,
      modifiers.graceGain,
    ],
    vigil: [vigil.efficiency, vigil.hours],
    devotion: E.computeDevotion(state),
    drain: E.computeSinnerDrain(state),
    ascension: [E.computeAscensionGrace(state), E.computeCanAscend(state)],
    keeps: [E.computeKeepsakeSlots(state), E.computeKeptGlobes(state), E.computeKeepsMinigames(state)],
    gift: [gift.joy, gift.acolytes],
    globe: [E.computeGlobeCost(state), E.computeGlobeAffordable(state), E.computeGlobeVisible(state)],
    bowl: [E.computeBowlReady(state), E.computeBowlActive(state), E.computeBowlMultiplier(state)],
    sources: SOURCES.map((s) => [
      E.computeSourceVisible(state, s.id),
      E.computeSourceCost(s.id, state.sources[s.id] ?? 0),
      E.computeSourceCostN(s.id, state.sources[s.id] ?? 0, 10),
      E.computeMaxAffordable(s.id, state.sources[s.id] ?? 0, state.joy),
      E.computeBuyCount(state, s.id),
      E.computeSourceJps(state, s.id),
      E.computeSourceGlobe(state, s.id),
    ]),
    legacy: LEGACY.map((l) => [E.computeLegacyVisible(state, l.id), E.computeLegacyAffordable(state, l.id)]),
    available: E.computeAvailableBlessings(state).map((b) => b.id),
    best: E.computeBestPurchase(state),
    alerts: computeAlerts(state),
    minigames: ['garden', 'choir', 'exchange', 'hours'].map((m) => E.computeMinigameUnlocked(state, m)),
    fervent: isFervent(state, now),
    steward: E.computeStewardActive(state),
    plots: state.garden.plots
      .filter((p) => p.seed)
      .map((p) => [freshness(p, state.garden.soil), harvestValue(p, jps, state.garden.soil)]),
    sow: SEEDS.map((s) => sowCost(s.id, jps)),
    market: [
      deskValue(state.exchange, jps),
      ...GOODS.map((g) => [trendOf(state.exchange.goods[g.id]), priceBand(g.id, 3).high]),
    ],
    prayers: PRAYERS.map((p) => [
      prayerCost(p.id, state.hours.maxMana),
      backfireChance(p.id, state.hours.said, state.rapture),
    ]),
    manna: ripenDuration(state.manna.kind, modifiers.mannaSpeed),
    words: [
      N.fmt(state.joy, format),
      N.fmt(state.lifetimeJoy, 'named'),
      N.fmt(state.lifetimeJoy, 'scientific'),
      N.fmtRate(rate, format),
      N.fmtCount(E.computeTotalSources(state)),
      N.fmtCount(state.totalTouches + 0.5),
      N.formatDuration(state.playtime),
      N.formatDuration(state.runPlaytime / 977),
      N.formatTimeTo(1e9, state.joy, rate),
      N.sharePercent(E.computeSourceJps(state, 'acolyte'), jps),
    ],
    save,
    summary: [summary.savedAt, summary.headline, ...summary.lines.map((l) => l.value)],
    choice: choice.kind === 'resolved' ? choice.origin : choice.kind,
  };
}

/** `mulberry32`, as `kit::js` has it: the whole state is one number. */
function draw(rng: { s: number }): number {
  rng.s = (rng.s + 0x6d2b79f5) | 0;
  let t = Math.imul(rng.s ^ (rng.s >>> 15), 1 | rng.s);
  t ^= t + Math.imul(t ^ (t >>> 7), 61 | t);
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
}

const MINUTE = 60_000;
const HOUR = 3_600_000;

export function* trace(seed: number): Generator<[act: unknown, state: unknown] | [start: unknown]> {
  const chooser = { s: (seed * 7919 + 13) | 0 };
  const next = () => draw(chooser);
  const upTo = (n: number) => Math.floor(next() * n);
  const pick = <T>(all: readonly T[]) => all[upTo(all.length)]!;
  const some = <T>(all: readonly T[], share: number) => all.filter(() => next() < share);
  const size = () => 10 ** (next() * next() * 40);

  const rng = { s: (seed * 2654435761) | 0 };
  let now = 1_700_000_000_000 + seed * 977;
  Math.random = () => draw(rng);
  let clock = now;
  Date.now = () => clock;

  // The tick's own carry toward the next audit outlives a game: a long step empties it.
  applyTick({ ...createInitialState(), lastTick: now - 60_000 }, now);
  const base = nextId();
  useTempleStore.setState(createInitialState());
  const start = { now, rng: rng.s, nextId: base + 1 };
  yield [start];
  let kept = plain(held());
  let lastSave: string | null;

  /** A temple far along, as a save. */
  function strong(): Obj {
    const state = createInitialState();
    const save = JSON.parse(JSON.stringify(stateToSave(state, now))) as Obj;
    const big = 10 ** (6 + next() * next() * 42);
    save.joy = big * next();
    save.runJoy = big * (1 + next());
    save.lifetimeJoy = big * (2 + next() * 50);
    save.peakJoy = save.joy * (1 + next());
    const reach = 1 + upTo(SOURCES.length);
    SOURCES.slice(0, reach).forEach((s) => {
      save.sources[s.id] = next() < 0.1 ? 1 : upTo(next() < 0.2 ? 460 : 120);
      save.sourceLevels[s.id] = next() < 0.6 ? upTo(12) : 0;
    });
    save.globes = 1 + upTo(8);
    save.blessings = some(BLESSINGS, next() * next()).map((b) => b.id);
    if (next() < 0.5) save.blessings.push('steward');
    save.stewardEnabled = next() < 0.3;
    save.trophies = some(TROPHIES, next() * next()).map((t) => t.id);
    save.legacy = some(LEGACY, next()).map((l) => l.id);
    save.grace = upTo(3) === 0 ? upTo(2_000_000_000) : upTo(20_000);
    save.graceEarned = next() < 0.7 ? save.grace : 0;
    save.ascensions = upTo(30);
    save.keepsakes = some(save.blessings as string[], 0.1);
    save.manna = {
      held: upTo(200),
      gathered: upTo(120),
      ripening: upTo(70_000_000),
      kind: pick(['plain', 'twin', 'gilded', 'rich', 'bitter']),
      revealed: true,
    };
    save.totalTouches = upTo(3) === 0 ? 0 : upTo(2_000_000);
    save.halosCaught = upTo(1100);
    save.haloStreak = upTo(30);
    save.rapture = upTo(4);
    save.sinners = Array.from({ length: save.rapture ? upTo(13) : upTo(3) }, (_, i) => ({
      id: base + 1 + i * 2,
      swallowed: size(),
      arrival: next(),
      angle: (i * 137.5) % 360,
      penitent: next() < 0.15,
    }));
    save.sinnersStruck = upTo(1200);
    save.garden.unlocked = next() < 0.8;
    save.garden.known = [
      'wheat',
      'vine',
      ...some(SEEDS, next())
        .map((s) => s.id)
        .filter((id) => id !== 'wheat' && id !== 'vine'),
    ];
    save.garden.soil = pick(SOILS).id;
    save.garden.plots = save.garden.plots.map(() =>
      next() < 0.5
        ? { seed: pick(SEEDS).id, growth: next() < 0.5 ? 100 : next() * 100, age: upTo(200_000) }
        : { seed: null, growth: 0, age: 0 },
    );
    save.choir = {
      unlocked: next() < 0.8,
      stalls: [0, 1, 2].map(() => (next() < 0.7 ? pick(SAINTS).id : null)),
      cooldown: 0,
      swaps: upTo(30),
    };
    save.exchange.unlocked = next() < 0.8;
    save.exchange.lifetimeProfit = next() < 0.5 ? 0 : size();
    for (const good of GOODS) save.exchange.goods[good.id].held = next() < 0.5 ? upTo(50) : 0;
    save.hours = {
      unlocked: next() < 0.8,
      mana: upTo(400),
      maxMana: 100 + upTo(300),
      carry: 0,
      said: upTo(400),
      backfired: upTo(3),
      last: null,
    };
    save.bowl = {
      cooldown: next() < 0.6 ? 0 : upTo(90_000),
      remaining: next() < 0.7 ? 0 : upTo(3600),
      multiplier: 1 + next() * 3,
      frames: upTo(60),
      bestPins: upTo(11),
      strikes: upTo(3),
      lastPins: upTo(11),
      revealed: next() < 0.5,
    };
    save.playtime = upTo(4_000_000);
    save.runPlaytime = upTo(20_000);
    save.numberFormat = pick(['named', 'scientific']);
    save.buyQty = pick([1, 10, 100, 'max']);
    save.lastSaved = now - pick([0, 3_000, 90_000, HOUR * next() * 30, HOUR * 24 * 40 * next()]);
    return save;
  }

  /** What a hand, an old build or a broken disk does to a save. */
  function damage(save: Obj): string {
    const s = JSON.parse(JSON.stringify(save)) as Obj;
    switch (upTo(9)) {
      case 0: // version 2
        s.version = 2;
        delete s.globes;
        delete s.globesBought;
        delete s.bowl;
        break;
      case 1: // missing things
        for (const key of Object.keys(s))
          if (!['version', 'joy', 'sources'].includes(key) && next() < 0.4) delete s[key];
        break;
      case 2:
        for (const part of ['manna', 'garden', 'choir', 'hours', 'bowl', 'exchange']) {
          for (const key of Object.keys(s[part] ?? {})) if (key !== 'goods' && next() < 0.3) delete s[part][key];
        }
        if (s.garden?.plots) s.garden.plots = s.garden.plots.slice(0, upTo(36));
        if (s.exchange?.goods) delete s.exchange.goods[pick(GOODS).id];
        break;
      case 3: // beside the known
        s.newThing = { a: [1, null, 'é \n "x"'] };
        s.sources.ghost = 7;
        s.sourceLevels.ghost = 2;
        if (s.manna) s.manna.newer = true;
        if (s.garden) s.garden.newer = [1.5];
        if (s.exchange) s.exchange.goods.incense.newer = 'yes';
        if (s.bowl) s.bowl.newer = null;
        break;
      case 4: // out of range
        s.globes = pick([-3, 0, 2.7, 99]);
        s.rapture = pick([-1, 1.5, 9]);
        s.musicVolume = pick([-1, 2, null]);
        s.bowl = {
          cooldown: 1e12,
          remaining: 1e9,
          multiplier: 1e9,
          frames: -4.5,
          bestPins: 99,
          strikes: 2.5,
          lastPins: -1,
          revealed: 1,
        };
        s.lastSaved = pick([0, now + HOUR]);
        break;
      case 5: // the old game
        return JSON.stringify({
          version: next() < 0.5 ? 1 : undefined,
          lifetimeHappiness: size(),
          prestigeCount: upTo(5),
          ascensionCount: upTo(3),
          totalPlaytime: upTo(100_000),
          totalClicks: upTo(10_000),
          theme: pick(['light', 'dark', undefined]),
          numberFormat: pick(['abbreviated', 'scientific']),
          soundEnabled: pick([true, false, undefined]),
          musicVolume: next() * 2,
        });
      case 6: // no temple
        return pick([
          '{"version":3}',
          '{"version":2,"score":5}',
          '{"version":3,"joy":"x","sources":[1]}',
          'null',
          '[1]',
          'nonsense',
          '{}',
          JSON.stringify({ ...s, blessings: 5 }),
        ]);
      case 7: // nulls where num() reads them
        for (const key of ['runJoy', 'peakJoy', 'grace', 'playtime', 'totalTouches', 'lastSaved'])
          if (next() < 0.5) s[key] = null;
        break;
      default:
        break;
    }
    return JSON.stringify(s);
  }

  function blind(state: Obj): Act {
    const acts: Act[] = [
      'tick',
      'touch',
      'buyGlobe',
      'strikeAll',
      'harvestAll',
      'openBowl',
      'closeBowl',
      'ascend',
      'wake',
      'audit',
      { buy: pick(SOURCES).id },
      { sell: [pick(SOURCES).id, pick([1, 10, 100, 0, -1])] },
      { buyBlessing: pick([...BLESSINGS.map((b) => b.id), 'nothing']) },
      { level: pick(SOURCES).id },
      { catchHalo: upTo(5) },
      { strikeSinner: upTo(5) },
      { sow: upTo(40) },
      { harvest: upTo(40) },
      { selectSeed: pick([...SEEDS.map((s) => s.id), null]) },
      { till: pick([...SOILS.map((s) => s.id), 'mud']) },
      { seatSaint: [upTo(3), pick([...SAINTS.map((s) => s.id), null])] },
      { buyGood: [pick(GOODS).id, pick([0, 1, 10, 1000])] },
      { sellGood: [pick(GOODS).id, pick([0, 1, 10, 1000])] },
      { focusGood: pick(GOODS).id },
      { pray: pick(PRAYERS).id },
      { finishFrame: [upTo(13) - 1, upTo(11)] },
      { buyLegacy: pick(LEGACY).id },
      { setKeepsakes: (state.blessings as string[]).slice(0, upTo(8)) },
      { dismissNotice: state.notices[0]?.id ?? -1 },
    ];
    return pick(acts);
  }

  function setting(): Act {
    return pick<Act>([
      { setTab: pick(['temple', 'sources', 'garden', 'legacy']) },
      { setBlessingFilter: pick(['all', 'touch', 'halo']) },
      { setBuyQty: pick([1, 10, 100, 'max']) },
      { setLevelMode: next() < 0.5 },
      { setTheme: pick(['dawn', 'vespers']) },
      { setNumberFormat: pick(['named', 'scientific']) },
      { setSoundEnabled: next() < 0.5 },
      { setMusicVolume: next() },
      { setSfxVolume: next() },
      { setStewardEnabled: next() < 0.6 },
      { setConfirmAscend: next() < 0.5 },
      { setReducedFlourish: next() < 0.5 },
      { showAscendDialog: next() < 0.5 },
      { showVigilDialog: next() < 0.5 },
      { showMannaDialog: next() < 0.5 },
      { showResetDialog: next() < 0.5 },
      { showBowl: next() < 0.5 },
      'saved',
    ]);
  }

  /** What somebody who plays would do. */
  function wise(state: Obj): Act {
    if (state.halos.length && next() < 0.5) return { catchHalo: pick<Entity>(state.halos).id };
    if (state.sinners.length && next() < 0.08)
      return next() < 0.3 ? 'strikeAll' : { strikeSinner: pick<Entity>(state.sinners).id };
    const roll = upTo(100);
    if (roll < 30) return 'tick';
    if (roll < 40) return 'touch';
    if (roll < 56) {
      const best = E.computeBestPurchase(
        data({
          ...state,
          blessings: new Set(state.blessings),
          legacy: new Set(state.legacy),
          trophies: new Set(state.trophies),
        }),
      );
      if (best && next() < 0.7) return best.kind === 'source' ? { buy: best.id } : { buyBlessing: best.id };
      const offered = E.computeAvailableBlessings(
        data({ ...state, blessings: new Set(state.blessings), trophies: new Set(state.trophies) }),
      );
      return offered.length && next() < 0.6
        ? { buyBlessing: pick(offered.slice(0, 6)).id }
        : { buy: pick(SOURCES.slice(0, 8)).id };
    }
    if (roll < 58) return 'buyGlobe';
    if (roll < 62) return { level: pick(SOURCES.slice(0, 10)).id };
    if (roll < 72) {
      return pick<Act>([
        { sow: pick([14, 15, 20, 21, 7, 0]) },
        { harvest: upTo(36) },
        'harvestAll',
        { selectSeed: pick<string>(state.garden.known) },
        { till: pick(SOILS).id },
        { seatSaint: [upTo(3), pick(SAINTS).id] },
        { buyGood: [pick(GOODS).id, 10] },
        { sellGood: [pick(GOODS).id, 100] },
        { pray: pick(PRAYERS).id },
        { pray: pick(PRAYERS).id },
      ]);
    }
    if (roll < 75) return state.showBowl ? { finishFrame: [upTo(11), upTo(11)] } : 'openBowl';
    if (roll < 77) return { buyLegacy: pick(LEGACY).id };
    if (roll < 78) return { setKeepsakes: (state.blessings as string[]).slice(-upTo(8) - 1) };
    if (roll < 80) return 'ascend';
    return setting();
  }

  const writable = () => JSON.stringify(stateToSave(held(), clock));

  /** Runs an act after `dt` milliseconds, and gives the line's two halves. */
  function step(act: Act, dt: number): [unknown, unknown] {
    clock = now + dt;
    const line = { dt, act };
    const rngBefore = rng.s;
    let said: Obj | undefined;
    if (act === 'look' || (typeof act === 'object' && 'look' in act)) {
      said = look(held(), clock, (act as { look: string | null }).look);
    } else if (!run(act, clock)) {
      rng.s = rngBefore;
      return [line, null];
    }
    now = clock;
    kept = plain(held());
    const id = nextId();
    return [line, { game: kept, now, rng: rng.s, nextId: id + 1, said }];
  }

  // The doors open.
  {
    const save = seed % 4 === 0 ? null : JSON.stringify(strong());
    yield step({ open: save }, 16);
    lastSave = save;
  }

  for (let i = 0; i < 200; i++) {
    const r = next();
    let dt = pick([0, 16, 16, 250, 1000, 1500, 5_000]);
    let act: Act;
    if (r < 0.02) {
      // Saved, shut, and opened again, perhaps much later.
      dt = pick([2_000, 90_000, HOUR * next() * 3, HOUR * next() * 40, HOUR * 24 * 30 * next()]);
      const save = writable();
      lastSave = save;
      act = { open: next() < 0.5 ? save : damage(JSON.parse(save)) };
    } else if (r < 0.028) {
      dt = 3_000;
      act = { open: damage(strong()) };
    } else if (r < 0.05) {
      // The tab slept.
      dt = pick([60_000, 130_000, 11 * MINUTE, HOUR * next() * 10, HOUR * 24 * 3 * next()]);
      act = 'wake';
    } else if (r < 0.058) {
      const code =
        next() < 0.8
          ? exportSave(held())
          : pick(['', '!!', 'aGVsbG8', ` ${btoa(damage(strong()).replace(/[^ -~]/g, '?'))} `]);
      act = { import: code };
    } else if (r < 0.061) {
      act = 'reset';
    } else if (r < 0.085) {
      act = { look: next() < 0.7 ? lastSave : null };
    } else if (r < 0.19) {
      dt = pick([1000, 30_000, 60_000, 60_000, 90_000, 10 * MINUTE]);
      act = 'tick';
    } else if (r < 0.31) {
      act = blind(kept);
    } else {
      act = wise(kept);
    }
    // A burst of offerings, so that fervour comes up.
    if (act === 'touch' && next() < 0.3) for (let k = 0; k < 16; k++) yield step('touch', 90);
    yield step(act, dt);
  }
  yield step({ look: lastSave }, 16);
}

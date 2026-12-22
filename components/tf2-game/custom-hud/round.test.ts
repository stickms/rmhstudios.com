/**
 * The round's HUD laid out from the base files: the match bar, the control points, the payload track, the
 * clocks, the flags, the win panel and the passing notices, against what the game's code does with them.
 */
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { SCENARIOS } from '@/components/tf2-game/preview/sample-states';
import type { ImageStore } from '@/lib/tf2-hud/assets/images';
import { PC_ENV } from '@/lib/tf2-hud/scheme/cond';
import { parseScheme } from '@/lib/tf2-hud/scheme/scheme';
import type { ImageOp, PanelNode, TextOp } from '@/lib/tf2-hud/scene/types';
import type { HudControlPoint, HudMatch, HudMvm, HudMvmEnemy, HudPayload, HudScoreRow, HudState, HudWinPanel } from '@/lib/tf2-game/client/hud-state';
import { MvmTest } from '@/lib/tf2-game/client/mvm-test';
import { liveVars, toTestState } from '@/lib/tf2-game/client/custom-hud/adapter';
import { bindingsFor, inGameFiles } from '@/lib/tf2-game/client/custom-hud/bindings';
import { captureToken, layoutRows, swipe } from '@/lib/tf2-game/client/custom-hud/control-points';
import { NO_TIMES, NO_UI, type ElementEnv } from '@/lib/tf2-game/client/custom-hud/elements';
import { hudAnimEvents, hudAnimStops } from '@/lib/tf2-game/client/custom-hud/events';
import { HudMoments } from '@/lib/tf2-game/client/custom-hud/moments';
import { clockText } from '@/lib/tf2-game/client/custom-hud/objective';
import { roundElements } from '@/lib/tf2-game/client/custom-hud/round';
import { InGameScene, type SceneSource } from '@/lib/tf2-game/client/custom-hud/scene';

const BASE = path.resolve(import.meta.dirname, '../../../public/tf2-hud/base');
const readBase = (p: string): string | undefined => {
  const f = path.join(BASE, p);
  return existsSync(f) ? readFileSync(f, 'utf8') : undefined;
};
const source: SceneSource = {
  readText: readBase,
  scheme: parseScheme(readBase('resource/clientscheme.res')!, PC_ENV),
  env: PC_ENV,
  minmode: false,
  strings: new Map([
    ['tf_goal', 'Take the point'],
    ['controlpointiconcappers', 'x%numcappers%'],
  ]),
};
const screen = { w: 1280, h: 720 };
const ALL_TEXTURES = { get: () => ({}) } as unknown as ImageStore;

interface DrawOptions {
  textures?: boolean;
  still?: boolean;
  source?: SceneSource;
}

/** The scene of the last state, after the ones before it went by. */
function draw(states: HudState | HudState[], { textures = true, still = false, source: src = source }: DrawOptions = {}) {
  const list = Array.isArray(states) ? states : [states];
  const moments = new HudMoments();
  const scene = new InGameScene(src);
  let nodes: PanelNode[] = [];
  for (const state of list) {
    moments.observe(state);
    const test = toTestState(state);
    const env: ElementEnv = {
      state,
      ui: NO_UI,
      uiAt: NO_TIMES,
      source: src,
      chatScheme: src.scheme,
      icons: new Map(),
      screen,
      textWidth: (t: string) => t.length * 6,
      images: textures ? ALL_TEXTURES : undefined,
      still,
    } as unknown as ElementEnv;
    nodes = scene.build({
      files: inGameFiles(state, test, { moments }),
      elements: roundElements(env, moments),
      test,
      vars: liveVars(state, test),
      bindings: bindingsFor(state, test, src.strings, { source: src, moments, still }),
      screen,
    }).scene.nodes;
  }
  const shown = nodes.filter((n) => n.shown);
  const named = (name: string, file = '') => shown.filter((n) => n.name.toLowerCase() === name && n.file.includes(file));
  const ops = (id: string) => shown.filter((n) => n.id.includes(id)).flatMap((n) => n.ops);
  const images = (id: string) => ops(id).flatMap((o) => (o.t === 'image' ? [o] : []));
  const texts = (id: string) => ops(id).flatMap((o) => (o.t === 'text' ? [o.text] : []));
  return { shown, named, ops, images, texts };
}
const textOf = (n: PanelNode | undefined) => n?.ops.find((o): o is TextOp => o.t === 'text')?.text;
const imageOf = (n: PanelNode | undefined) => n?.ops.find((o): o is ImageOp => o.t === 'image')?.path;
const files = (list: ImageOp[]) => list.map((o) => o.path.split('/').at(-1));

const withMatch = (s: HudState, match: Partial<HudMatch>, more: Partial<HudState> = {}): HudState => ({ ...s, ...more, match: { ...s.match, ...match } });
const later = (s: HudState, seconds: number, match: Partial<HudMatch> = {}): HudState => withMatch(s, match, { now: s.now + seconds });

describe('the match bar', () => {
  const s = SCENARIOS.soldierCp();
  const row = (over: Partial<HudScoreRow>): HudScoreRow => ({ ...s.scoreboard[0], isLocal: false, dead: false, ...over });

  it('puts our side’s classes and the enemy’s silhouettes either side of the clock, the player innermost', () => {
    const scoreboard = [
      row({ id: 9, team: 2, cls: 5 }),
      row({ id: 3, team: 2, cls: 3, isLocal: true }),
      row({ id: 4, team: 3, cls: 8 }),
      row({ id: 5, team: 3, cls: 2 }),
    ];
    const { shown } = draw({ ...s, scoreboard });
    const at = shown.filter((n) => /#TeamStatus\/\d+$/.test(n.id)).sort((a, b) => a.rect.x - b.rect.x);
    expect(at.map((n) => files(n.ops.filter((o): o is ImageOp => o.t === 'image')).at(-1))).toEqual([
      'silhouette_alpha',
      'silhouette_alpha',
      'soldier_alpha',
      'medic_alpha',
    ]);
    expect(at[1].rect.x + at[1].rect.w).toBeLessThan(screen.w / 2);
    expect(at[2].rect.x).toBeGreaterThan(screen.w / 2);
  });

  it('hangs a card with the respawn time under a dead teammate, and shows what a dead enemy was', () => {
    const mate = row({ id: 9, team: 2, cls: 5 });
    const enemy = row({ id: 4, team: 3, cls: 8 });
    const alive = { ...s, scoreboard: [mate, enemy] };
    const dead = { ...later(s, 1), scoreboard: [{ ...mate, dead: true, respawnIn: 7.9 }, { ...enemy, dead: true }] };
    const { images, texts } = draw([alive, dead, { ...dead, now: dead.now + 1 }]);
    expect(files(images('#TeamStatus/'))).toEqual(
      expect.arrayContaining(['comp_player_status', 'comp_player_status_blue', 'medic_grey_alpha', 'spy_blue_grey_alpha']),
    );
    expect(texts('#TeamStatus/')).toEqual(['7']);
  });

  it('has a light for every round to win, and the winner’s goes on two seconds after the win', () => {
    const won = (since: number) =>
      draw(
        withMatch(s, {
          winLimit: 3,
          redScore: 1,
          blueScore: 2,
          win: { ...SCENARIOS.winPanel().match.win!, team: 3, redScore: 1, blueScore: 2, redScoreBefore: 1, blueScoreBefore: 1, since },
        }),
      );
    const lights = (d: ReturnType<typeof draw>, image: string) => files(d.images('#RoundCounter/')).filter((f) => f === image).length;
    expect(lights(won(1), 'comp_round_counter_dot_bg')).toBe(6);
    expect([lights(won(1), 'comp_round_counter_light_blue'), lights(won(3), 'comp_round_counter_light_blue')]).toEqual([1, 2]);
    expect(lights(won(3), 'comp_round_counter_light_red')).toBe(1);
    expect(textOf(won(1).named('blueteamscore', 'winpanel')[0])).toBe('1');
    expect(textOf(won(3).named('blueteamscore', 'winpanel')[0])).toBe('2');
  });
});

describe('the clocks', () => {
  const s = SCENARIOS.soldierCp();
  const timer = { remaining: 90.9, setup: false, paused: false, overtime: false, length: 600, id: 1 };

  it('cuts to whole seconds and shows time added sliding past, except with a new timer', () => {
    expect([clockText(90.9), clockText(0.4)]).toEqual(['1:30', '0:00']);
    const running = withMatch(s, { roundState: 'running', timer });
    const added = (over: Partial<typeof timer>) =>
      draw([running, later(running, 0.1, { timer: { ...timer, remaining: 270.8, ...over } })]).texts('#ObjectiveStatusTimePanel/');
    expect(added({})).toEqual(['+3:00']);
    expect(added({ id: 2 })).toEqual([]);
  });

  it('keeps its card and ring in a HUD whose file has no `if_match`', () => {
    const readText = (p: string) => {
      const text = readBase(p);
      return p.endsWith('hudobjectivetimepanel.res') ? text?.replace(/if_match/g, 'if_never') : text;
    };
    const { named } = draw(withMatch(s, { timer: { ...timer, remaining: 150 } }), { source: { ...source, readText } });
    expect(named('timepanelprogressbar')[0].ops).toMatchObject([{ t: 'image' }, { t: 'image', pie: 0.25 }]);
    expect(imageOf(named('timepanelbg')[0])).toContain('timepanel_red_bg');
  });

  it('pulses the label under it for as long as it is up', () => {
    const pair = (state: HudState) => ({ state, test: toTestState(state) });
    const plain = pair(withMatch(s, { timer }));
    const over = pair(withMatch(s, { timer: { ...timer, overtime: true } }));
    const sudden = pair(withMatch(s, { roundState: 'stalemate' }));
    expect(hudAnimEvents(plain, over)).toEqual(['OvertimeLabelPulseRed']);
    expect(hudAnimEvents(plain, sudden)).toEqual(['SuddenDeathLabelPulseRed']);
    expect([hudAnimStops(over, plain), hudAnimStops(plain, over)]).toEqual([['OvertimeLabelPulseRed'], []]);
  });

  it('lights only the running King of the Hill clock', () => {
    const { named } = draw(SCENARIOS.sniperKoth());
    const colours = named('timepanelvalue').map((n) => n.ops.find((o): o is TextOp => o.t === 'text')?.color.r);
    expect([...new Set(colours)].sort()).toEqual([142, 235]);
  });
});

describe('the control points', () => {
  const s = SCENARIOS.soldierCp();
  const [first, second, middle] = s.match.controlPoints;
  const on = (p: Partial<HudControlPoint>, more: Partial<HudState> = {}): HudState => {
    const state = withMatch(s, { roundState: 'running', controlPoints: [{ ...middle, index: 0, mayCapRed: true, mayCapBlue: true, ...p }] }, more);
    return { ...state, local: { ...state.local!, capArea: 0 } };
  };

  it('stands in the rows the map asks for, middled over the bottom of the screen', () => {
    const rows = (layout: string | undefined) => layoutRows(s.match.controlPoints, layout).map((r) => r.map((p) => p.index));
    expect(rows(undefined)).toEqual([[0, 1, 2, 3, 4]]);
    expect(rows('2,1 3,9')).toEqual([[2], [1, 3]]);
    const { shown } = draw(withMatch(s, { capLayout: '2,1 3' }));
    const boxes = shown.filter((n) => /^cp-\d\/0$/.test(n.id)).map((n) => n.ops.find((o): o is ImageOp => o.t === 'image')!.rect);
    expect(boxes).toHaveLength(3);
    const [top] = [...boxes].sort((a, b) => a.y - b.y);
    expect(Math.abs(top.x + top.w / 2 - screen.w / 2)).toBeLessThanOrEqual(1);
  });

  it('draws the owner’s icon, locked where nobody may take it, and a plain box until the icons are there', () => {
    const state = withMatch(s, { controlPoints: [{ ...first, locked: true }, { ...second, cappingTeam: 0 }, { ...middle, owner: 0, locked: true, unlocksIn: 3.5 }] });
    const real = draw(state);
    expect([0, 1, 2].map((i) => files(real.images(`cp-${i}`))[0])).toEqual(['icon_obj_blu_locked', 'icon_obj_blu', 'icon_obj_neutral']);
    expect(real.texts('cp-2')).toEqual(['3']);
    const plain = draw(state, { textures: false });
    expect(plain.images('cp-0')).toEqual([]);
    expect(plain.ops('cp-0').filter((o) => o.t === 'rect').length).toBeGreaterThan(0);
  });

  it('sweeps the capturing team’s arrow across, RED’s from the right, with a figure and how many', () => {
    const box = { x: 100, y: 0, w: 50, h: 50 };
    const [red, blue] = [2, 3].map((team) => [0, 0.5, 1].map((p) => swipe(box, team, false, p).x));
    expect(red[0]).toBeGreaterThan(red[1]);
    expect(red[1]).toBeGreaterThan(red[2]);
    expect(blue[0]).toBeLessThan(blue[1]);
    const d = draw(on({ owner: 3, cappingTeam: 2, progress: 0.5, cappers: 3 }));
    expect(files(d.images('cp-0'))).toEqual(expect.arrayContaining(['icon_obj_cap_red', 'capture_icon']));
    expect(d.texts('cp-0')).toEqual(['x3']);
  });

  it('says over the player why the point is not his', () => {
    const say = (p: Partial<HudControlPoint>, more: Partial<HudState> = {}) => {
      const state = on(p, more);
      return captureToken(state, state.match.controlPoints[0], false);
    };
    expect(say({ owner: 3, cappingTeam: 2, progress: 0.2 })).toBeNull();
    expect(say({ owner: 2 })).toBe('Team_Capture_OwnPoint');
    expect(say({ owner: 2, cappingTeam: 3, blocked: true })).toBe('Team_Blocking_Capture');
    expect(say({ owner: 3, cappingTeam: 2, blocked: true })).toBe('Team_Capture_Blocked');
    expect(say({ owner: 3, mayCapRed: false })).toBe('Team_Capture_Linear');
    expect(say({ owner: 3, locked: true })).toBe('Team_Capture_NotNow');
    const cloaked = { ...s.local!, conditions: { ...s.local!.conditions, cloaked: true } };
    expect(say({ owner: 3 }, { local: cloaked })).toBe('Cant_cap_stealthed');
    const words = draw(on({ owner: 2 })).texts('cp-teardrop').join(' ');
    expect(words).toContain('Defend');
    const away = on({ owner: 2 });
    expect(draw({ ...away, local: { ...away.local!, capArea: -1 } }).ops('cp-teardrop')).toEqual([]);
  });

  it('drops a light on a point the enemy starts to take, and none with Still motion', () => {
    const quiet = on({ owner: 2 });
    const taken = later(quiet, 0.1, { controlPoints: [{ ...quiet.match.controlPoints[0], cappingTeam: 3, progress: 0.01, cappers: 1 }] });
    const states = [quiet, taken, later(taken, 0.1)];
    expect(files(draw(states).images('cp-swoop-0'))).toEqual(['capture_highlight']);
    expect(draw(states, { still: true }).ops('cp-swoop')).toEqual([]);
    expect(draw([...states, later(taken, 1)]).ops('cp-swoop')).toEqual([]);
  });
});

describe('the payload track', () => {
  const s = SCENARIOS.medicPayload();
  const cart: HudPayload = { ...s.match.payloads[0], speedLevel: 0, pushers: 0 };
  const track = (over: Partial<HudPayload>, match: Partial<HudMatch> = {}) => withMatch(s, { payloads: [{ ...cart, ...over }], ...match });

  it('moves the cart along the bar, with the points at their places', () => {
    const x = (progress: number) => {
      const r = draw(track({ progress })).named('escortitempanel')[0].rect;
      return r.x + r.w / 2;
    };
    const bar = draw(track({})).named('levelbar')[0].rect;
    expect(Math.abs(x(0) - bar.x)).toBeLessThanOrEqual(1);
    expect(Math.abs(x(1) - (bar.x + bar.w))).toBeLessThanOrEqual(1);
    expect(files(draw(track({})).images('#ObjectiveStatusEscort/'))).toEqual(['cart_point_blue', ...Array(3).fill('cart_point_neutral')]);
  });

  it('counts the pushers, shows a block, and the last seconds before it rolls back', () => {
    const push = draw(track({ speedLevel: 2, pushers: 2 }));
    expect(textOf(push.named('capnumplayers')[0])).toBe('x2');
    expect(push.named('blocked')).toHaveLength(0);
    expect(draw(track({ blocked: true })).named('blocked')).toHaveLength(1);
    expect(textOf(draw(track({ recedeIn: 7.4 })).named('recedetime')[0])).toBe('8');
    expect(textOf(draw(track({ recedeIn: 60 })).named('recedetime')[0]) ?? '').toBe('');
    expect(draw(track({ speedLevel: -1 })).named('speed_backwards')).toHaveLength(1);
  });

  it('has two tracks in a race, the player’s on top, each filled as far as its own cart', () => {
    const race = withMatch(s, { payloads: [{ ...cart, team: 2, progress: 0.8 }, { ...cart, team: 3, progress: 0.4 }] });
    const bars = draw(race).named('progressbar', 'objectivestatusescort')
      .filter((n) => n.id.endsWith('#ProgressBar'))
      .sort((a, b) => a.rect.y - b.rect.y);
    expect(bars).toHaveLength(2);
    const fills = draw(race)
      .shown.filter((n) => /#ProgressBar\/\d+$/.test(n.id))
      .sort((a, b) => a.rect.y - b.rect.y)
      .map((n) => n.ops.find((o): o is ImageOp => o.t === 'image')!);
    expect(files(fills)).toEqual(['cart_track_blue_opaque', 'cart_track_red_opaque']);
    expect(fills.map((f) => Math.round((f.rect.w / bars[0].rect.w) * 10))).toEqual([4, 8]);
    // Nothing but the line itself: the builder's own bar stays empty.
    expect(bars.flatMap((b) => b.ops).filter((o) => o.t !== 'rect' || o.rect.w > 0)).toEqual([]);
  });

  it('gives way to the win panel', () => {
    expect(draw(track({}, { win: SCENARIOS.winPanel().match.win })).named('levelbar')).toHaveLength(0);
  });
});

describe('the flags', () => {
  const s = SCENARIOS.engineerCtf();
  const carrying = withMatch(s, { flags: s.match.flags.map((f) => ({ ...f, carriedByLocal: f.team === 3, status: f.team === 3 ? 'stolen' : 'home' })) });

  it('gives way to the one in the player’s hands, and says how many to win', () => {
    const { named } = draw(carrying);
    expect(named('carriedimage')).toHaveLength(1);
    expect(named('blueflag').concat(named('redflag'))).toHaveLength(0);
    expect(draw(withMatch(s, { flagCapLimit: 0 })).named('playingto')).toHaveLength(0);
    expect(named('playingto')).toHaveLength(1);
    const pair = (state: HudState) => ({ state, test: toTestState(state) });
    expect(hudAnimEvents(pair(s), pair(carrying))).toContain('FlagOutline');
    expect(hudAnimEvents(pair(carrying), pair(s))).toContain('FlagOutline');
  });
});

describe('the win panel', () => {
  const s = SCENARIOS.winPanel();
  const win = (over: Partial<HudWinPanel>, match: Partial<HudMatch> = {}) => draw(withMatch(s, { ...match, win: { ...s.match.win!, since: 5, ...over } }));
  const say = (d: ReturnType<typeof draw>, name: string) => textOf(d.named(name, 'winpanel')[0]) ?? '';

  it('says who won, how, and who made the last capture', () => {
    const blue = win({ team: 3, reason: 1, cappers: ['Ann', 'Bob'] });
    expect([say(blue, 'winningteamlabel'), say(blue, 'winreasonlabel'), say(blue, 'detailslabel')]).toEqual([
      'BLU TEAM WINS!',
      'BLU captured all control points',
      'Winning capture: Ann, Bob',
    ]);
    expect(say(win({ team: 2, reason: 3 }, { flagCapLimit: 3 }), 'winreasonlabel')).toBe('RED captured the enemy intelligence 3 times');
    const none = win({ team: 0, reason: 5 });
    expect([say(none, 'winningteamlabel'), say(none, 'winreasonlabel')]).toEqual(['STALEMATE!', "You're all losers"]);
  });

  it('keeps the scores back when only a part of the map was taken', () => {
    const part = win({ team: 3, reason: 1, roundComplete: false, roundsRemaining: 2 });
    expect(say(part, 'advancingteamlabel')).toBe('BLU TEAM SEIZES AREA');
    expect(say(part, 'detailslabel')).toBe('2 more areas to win');
    expect(part.named('teamscorespanel')).toHaveLength(0);
  });

  it('has a row for each of the best players and none for the rest', () => {
    const top = s.match.win!.top.slice(0, 2);
    const d = win({ top });
    expect([1, 2, 3].map((i) => say(d, `player${i}name`))).toEqual([top[0].name, top[1].name, '']);
    expect(d.named('player3score')).toHaveLength(0);
  });
});

describe('notices', () => {
  const s = SCENARIOS.soldierCp();

  it('tells the team its goal when the round starts, for fifteen seconds', () => {
    const goals = { red: '#TF_Goal', blue: '', redRole: 2, blueRole: 1 };
    const start = withMatch(s, { goals });
    const d = draw([s, start]);
    expect(textOf(d.named('goallabel')[0])).toBe('Take the point');
    expect(imageOf(d.named('goalimage')[0])).toContain('hud_icon_attack');
    expect(draw([s, start, later(start, 16)]).named('goallabel')).toHaveLength(0);
  });

  it('announces sudden death', () => {
    const sudden = later(s, 1, { roundState: 'stalemate' });
    expect(textOf(draw([s, sudden]).named('stalematelabel')[0])).toBe('SUDDEN DEATH!');
    // Joining into it is not its start.
    expect(draw(sudden).named('stalematelabel')).toHaveLength(0);
  });

  it('counts who is left in Arena and the last five seconds before the point opens', () => {
    const arena = (over: Partial<HudMatch>) => draw(withMatch(s, { mode: 'arena', roundState: 'stalemate', ...over }));
    const alive = (team: number) => String(s.scoreboard.filter((r) => r.team === team && !r.dead).length);
    const texts = arena({}).shown.filter((n) => n.file.includes('hudarenaplayercount')).map(textOf);
    expect(texts).toEqual(expect.arrayContaining([alive(2), alive(3)]));
    const cap = (left: number) => arena({ arenaCapIn: left }).shown.filter((n) => n.file.includes('hudarenacappointcountdown')).map(textOf);
    expect(cap(4.2)).toContain('5');
    expect(cap(20)).toEqual([]);
  });
});

describe('Mann vs. Machine', () => {
  const base = withMatch(SCENARIOS.soldierCp(), { controlPoints: [], timer: null });
  const enemies: HudMvmEnemy[] = [
    { icon: 'heavy', count: 2, kind: 'miniboss' },
    { icon: 'scout', count: 9, kind: 'normal' },
    { icon: 'spy', count: 3, kind: 'normal' },
    { icon: 'pyro', count: 5, kind: 'support', limited: true, active: true },
    { icon: 'medic', count: 5, kind: 'support' },
    { icon: 'engineer', count: 1, kind: 'mission' },
    { icon: 'sentry_buster', count: 0, kind: 'mission' },
  ];
  const at = (mvm: Partial<HudMvm>, more: Partial<HudState> = {}): HudState => ({
    ...base,
    ...more,
    mvm: { ...new MvmTest(0).update(1, 0), phase: 'wave', summary: null, enemies, ...mvm },
  });
  const wave = (d: ReturnType<typeof draw>) => ({
    icons: d.named('enemycountimage', 'enemycountpanel').map((n) => imageOf(n)?.split('leaderboard_class_').at(-1)),
    counts: d.named('enemycount', 'enemycountpanel').map((n) => textOf(n)).filter(Boolean),
    label: d.named('supportlabel').length > 0,
    tall: d.named('background', 'wavestatuspanel')[0].rect.h,
  });

  it('lists the wave between waves and keeps up only what to look out for while it runs', () => {
    const setup = wave(draw(at({ phase: 'setup' })));
    expect(new Set(setup.icons)).toEqual(new Set(['heavy', 'scout', 'spy', 'pyro', 'medic', 'engineer']));
    expect(setup.counts.toSorted()).toEqual(['2', '3', '9']);
    expect(setup.label).toBe(true);

    const running = wave(draw(at({})));
    expect(new Set(running.icons)).toEqual(new Set(['spy', 'pyro', 'engineer']));
    expect(running).toMatchObject({ counts: [], label: false });
    // 65, 53 and 35 units at 1.5 pixels each.
    const quiet = wave(draw(at({ enemies: enemies.slice(0, 2) })));
    expect(quiet.icons).toEqual([]);
    expect([setup.tall, running.tall, quiet.tall].map((h) => Math.round(h / 1.5))).toEqual([65, 53, 35]);
  });

  it('shows one icon for machines of a kind', () => {
    const twice = [...enemies, { icon: 'engineer', count: 1, kind: 'mission' as const }];
    expect(wave(draw(at({ enemies: twice }))).icons.filter((i) => i === 'engineer')).toHaveLength(1);
  });

  it('flashes the icons to look out for, and holds them red in Still', () => {
    const colours = (still: boolean) =>
      new Set(
        [0.1, 0.3].map((now) => {
          const d = draw(at({ enemies: [{ icon: 'spy', count: 2, kind: 'mission' }] }, { now }), { still });
          return JSON.stringify(d.named('enemycountimagebg')[0].ops);
        }),
      ).size;
    expect(colours(false)).toBe(2);
    expect(colours(true)).toBe(1);
  });

  it('fills the bomb’s upgrade bar and lights the stages it reached', () => {
    const track = (bombLevel: number, bombUpgrade: number) => {
      const d = draw(at({ bombLevel, bombUpgrade }));
      return {
        fill: Math.round((d.named('fillcontainer', 'mvmbombcarrier')[0]?.rect.w ?? 0) / 1.5),
        lit: [1, 2, 3].filter((n) => d.named(`upgradelevel${n}`).some((p) => !imageOf(p)?.endsWith('_disabled'))),
        boss: d.named('upgradelevelboss').length,
      };
    };
    expect(track(0, 0.5)).toEqual({ fill: 30, lit: [], boss: 0 });
    expect(track(2, 0)).toEqual({ fill: 60, lit: [1, 2], boss: 0 });
    expect(track(4, 0)).toEqual({ fill: 120, lit: [], boss: 1 });
    expect(draw(at({ phase: 'setup', bombLevel: 2 })).named('fillcontainer', 'mvmbombcarrier')).toHaveLength(0);
  });

  it('counts the wave’s credits in turn, then rates them, and goes after 16 seconds', () => {
    const card = (age: number) => {
      const summary = { wave: 1, collected: 400, missed: 100, bonus: 100, age };
      return draw(at({ phase: 'complete', summary })).texts('wavecompletesummarypanel');
    };
    expect(card(1)).toContain('200');
    expect(card(1)).not.toContain('100');
    expect(card(2.5)).toEqual(expect.arrayContaining(['400', '50']));
    expect(card(2.5)).not.toContain('Credit Rating');
    expect(card(3.2)).toContain('Credit Rating');
    expect(card(3.2)).not.toContain('B');
    expect(card(4)).toContain('B');
    expect(card(16)).toEqual([]);
  });

  it('runs the credits up a hundred, ten and one at a time, also while dead', () => {
    const states = (n: number, more: Partial<HudState> = {}) =>
      Array.from({ length: n + 1 }, (_, i) => at({ credits: 235 }, { ...more, now: 100 + i * 0.0501 }));
    const shown = (list: HudState[]) => textOf(draw(list).named('currency', 'hudcurrencyaccount')[0]);
    expect(shown(states(2))).toBe('$200');
    expect(shown(states(4))).toBe('$220');
    expect(shown(states(40, { local: { ...base.local!, alive: false } }))).toBe('$235');
  });

  it('sends the warning light up when Spies come in, except in Still', () => {
    const light = (spiesAge: number | null, still = false) => draw(at({ spiesAge }), { still }).images('WarningSwoop')[0]?.rect.y;
    expect(light(0.1)).toBeGreaterThan(light(0.2)!);
    expect(light(0.4)).toBeUndefined();
    expect(light(null)).toBeUndefined();
    expect(light(0.1, true)).toBeUndefined();
  });

  it('hangs under the spectator bar and leaves the freeze cam alone', () => {
    const local = { ...base.local!, alive: false };
    const top = (more: Partial<HudState>) => draw(at({}, more)).named('wavestatuspanel')[0]?.rect.y;
    expect(top({ local, freezecam: null })! - top({})!).toBe(84 * 1.5);
    expect(top({ local, freezecam: {} as HudState['freezecam'] })).toBeUndefined();
  });
});

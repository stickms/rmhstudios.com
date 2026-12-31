/** The HUD's own files in the game: which panels show, what the code sets and paints, and what has no file at all. */
import { toTestState, liveVars } from '@/lib/tf2-game/client/custom-hud/adapter';
import {
  ALL_INGAME_FILES,
  bindingsFor,
  EMBEDDED_INGAME_FILES,
  inGameFiles,
} from '@/lib/tf2-game/client/custom-hud/bindings';
import { NO_TIMES, NO_UI, type ElementEnv, type HudUi } from '@/lib/tf2-game/client/custom-hud/elements';
import { hudAnimEvents, hudAnimStops } from '@/lib/tf2-game/client/custom-hud/events';
import { CHAT_SCHEME_FILE, hudElements } from '@/lib/tf2-game/client/custom-hud/hud-elements';
import { MOD_TEXTURES_FILE, modTextures } from '@/lib/tf2-game/client/custom-hud/mod-textures';
import { HudMoments } from '@/lib/tf2-game/client/custom-hud/moments';
import { roundElements } from '@/lib/tf2-game/client/custom-hud/round';
import { InGameScene } from '@/lib/tf2-game/client/custom-hud/scene';
import type { HudMvm, HudState, HudTarget } from '@/lib/tf2-game/client/hud-state';
import { EMPTY_SNAPSHOT } from '@/lib/tf2-hud/anim/style';
import { HUD_LAYOUT_FILE } from '@/lib/tf2-hud/scene/build';
import { PC_ENV } from '@/lib/tf2-hud/scheme/cond';
import { parseScheme } from '@/lib/tf2-hud/scheme/scheme';
import type { Case } from '../../../../scripts/web-rs/compare';
import { dice, type Dice } from './dice';
import { base, holed, plain, reader, scheme, screen, type Files } from './files';
import { states } from './state';

export const KEPT = 5;

const chatScheme = parseScheme(base(CHAT_SCHEME_FILE) ?? '', PC_ENV);
const ICONS = modTextures(base(MOD_TEXTURES_FILE));
const FILES = [...ALL_INGAME_FILES, ...EMBEDDED_INGAME_FILES].filter((path) => base(path) !== undefined);
const WORDS: Record<string, string> = {
  tf_playerid_healtarget: 'Healing > ',
  tip_4_count: '3',
  tip_4_1: 'Press %+attack% or %reload%',
  tip_4_2: 'Tip é 100%',
  tip_4_3: '%nope% %a',
  voice: 'Voice é',
  tf_chat_team: '\u0001[T] \u0003%s1\u0001: %s2',
  voice_menu_medic: 'MEDIC!',
  tf_pve_wavecount: 'Wave %wave% %s1',
};
const KEYS: Record<string, string> = {
  attack: 'MOUSE1',
  jump: 'SPACE',
  changeclass: ',',
  lastinv: 'q',
};

/** What the painter would say of a text. */
const width = (text: string, f: { px: number; outline: boolean }): number => {
  let w = 0;
  for (const c of text) w += Math.round((f.px * ((c.codePointAt(0)! % 7) + 3)) / 12) + (f.outline ? 2 : 0);
  return w;
};
export const measure = (text: string, font: string | undefined): number => [...text].length * 4.5 + (font?.length ?? 1);
/** Some of the pictures are there. */
const picture = (path: string) => {
  let h = 0;
  for (const c of path) h = (h * 31 + c.codePointAt(0)!) % 9973;
  return h % 4 ? { width: 256, height: 128 } : undefined;
};

const maybe = <T>(d: Dice, p: number, value: () => T): T | undefined => (d.chance(p) ? value() : undefined);

function mvm(d: Dice): HudMvm {
  const robot = () => ({
    icon: d.pick(['scout', 'spy', 'sentry_buster', 'heavy_giant', 'engineer', 'teleporter']),
    count: d.upTo(20),
    kind: d.pick(['normal', 'miniboss', 'support', 'mission'] as const),
    ...(d.chance(0.3) ? { crit: true } : {}),
    ...(d.chance(0.5) ? { limited: true, active: d.chance(0.5) } : {}),
  });
  return {
    phase: d.pick(['setup', 'wave', 'wave', 'tank', 'complete']),
    wave: 2,
    waves: 6,
    enemies: Array.from({ length: d.upTo(9) }, robot),
    remaining: d.upTo(50),
    total: d.pick([0, 50]),
    credits: d.pick([0, 400, 1234]),
    worldCredits: d.pick([0, 55]),
    startsIn: null,
    bosses: Array.from({ length: d.upTo(3) }, () => ({
      icon: 'tank',
      health: d.next(),
    })),
    ...(d.chance(0.6)
      ? {
          bombBearing: d.upTo(360) - 180,
          bombCarried: d.chance(0.6),
          bombAlarm: d.chance(0.5),
          bombLevel: d.upTo(5),
          bombUpgrade: d.next(),
          missed: d.pick([0, 60]),
          spiesAge: d.pick([null, 0.1, 2]),
        }
      : {}),
    summary:
      maybe(d, 0.5, () => ({
        collected: d.pick([0, 700]),
        missed: d.pick([0, 100, 500]),
        bonus: d.pick([0, 100]),
        age: d.next() * 18,
      })) ?? null,
  };
}
const target = (d: Dice): HudTarget => ({
  id: 3,
  name: d.pick(['Someone', 'é']),
  team: d.pick([2, 3]),
  cls: d.upTo(10),
  health: d.pick([0, 40, 125, 180]),
  maxHealth: 125,
  uber: d.pick([null, null, 0.456]),
  ...(d.chance(0.3) ? { maxBuffed: 200 } : {}),
  ...(d.chance(0.3) ? { disguisedAs: { cls: d.upTo(11), enemy: d.chance(0.5) } } : {}),
  ...(d.chance(0.35)
    ? {
        object: {
          kind: d.pick(['sentry', 'dispenser', 'entrance', 'exit']),
          level: d.upTo(3) + 1,
          upgradeMetal: 25,
          upgradeMetalRequired: 200,
        },
      }
    : {}),
  ...(d.chance(0.4) ? { heals: d.pick(['target', 'healer']) } : {}),
  ...(d.chance(0.6) ? { head: d.pick([null, { x: 0.31, y: 0.4 }]) } : {}),
});

/** What the adapter does not say, and other parts of the page do. */
export function more(d: Dice, state: HudState): HudState {
  const { local, now } = state;
  // A map numbers each of its points once.
  const seen = new Set<number>();
  state.match.controlPoints = state.match.controlPoints.filter((p) => !seen.has(p.index) && seen.add(p.index));
  if (d.chance(0.25)) state.mvm = mvm(d);
  if (d.chance(0.4)) state.target = target(d);
  if (d.chance(0.25)) state.target2 = target(d);
  if (d.chance(0.3))
    state.callers = Array.from({ length: d.upTo(3) }, (_, id) => ({
      id,
      screen: d.pick([null, { x: d.next(), y: d.next() }]),
      angle: d.upTo(360) - 180,
      scale: 0.5 + d.next() / 2,
      hurt: d.next(),
      burning: d.chance(0.3),
      bleeding: d.chance(0.3),
    }));
  for (const n of state.damageNumbers) if (d.chance(0.7)) n.screen = { x: d.next(), y: d.next() };
  for (const h of state.hurts ?? []) h.angle = d.upTo(360) - 180 + 0.4;
  if (d.chance(0.2)) state.metalDeltas = [{ id: 900, at: now - d.next() * 2, amount: d.pick([-25, 40]) }];
  if (local) {
    if (d.chance(0.3))
      state.weaponSelection = {
        selected: d.upTo(4),
        demo: d.chance(0.2),
        weapons: local.slots,
      };
    if (d.chance(0.4)) local.conditions.invis = d.next();
    local.meters.resistType = d.upTo(3);
    if (d.chance(0.1)) local.meters.items.push({ kind: 'rocketpack', label: '#x', value: 0.7 });
  }
  for (const row of state.scoreboard) if (d.chance(0.05)) delete row.health;
  return state;
}

function* steps(d: Dice, all: HudState[]) {
  let ui: HudUi = NO_UI;
  let uiAt = NO_TIMES;
  for (const state of all) {
    more(d, state);
    const was = ui;
    ui = {
      scores: d.chance(0.05),
      chat: d.pick([null, null, was.chat, 'all']),
      menu: d.pick([
        null,
        was.menu,
        [
          { token: 'Voice_Menu_Medic', text: 'Medic' },
          { token: 'x', text: 'Thanks' },
          { token: 'Cancel', text: 'Cancel' },
        ],
      ]),
      pda: d.chance(0.3)
        ? {
            kind: d.pick(['build', 'destroy', 'disguise']),
            team: d.pick([2, 3]),
          }
        : null,
      view: {
        crosshair: d.pick([
          null,
          {
            style: d.pick(['default', 'crosshair3', 'dot']),
            color: d.pick(['rgb(200 10 20)', '#fff']),
            scale: d.pick([0.1, 1, 1.7]),
          },
        ]),
        damageNumbers: d.chance(0.8),
      },
    };
    const at = { ...uiAt };
    if (!was.chat !== !ui.chat) at[ui.chat ? 'chatOpened' : 'chatClosed'] = state.now;
    if (was.menu && !ui.menu) {
      at.menuClosed = state.now;
      at.lastMenu = was.menu;
    }
    uiAt = at;
    yield { state, ui, uiAt };
  }
}

function hud(d: Dice, few: boolean): Case {
  const files: Files = {};
  if (!few && d.chance(0.35))
    for (let i = d.upTo(4); i >= 0; i--) {
      const path = d.pick([...FILES, HUD_LAYOUT_FILE, CHAT_SCHEME_FILE]);
      files[path] = d.chance(0.2) ? null : holed(d, base(path) ?? '');
    }
  if (files[HUD_LAYOUT_FILE] === null) delete files[HUD_LAYOUT_FILE];
  delete files[CHAT_SCHEME_FILE];
  const source = {
    readText: reader(files),
    scheme,
    env: PC_ENV,
    minmode: d.chance(0.15),
    strings: new Map(Object.entries(WORDS)),
  };
  const size = screen(d);
  const still = d.chance(0.15);
  const keys = d.chance(0.8) ? new Map(Object.entries(KEYS)) : null;
  const reserve = d.chance(0.3)
    ? [
        { x: size.w - 200, y: size.h - 190, w: 90, h: 90 },
        { x: size.w - 300, y: size.h - 90, w: 80, h: 80 },
      ]
    : null;
  const moments = new HudMoments();
  const stage = new InGameScene(source);
  const [ask, got]: unknown[][] = [[], []];
  let prev: { state: HudState; test: ReturnType<typeof toTestState> } | null = null;
  for (const { state, ui, uiAt } of steps(d, states(d, few).slice(0, few ? 1 : 5))) {
    const { pda } = ui;
    moments.observe(state);
    const test = toTestState(state);
    const events = [hudAnimStops(prev, { state }), hudAnimEvents(prev, { state, test })];
    prev = { state, test };
    const env: ElementEnv = {
      state,
      ui: { ...ui, keys },
      uiAt,
      source,
      chatScheme,
      icons: ICONS,
      screen: size,
      textWidth: width,
      images: { get: picture } as never,
      anim: EMPTY_SNAPSHOT,
      still,
    };
    const bindings = bindingsFor(state, test, source.strings, {
      source,
      measure,
      screen: size,
      still,
      moments,
      keys,
      pda,
    });
    const list = ui.scores
      ? []
      : inGameFiles(state, test, {
          buildings: true,
          spectator: true,
          moments,
          pda,
        });
    const vars = liveVars(state, test);
    const { scene } = stage.build({
      files: list,
      elements: ui.scores ? [] : [...roundElements(env, moments), ...hudElements(env)],
      test,
      vars,
      bindings,
      screen: size,
      reserve,
    });
    ask.push(JSON.parse(JSON.stringify({ state, ui })));
    got.push({
      files: list,
      events,
      scene: { ...plain(scene), images: [...scene.images].sort() },
      vars: Object.fromEntries(vars),
    });
  }
  return {
    ask: {
      files,
      minmode: source.minmode,
      screen: size,
      still,
      keys: keys && KEYS,
      reserve,
      words: WORDS,
      steps: ask,
    },
    got,
  };
}

export function* cases(count: number): Generator<Case> {
  for (let i = 0; i < count; i++) yield hud(dice(i * 8887 + 21), count === KEPT);
}

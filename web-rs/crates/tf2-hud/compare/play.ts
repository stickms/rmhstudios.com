/** Playing with a HUD: keys, time, buttons, the events they start, and what is wrong with a HUD's files. */
import { DEFAULT_TEST_STATE, TF2_CLASSES, type TestState } from '@/lib/tf2-hud/fixtures';
import { EVENTS, SITUATIONS, WEAPONS, currentWeapon, weaponsFor } from '@/lib/tf2-hud/game-state';
import { parseKv } from '@/lib/tf2-hud/kv/parse';
import { kvWalk } from '@/lib/tf2-hud/kv/query';
import { PAGES } from '@/lib/tf2-hud/pages';
import { lowAmmo } from '@/lib/tf2-hud/play/ammo';
import { animationEvents } from '@/lib/tf2-hud/play/anim-events';
import { interpretCommand } from '@/lib/tf2-hud/play/commands';
import { clearPlayTimers, playKey, runAction } from '@/lib/tf2-hud/play/run';
import { press, tick } from '@/lib/tf2-hud/play/sim';
import { COND_ENVS, type CondEnvName } from '@/lib/tf2-hud/scheme/cond';
import { parseScheme } from '@/lib/tf2-hud/scheme/scheme';
import { useEditor } from '@/lib/tf2-hud/store';
import { countBySeverity, validateFiles } from '@/lib/tf2-hud/validate';
import type { Case } from '../../../../scripts/web-rs/compare';
import { FILES, PANELS, base, dice } from './base';

export const KEPT = 170;

type Dice = ReturnType<typeof dice>;

/** Every `command` of the game's own files. */
const COMMANDS = [
  ...new Set(
    PANELS.flatMap((path) => {
      const found: string[] = [];
      kvWalk(parseKv(base(path)!), (node) => {
        if (/command/i.test(node.key.text) && node.value) found.push(node.value.text);
      });
      return found;
    }),
  ),
].sort();
const MORE = [
  'jointeam red',
  ' JoinTeam  BLUE ',
  'jointeam',
  'engine',
  'engine  close',
  'enginex close',
  'select 1',
  'select  +7.0',
];
MORE.push(
  'select',
  'select 0',
  'select 10',
  'select 2.5',
  'select x',
  'Ok',
  '',
  '  ',
  '\tENGINE\tselect 09\n',
  'é',
  'constructor',
  'select toString',
);

const KEYS = [
  '1',
  '2',
  '3',
  '4',
  'f',
  'F',
  'fire',
  'f',
  'r',
  'R',
  'h',
  'h',
  'H',
  'j',
  'K',
  'n',
  't',
  'A',
  'x',
  '',
  'Enter',
];

function state(d: Dice): TestState {
  const playerClass = d.pick(TF2_CLASSES);
  const maxHealth = d.pick([125, 150, 200, 300]);
  const out: TestState = {
    ...DEFAULT_TEST_STATE,
    playerClass,
    maxHealth,
    health: d.pick([0, 10, 61, 74, maxHealth, maxHealth + 40, d.upTo(400)]),
    ammoClip: d.pick([0, 1, 4, 6, d.upTo(50)]),
    ammoReserve: d.pick([0, 1, 13, 32, d.upTo(220)]),
    charge: d.pick([0, 85, 99, 100, d.upTo(800) / 8]),
    meter: d.pick([0, 5, 70, 97, 100]),
    roundSeconds: d.pick([0, 0.5, 7, 272]),
    weapon:
      d.next() < 0.5 ? 'auto' : d.pick([...(weaponsFor(playerClass) ?? []), ...WEAPONS, { id: '' }, { id: 'none' }]).id,
    events: [...EVENTS, ...SITUATIONS].map((e) => e.id).filter(() => d.next() < 0.1),
  };
  if (d.next() < 0.2) out.maxClip = d.pick([0, 4, 25]);
  if (d.next() < 0.2) out.maxReserve = d.pick([0, 20, 75]);
  return out;
}

/** The editor's own timers, on a clock that is set by hand. */
let clock = 0;
let nextTimer = 1;
const timers = new Map<number, { at: number; run: () => void }>();
const later = { setTimeout: globalThis.setTimeout, clearTimeout: globalThis.clearTimeout };
const fake = {
  setTimeout: (run: () => void, ms: number) => {
    timers.set(nextTimer, { at: clock + ms, run });
    return nextTimer++;
  },
  clearTimeout: (id: number) => void timers.delete(id),
};
function until(now: number) {
  clock = now;
  for (const [id, timer] of timers) {
    if (timer.at > now) continue;
    timers.delete(id);
    timer.run();
  }
}

/** Keys, clicks and time, on the editor's own store. */
function tour(d: Dice): Case {
  const start = state(d);
  const page = d.next() < 0.5 ? 'gameplay' : d.pick(PAGES).id;
  Object.assign(globalThis, fake);
  clock = 0;
  useEditor.setState({ test: start, pageId: page, playStack: [] });
  const acts: unknown[][] = [];
  const got: unknown[] = [];
  let before: TestState | null = null;
  for (let n = 3 + d.upTo(16); n > 0; n--) {
    const roll = d.next();
    let said: unknown;
    if (roll < 0.55) {
      const key = d.pick(KEYS);
      acts.push(['key', key]);
      said = playKey(key);
    } else if (roll < 0.7) {
      const seconds = d.pick([1, 1, 0.5, 4, 40.25]);
      acts.push(['tick', seconds]);
      const patch = tick(useEditor.getState().test, seconds);
      if (patch) useEditor.getState().setTest(patch);
      said = patch !== null;
    } else if (roll < 0.8) {
      const now = clock + d.pick([16, 500, 1500, 3000]);
      acts.push(['time', now]);
      until(now);
    } else {
      const command = d.pick([
        ...MORE,
        'openloadout',
        'back',
        'close',
        'changeteam',
        'select 5',
        'intro',
        d.pick(COMMANDS),
      ]);
      acts.push(['run', command]);
      said = runAction(interpretCommand(command));
    }
    const s = useEditor.getState();
    got.push([
      said ?? null,
      s.test,
      s.pageId,
      s.playStack,
      animationEvents(before, s.test),
      lowAmmo(s.test),
      currentWeapon(s.test)?.id ?? null,
    ]);
    before = s.test;
  }
  clearPlayTimers();
  Object.assign(globalThis, later);
  return { ask: { state: start, page, acts }, got };
}

const PIECES = [
  'font "Nope"',
  'font Default',
  'Font_2 "x"',
  'myFont "HudFontSmall"',
  'fontsize 4',
  'fgcolor "NoSuch"',
  'fgcolor_override "TanLight"',
  'someColour "1 2 3"',
  'color_Override ""',
  'colors "x"',
  'fgcolour_x y',
  'border NoBorder9',
  'border_default "MainMenuButtonDefault"',
  'borders x',
  'image "../hud/health_bg"',
  'Icon "nothing/here"',
  'image_default ""',
  'fg_image "a\\b.vtf"',
  'font "Nope" [$X360]',
  'image "é/ü"',
  'x { font "No" }',
  '}',
  '{',
  '"open',
  'alone',
];
const PATHS = [
  'resource/ui/x.res',
  'Resource/UI/X.res',
  'other/x.res',
  'x.res',
  'scripts/x.res',
  'scripts/x.txt',
  'scripts/hudanimations_tf.txt',
  'scripts/HudAnimations_Manifest.txt',
  'resource/clientscheme.res',
];
PATHS.push(
  'resource/xscheme.res',
  'info.vdf',
  'materials/a.png',
  'materials/A.vtf',
  'materials/a.vmt',
  'sound/a.wav',
  'resource/a.ttf',
  '.res',
  'a.b/res',
);
const SIZES = [0, 100, 4194304, 4194305, 8493466, 8650752, 9000000, 6400000, 123456789];
const SMALL = PANELS.filter((path) => base(path)!.length < 1500);

function check(d: Dice, i: number): Case {
  const own: Record<string, string> = {};
  const scope: string[] = [];
  for (let n = 1 + d.upTo(4); n > 0; n--) {
    if (d.next() < 0.4) scope.push(d.pick(i % 4 ? SMALL : FILES));
    else {
      const path = d.pick(PATHS);
      scope.push(path);
      if (d.next() < 0.9) {
        const bases = Array.from(
          { length: d.upTo(3) },
          () =>
            `#${d.pick(['base', 'BASE', 'include'])} "${d.pick(['nope.res', 'hudplayerhealth.res', 'resource/ui/hudammoweapons.res', '..\\x.res', ''])}"`,
        );
        const body = Array.from({ length: d.upTo(8) }, () => d.pick(PIECES)).join('\n\t');
        own[path] = `${bases.join('\n')}\n"A" { "B" {\n\t${body}\n} }`;
      }
    }
  }
  const env = d.pick(Object.keys(COND_ENVS) as CondEnvName[]);
  const sizes = Object.fromEntries(scope.filter(() => d.next() < 0.5).map((path) => [path, d.pick(SIZES)]));
  const readText = (path: string) => own[path] ?? (FILES.includes(path) ? base(path) : undefined);
  const issues = validateFiles({
    scope,
    readText,
    size: (path) => sizes[path],
    exists: (path) => path in own || FILES.includes(path),
    scheme: parseScheme(base('resource/clientscheme.res')!, COND_ENVS[env]),
    env: COND_ENVS[env],
  });
  const at = (path: string, offset?: number) =>
    offset === undefined ? null : Buffer.byteLength(readText(path)!.slice(0, offset));
  return {
    ask: { scope, own, env, sizes },
    got: [
      issues.map((one) => [
        one.severity,
        one.code,
        one.path,
        one.message,
        one.line ? [one.line, one.column] : null,
        at(one.path, one.offset),
      ]),
      Object.values(countBySeverity(issues)),
    ],
  };
}

export function* cases(count: number): Generator<Case> {
  // All of them in one question, so that the kept ones have every command there is.
  yield { ask: { commands: [...COMMANDS, ...MORE] }, got: [...COMMANDS, ...MORE].map((raw) => interpretCommand(raw)) };
  for (let i = 1; i < count; i++) {
    const d = dice(i * 4001 + 3);
    if (i % 3 === 0) yield check(d, i);
    else if (i % 3 === 1) yield tour(d);
    else {
      const s = state(d);
      const key = d.pick(KEYS);
      const pressed = press(s, key);
      yield {
        ask: { state: s, press: key },
        got: pressed && [{ ...s, ...pressed.patch }, pressed.pulse ? [pressed.pulse.event, pressed.pulse.ms] : null],
      };
    }
  }
}

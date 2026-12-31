/** The menus that a HUD draws, and which HUD that is. */
import {
  buildMenu,
  classPortraitFor,
  mapDisplayName,
  menuAction,
  MENU_FILES,
  MVM_SCOREBOARD_FILE,
  readMenuText,
  teamMenuHotkeys,
  type MenuAction,
} from '@/lib/tf2-game/client/custom-hud/menus';
import { buildMvmScoreboard } from '@/lib/tf2-game/client/custom-hud/mvm-scoreboard';
import { LiveOverlay } from '@/lib/tf2-game/client/custom-hud/live-overlay';
import {
  parseHudLink,
  parseSelection,
  saveSelection,
  selectionKey,
  testInGameUrl,
} from '@/lib/tf2-game/client/custom-hud/selection';
import { PC_ENV } from '@/lib/tf2-hud/scheme/cond';
import type { Case } from '../../../../scripts/web-rs/compare';
import { dice, type Dice } from './dice';
import { base, holed, plain, reader, scheme, screen, type Files } from './files';
import { more } from './panels';
import { states } from './state';

export const KEPT = 12;

const WORDS: Record<string, string> = {
  classtips_1_count: '3',
  classtips_1_1: 'Jump é',
  classtips_1_1_icon: '/hud/x.vmt',
  classtips_1_2: '',
  classtips_1_3: 'Run',
  classtips_6_count: '1',
  classtips_6_1: 'Eat',
  scoreboard_server: 'S: %s1',
  scoreboard_timeleftnew: '%s1h %s2 %s3',
};
const COMMANDS = [
  'jointeam blue',
  'JoinTeam SPECTATE',
  'jointeam',
  'engine  jointeam auto',
  'select 4',
  'select 12',
  'select 0',
  'select x',
  'joinclass heavyweapons',
  'join_class random',
  'joinclass nobody',
  'openloadout',
  'Close',
  'cancelmenu',
  'engine',
  '',
  'select 1.5',
  'joinclass spy',
];
const LINKS = [
  'default',
  ' draft:abc_1 ',
  'cloud:',
  'share:a b',
  'x:1',
  ':a',
  'https://x.y/tf2/hud-editor/s/Tok-en?x',
  'https://x.y/tf2/hud-editor/s/a.b/tf2/hud-editor/s/ok/',
  '/tf2/hud-editor/h/slug-1#a',
  'https://x/tf2/play?a=1&hud=cloud%3Aabc&b',
  '?hud=%E0',
  '?hud=draft%3a%41',
  '?hud=nope',
  'abcdefghijklmnop',
  'short',
  '',
  'xhud=default',
  `share:${'a'.repeat(129)}`,
];

const say = (a: MenuAction | null) =>
  a && (a.kind === 'team' ? `team ${a.team}` : a.kind === 'class' ? `class ${a.cls}` : a.kind);

function menus(d: Dice): Case {
  const files: Files = {};
  if (d.chance(0.2)) {
    const path = d.pick([...Object.values(MENU_FILES), MVM_SCOREBOARD_FILE]);
    files[path] = d.chance(0.2) ? null : holed(d, base(path) ?? '');
  }
  const source = {
    readText: readMenuText(reader(files)),
    scheme,
    env: PC_ENV,
    minmode: d.chance(0.15),
    strings: new Map(Object.entries(WORDS)),
  };
  const state = more(d, states(d, true)[0]!);
  // As many as a server has.
  if (d.chance(0.4))
    state.scoreboard = Array.from({ length: d.upTo(26) }, (_, id) => ({
      id,
      name: `P${id}`,
      team: d.pick([2, 2, 3, 3, 1]),
      cls: d.upTo(10),
      score: d.upTo(9),
      kills: 1,
      deaths: 2,
      assists: 3,
      ping: d.pick([0, 50, 130, 220, 400]),
      dead: d.chance(0.3),
      bot: d.chance(0.2),
      isLocal: id === 3,
      dominated: d.chance(0.1),
      nemesis: d.chance(0.1),
      dominating: d.pick([0, 0, 3, 20]),
    }));
  state.match.mapTimeLeft = d.pick([null, 0, 59.5, 754, 7322]);
  const size = screen(d);
  const input = {
    state,
    source,
    screen: size,
    hover: d.pick([null, 'teambutton0', 'scout', 'CancelButton', 'heavyweapons']),
    selected: d.pick([null, 'HeavyWeapons', 'random', 'medic']),
    ...(d.chance(0.5) ? { team: d.pick([2, 3]) } : {}),
  };
  const shown = [];
  for (const kind of ['team', 'class', 'scoreboard'] as const) {
    const { team, ...rest } = input;
    const made = buildMenu({
      ...rest,
      ...(kind === 'class' && team ? { team } : {}),
      kind,
    });
    shown.push({
      scene: { ...plain(made.scene), images: [...made.scene.images].sort() },
      targets: made.targets.map((t) => [
        t.id,
        t.name,
        t.rect,
        say(t.action),
        t.hotkey ?? null,
        t.current,
        t.image ?? null,
      ]),
      doors: made.doors ?? [],
      chosen: made.chosen ?? null,
    });
  }
  const mvm = state.mvm ? buildMvmScoreboard({ ...input, team: undefined, kind: 'scoreboard' }).scene : null;
  // TypeScript asks for the picture of the class "undefined" while the player has none. Neither name is a file.
  const got = {
    shown,
    mvm: mvm && { ...plain(mvm), images: [...mvm.images].sort() },
    keys: [...teamMenuHotkeys(source)],
  };
  return {
    ask: {
      menu: JSON.parse(JSON.stringify({ ...input, source: null })),
      files,
      minmode: source.minmode,
      words: WORDS,
    },
    got: JSON.parse(JSON.stringify(got).replaceAll('hud/class_undefined', 'hud/class_')),
  };
}

function little(d: Dice): Case {
  const [command, link, map, path] = [
    d.pick(COMMANDS),
    d.pick(LINKS),
    d.pick(['cp_dustbowl', 'koth_my_map_final1', 'PL_Bad_final', 'x', 'pass_a_b', 'plr_z']),
    d.pick([
      'materials/vgui/class_sel_sm_demo_red',
      'class_sel_sm_random_blu',
      'a/class_sel_sm_engineer_inactive',
      'class_sel_sm_x_red',
      'y',
    ]),
  ];
  const kept = (s: ReturnType<typeof parseSelection>) => {
    let out: string | null = null;
    if (s)
      saveSelection(s, {
        getItem: () => null,
        setItem: (_, value) => (out = value),
        removeItem: () => undefined,
      });
    return s && [selectionKey(s), out, testInGameUrl(s)];
  };
  return {
    ask: { command, link, map, path },
    got: [
      say(menuAction(command)),
      kept(parseSelection(link)),
      kept(parseHudLink(link)),
      mapDisplayName(map),
      classPortraitFor(path, 3) ?? null,
    ],
  };
}

/** A HUD while it is typed, a state after another. */
function typing(d: Dice): Case {
  const good = '"a.res"\n{\n\t"P"\n\t{\n\t\t"wide"\t"10"\n\t}\n}\n';
  const texts = [
    good,
    good.replace('10"', '10'),
    good.replace('10', '20'),
    `${good}}`,
    good.slice(0, d.upTo(good.length)),
    '"',
    '{{{',
    '',
    '"a" [$X',
  ];
  const names = ['resource/ui/a.res', 'resource/ui/B.RES', 'scripts/hudanimations.txt'];
  const first: Record<string, string> = {};
  for (const name of names) if (d.chance(0.6)) first[name] = d.pick(texts);
  const live = new LiveOverlay((path) => first[path]);
  const states: [string, string | null][][] = [];
  const got = [];
  for (let i = 0; i < 8; i++) {
    const files = names
      .filter(() => d.chance(0.8))
      .map((name): [string, string | null] => [name, d.chance(0.1) ? null : d.pick(texts)]);
    states.push(files);
    const { overlay, waiting } = live.take(
      new Map(files.map(([name, text]) => [name, text === null ? null : { kind: 'text', text, sha1: text }])),
    );
    got.push([
      Object.fromEntries([...overlay].map(([name, file]) => [name, file?.kind === 'text' ? file.text : null])),
      waiting,
    ]);
  }
  return { ask: { base: first, states }, got };
}

export function* cases(count: number): Generator<Case> {
  for (let i = 0; i < count; i++) {
    const d = dice(i * 7001 + 77);
    yield i % 3 === 0 ? menus(d) : i % 9 === 1 ? typing(d) : little(d);
  }
}

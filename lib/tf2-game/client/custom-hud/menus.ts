/**
 * The menus a custom HUD restyles — the scoreboard (`scoreboard.res`), team
 * select (`teammenu.res`) and class select (`classselection.res`) — and the
 * spectator GUI (`spectator.res`, plus the spectated player's target ID).
 *
 * As in TF2, a HUD that ships its own copy of one of these files gets its
 * menu drawn from it; any other HUD keeps the game's own menus. The panels
 * are built by the HUD editor's scene builder (lib/tf2-hud/scene/build.ts), so
 * positions, sizes, fonts, colours, images and labels are exactly what the
 * editor previews for that file; this module adds what TF2's code adds at run
 * time: the live numbers (`%variables%`), what each panel shows for this
 * player (`gate`), the scoreboard's player rows (`SectionedListPanel` is
 * filled by the game), the hovered button's armed look, and the buttons'
 * commands — returned as hit targets for the accessible layer the UI puts
 * over the canvas.
 *
 * Menus open rarely and briefly, so a menu is rebuilt whenever its inputs
 * change (a few ms for the scoreboard's ~150 panels) rather than cached per
 * panel like the HUD (scene.ts). Pure: tested in custom-hud.test.ts.
 */

import { buildScene, imagePath, parseCached, type SceneContext, type SceneEmbed } from '@/lib/tf2-hud/scene/build';
import type { ImageOp, PanelNode, Scene, TextOp } from '@/lib/tf2-hud/scene/types';
import { activeEntries, propsFromMap, propsOf, type Props } from '@/lib/tf2-hud/kv/props';
import { screenScale, type Rect, type Screen } from '@/lib/tf2-hud/layout/geometry';
import { pickFont, resolveColor, type Rgba } from '@/lib/tf2-hud/scheme/scheme';
import { armedStyle } from '@/lib/tf2-hud/play/style';
import { CLASS_NAMES, TF_TEAM_BLUE, TF_TEAM_RED } from '../../core/constants';
import type { ClassChoice, TeamChoice } from '../../net/events';
import { SCORE_STATS } from '../../net/protocol';
import { findTf2LocalMap } from '../../data/maps';
import type { HudScoreRow, HudState } from '../hud-state';
import { CLASS_ID, teamOf } from './adapter';
import { blockProps } from './block-props';
import type { SceneSource } from './scene';

const ui = (name: string) => `resource/ui/${name}.res`;

export type HudMenuKind = 'scoreboard' | 'team' | 'class';

/** The file each menu is drawn from. */
export const MENU_FILES: Readonly<Record<HudMenuKind, string>> = {
  scoreboard: ui('scoreboard'),
  team: ui('teammenu'),
  class: ui('classselection'),
};

export const SPECTATOR_FILE = ui('spectator');
const TARGET_ID_FILE = ui('targetid');
/**
 * The spectated player's target ID: TF2's `CSpectatorTargetID` loads `TargetID.res` and is placed by its
 * own `hudlayout.res` block. The scene builder places a file by the layout block named like the file, so
 * the target ID is read under that block's name (`readMenuText`).
 */
export const SPECTATOR_TARGET_FILE = ui('cspectatortargetid');

/** Every file the menus read (loaded with the HUD, so a menu opens without a fetch). */
/** What `scoreboard.res` loads into its `MvMScoreboard` panel (mvm-scoreboard.ts). */
export const MVM_SCOREBOARD_FILE = ui('mvmscoreboard');

/** What the class menu loads into its `ClassTipsPanel`: the list, and one of these a tip. */
const TIPS_LIST_FILE = ui('classtipslist');
const TIPS_ITEM_FILE = ui('classtipsitem');

export const MENU_SOURCE_FILES: readonly string[] = [...Object.values(MENU_FILES), MVM_SCOREBOARD_FILE, TIPS_LIST_FILE, TIPS_ITEM_FILE, SPECTATOR_FILE, TARGET_ID_FILE];

/** `readText` with the virtual files the menus use. */
export function readMenuText(readText: (path: string) => string | undefined) {
  return (path: string): string | undefined =>
    path === SPECTATOR_TARGET_FILE ? readText(TARGET_ID_FILE) : readText(path);
}

/* ───────────────────────── strings ───────────────────────── */

/** A `#Token` with `%s1`… filled in, or `fallback` when no localisation defines it. */
export function localize(
  strings: ReadonlyMap<string, string>,
  token: string,
  fallback: string,
  ...args: (string | number)[]
): string {
  let text = strings.get(token.toLowerCase()) ?? fallback;
  args.forEach((a, i) => {
    text = text.split(`%s${i + 1}`).join(String(a));
  });
  return text;
}

/* ───────────────────────── commands ───────────────────────── */

export type MenuAction =
  | {
      kind: 'team';
      team: TeamChoice;
    }
  | {
      kind: 'class';
      cls: ClassChoice;
    }
  | {
      kind: 'close';
    }
  | {
      kind: 'loadout';
      /** The class picked out in the class menu. */
      cls?: ClassChoice;
    };

const CLOSE = new Set(['close', 'cancel', 'vguicancel', 'cancelmenu', 'back']);

/** What a menu button's `command` does in this game; null for commands it has no meaning for. */
export function menuAction(raw: string | undefined): MenuAction | null {
  const [cmd = '', arg = ''] = (raw ?? '')
    .trim()
    .toLowerCase()
    .replace(/^engine\s+/, '')
    .split(/\s+/);
  if (CLOSE.has(cmd))
    return {
      kind: 'close',
    };
  if (cmd === 'jointeam') {
    if (arg === 'blue' || arg === 'red' || arg === 'auto')
      return {
        kind: 'team',
        team: arg,
      };
    if (arg === 'spectate' || arg === 'spectator')
      return {
        kind: 'team',
        team: 'spectator',
      };
    return null;
  }
  // `select N` (the class menu: ETFClass numbers, 12 = random) and `joinclass <name>`.
  if (cmd === 'select') {
    const n = Number(arg);
    if (n === 12)
      return {
        kind: 'class',
        cls: 'random',
      };
    const name = CLASS_NAMES[n];
    return name
      ? {
          kind: 'class',
          cls: name,
        }
      : null;
  }
  if (cmd === 'joinclass' || cmd === 'join_class') {
    const name = arg === 'heavyweapons' ? 'heavy' : arg;
    if (name === 'random' || (CLASS_NAMES as readonly string[]).includes(name))
      return {
        kind: 'class',
        cls: name as ClassChoice,
      };
    return null;
  }
  if (cmd === 'openloadout' || cmd === 'open_charinfo')
    return {
      kind: 'loadout',
    };
  return null;
}

/* ───────────────────────── building ───────────────────────── */

export interface MenuTarget {
  /** The button's panel id in the scene. */
  id: string;
  /** Its block name in the file. */
  name: string;
  rect: Rect;
  action: MenuAction;
  /** The number key that picks it (the menus' 1–9 / 1–4), if any. */
  hotkey?: number;
  /** The team or class the player is on now. */
  current: boolean;
  /** The class menu opens on this one (your own, or the Heavy before you have one). */
  preselected?: boolean;
  /** Its image (to tell when it is missing: the UI then labels the button). */
  image?: string;
}

export interface MenuInput {
  kind: HudMenuKind;
  state: HudState;
  source: SceneSource;
  screen: Screen;
  /** The block name of the button under the pointer / with focus. */
  hover?: string | null;
  /** The class menu's class: the last one pointed at or focused (`CTFClassMenu::SelectClass`). */
  selected?: string | null;
  /** The class menu's team (the player's, or RED before they have one). */
  team?: number;
}

/** A team button's 3D door (`CTFTeamButton`): it opens for the pointer, unless the team cannot be joined. */
export interface MenuDoor {
  button: string;
  /** The model panel's name. */
  model: string;
  shut: boolean;
}

export interface MenuResult {
  scene: Scene;
  targets: MenuTarget[];
  doors?: MenuDoor[];
  /** The class the class menu has picked out. */
  chosen?: ClassChoice;
}

const TEAM_HOTKEY: Readonly<Record<TeamChoice, number>> = {
  blue: 1,
  red: 2,
  auto: 3,
  spectator: 4,
};
/** Class menu keys 1–9 in menu order (scout, soldier, pyro, demoman, heavy, engineer, medic, sniper, spy). */
const CLASS_HOTKEY: Readonly<Record<string, number>> = {
  scout: 1,
  soldier: 2,
  pyro: 3,
  demoman: 4,
  heavy: 5,
  heavyweapons: 5,
  engineer: 6,
  medic: 7,
  sniper: 8,
  spy: 9,
};
/** `class_sel_sm_<name>_*` texture names. */
const CLASS_SEL: Readonly<Record<string, string>> = {
  scout: 'scout',
  soldier: 'soldier',
  pyro: 'pyro',
  demoman: 'demo',
  heavy: 'heavy',
  heavyweapons: 'heavy',
  engineer: 'engineer',
  medic: 'medic',
  sniper: 'sniper',
  spy: 'spy',
  random: 'random',
};
const CLASS_PORTRAIT: Readonly<Record<string, string>> = {
  demoman: 'demo',
  engineer: 'engi',
};

const count = (rows: readonly HudScoreRow[], team: number) => rows.filter((r) => r.team === team).length;

export function baseContext(input: Pick<MenuInput, 'state' | 'source' | 'screen' | 'hover' | 'team'> & { file: string }, vars: Map<string, string>): SceneContext {
  const s = input.source;
  const local = input.state.local;
  const cls = local ? CLASS_ID[local.cls] : undefined;
  const team = input.team ?? local?.team ?? TF_TEAM_RED;
  return {
    readText: readMenuText(s.readText),
    scheme: s.scheme,
    env: s.env,
    screen: input.screen,
    minmode: s.minmode,
    showHidden: false,
    forceShown: new Set(),
    forceHidden: new Set(),
    vars,
    strings: s.strings,
    progress: 0,
    player: {
      playerClass: cls ?? 'scout',
      team: teamOf(team),
    },
    armedId: input.hover ? `${input.file}#${input.hover}` : null,
    styleFor: armedStyle(
      input.hover
        ? {
            file: input.file,
            name: input.hover,
          }
        : null,
    ),
  };
}

/** The buttons of a built menu that do something here. */
function targetsOf(
  scene: Scene,
  file: string,
  text: string,
  source: SceneSource,
  current: (a: MenuAction) => boolean,
): MenuTarget[] {
  const out: MenuTarget[] = [];
  for (const n of scene.nodes) {
    if (!n.shown || n.file !== file || n.isFrame || n.rect.w <= 0 || n.rect.h <= 0) continue;
    if (!/button/i.test(n.control)) continue;
    const key = n.keyPath[n.keyPath.length - 1] ?? n.name;
    const props = blockProps(text, source, key);
    const action = menuAction(props?.get('command'));
    if (!action) continue;
    // An image button's picture is on the `SubImage` panel inside it.
    const picture = scene.nodes.find((c) => c.parentId === n.id && c.name.toLowerCase() === 'subimage');
    const image = [...n.ops, ...(picture?.ops ?? [])].find((o): o is ImageOp => o.t === 'image')?.path;
    out.push({
      id: n.id,
      name: key,
      rect: n.rect,
      action,
      hotkey:
        hotkeyOf(props?.get('labeltext')) ??
        (action.kind === 'team'
          ? TEAM_HOTKEY[action.team]
          : action.kind === 'class'
            ? CLASS_HOTKEY[action.cls]
            : undefined),
      current: current(action),
      image,
    });
  }
  return out;
}

/** A VGUI hotkey marker in a label (`&3`): the number key that presses the button. */
function hotkeyOf(label: string | undefined): number | undefined {
  const m = /&(\d)/.exec(label ?? '');
  return m ? Number(m[1]) : undefined;
}

/**
 * The team menu's number keys as the HUD marks them: VGUI presses the button whose label carries `&N`
 * (TF2's own file puts 1 on Auto-assign, 3 on BLU). Empty when the file marks none (the game's 1–4 stay).
 */
export function teamMenuHotkeys(source: SceneSource): Map<number, TeamChoice> {
  const out = new Map<number, TeamChoice>();
  const text = readMenuText(source.readText)(MENU_FILES.team);
  const top = text === undefined ? undefined : parseCached(text).roots.find((n) => n.children);
  if (!text || !top?.children) return out;
  for (const e of activeEntries(top, source.env)) {
    if (!e.children) continue;
    const props = propsOf(e, {
      env: source.env,
      minmode: source.minmode,
    });
    if (!props.bool('visible', true)) continue;
    const action = menuAction(props.get('command'));
    const key = hotkeyOf(props.get('labeltext'));
    if (action?.kind === 'team' && key !== undefined && !out.has(key)) out.set(key, action.team);
  }
  return out;
}

export function buildMenu(input: MenuInput): MenuResult {
  switch (input.kind) {
    case 'scoreboard':
      return buildScoreboard(input);
    case 'team':
      return buildTeamMenu(input);
    case 'class':
      return buildClassMenu(input);
  }
}

/* ── team menu (CTFTeamMenu) ── */

function buildTeamMenu(input: MenuInput): MenuResult {
  const file = MENU_FILES.team;
  const rows = input.state.scoreboard;
  const vars = new Map([
    ['bluecount', String(count(rows, TF_TEAM_BLUE))],
    ['redcount', String(count(rows, TF_TEAM_RED))],
  ]);
  const now = input.state.local?.team ?? 0;
  const ctx = baseContext({ ...input, file }, vars);
  // Highlander / teams-full notices are switched on by the server's rules, which this game never sets.
  ctx.gate = (f, name) => {
    if (f !== file) return undefined;
    const n = name.toLowerCase();
    if (n.startsWith('highlander') || n.startsWith('teamsfull')) return false;
    // Nothing to go back to before the first pick (CTFTeamMenu::Update).
    if (n === 'cancelbutton') return now !== 0;
    return undefined;
  };
  const scene = buildScene(ctx, [file]);
  const text = ctx.readText(file) ?? '';
  const targets = targetsOf(scene, file, text, input.source, (a) =>
    a.kind === 'team'
      ? (a.team === 'blue' && now === TF_TEAM_BLUE) ||
        (a.team === 'red' && now === TF_TEAM_RED) ||
        (a.team === 'spectator' && now === 1)
      : false,
    // Mann vs. Machine's robots have the BLU door to themselves; no server here limits the teams otherwise.
  ).filter((t) => !(input.state.mvm && t.action.kind === 'team' && t.action.team === 'blue'));
  // `associated_model`: the door each button opens, whoever the button is for.
  const doors: MenuDoor[] = [];
  for (const e of scene.nodes) {
    if (!/teambutton/i.test(e.control) || !e.shown) continue;
    // `CTFTeamButton::ApplySchemeSettings`: no background in any state, only the number.
    e.ops = e.ops.filter((o) => o.t === 'text');
    const button = e.keyPath[e.keyPath.length - 1] ?? e.name;
    const model = blockProps(text, input.source, button)?.get('associated_model')?.toLowerCase();
    if (model) doors.push({ button, model, shut: !targets.some((t) => t.id === e.id) });
  }
  return {
    scene,
    targets,
    doors,
  };
}

/* ── class menu (CTFClassMenu) ── */

/** The menu's classes, left to right. */
const CLASS_ORDER = ['scout', 'soldier', 'pyro', 'demoman', 'heavy', 'engineer', 'medic', 'sniper', 'spy'] as const;
const plainClass = (name: string): string => (name.toLowerCase() === 'heavyweapons' ? 'heavy' : name.toLowerCase());

/** `PanelListPanel`: its buffer between rows (units), its scrollbar and the margin beside it. */
const TIPS_BUFFER = 5;
const TIPS_BAR = 29;

/** The class's tips (`CTFClassTipsPanel::SetClass`): the ones with words of their own, not Mann vs. Machine's. */
function classTips(
  ctx: SceneContext,
  source: SceneSource,
  screen: Screen,
  cls: string,
): readonly SceneEmbed[] | undefined {
  const id = (CLASS_NAMES as readonly string[]).indexOf(cls);
  const item = ctx.readText(TIPS_ITEM_FILE);
  if (id <= 0 || item === undefined) return undefined;
  const list = blockProps(ctx.readText(TIPS_LIST_FILE) ?? '', source, 'ClassTipsListPanel');
  const w = (list?.num('wide', 235) ?? 235) - TIPS_BUFFER - TIPS_BAR / screenScale(screen);
  const block = blockProps(item, source, 'ClassTipsItemPanel');
  const h = block?.num('tall', 30) ?? 30;
  // The words stretch with the row (`autoResize 3`), and stop at its end, where the row cuts them off.
  const label = blockProps(item, source, 'TipLabel');
  const wide = Math.min((label?.num('wide', 140) ?? 140) + w - (block?.num('wide', 160) ?? 160), w - (label?.num('xpos', 25) ?? 25));
  const out: SceneEmbed[] = [];
  const count = Number(source.strings.get(`classtips_${id}_count`)) || 0;
  for (let i = 1; i <= count; i++) {
    const words = source.strings.get(`classtips_${id}_${i}`);
    if (!words) continue;
    const icon = source.strings.get(`classtips_${id}_${i}_icon`)?.replace(/^\/|\.vmt$/g, '');
    out.push({
      file: TIPS_ITEM_FILE,
      at: { x: TIPS_BUFFER, y: TIPS_BUFFER + out.length * (h + TIPS_BUFFER), w, h },
      panels: { classtipsitempanel: { wide: String(w) }, tiplabel: { labeltext: words, wide: String(wide) }, tipicon: icon ? { image: icon } : { visible: '0' } },
    });
  }
  return out;
}

/** `CLASS_COUNT_IMAGES`. */
const CLASS_COUNT_IMAGES = 11;

function buildClassMenu(input: MenuInput): MenuResult {
  const file = MENU_FILES.class;
  const rows = input.state.scoreboard;
  const local = input.state.local;
  const team = input.team ?? (local && local.team >= 2 ? local.team : TF_TEAM_RED);
  const teamName = team === TF_TEAM_BLUE ? 'blu' : 'red';
  const vars = new Map<string, string>([['hint', '']]);
  for (const [cls, name] of CLASS_NAMES.entries()) {
    if (!name) continue;
    const n = rows.filter((r) => r.team === team && r.cls === cls).length;
    // numScout … numSpy: blank when nobody plays it (CTFClassMenu::UpdateNumClassLabels).
    vars.set(`num${name}`, n && local?.team !== 1 ? String(n) : '');
  }
  const ctx = baseContext({ ...input, file }, vars);
  ctx.player = {
    playerClass: CLASS_ID[local?.cls ?? 0] ?? 'scout',
    team: teamOf(team),
  };
  // Who else is on the team, one portrait each, and the words above them (CTFClassMenu::UpdateClassCounts).
  // in the menu's own order (`g_ClassDefinesRemap`).
  const mates = CLASS_ORDER.flatMap((name) =>
    rows.filter((r) => r.team === team && CLASS_NAMES[r.cls] === name && !r.isLocal).map(() => name),
  ).slice(0, CLASS_COUNT_IMAGES);
  // Picking for the first time there is nothing to go back to, and the title stands where Cancel would (Update).
  const mine = CLASS_NAMES[local?.desiredCls || local?.cls || 0] ?? '';
  const picked = mine !== '';
  // SelectClass: the class last pointed at stays picked out; the menu opens on yours, or the Heavy.
  const chosen = plainClass(input.selected ?? '') || mine || 'heavy';
  ctx.gate = (f, name) => {
    if (f !== file) return undefined;
    const n = name.toLowerCase();
    if (n === 'cancelbutton') return picked;
    if (n === 'classmenuselect') return !picked;
    if (n === 'resetbutton') return false;
    if (n === 'countlabel') return mates.length > 0;
    if (n.startsWith('countimage')) return Number(n.slice('countimage'.length)) < mates.length;
    // MvM upgrades and the first-run explanation are not this game's.
    if (n.startsWith('mvmupgradeimage') || n === 'startexplanation') return false;
    if (n === 'localplayerimage' || n === 'localplayerbg') return picked && (local?.team ?? 0) >= 2;
    if (n === 'classhighlightpanel') return false;
    if (n === 'editloadoutbutton') return chosen !== 'random';
    return undefined;
  };
  // The chosen class shows its team-coloured picture (`SetImageSelected`).
  const lit = (name: string) => plainClass(name) === chosen;
  ctx.embeds = (f, name) =>
    f === file && name.toLowerCase() === 'classtipspanel' ? classTips(ctx, input.source, input.screen, chosen) : undefined;
  ctx.overridesFor = (f, keyPath) => {
    if (f !== file) return undefined;
    const own = keyPath[keyPath.length - 1]?.toLowerCase() ?? '';
    // `SizeToContents`: as wide as its words.
    if (own === 'countlabel') return { wide: '300' };
    if (own === 'localplayerimage') return { image: `class_sel_sm_${CLASS_SEL[mine]}_${teamName}` };
    if (own.startsWith('countimage')) {
      const mate = mates[Number(own.slice('countimage'.length))];
      return mate ? { image: `class_sel_sm_${CLASS_SEL[mate]}_${teamName}` } : undefined;
    }
    const button = (own === 'subimage' ? keyPath[keyPath.length - 2] : keyPath[keyPath.length - 1])?.toLowerCase();
    const sel = button ? CLASS_SEL[button] : undefined;
    if (!sel || !lit(button)) return undefined;
    const image = `class_sel_sm_${sel}_${teamName}`;
    const out: Record<string, string> =
      own === 'subimage'
        ? {
            image,
          }
        : {
            image_default: image,
            image,
          };
    return out;
  };
  const scene = buildScene(ctx, [file]);
  const text = ctx.readText(file) ?? '';
  const targets = targetsOf(scene, file, text, input.source, (a) => a.kind === 'class' && a.cls === mine);
  for (const t of targets) t.preselected = t.action.kind === 'class' && t.action.cls === chosen;
  return {
    scene,
    targets,
    chosen: chosen as ClassChoice,
  };
}

/**
 * Where a class button's own picture (`vgui/class_sel_sm_*`) is missing, the HUD's class portrait
 * (`hud/class_<name><team>`) stands in, so the menu still shows who is who before the textures are
 * published.
 */
export function classPortraitFor(path: string, team: number): string | undefined {
  const m = /class_sel_sm_([a-z]+)_(?:inactive|red|blu)$/.exec(path);
  if (!m || m[1] === 'random') return undefined;
  const name = Object.entries(CLASS_SEL).find(([, v]) => v === m[1])?.[0];
  if (!name) return undefined;
  return imagePath(`../hud/class_${CLASS_PORTRAIT[name] ?? name}${team === TF_TEAM_BLUE ? 'blue' : 'red'}`);
}

/* ── scoreboard (CTFClientScoreBoardDialog) ── */

const LIST_CONTROL = /^sectionedlistpanel$/i;
/** The player rows' colours (`g_PR->GetTeamColor`): the living, then the dead, then you when dead (UpdatePlayerList). */
const ROW_TEXT: Readonly<Record<number, Rgba>> = {
  [TF_TEAM_BLUE]: {
    r: 153,
    g: 204,
    b: 255,
    a: 255,
  },
  [TF_TEAM_RED]: {
    r: 255,
    g: 64,
    b: 64,
    a: 255,
  },
};
const rgb = (r: number, g: number, b: number): Rgba => ({ r, g, b, a: 255 });
const ROW_DEAD: Readonly<Record<number, { other: Rgba; me: Rgba }>> = {
  [TF_TEAM_BLUE]: { other: rgb(81, 97, 129), me: rgb(123, 153, 187) },
  [TF_TEAM_RED]: { other: rgb(135, 83, 83), me: rgb(182, 75, 75) },
};
const CLASS_LEADERBOARD: Readonly<Record<string, string>> = {
  demoman: 'demo',
};

/** `GetMapDisplayName`: the name TF2 shows for a map file. */
export function mapDisplayName(map: string): string {
  const known = findTf2LocalMap(map);
  if (known) return known.title;
  return map
    .toLowerCase()
    .replace(/_final1?$/, '')
    .replace(/^(cp|tc|pl|ad|sd|rd|pd|ctf|plr|koth|pass|mvm|arena)_/, '')
    .replaceAll('_', ' ');
}

/** `UpdateServerTimeLeft`: the map's time limit, in words (`servertimeleft`) or alone (`servertime`). */
function timeLeft(state: HudState, strings: ReadonlyMap<string, string>, alone: boolean): string {
  const left = state.match.mapTimeLeft;
  const [suffix, before] = alone ? ['New', ''] : ['', 'Server map time left: '];
  if (left === undefined || left === null)
    return localize(strings, `Scoreboard_NoTimeLimit${suffix}`, `${before}No time limit`);
  const t = Math.floor(left);
  if (t <= 0)
    return localize(
      strings,
      `Scoreboard_ChangeOnRoundEnd${suffix}`,
      alone ? 'Map change on round end...' : '(Map change on round end...) Server map time left: 00:00',
    );
  const two = (n: number) => String(n).padStart(2, '0');
  const h = Math.floor(t / 3600);
  const min = two(Math.floor((t % 3600) / 60));
  return h
    ? localize(strings, `Scoreboard_TimeLeft${suffix}`, `${before}%s1:%s2:%s3`, h, min, two(t % 60))
    : localize(strings, `Scoreboard_TimeLeftNoHours${suffix}`, `${before}%s1:%s2`, min, two(t % 60));
}

/** The scoreboard's numbers as TF2 sets them (`UpdateTeamInfo`, `UpdatePlayerDetails`, `UpdateSpectatorList`). */
export function scoreboardVars(state: HudState, strings: ReadonlyMap<string, string>): Map<string, string> {
  const rows = state.scoreboard;
  const m = state.match;
  const me = rows.find((r) => r.isLocal);
  const players = (n: number) =>
    n === 1
      ? localize(strings, 'TF_ScoreBoard_Player', '%s1 player', n)
      : localize(strings, 'TF_ScoreBoard_Players', '%s1 players', n);
  const spectators = rows.filter((r) => r.team < 2);
  const vars = new Map<string, string>([
    ['blueteamname', localize(strings, 'TF_BlueTeam_Name', 'BLU')],
    ['redteamname', localize(strings, 'TF_RedTeam_Name', 'RED')],
    ['blueteamscore', String(m.blueScore)],
    ['redteamscore', String(m.redScore)],
    ['blueteamplayercount', players(count(rows, TF_TEAM_BLUE))],
    ['redteamplayercount', players(count(rows, TF_TEAM_RED))],
    ['server', m.server ? localize(strings, 'Scoreboard_Server', 'Server: %s1', m.server) : ''],
    ['mapname', mapDisplayName(m.map)],
    ['servertime', timeLeft(state, strings, true)],
    ['servertimeleft', timeLeft(state, strings, false)],
    ['gametype', ''],
    ['waitingtoplay', ''],
    [
      'spectators',
      spectators.length
        ? spectators.length === 1
          ? localize(strings, 'ScoreBoard_Spectator', '%s1 spectator: %s2', 1, spectators[0].name)
          : localize(
              strings,
              'ScoreBoard_Spectators',
              '%s1 spectators: %s2',
              spectators.length,
              spectators.map((s) => s.name).join(', '),
            )
        : '',
    ],
    ['playername', me?.name ?? state.local?.name ?? ''],
    ['playerscore', me
        ? me.score === 1
          ? localize(strings, 'TF_ScoreBoard_Point', '%s1 point', 1)
          : localize(strings, 'TF_ScoreBoard_Points', '%s1 points', me.score)
        : ''],
    ['kills', String(me?.kills ?? 0)],
    ['deaths', String(me?.deaths ?? 0)],
    ['assists', String(me?.assists ?? 0)],
  ]);
  for (const k of SCORE_STATS) vars.set(k, String(me?.stats?.[k] ?? 0));
  return vars;
}

/** `TFPlayerSortFunc`: by score, the later slot first between equals. */
const sortRows = (rows: readonly HudScoreRow[]) => [...rows].sort((a, b) => b.score - a.score || b.id - a.id);

/** The local player's stat labels (`LocalPlayerStatsPanel`), by the number each shows: green once it has one. */
const STAT_LABEL: Readonly<Record<string, string>> = {
  kills: 'kills',
  deaths: 'deaths',
  assists: 'assists',
  destruction: 'destruction',
  captures: 'captures',
  defenses: 'defenses',
  domination: 'dominations',
  revenge: 'revenge',
  healing: 'healing',
  invuln: 'invulns',
  teleports: 'teleports',
  headshots: 'headshots',
  backstabs: 'backstabs',
  bonus: 'bonus',
  support: 'support',
  damage: 'damage',
};

function rowText(
  base: Omit<TextOp, 'rect' | 'text' | 'align'>,
  rect: Rect,
  text: string,
  align: TextOp['align'],
): TextOp {
  return {
    ...base,
    rect,
    text,
    align,
  };
}

/** The ping column's icon (`tf_scoreboard_ping_as_text 0`, the default): a bot's mark, or how good the connection is. */
function pingIcon(r: HudScoreRow, team: number): string | null {
  if (r.bot) return team === TF_TEAM_RED ? 'bot_red' : 'bot_blue';
  if (r.ping < 1) return null;
  return r.ping < 125 ? 'low' : r.ping < 200 ? 'med' : r.ping < 275 ? 'high' : 'very_high';
}

/** `SectionedListPanel::COLUMN_DATA_INDENT` and `COLUMN_DATA_GAP`, in real pixels. */
const COLUMN_INDENT = 6;
const COLUMN_GAP = 2;
/** The images of the list, resized to 13 by 13 units (`ApplySchemeSettings`). */
const LIST_ICON = 13;
/** `SCOREBOARD_DOMINATION_ICONS` - 1. */
const MAX_DOM_ICON = 16;
/** `SectionedListPanel.OutOfFocusSelectedBgColor`, what the scheme has where it names none. */
const SELECTED_ROW: Rgba = { r: 255, g: 255, b: 255, a: 32 };

/**
 * The rows the game puts in a `SectionedListPanel` (`InitPlayerList`, `UpdatePlayerList`): medal, avatar
 * (both empty: no medals or Steam avatars here), name, killstreak (none here), how many players he
 * dominates, whether you and he dominate each other, score, class and ping, in the widths the dialog's
 * own keys give; the name takes what is left. One row per `linespacing` and `linegap`, under the header.
 */
function listRows(
  list: PanelNode,
  team: number,
  rows: readonly HudScoreRow[],
  dialog: Props,
  listProps: Props | undefined,
  input: MenuInput,
  images: Set<string>,
): PanelNode[] {
  const s = input.source;
  const scale = screenScale(input.screen);
  const px = (key: string, d: number) => Math.trunc(dialog.num(key, d) * scale);
  const medal = px('medal_column_width', 15);
  const avatar = px('avatar_width', 34);
  const spacer = px('spacer', 5);
  const streak = px('killstreak_width', 20) + px('killstreak_image_width', 20);
  const nemesis = px('nemesis_width', 20);
  const classW = px('class_width', 20);
  const scoreW = px('score_width', 35);
  const pingW = px('ping_width', 23);
  const lineH = Math.max(1, Math.trunc((listProps?.num('linespacing', 18) ?? 18) * scale));
  const lineGap = Math.trunc((listProps?.num('linegap', 0) ?? 0) * scale);
  // Only a first column of words is indented, and this one is the medal's: the room kept for it stays at the end.
  const nameX = list.rect.x + medal + avatar + spacer;
  const nameW = Math.max(
    0,
    list.rect.w - 2 * COLUMN_INDENT - medal - avatar - spacer - streak - 2 * nemesis - scoreW - classW - pingW - spacer,
  );
  const font = pickFont(s.scheme, 'Default', input.screen.h);
  const fg = ROW_TEXT[team] ?? {
      r: 235,
      g: 226,
      b: 202,
      a: 255,
    };
  const selected = resolveColor(s.scheme, 'SectionedListPanel.OutOfFocusSelectedBgColor') ?? SELECTED_ROW;
  const text: Omit<TextOp, 'rect' | 'text' | 'align'> = {
    t: 'text',
    color: fg,
    fontName: font?.def.name ?? 'Verdana',
    px: font?.px ?? 12 * scale,
    weight: font?.def.weight ?? 400,
    italic: false,
    underline: false,
    outline: font?.def.outline ?? false,
    dropshadow: font?.def.dropshadow ?? false,
    valign: 'middle',
    wrap: false,
    insetX: 0,
    insetY: 0,
  };
  const localTeam = input.state.local?.team ?? 0;
  const showClass = localTeam === team || localTeam < 2;
  const clip = list.clip ? intersectRect(list.clip, list.rect) : list.rect;
  // The section's header: the columns' names and a line under them (SectionedListPanelHeader).
  const small = pickFont(s.scheme, 'DefaultVerySmall', input.screen.h);
  const headPx = small?.px ?? 9 * scale;
  const headH = Math.round(headPx * 1.12) + 7;
  const headY = list.rect.y + 5;
  const top = headY + headH;
  const white = rgb(255, 255, 255);
  const head = { ...text, color: white, fontName: small?.def.name ?? 'Verdana', px: headPx, weight: small?.def.weight ?? 0 };
  const scoreX = nameX + nameW + streak + 2 * nemesis;
  const out: PanelNode[] = [
    {
      ...list,
      id: `${list.id}/header`,
      keyPath: [...list.keyPath, 'header'],
      name: 'header',
      control: 'SectionedListPanelHeader',
      rect: { x: list.rect.x, y: headY, w: list.rect.w, h: headH },
      parentId: list.id,
      ops: [
        rowText(
          head,
          { x: nameX, y: headY, w: nameW, h: headH },
          localize(s.strings, 'TF_Scoreboard_Name', 'Name'),
          'left',
        ),
        rowText(
          head,
          { x: scoreX - scoreW, y: headY, w: scoreW * 2, h: headH },
          localize(s.strings, 'TF_Scoreboard_Score', 'Score'),
          'right',
        ),
        {
          t: 'rect',
          rect: { x: list.rect.x + 1, y: headY + headH - 2, w: Math.max(0, list.rect.w - 2), h: 1 },
          fill: white,
          radius: 0,
        },
      ],
    },
  ];
  sortRows(rows).forEach((r, i) => {
    const y = top + i * (lineH + lineGap);
    const bottom = list.rect.y + list.rect.h;
    if (y >= bottom) return;
    let x = nameX;
    const cell = (w: number): Rect => {
      const c = {
        x,
        y,
        w,
        h: lineH,
      };
      x += w;
      return c;
    };
    const color = r.dead ? (ROW_DEAD[team]?.[r.isLocal ? 'me' : 'other'] ?? fg) : fg;
    const t = {
      ...text,
      color,
    };
    const ops: PanelNode['ops'] = [];
    if (r.isLocal)
      ops.push({
        t: 'rect',
        rect: {
          x: list.rect.x,
          y,
          w: list.rect.w,
          h: lineH,
        },
        fill: selected,
        radius: 0,
      });
    const image = (at: Rect, name: string, align: 'left' | 'center' | 'right') => {
      const path = imagePath(`../hud/${name}${r.dead ? '_d' : ''}`);
      images.add(path);
      const size = Math.trunc(LIST_ICON * scale);
      const h = Math.min(size, lineH);
      const spare = align === 'center' ? (at.w - size) / 2 : align === 'right' ? at.w - size : 0;
      ops.push({ t: 'image', rect: { x: at.x + Math.trunc(spare), y: y + Math.trunc((lineH - h) / 2), w: size, h }, path });
    };
    const nameCell = cell(nameW);
    ops.push(rowText(t, { ...nameCell, w: Math.max(0, nameW - COLUMN_GAP) }, r.name, 'left'));
    x += streak;
    const doms = Math.min(MAX_DOM_ICON, r.dominating ?? 0);
    const domCell = cell(nemesis);
    if (doms > 0) image(domCell, `leaderboard_dom${doms}`, 'center');
    const nemesisCell = cell(nemesis);
    if (r.nemesis) image(nemesisCell, 'leaderboard_nemesis', 'center');
    else if (r.dominated) image(nemesisCell, 'leaderboard_dominated', 'center');
    ops.push(rowText(t, cell(scoreW), String(r.score), 'right'));
    const classCell = cell(classW);
    const clsName = CLASS_NAMES[r.cls];
    if (clsName && (showClass || r.isLocal))
      image(classCell, `leaderboard_class_${CLASS_LEADERBOARD[clsName] ?? clsName}`, 'right');
    const ping = pingIcon(r, team);
    if (ping) image(cell(pingW), `scoreboard_ping_${ping}`, 'right');
    out.push({
      id: `${list.id}/row${r.id}`,
      file: list.file,
      keyPath: [...list.keyPath, `row${r.id}`],
      name: r.name,
      control: 'SectionedListPanelRow',
      rect: {
        x: list.rect.x,
        y,
        w: list.rect.w,
        h: Math.min(lineH, bottom - y),
      },
      z: list.z,
      visible: true,
      shown: true,
      isFrame: false,
      parentId: list.id,
      clip,
      source: list.source,
      ops,
    });
  });
  return out;
}

function intersectRect(a: Rect, b: Rect): Rect {
  const x = Math.max(a.x, b.x);
  const y = Math.max(a.y, b.y);
  return {
    x,
    y,
    w: Math.max(0, Math.min(a.x + a.w, b.x + b.w) - x),
    h: Math.max(0, Math.min(a.y + a.h, b.y + b.h) - y),
  };
}

/** The player's own class portrait (CTFClientScoreBoardDialog::UpdatePlayerDetails → SetClass). */
export function portraitOverride(state: HudState, name: string): Readonly<Record<string, string>> | undefined {
  const local = state.local;
  if (!local || local.cls <= 0 || name.toLowerCase() !== 'classimage') return undefined;
  const cls = CLASS_NAMES[local.cls];
  return { image: `../hud/class_${CLASS_PORTRAIT[cls] ?? cls}${local.team === TF_TEAM_BLUE ? 'blue' : 'red'}` };
}

function buildScoreboard(input: MenuInput): MenuResult {
  const file = MENU_FILES.scoreboard;
  const state = input.state;
  const s = input.source;
  const vars = scoreboardVars(state, s.strings);
  const ctx = baseContext({ ...input, file }, vars);
  const local = state.local;
  ctx.gate = (f, name) => {
    if (f !== file) return undefined;
    const n = name.toLowerCase();
    // Competitive duels, the console's button legend and MvM are not this game's.
    if (n === 'localplayerduelstatspanel' || n.startsWith('buttonlegend') || n.includes('mannvsmachine')) return false;
    if (n === 'mvmscoreboard') return false;
    if (n === 'classimage') return !!local && local.cls > 0 && local.team >= 2;
    return undefined;
  };
  const [hasLimit, team] = [(state.match.mapTimeLeft ?? 0) >= 1, ROW_TEXT[local?.team ?? 0]];
  ctx.overridesFor = (f, keyPath) => {
    if (f !== file) return undefined;
    const own = keyPath[keyPath.length - 1] ?? '';
    const n = own.toLowerCase();
    if (n === 'servertimeleftvalue') return { font: hasLimit ? 'ScoreboardMediumSmall' : 'ScoreboardVerySmall' };
    // `UpdatePlayerDetails`: your name and the rule under it in your team's colour, the stats you have in green.
    if (team && n === 'playernamelabel') return { fgcolor_override: `${team.r} ${team.g} ${team.b} 255` };
    if (team && n === 'horizontalline') return { fillcolor: `${team.r} ${team.g} ${team.b} 255` };
    const stat = STAT_LABEL[n];
    if (stat && keyPath.some((k) => k.toLowerCase() === 'localplayerstatspanel'))
      return { fgcolor_override: Number(vars.get(stat)) > 0 ? '0 255 0 255' : '255 255 255 255' };
    return portraitOverride(state, own);
  };
  const scene = buildScene(ctx, [file]);
  const text = ctx.readText(file) ?? '';
  const top = parseCached(text).roots.find((n) => n.children);
  const first = top?.children ? activeEntries(top, s.env).find((e) => e.children) : undefined;
  const dialog = first
    ? propsOf(first, {
        env: s.env,
        minmode: s.minmode,
      })
    : propsFromMap({});
  const images = new Set(scene.images);
  const nodes: PanelNode[] = [];
  for (const n of scene.nodes) {
    nodes.push(n);
    if (!n.shown || n.file !== file || !LIST_CONTROL.test(n.control)) continue;
    const key = (n.keyPath[n.keyPath.length - 1] ?? '').toLowerCase();
    const team = key.startsWith('blue') ? TF_TEAM_BLUE : key.startsWith('red') ? TF_TEAM_RED : 0;
    if (!team) continue;
    nodes.push(
      ...listRows(
        n,
        team,
        state.scoreboard.filter((r) => r.team === team),
        dialog,
        blockProps(text, s, n.keyPath[n.keyPath.length - 1] ?? ''),
        input,
        images,
      ),
    );
  }
  return {
    scene: {
      ...scene,
      nodes,
      images: [...images],
    },
    targets: [],
  };
}

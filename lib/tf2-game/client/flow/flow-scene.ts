/**
 * The screens on TF2's way into a match, drawn from the HUD's own files as the game's classes fill them:
 *
 *   - `CTFMatchmakingDashboard` (matchmakingdashboard.res): the bar with Find a Game, Quit or Resume and
 *     Disconnect, and the queue that drops in from the top;
 *   - its side panels, stacked from the right edge: the mode list (matchmakingdashboardplaylist.res with
 *     matchmakingplaylist.res and one mainmenuplaylistentry.res per mode), Casual
 *     (matchmakingdashboardcasualcriteria.res with matchmakingcasualcriteria.res and one
 *     matchmakingcategorypanel.res per game mode), and Mann vs. Machine
 *     (matchmakingdashboardmvmmodeselect.res, matchmakingdashboardmvmcriteria.res with mvmcriteria.res);
 *   - "your match is ready" (matchmakingdashboardpopup_newmatch.res);
 *   - the message of the day (textwindow.res) and the map's page (mapinfomenu.res) on joining.
 *
 * As with the other menus (custom-hud/menus.ts) the scene is the HUD editor's, so a panel lands where the
 * editor previews it, and the result carries the buttons as targets. Behaviour follows Source SDK 2013's
 * tf_matchmaking_dashboard*.cpp, tf_casual_criteria.cpp, tf_mvm_criteria.cpp, tf_textwindow.cpp and
 * tf_mapinfomenu.cpp. Pure; tested in flow.test.ts.
 */

import { buildScene, type SceneEmbed } from '@/lib/tf2-hud/scene/build';
import type { DrawOp, PanelNode, Scene, TextOp } from '@/lib/tf2-hud/scene/types';
import type { Props } from '@/lib/tf2-hud/kv/props';
import { screenScale, type Rect, type Screen } from '@/lib/tf2-hud/layout/geometry';
import { pickFont, resolveColor, type Rgba } from '@/lib/tf2-hud/scheme/scheme';
import type { Tf2Mode } from '../../data/maps';
import { blockProps } from '../custom-hud/block-props';
import { baseContext, localize } from '../custom-hud/menus';
import type { SceneSource } from '../custom-hud/scene';
import { emptyHudState } from '../hud-state';
import {
  AUTO_JOIN_SECONDS,
  canQueue,
  CASUAL_MODES,
  MVM_MISSIONS,
  MVM_TOURS,
  type FlowAction,
  type FlowPanel,
  type FlowRequest,
  type FlowState,
} from './flow-state';

const ui = (name: string) => `resource/ui/${name}.res`;

export const DASHBOARD_FILE = ui('matchmakingdashboard');
const PANEL_FILE: Readonly<Record<FlowPanel, string>> = {
  playlist: ui('matchmakingdashboardplaylist'),
  casual: ui('matchmakingdashboardcasualcriteria'),
  'mvm-modes': ui('matchmakingdashboardmvmmodeselect'),
  mvm: ui('matchmakingdashboardmvmcriteria'),
};
const PARTY_FILE = ui('dashboardpartymember');
const PLAYLIST_FILE = ui('matchmakingplaylist');
const PLAYLIST_ENTRY_FILE = ui('mainmenuplaylistentry');
const CASUAL_FILE = ui('matchmakingcasualcriteria');
const CATEGORY_FILE = ui('matchmakingcategorypanel');
const MVM_CRITERIA_FILE = ui('mvmcriteria');
export const FOUND_FILE = ui('matchmakingdashboardpopup_newmatch');
export const MOTD_FILE = ui('textwindow');
export const MAP_INFO_FILE = ui('mapinfomenu');

/** Every file the flow's screens read (loaded with a live HUD). */
export const FLOW_FILES: readonly string[] = [
  DASHBOARD_FILE,
  ...Object.values(PANEL_FILE),
  PARTY_FILE,
  PLAYLIST_FILE,
  PLAYLIST_ENTRY_FILE,
  CASUAL_FILE,
  CATEGORY_FILE,
  MVM_CRITERIA_FILE,
  FOUND_FILE,
  MOTD_FILE,
  MAP_INFO_FILE,
];

/** `tf_mm_dashboard_slide_panel_step`: how far a side panel sticks out from under the next. */
const PANEL_STEP = 20;
/** A category row's height (matchmakingcategorypanel.res `collapsed_height`) when the file gives none. */
const CATEGORY_TALL = 57;

export interface FlowTarget {
  id: string;
  /** The file and block it is written in (picking it opens the code there). */
  file: string;
  name: string;
  rect: Rect;
  /** Its words, as drawn; '' for a picture button. */
  label: string;
  action: FlowAction | { kind: 'request'; request: FlowRequest } | { kind: 'command'; command: string };
  /** A tick box: its state. */
  checked?: boolean;
  /** One of many alike (a friend, a backpack cell): a phone's list of buttons leaves it out. */
  minor?: boolean;
}

export interface FlowScene {
  scene: Scene;
  targets: FlowTarget[];
}

export interface Common {
  source: SceneSource;
  screen: Screen;
  /** The button under the pointer or with focus (its target id). */
  hover?: string | null;
}

/* ───────────────────────── words ───────────────────────── */

export const MODE_WORDS: Readonly<Record<Tf2Mode, { token: string; name: string; desc: string; image: string }>> = {
  cp_ad: { token: 'Gametype_AttackDefense', name: 'Attack / Defense', desc: 'Take turns capturing enemy points and stopping the enemy from capturing yours.', image: 'attackdefend' },
  ctf: { token: 'Gametype_CTF', name: 'Capture the Flag', desc: "Steal the enemy's intelligence and get it back to your base!", image: 'ctf' },
  cp: { token: 'Gametype_CP', name: 'Control Points', desc: 'Capture and defend a series of control points. Capture them all to win!', image: 'cp' },
  koth: { token: 'Gametype_Koth', name: 'King of the Hill', desc: 'Show your enemies who is the boss while fighting over a single capture point.', image: 'koth' },
  pl: { token: 'Gametype_Escort', name: 'Payload', desc: 'Push a cart full of explosives to wreak havoc on your enemies!', image: 'payload' },
  arena: { token: 'Gametype_Arena', name: 'Arena', desc: 'One life each. The last team standing wins.', image: 'cp' },
};

/** The English of the game's tokens these screens add at run time, under its localisation. */
export const text = (s: SceneSource, token: string, fallback: string, ...args: (string | number)[]) =>
  localize(s.strings, token, fallback, ...args);

export const matchName = (s: SceneSource, kind: 'casual' | 'mvm') =>
  kind === 'mvm'
    ? text(s, 'MMenu_PlayList_MvM_Button', 'Mann vs. Machine')
    : text(s, 'MMenu_PlayList_Casual_Button', 'Casual');

/* ───────────────────────── building ───────────────────────── */

export type Runtime = Readonly<Record<string, string>>;

/** What the code sets on a panel, by file and lower-case name. */
export interface Fill {
  gate: Map<string, boolean>;
  /** By name (`at(file, 'SubButton')`), or by path where a name repeats (`at(file, 'QuestLogButton/SubButton')`). */
  set: Map<string, Runtime>;
  embeds: Map<string, readonly SceneEmbed[]>;
  vars: Map<string, string>;
  /** How far a progress bar is filled (0–1). */
  progress: Map<string, number>;
  /** The `if_*` blocks that apply (`LoadControlSettings`' conditions). */
  conditions: ReadonlySet<string>;
}
export const newFill = (): Fill => ({
  gate: new Map(),
  set: new Map(),
  embeds: new Map(),
  vars: new Map(),
  progress: new Map(),
  conditions: new Set(),
});
export const at = (file: string, name: string) => `${file}#${name.toLowerCase()}`;

export function build(
  input: Common,
  files: readonly string[],
  fill: Fill,
  /** Keys for one panel by its whole path, over the ones set by name. */
  setAt?: (file: string, path: readonly string[]) => Runtime | undefined,
): Scene {
  const ctx = baseContext(
    {
      state: emptyHudState(),
      source: input.source,
      screen: input.screen,
      file: '',
    },
    fill.vars,
  );
  ctx.armedId = input.hover;
  ctx.gate = (f, n) => fill.gate.get(at(f, n));
  ctx.overridesFor = (f, path) =>
    setAt?.(f, path) ??
    (path.length > 2 ? fill.set.get(at(f, path.slice(1).join('/'))) : undefined) ?? fill.set.get(at(f, path[path.length - 1] ?? ''));
  ctx.conditions = fill.conditions;
  ctx.progressFor = (f, n) => fill.progress.get(at(f, n));
  ctx.embeds = (f, n) => fill.embeds.get(at(f, n));
  return buildScene(ctx, files);
}

/** A line or a paragraph the panel's code writes (`RichText`, list rows), in the panel's own font. */
export function textOp(
  input: Common,
  rect: Rect,
  words: string,
  props: Props | undefined,
  over: Partial<Pick<TextOp, 'align' | 'valign' | 'wrap' | 'color'>> & { font?: string } = {},
): TextOp {
  const s = input.source.scheme;
  const font = pickFont(s, over.font ?? props?.get('font') ?? 'HudFontSmallest', input.screen.h);
  const color: Rgba = over.color ??
    resolveColor(s, props?.get('fgcolor_override') ?? props?.get('fgcolor')) ??
    resolveColor(s, 'TanLight') ?? { r: 235, g: 226, b: 202, a: 255 };
  return {
    t: 'text',
    rect,
    text: words,
    color,
    fontName: font?.def.name ?? 'Verdana',
    px: font?.px ?? 12 * screenScale(input.screen),
    weight: font?.def.weight ?? 400,
    italic: false,
    underline: false,
    outline: font?.def.outline ?? false,
    dropshadow: font?.def.dropshadow ?? false,
    align: over.align ?? 'left',
    valign: over.valign ?? 'top',
    wrap: over.wrap ?? false,
    insetX: 0,
    insetY: 0,
  };
}

/** The part of a panel on screen: inside its parents and the screen. */
function visibleRect(n: PanelNode, screen: Screen): Rect {
  const all = [n.rect, ...(n.clip ? [n.clip] : []), { x: 0, y: 0, ...screen }];
  const x = Math.max(...all.map((r) => r.x));
  const y = Math.max(...all.map((r) => r.y));
  return {
    x,
    y,
    w: Math.min(...all.map((r) => r.x + r.w)) - x,
    h: Math.min(...all.map((r) => r.y + r.h)) - y,
  };
}

const wordsOf = (scene: Scene, n: PanelNode) => {
  const own = n.ops.find((o): o is TextOp => o.t === 'text')?.text ?? '';
  return own.replace(/&(\p{L})/u, '$1').trim();
};

/** The scene's buttons that do something, in drawing order. */
export function targetsOf(scene: Scene, screen: Screen, actionOf: (n: PanelNode, command: string) => FlowTarget['action'] | null): FlowTarget[] {
  const out: FlowTarget[] = [];
  for (const n of scene.nodes) {
    if (!n.shown || !n.command) continue;
    const rect = visibleRect(n, screen);
    if (rect.w < 2 || rect.h < 2) continue;
    const action = actionOf(n, n.command.trim().toLowerCase());
    if (!action) continue;
    out.push({ id: n.id, file: n.file, name: n.keyPath[n.keyPath.length - 1] ?? n.name, rect, label: wordsOf(scene, n), action });
  }
  return out;
}

export const request = (r: FlowRequest): FlowTarget['action'] => ({ kind: 'request', request: r });

/* ── the dashboard ── */

export interface DashboardInput extends Common {
  flow: FlowState;
  /** Seconds, the clock `flow` was stepped with. */
  now: number;
  /** A match is running behind it (the Esc menu). */
  inGame: boolean;
  /** Without its side panels (they are listed by the UI on a phone). */
  bare?: boolean;
}

export function buildDashboard(input: DashboardInput): FlowScene {
  const { flow, inGame, source } = input;
  const fill = newFill();
  const files = [DASHBOARD_FILE];
  const panels = input.bare ? [] : flow.panels;

  fill.gate.set(at(DASHBOARD_FILE, 'QuitButton'), !inGame);
  fill.gate.set(at(DASHBOARD_FILE, 'DisconnectButton'), inGame);
  fill.gate.set(at(DASHBOARD_FILE, 'ResumeButton'), inGame);
  fill.gate.set(at(DASHBOARD_FILE, 'JoinPartyLobbyContainer'), false);
  fill.gate.set(at(DASHBOARD_FILE, 'MultiQueuesManageButton'), false);
  // UpdateFindAGameButton: out of the way while a side panel is open, or a queue runs.
  fill.gate.set(at(DASHBOARD_FILE, 'FindAGameButton'), !panels.length);
  placeButtons(input, fill);
  fillParty(fill);
  fill.gate.set(at(DASHBOARD_FILE, 'QueueContainer'), !!flow.queue);
  if (flow.queue) {
    fill.set.set(at(DASHBOARD_FILE, 'QueueContainer'), { ypos: '0' });
    fill.vars.set('queue_state', text(source, 'TF_MM_QueueState_Format', 'Queued for %s1', matchName(source, flow.queue.kind)));
  }

  // RepositionSidePanels: the active panel at the edge, the ones under it a step further in each.
  let edge = 0;
  for (let i = panels.length - 1; i >= 0; i--) {
    const file = PANEL_FILE[panels[i]];
    const frame = FRAME[panels[i]];
    const wide = blockProps(source.readText(file) ?? '', source, frame)?.num('wide', 270) ?? 270;
    const x = Math.max(edge, wide);
    edge = x + PANEL_STEP;
    const top = i === panels.length - 1;
    fill.set.set(at(file, frame), { xpos: `r${x}` });
    fill.set.set(at(file, 'Shade'), { alpha: top ? '0' : '50' });
    fill.set.set(at(file, 'InnerGradient'), { alpha: top ? '0' : '230' });
    fill.set.set(at(file, 'OuterGradient'), { alpha: top ? '0' : '230' });
    fill.gate.set(at(file, 'ReturnButton'), !top);
    FILLERS[panels[i]](input, fill);
    files.push(file);
  }
  if (flow.found) {
    files.push(FOUND_FILE);
    const f = flow.found;
    // A notification, which the dashboard places itself: 10 units up under its bar, less the card's own margin of 5
    // (CTFMatchmakingDashboard::PositionNotifications, CMatchInviteNotification::GetYMargin).
    const bar = source.readText(DASHBOARD_FILE);
    const barTall = (bar && blockProps(bar, source, 'TopBar')?.num('tall', 35)) || 35;
    fill.set.set(at(FOUND_FILE, 'NewMatchFound'), { ypos: String(barTall - 15) });
    const seconds = Math.max(0, Math.ceil(AUTO_JOIN_SECONDS - (input.now - f.at)));
    fill.vars.set(
      'match_type',
      text(source, 'TF_Matchmaking_RollingQueue_NewTypedMatchReady', 'Your %matchtype% match is ready')
        .split('%matchtype%')
        .join(matchName(source, f.kind)),
    );
    fill.vars.set('auto_join', text(source, 'TF_Matchmaking_RollingQueue_AutojoinWarning', 'Joining in %s1', seconds));
    const show = (name: string, on: boolean) => fill.gate.set(at(FOUND_FILE, name), on);
    show('AbandonButton', false);
    show('SmallJoinButton', false);
    show('WideJoinButton', !f.joining);
    show('DescLabel', !f.joining);
    show('AutoJoinLabel', !f.joining);
    show('Spinner', f.joining);
    show('JoiningLabel', f.joining);
  }

  let scene = withPartyLine(input, build(input, files, fill));
  if (panels.includes('mvm')) scene = withMvmLists(input, scene);
  if (panels.includes('casual')) scene = withTicks(input, scene);
  const activeFile = panels.length ? PANEL_FILE[panels[panels.length - 1]] : null;
  const targets = targetsOf(scene, input.screen, (n, command) => {
    const inBar = n.file === DASHBOARD_FILE;
    switch (command) {
      case 'find_game':
        return inBar ? { kind: 'find' } : canQueue(flow, 'casual') ? { kind: 'queue', match: 'casual' } : null;
      case 'start_search':
        return canQueue(flow, 'mvm') ? { kind: 'queue', match: 'mvm' } : null;
      case 'quit':
      case 'quitnoconfirm':
      case 'disconnect':
        return request(inGame ? 'disconnect' : 'quit');
      case 'resume_game':
      case 'resumegame':
        return request('resume');
      case 'leave_queue':
        return { kind: 'leave-queue' };
      case 'play_casual':
        return { kind: 'open', panel: 'casual' };
      case 'play_mvm':
        return { kind: 'open', panel: 'mvm-modes' };
      case 'play_competitive':
      case 'play_community':
      case 'play_training':
      case 'create_server':
        return request('unavailable');
      case 'mannup':
        return { kind: 'mvm-mode', mannUp: true };
      case 'bootcamp':
        return { kind: 'mvm-mode', mannUp: false };
      case 'select_tour':
        return { kind: 'mvm-step', step: 'missions' };
      case 'back':
        return { kind: 'mvm-step', step: 'tour' };
      case 'join_match':
        return { kind: 'join' };
      case 'nav_close':
        return { kind: 'close' };
      case 'nav_to':
        return { kind: 'return' };
      default: {
        const [verb, arg = ''] = command.split(' ');
        if (verb === '_mode') return { kind: 'mode', mode: arg as Tf2Mode };
        if (verb === '_tour') return { kind: 'tour', index: Number(arg) };
        if (verb === '_mission') return { kind: 'mission', index: Number(arg) };
        return null;
      }
    }
  });
  // A panel under the active one only takes the click that returns to it.
  const ticked = new Set<string>();
  const reachable = targets.filter((t) => {
    // A mode's row and its box are one button.
    if (t.action.kind === 'mode' && ticked.size === ticked.add(t.action.mode).size) return false;
    if (t.action.kind === 'return' || t.action.kind === 'close') return true;
    const node = scene.nodes.find((n) => n.id === t.id);
    return !activeFile || t.file === DASHBOARD_FILE || t.file === FOUND_FILE || !!node && ownerOf(scene, node) === activeFile;
  });
  for (const t of reachable) {
    if (t.action.kind === 'mode') t.checked = flow.modes.has(t.action.mode);
    if (t.action.kind === 'mission') t.checked = flow.mvm.missions.has(t.action.index);
    if (t.action.kind === 'tour') t.checked = flow.mvm.tour === t.action.index;
  }
  return { scene, targets: reachable };
}

const FRAME: Readonly<Record<FlowPanel, string>> = {
  playlist: 'ExpandableList',
  casual: 'CasualCriteria',
  'mvm-modes': 'MVMModeSelect',
  mvm: 'MVMCriteria',
};

/** The side-panel file a node belongs to (a panel's content comes from files of its own). */
function ownerOf(scene: Scene, node: PanelNode): string | undefined {
  const byId = new Map(scene.nodes.map((n) => [n.id, n]));
  let cur: PanelNode | undefined = node;
  while (cur?.parentId) cur = byId.get(cur.parentId);
  return cur?.id.split('#')[0];
}

/** UpdateDisconnectAndResume: Find a Game sits left of Quit or Disconnect, Resume left of Find a Game. */
function placeButtons({ source, inGame }: DashboardInput, fill: Fill): void {
  const words = source.readText(DASHBOARD_FILE) ?? '';
  const wide = (name: string) => blockProps(words, source, name)?.num('wide', 0) ?? 0;
  const play = wide(inGame ? 'DisconnectButton' : 'QuitButton') + wide('FindAGameButton') + 1;
  fill.set.set(at(DASHBOARD_FILE, 'FindAGameButton'), { xpos: `r${play}` });
  fill.set.set(at(DASHBOARD_FILE, 'ResumeButton'), { xpos: `r${play + wide('ResumeButton') + 1}` });
}

/** `CDashboardPartyMember`: the player alone in the first of six slots. */
function fillParty(fill: Fill): void {
  for (let slot = 0; slot < 6; slot++) {
    const me = slot === 0;
    const off = { visible: '0' };
    fill.embeds.set(at(DASHBOARD_FILE, `PartySlot${slot}`), [
      {
        file: PARTY_FILE,
        panels: {
          // A stand-in for the player's picture on Steam.
          avatar: me ? { controlname: 'ImagePanel', image: 'class_portraits/all_class', scaleimage: '1' } : off,
          leadericon: off,
          bannedicon: off,
          outofdateicon: off,
          offlineicon: off,
          statusdimmer: off,
          spinner: off,
        },
      },
    ]);
  }
}

/** `PostChildPaint`: a line in the member's colour along the bottom of a taken slot. */
function withPartyLine(input: Common, scene: Scene): Scene {
  const color = resolveColor(input.source.scheme, 'PartyMember1');
  if (!color) return scene;
  const nodes: PanelNode[] = [];
  let slot: PanelNode | undefined;
  const line = () => {
    if (!slot?.shown) return;
    const r = slot.rect;
    const y = r.y + r.h - Math.trunc(screenScale(input.screen)) - 1;
    nodes.push({ ...slot, id: `${slot.id}/line`, parentId: slot.id, ops: [{ t: 'rect', rect: { x: r.x + 1, y, w: r.w - 2, h: 2 }, fill: color, radius: 0 }] });
  };
  for (const n of scene.nodes) {
    // After the slot's own children.
    if (slot && n.parentId !== slot.id && n.file !== PARTY_FILE) {
      line();
      slot = undefined;
    }
    nodes.push(n);
    if (n.file === DASHBOARD_FILE && (n.keyPath[n.keyPath.length - 1] ?? '').toLowerCase() === 'partyslot0') slot = n;
  }
  line();
  return { ...scene, nodes };
}

/* ── the side panels ── */

const FILLERS: Readonly<Record<FlowPanel, (input: DashboardInput, fill: Fill) => void>> = {
  playlist({ source }, fill) {
    fill.embeds.set(at(PANEL_FILE.playlist, 'playlist'), [{ file: PLAYLIST_FILE }]);
    // The event of the season: none runs.
    fill.gate.set(at(PLAYLIST_FILE, 'EventEntry'), false);
    const words = source.readText(PLAYLIST_FILE) ?? '';
    for (const name of ['CasualEntry', 'CompetitiveEntry', 'MvMEntry', 'ServerBrowserEntry', 'TrainingEntry', 'CreateServerEntry']) {
      const p = blockProps(words, source, name);
      if (!p) continue;
      const token = (k: string) => {
        const raw = p.get(k) ?? '';
        return raw.startsWith('#') ? text(source, raw.slice(1), raw.slice(1)) : raw;
      };
      fill.embeds.set(at(PLAYLIST_FILE, name), [
        {
          file: PLAYLIST_ENTRY_FILE,
          vars: {
            button_token: token('button_token'),
            button_command: p.get('button_command') ?? '',
            desc_token: token('desc_token'),
          },
          panels: { modeimage: { image: p.get('image_name') ?? '' } },
        },
      ]);
    }
  },

  casual({ source, flow }, fill) {
    const file = PANEL_FILE.casual;
    fill.embeds.set(at(file, 'criteria'), [{ file: CASUAL_FILE }]);
    // Casual ranks are the game's servers'.
    for (const n of ['RankImage', 'RankPanel']) fill.gate.set(at(CASUAL_FILE, n), false);
    const count = flow.modes.size;
    fill.vars.set(
      'selected_maps_count',
      count === 1
        ? text(source, 'TF_Casual_SelectedMaps_Singular', '%s1 map selected', count)
        : text(source, 'TF_Casual_SelectedMaps_Plural', '%s1 maps selected', count),
    );
    const list = blockProps(source.readText(CATEGORY_FILE) ?? '', source, 'MatchmakingCategoryPanel');
    const tall = list?.num('collapsed_height', CATEGORY_TALL) ?? CATEGORY_TALL;
    const wide = casualListWide(source);
    fill.embeds.set(
      at(CASUAL_FILE, 'GameModesList'),
      CASUAL_MODES.map((mode, i) => {
        const w = MODE_WORDS[mode];
        return {
          file: CATEGORY_FILE,
          // The rows' files size themselves against a 50-unit panel (`p1.17`).
          at: { x: 0, y: i * tall, w: wide, h: list?.num('tall', 50) ?? 50 },
          vars: { title_token: text(source, w.token, w.name), desc_token: text(source, `${w.token}_Desc`, w.desc) },
          panels: {
            bgimage: { image: `illustrations/gamemode_${w.image}` },
            // The whole row ticks the mode: this game's Casual list has no maps to unfold.
            topcontainer: { command: `_mode ${mode}` },
            checkbutton: { command: `_mode ${mode}` },
            entrytogglebutton: { command: '' },
          },
        };
      }),
    );
  },

  'mvm-modes'() {
    /* its two buttons are the file's */
  },

  mvm({ source, flow }, fill) {
    const file = PANEL_FILE.mvm;
    const { mannUp, step, tour } = flow.mvm;
    const missions = step === 'missions';
    fill.embeds.set(at(file, 'criteria'), [{ file: MVM_CRITERIA_FILE }]);
    // UpdateFlowControlButtonsVisibility
    const show = (name: string, on: boolean) => fill.gate.set(at(file, name), on);
    show('BootCampQueueButton', missions && !mannUp);
    show('MannUpQueueButton', missions && mannUp);
    show('BackButton', missions && mannUp);
    show('NextButton', !missions);
    // CMVMCriteriaPanel::WriteControls
    const box = (name: string, on: boolean) => fill.gate.set(at(MVM_CRITERIA_FILE, name), on);
    box('MvMTourOfDutyGroupBox', !missions);
    box('MannUpTourLootDescriptionBox', !missions);
    box('MvMSelectChallengeGroupBox', missions);
    box('MvMEconItemsGroupBox', false);
    box('MvMPracticeGroupBox', missions);
    box('GreyOutPanel', false);
    box('TourLevelImage', false);
    const t = MVM_TOURS[tour] ?? MVM_TOURS[0];
    fill.vars.set(
      'tour_name',
      missions && mannUp ? text(source, t.token, t.name) : text(source, 'TF_MvM_Missions', 'Missions'),
    );
    fill.vars.set('complete_heading', text(source, 'TF_MvM_Difficulty', 'Difficulty'));
    fill.vars.set('tour_level', '');
    fill.vars.set('tour_loot_detail', text(source, `${t.token}_LootDescription`, ''));
  },
};

/** `GameModesList`'s width inside the criteria panel, in virtual units (its file sizes it by its parents). */
function casualListWide(source: SceneSource): number {
  const criteria = blockProps(source.readText(PANEL_FILE.casual) ?? '', source, 'criteria')?.num('wide', 270) ?? 270;
  const inner = blockProps(source.readText(CASUAL_FILE) ?? '', source, 'PlaylistBGPanel');
  const share = /^p([\d.]+)$/.exec(inner?.get('wide') ?? '');
  const parent = share ? criteria * Number(share[1]) : criteria;
  const list = blockProps(source.readText(CASUAL_FILE) ?? '', source, 'GameModesList')?.get('wide') ?? '';
  const fillBy = /^f([\d.]+)$/.exec(list);
  return Math.floor(fillBy ? parent - Number(fillBy[1]) : Number(list) || parent);
}

const TICK = '✓';

/** The ticks in Casual's boxes (`CExCheckButton` draws its own). */
function withTicks(input: DashboardInput, scene: Scene): Scene {
  const nodes = scene.nodes.map((n) => {
    if (!n.shown || !n.command?.startsWith('_mode ') || !/check/i.test(n.control)) return n;
    const on = input.flow.modes.has(n.command.slice(6) as Tf2Mode);
    return { ...n, ops: tickOps(input, n.rect, on) };
  });
  return { ...scene, nodes };
}

/** A tick box at the left middle of `rect`. */
function tickOps(input: Common, rect: Rect, on: boolean): DrawOp[] {
  const s = input.source.scheme;
  const size = Math.round(Math.min(rect.h, rect.w, 11 * screenScale(input.screen)));
  const box = { x: rect.x + Math.round(size * 0.25), y: Math.round(rect.y + (rect.h - size) / 2), w: size, h: size };
  const edge = resolveColor(s, 'TanLight') ?? { r: 235, g: 226, b: 202, a: 255 };
  const ops: DrawOp[] = [
    { t: 'rect', rect: box, fill: edge, radius: 0 },
    { t: 'rect', rect: { x: box.x + 1, y: box.y + 1, w: box.w - 2, h: box.h - 2 }, fill: { r: 42, g: 39, b: 37, a: 255 }, radius: 0 },
  ];
  if (on) {
    const op = textOp(input, box, TICK, undefined, { align: 'center', valign: 'middle', color: edge });
    ops.push({ ...op, fontName: 'Verdana', px: Math.round(size * 0.95), weight: 700 });
  }
  return ops;
}

/** The rows `CMVMCriteriaPanel` puts in its two lists: the tours, or the missions with their boxes. */
function withMvmLists(input: DashboardInput, scene: Scene): Scene {
  const { source, flow } = input;
  const scale = screenScale(input.screen);
  const nodes: PanelNode[] = [];
  for (const n of scene.nodes) {
    nodes.push(n);
    const key = (n.keyPath[n.keyPath.length - 1] ?? '').toLowerCase();
    if (!n.shown || (key !== 'tourlist' && key !== 'challengelist')) continue;
    const tours = key === 'tourlist';
    const props = blockProps(source.readText(MVM_CRITERIA_FILE) ?? '', source, key);
    const rows = tours ? MVM_TOURS : MVM_MISSIONS;
    const h = Math.min(Math.trunc((props?.num('linespacing', 23) ?? 23) * scale), Math.floor(n.rect.h / rows.length));
    rows.forEach((row, i) => {
      const rect = { x: n.rect.x, y: n.rect.y + i * h, w: n.rect.w, h };
      const picked = tours ? flow.mvm.tour === i : flow.mvm.missions.has(i);
      const name = `${key}-row${i}`;
      const id = `${n.id}/${name}`;
      const lit = input.hover === id;
      const ops: DrawOp[] = [];
      if (picked || lit)
        ops.push({ t: 'rect', rect, fill: { r: 235, g: 226, b: 202, a: picked ? 40 : 20 }, radius: 0 });
      const box = Math.round(22 * scale);
      ops.push(...tickOps(input, { ...rect, w: box }, picked));
      const cell = (from: number, w: number, words: string) =>
        ops.push(textOp(input, { x: rect.x + from, y: rect.y, w, h }, words, props, { valign: 'middle', font: props?.get('font') ?? 'HudFontSmallest' }));
      const skillAt = tours ? Math.round(189 * scale) : rect.w - Math.round(110 * scale);
      cell(box, skillAt - box - 2, text(source, row.token, row.name));
      cell(skillAt, Math.round(85 * scale), text(source, `TF_MvM_${row.skill}`, row.skill));
      if (tours) {
        cell(Math.round(279 * scale), Math.round(60 * scale), '0 / 6');
        cell(Math.round(355 * scale), Math.round(30 * scale), '0');
      }
      nodes.push({
        id,
        file: n.file,
        keyPath: [...n.keyPath, name],
        name,
        control: 'SectionedListPanelRow',
        rect,
        z: n.z,
        visible: true,
        shown: true,
        isFrame: false,
        parentId: n.id,
        clip: n.clip,
        source: n.source,
        command: `${tours ? '_tour' : '_mission'} ${i}`,
        ops,
      });
    });
  }
  return { ...scene, nodes };
}

/* ── joining: the message of the day and the map's page ── */

export interface MotdInput extends Common {
  title?: string;
  /** The server's motd.txt. */
  body: string;
}

export function buildMotd(input: MotdInput): FlowScene {
  const fill = newFill();
  // CTFTextWindow: the text of a plain-text MOTD; the page of a web one and the 3D room are not drawn.
  for (const n of ['TextMessage', 'MessageTitle', 'HTMLMessage', 'MenuBG']) fill.gate.set(at(MOTD_FILE, n), false);
  if (input.title) fill.set.set(at(MOTD_FILE, 'TFMessageTitle'), { labeltext: input.title });
  const scene = withParagraph(input, build(input, [MOTD_FILE], fill), MOTD_FILE, 'TFTextMessage', input.body);
  return { scene, targets: targetsOf(scene, input.screen, (_n, c) => (c === 'okay' ? request('continue') : null)) };
}

export interface MapInfoInput extends Common {
  /** The BSP name, and how the page titles it. */
  map: string;
  title: string;
  mode: Tf2Mode | 'mvm' | null;
  /** Whether a texture is there (undefined: still loading). */
  hasImage?: (path: string) => boolean | undefined;
  /** What to say about a map the game has no text for. */
  fallback: string;
}

const DESCRIPTION: Readonly<Record<Tf2Mode | 'mvm', string>> = {
  cp_ad: 'cp',
  cp: 'cp',
  ctf: 'ctf',
  koth: 'koth',
  pl: 'payload',
  arena: 'arena',
  mvm: 'mvm',
};

export function buildMapInfo(input: MapInfoInput): FlowScene {
  const { source, map, mode } = input;
  const fill = newFill();
  fill.vars.set('mapname', input.title);
  fill.vars.set(
    'gamemode',
    mode === 'mvm'
      ? text(source, 'Gametype_MVM', 'Mann vs. Machine')
      : mode
        ? text(source, MODE_WORDS[mode].token, MODE_WORDS[mode].name)
        : '',
  );
  const photo = `maps/menu_photos_${map.toLowerCase()}`;
  fill.set.set(at(MAP_INFO_FILE, 'MapImage'), { image: photo, scaleimage: '1' });
  fill.gate.set(at(MAP_INFO_FILE, 'MapImage'), input.hasImage?.(`materials/vgui/${photo}`) === true);
  fill.gate.set(at(MAP_INFO_FILE, 'MenuBG'), false);
  fill.gate.set(at(MAP_INFO_FILE, 'MapInfoWatchIntro'), false);
  const strings = source.strings;
  // CTFMapInfoMenu::LoadMapPage: the map's own words, else its mode's.
  const words =
    strings.get(`${map.toLowerCase()}_description`) ??
    (mode ? strings.get(`default_${DESCRIPTION[mode]}_description`) : undefined) ??
    input.fallback;
  const scene = withParagraph(input, build(input, [MAP_INFO_FILE], fill), MAP_INFO_FILE, 'MapInfoText', words);
  return {
    scene,
    targets: targetsOf(scene, input.screen, (_n, c) => (c === 'continue' ? request('continue') : c === 'back' ? request('back') : null)),
  };
}

/** `CExRichText`: the words its code inserts. */
export function withParagraph(input: Common, scene: Scene, file: string, name: string, words: string): Scene {
  const props = blockProps(input.source.readText(file) ?? '', input.source, name);
  const key = name.toLowerCase();
  return {
    ...scene,
    nodes: scene.nodes.map((n) =>
      n.shown && (n.keyPath[n.keyPath.length - 1] ?? '').toLowerCase() === key
        ? { ...n, ops: [textOp(input, n.rect, words.replace(/\\n/g, '\n'), props, { wrap: true })] }
        : n,
    ),
  };
}

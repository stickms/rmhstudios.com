/**
 * TF2's main menu as the game shows it, and the same screen behind Esc in a match: `CHudMainMenuOverride`
 * (tf_hud_mainmenuoverride.cpp) with everything its classes put into resource/ui/mainmenuoverride.res:
 *
 *   - the background and the character of the day (holiday.ts), never in a match;
 *   - the rank (`CPvPRankPanel`: pvpcasualrankpanel.res), the featured items (`CCyclingAdContainerPanel`:
 *     econ/cyclingadcontainer.res with an econ/itemaddefault.res per item), and the friends
 *     (`CSteamFriendsListPanel`: a steamfriendpanel.res per friend);
 *   - every button the file places, with its tooltip, and the entries of resource/gamemenu.res: one that
 *     names a panel of the file dresses that panel; any other is a `button_kv` button in the stack.
 *
 * What a player's account would fill (rank, friends, prices, news) is sample data, so its panels can be seen
 * and edited. menus/game-menu.ts is this port's own menu, which lists what the browser game offers; this one
 * is for editing a HUD, so it shows what TF2 shows. Pure; tested in menu-screens.test.ts.
 */

import { imagePath, parseCached, type SceneEmbed } from '@/lib/tf2-hud/scene/build';
import type { KvNode } from '@/lib/tf2-hud/kv/types';
import { activeEntries, propsOf } from '@/lib/tf2-hud/kv/props';
import type { Scene } from '@/lib/tf2-hud/scene/types';
import { screenScale, type Rect } from '@/lib/tf2-hud/layout/geometry';
import { pickFont } from '@/lib/tf2-hud/scheme/scheme';
import { blockProps } from '../custom-hud/block-props';
import type { SceneSource } from '../custom-hud/scene';
import { lineWidthOf } from '@/lib/tf2-hud/scene/paint';
import { backgroundImage, GAME_MENU_FILE, MAIN_MENU_FILE, parseGameMenu } from '../menus/game-menu';
import { at, build, newFill, targetsOf, text, type Common, type Fill, type FlowScene, type FlowTarget } from './flow-scene';
import type { PanelShow } from '../../render/panels/panel-stage';
import { fillRankPanel, RANK_FILES, rankBadge, withSegments, type RankType } from './rank';
import { POPUP_FILE, popupFile, type PopupItem } from './popup';
import { shapeCondition, type MenuLook } from './holiday';

const ui = (name: string) => `resource/ui/${name}.res`;
export const FRIEND_FILE = ui('steamfriendpanel');
export const ADS_FILE = ui('econ/cyclingadcontainer');
export const AD_FILE = ui('econ/itemaddefault');
/** The `button_kv` buttons, in a file of their own (never read from disk). */
const ENTRIES_FILE = ui('_rmh_mainmenu_entries');
/** The menu a press opens (vgui `Menu`), likewise. */

export const MAIN_MENU_FILES: readonly string[] = [...RANK_FILES, FRIEND_FILE, ADS_FILE, AD_FILE];

/** `CCyclingAdContainerPanel`: how long an item stays (seconds). */
export const AD_SECONDS = 10;

export interface MenuNews {
  header: string;
  title: string;
  date: string;
  body: string;
}

export interface MainMenuInput extends Common {
  /** Behind it a match runs (Esc). */
  inGame: boolean;
  look: MenuLook;
  /** The console background a day without a holiday has (`background_upward`). */
  background: string;
  /** Which featured item shows; any integer. */
  ad: number;
  /** The news panel is open. */
  news: MenuNews | null;
  hasImage?: (path: string) => boolean | undefined;
  /** The badge was pressed: how it answers (`medal_clicked`). */
  medal?: PanelShow['play'];
  /** Whose rank the panel shows (`tf_mainmenu_match_panel_type`). */
  rank?: RankType;
  /** The menu opened over the screen. */
  popup?: MenuPopup | null;
}


/** What the rank's gear opens, or a friend: with the button it hangs from. */
export type MenuPopup = { kind: 'rank'; at: string } | { kind: 'friend'; at: string; friend: number };

/* ───────────────────────── sample account ───────────────────────── */

type Status = 'tf2' | 'other' | 'online' | 'away' | 'offline';
/** Names TF2 gives its own bots (tf_bot.cpp), as `CSteamFriendsListPanel` sorts them: in the game first. */
const FRIENDS: readonly { name: string; status: Status; cls: string }[] = [
  { name: 'Saxton Hale', status: 'tf2', cls: 'soldier' },
  { name: 'Archimedes!', status: 'tf2', cls: 'medic' },
  { name: 'Mentlegen', status: 'other', cls: 'spy' },
  { name: 'Tiny Baby Man', status: 'online', cls: 'heavy' },
  { name: 'Crazed Gunman', status: 'online', cls: 'sniper' },
  { name: 'Kill Me', status: 'away', cls: 'pyro' },
  { name: 'Ribs Grow Back', status: 'offline', cls: 'demoman' },
  { name: 'Totally Not A Bot', status: 'offline', cls: 'engineer' },
];
const STATUS: Readonly<Record<Status, readonly [token: string, words: string, color: string]>> = {
  tf2: ['TF_Friends_PlayingTF2', 'Playing TF2', 'CreditsGreen'],
  other: ['TF_Friends_PlayingOther', 'Playing other game', 'ProgressBarBlue'],
  online: ['TF_Friends_Online', 'Online', 'ProgressBarBlue'],
  away: ['TF_Friends_Away', 'Away', 'ProgressBarBlue'],
  offline: ['TF_Friends_Offline', 'Offline', 'QuestMap_InactiveGrey'],
};
const SAMPLE_PRICE = '$2.49';

/* ───────────────────────── words ───────────────────────── */

/** `lambdaAddTooltip` in ApplySchemeSettings: what the icon buttons are called. */
const TOOLTIPS: Readonly<Record<string, readonly [token: string, words: string]>> = {
  commentarybutton: ['MMenu_Tooltip_Commentary', 'Developer Commentary'],
  coachplayersbutton: ['MMenu_Tooltip_Coach', 'Be a Coach'],
  reportbugbutton: ['MMenu_Tooltip_ReportBug', 'Report a Bug'],
  achievementsbutton: ['MMenu_Tooltip_Achievements', 'View Achievements'],
  newuserforumsbutton: ['MMenu_Tooltip_NewUserForum', 'New User Forum'],
  replaybutton: ['MMenu_Tooltip_Replay', 'Replays'],
  workshopbutton: ['MMenu_Tooltip_Workshop', 'Workshop'],
  settingsbutton: ['MMenu_Tooltip_Options', 'Options'],
  tf2settingsbutton: ['MMenu_Tooltip_AdvOptions', 'Advanced Options'],
};
/** What a picture button with no tooltip in the game is called, for screen readers. */
const NAMES: Readonly<Record<string, readonly [token: string, words: string]>> = {
  watch_stream: ['MMenu_Stream_LiveStream', 'Live streams'],
  questlog: ['TF_Quest_Title', 'Contracts'],
  motd_show: ['MMenu_MOTD_Show', 'Messages'],
  motd_hide: ['GameUI_Close', 'Close'],
  open_rank_type_menu: ['TF_Competitive_Ranks', 'Ranks'],
  prev: ['TF_PreviousPage', 'Previous item'],
  next: ['TF_NextPage', 'Next item'],
};

/** `command` as the menu passes it on: lower case, without `engine `. */
export const plainCommand = (raw: string): string =>
  raw.trim().toLowerCase().replace(/^engine\s+/, '').replace(/\s+/g, ' ');

/* ───────────────────────── gamemenu.res ───────────────────────── */

const quoted = (s: string) => `"${s.replace(/["\\\r\n]/g, ' ')}"`;
const childBlock = (block: KvNode, env: SceneSource['env'], name: string) =>
  activeEntries(block, env).find((c) => c.children && c.key.text.toLowerCase() === name);

interface Entries {
  /** The `button_kv` buttons' file, or null when gamemenu.res adds none. */
  file: string | null;
  tooltips: Map<string, string>;
}

/** `LoadMenuEntries`, `OnUpdateMenu` and the stacking in `PerformLayout`. */
function menuEntries(input: MainMenuInput, menu: string, fill: Fill): Entries {
  const { source, inGame } = input;
  const { env } = source;
  const top = parseCached(menu).roots.find((n) => n.children);
  const blocks = top ? activeEntries(top, env).filter((e) => e.children) : [];
  const frame = blocks[0];
  const props = frame ? propsOf(frame, { env }) : undefined;
  const template = frame ? childBlock(frame, env, 'button_kv') : undefined;
  const inner = template?.open && template.close ? menu.slice(template.open.end, template.close.start) : '';
  const tall = template ? propsOf(template, { env }).num('tall', 26) : 26;
  const step = tall + (props?.num('button_y_delta', 0) ?? 0);
  const x = props?.num('button_x_offset', 0) ?? 0;
  let y = props?.num('button_y', 0) ?? 0;
  const tooltips = new Map<string, string>();
  const made: string[] = [];
  parseGameMenu(source.readText(GAME_MENU_FILE), env).forEach((e, i) => {
    const on = !(e.onlyInGame && !inGame) && !(e.onlyAtMenu && inGame) && !e.special;
    if (!e.command) {
      if (on) y += 20;
      return;
    }
    const own = blocks.find((b) => b.key.text.toLowerCase() === e.name.toLowerCase());
    // A panel of the file by that name (an EditablePanel holding a SubButton) becomes the entry's button.
    const custom = own && !/button$/i.test(propsOf(own, { env }).get('controlname') ?? 'EditablePanel');
    const name = custom ? own.key.text : `${e.name}_${i}`;
    const file = custom ? MAIN_MENU_FILE : ENTRIES_FILE;
    fill.gate.set(at(file, name), on);
    if (e.tooltip) tooltips.set(name.toLowerCase(), e.tooltip);
    fill.set.set(at(file, `${name}/SubButton`), { labeltext: e.label ?? '<unknown>', command: e.command });
    if (e.subimage) fill.set.set(at(file, `${name}/SubButton/SubImage`), { image: e.subimage });
    if (custom || !on) return;
    fill.set.set(at(file, name), { xpos: `c${x < 0 ? '' : '+'}${x}`, ypos: String(y) });
    y += step;
    made.push(`${quoted(name)} { "ControlName" "EditablePanel" ${inner} }`);
  });
  if (!made.length) return { file: null, tooltips };
  const full = '"xpos" "0" "ypos" "0" "wide" "f0" "tall" "f0"';
  return {
    file: `"${ENTRIES_FILE}" { "RmhMenuEntries" { "ControlName" "EditablePanel" "fieldName" "RmhMenuEntries" ${full} } ${made.join('\n')} }`,
    tooltips,
  };
}

/* ───────────────────────── featured items ───────────────────────── */

interface Ad {
  item: string;
  market: boolean;
  name: boolean;
  words: boolean;
  background: boolean;
}

/** `CyclingAd`'s `items`. */
export function menuAds(source: SceneSource): Ad[] {
  const menu = source.readText(MAIN_MENU_FILE);
  const top = menu ? parseCached(menu).roots.find((n) => n.children) : undefined;
  const { env } = source;
  const find = (entries: readonly KvNode[]): KvNode | undefined => {
    for (const e of entries) {
      if (!e.children) continue;
      if (e.key.text.toLowerCase() === 'cyclingad') return e;
      const hit = find(activeEntries(e, env));
      if (hit) return hit;
    }
    return undefined;
  };
  const items = top ? childBlock(find(activeEntries(top, env)) ?? top, env, 'items') : undefined;
  return (items ? activeEntries(items, env) : []).flatMap((e) => {
    if (!e.children) return [];
    const p = propsOf(e, { env });
    const item = p.get('item');
    return item
      ? [
          {
            item,
            market: p.bool('show_market', true),
            name: p.bool('show_name', true),
            words: p.bool('show_ad_text', true),
            background: p.bool('show_background', true),
          },
        ]
      : [];
  });
}

const tokensByWords = new WeakMap<ReadonlyMap<string, string>, Map<string, string>>();
/** An item of the schema by its English name: its words in the player's language, and what its ad says. */
export function itemWords(source: SceneSource, item: string): { name: string; ad: string } {
  const { strings } = source;
  const stem = item.replace(/[^\p{L}\p{N}]/gu, '');
  let token = [`tf_${stem}`, `tf_tool_${stem}`, `tf_${stem.replace(/^MapToken/, 'maptoken_')}`]
    .map((k) => k.toLowerCase())
    .find((k) => strings.has(k));
  if (!token) {
    let index = tokensByWords.get(strings);
    if (!index) {
      index = new Map();
      for (const [k, v] of strings) if (k.startsWith('tf_') && !index.has(v)) index.set(v, k);
      tokensByWords.set(strings, index);
    }
    token = index.get(item);
  }
  const get = (suffix: string) => (token ? strings.get(`${token}${suffix}`) : undefined);
  return { name: get('') ?? item, ad: get('_adtext') ?? get('_desc') ?? '' };
}

/** The item the ad at `index` shows, for the page to lay its icon over the `ItemIcon` panel. */
export function adAt(source: SceneSource, index: number): Ad | null {
  const ads = menuAds(source);
  return ads.length ? ads[((index % ads.length) + ads.length) % ads.length] : null;
}

/** The game's own picture of an item, where one is in the HUD's files (`backpack/…`). */
function adImage(item: string): string | null {
  const map = /^Map Token (.+)$/.exec(item)?.[1];
  if (map) return `../backpack/player/items/all_class/stamp_${map.toLowerCase().replace(/[^a-z0-9]+/g, '_')}_large`;
  return /\bCase$/.test(item) ? '../backpack/player/items/crafting/crate' : null;
}

function fillAd(input: MainMenuInput, fill: Fill): void {
  const { source } = input;
  const ad = adAt(source, input.ad);
  fill.embeds.set(at(MAIN_MENU_FILE, 'CyclingAd'), [{ file: ADS_FILE }]);
  fill.gate.set(at(ADS_FILE, 'FadeTransition'), false);
  if (!ad) return;
  const words = itemWords(source, ad.item);
  const file = source.readText(AD_FILE) ?? '';
  const name = blockProps(file, source, 'ItemName');
  const font = pickFont(source.scheme, name?.get('font') ?? 'AdFont_ItemName', input.screen.h);
  const nameTall = (font?.px ?? 12) / screenScale(input.screen);
  const image = adImage(ad.item);
  const drawn = !!image && input.hasImage?.(imagePath(image)) === true;
  fill.embeds.set(at(ADS_FILE, 'AdsContainer'), [
    {
      file: AD_FILE,
      vars: { item_name: words.name, item_ad_text: words.ad.replace(/\\n/g, '\n'), price: SAMPLE_PRICE },
      panels: {
        buybutton: { visible: ad.market ? '0' : '1' },
        marketbutton: { visible: ad.market ? '1' : '0' },
        itemname: { visible: ad.name ? '1' : '0' },
        background: { visible: ad.background ? '1' : '0' },
        scrollableitemtext: { visible: ad.words ? '1' : '0', ypos: String((name?.num('ypos', 5) ?? 5) + nameTall) },
        itemadtext: { tall: '200' },
        ...(drawn ? { itemicon: { controlname: 'ImagePanel', image, scaleimage: '1' } } : {}),
      },
    },
  ]);
}

/* ───────────────────────── rank and friends ───────────────────────── */

function fillFriends({ source }: MainMenuInput, fill: Fill): void {
  const menu = source.readText(MAIN_MENU_FILE) ?? '';
  const list = blockProps(menu, source, 'SteamFriendsList');
  if (!list) return;
  const cell = blockProps(menu, source, 'friendpanel_kv');
  const w = cell?.num('wide', 110) ?? 110;
  const h = cell?.num('tall', 20) ?? 20;
  const columns = Math.max(1, list.num('columns_count', 1));
  const place = (i: number): Rect => ({
    x: (i % columns) * (w + list.num('column_gap', 0)) + list.num('inset_x', 0),
    y: Math.floor(i / columns) * (h + list.num('row_gap', 0)) + list.num('inset_y', 0),
    w,
    h,
  });
  fill.embeds.set(
    at(MAIN_MENU_FILE, 'SteamFriendsList'),
    FRIENDS.map(({ name, status, cls }, i): SceneEmbed => {
      const [token, words, color] = STATUS[status];
      return {
        file: FRIEND_FILE,
        at: place(i),
        vars: { name, status: text(source, token, words) },
        panels: {
          statuslabel: { fgcolor_override: color },
          // A stand-in for the friend's picture on Steam.
          avatar: { controlname: 'ImagePanel', image: `class_portraits/${cls}`, scaleimage: '1' },
          interactbutton: { visible: status === 'offline' ? '0' : '1' },
        },
      };
    }),
  );
}

/* ───────────────────────── a press's menu ───────────────────────── */

/** `CSteamFriendPanel::OnCommand` and `open_rank_type_menu`: what the menu lists, each with its command. */
export function popupItems(source: SceneSource, popup: MenuPopup): PopupItem[] {
  const item = (token: string, words: string, command: string) => ({ label: text(source, token, words), command });
  if (popup.kind === 'rank')
    return [
      item('TF_Matchmaking_HeaderCasual', 'Casual', 'view_match_rank_casual'),
      item('TF_Matchmaking_HeaderCompetitive', 'Competitive', 'view_match_rank_comp'),
    ];
  const { status } = FRIENDS[popup.friend] ?? FRIENDS[0];
  return [
    ...(status === 'tf2' ? [item('TF_Friends_JoinParty', 'Join party', 'context_joinparty')] : []),
    item('TF_Friends_InviteParty', 'Invite to party', 'context_inviteparty'),
    item('TF_Friends_SendMessage', 'Send message', 'context_sendmessage'),
  ];
}

export const friendName = (i: number): string => FRIENDS[i]?.name ?? '';

/* ───────────────────────── the screen ───────────────────────── */

/** Panels the game keeps off this screen until something happens (a notification, a prompt, VR). */
const OFF = [
  'mouseoveritempanel',
  'Notifications_ShowButtonPanel',
  'Notifications_Panel',
  'VRBGPanel',
  'VRModeButton',
  'CompetitiveAccessInfoPanel',
  'SafeMode',
  'ShowPromoCodesButton',
  'StoreHasNewItemsImage',
  'BackToReplaysButton',
  'icon_generator',
  // The mod SDK's copies; the game's own SettingsButton and TF2SettingsButton are the ones on screen.
  'SettingsButtonSDK',
  'TF2SettingsButtonSDK',
];

export function buildMainMenu(input: MainMenuInput): FlowScene | null {
  const { source, screen, inGame, look, news } = input;
  const menu = source.readText(MAIN_MENU_FILE);
  if (menu === undefined) return null;
  const fill = newFill();
  const conditions = new Set([...look.conditions, shapeCondition(screen)]);
  fill.conditions = conditions;
  const show = (name: string, on: boolean) => fill.gate.set(at(MAIN_MENU_FILE, name), on);
  for (const name of OFF) show(name, false);
  show('QuitButton', !inGame);
  show('DisconnectButton', inGame);

  // By path: the featured items' frame holds a `Background` of its own.
  const holiday = dressed(source, menu, conditions);
  const root = (name: string, props: Record<string, string>) => {
    const own = blockProps(menu, source, name);
    if (own) fill.set.set(at(MAIN_MENU_FILE, name), props);
  };
  fill.vars.set('motdheader', news?.header ?? '');
  fill.vars.set('motdtitle', news?.title ?? '');
  fill.vars.set('motddate', news?.date ?? '');
  fill.vars.set('motdtext', news?.body ?? '');
  show('MOTD_Panel', !!news);
  show('MOTD_URLButton', false);
  root('MOTD_HeaderLabel', { bgcolor_override: '183 108 58 255', paintbackground: '1' });
  root('MOTD_TitleImage', { image: '../logo/new_tf2_logo', scaleimage: '1', xpos: '0', ypos: '44', wide: '250', tall: '62' });
  root('TFCharacterImage', { image: look.character ?? '' });
  show('TFCharacterImage', !inGame && !!look.character);

  for (const name of ['RankPanel', 'RankModelPanel']) fillRankPanel(input, fill, MAIN_MENU_FILE, name, input.rank);
  for (const n of ['NoGCMessage', 'NoGCImage', 'RankBorder']) fill.gate.set(at(MAIN_MENU_FILE, n), false);
  fillFriends(input, fill);
  fillAd(input, fill);
  const entries = menuEntries(input, menu, fill);
  // The top-level Background only: its image is the holiday's, or the console background of any other day.
  const backdrop: Record<string, string> = {
    visible: inGame ? '0' : '1',
    ...(holiday ? {} : { image: backgroundImage(input.background, screen) }),
  };
  const draw = (popup: string | null) => {
    const made = new Map([
      [ENTRIES_FILE, entries.file],
      [POPUP_FILE, popup],
    ]);
    const from: Common = { ...input, source: { ...source, readText: (p) => made.get(p) ?? source.readText(p) } };
    const files = [MAIN_MENU_FILE, ...[...made].flatMap(([name, file]) => (file ? [name] : []))];
    return build(from, files, fill, (file, path) =>
      file === MAIN_MENU_FILE && path.length === 2 && path[1].toLowerCase() === 'background' ? backdrop : undefined,
    );
  };
  let scene = draw(null);
  const { popup } = input;
  const opener = popup && scene.nodes.find((n) => n.id === popup.at)?.rect;
  if (popup && opener) scene = draw(popupFile(input, popupItems(input.source, popup), opener));
  scene = withSegments(input, scene);

  // The arrows come out while the pointer is on the item; without one they are still buttons, just not drawn.
  const onAd = !!input.hover && [ADS_FILE, AD_FILE].some((f) => input.hover?.startsWith(`${f}#`));
  const targets = targetsOf(scene, screen, (_n, command) => ({ kind: 'command', command: plainCommand(command) }));
  for (const t of targets) {
    const node = scene.nodes.find((n) => n.id === t.id);
    const owner = (node?.keyPath[1] ?? t.name).toLowerCase();
    t.minor = t.file === FRIEND_FILE;
    if (t.minor) {
      const i = friendAt(targets, t);
      t.label = friendName(i);
      t.action = { kind: 'command', command: `open_menu ${i}` };
    } else if (!/\p{L}{2,}/u.test(t.label)) t.label = nameOf(source, entries.tooltips, owner, t);
  }
  if (!onAd)
    scene = {
      ...scene,
      nodes: scene.nodes.map((n) => (n.file === ADS_FILE && (n.command === 'prev' || n.command === 'next') ? { ...n, ops: [] } : n)),
    };
  const tip = targets.find((t) => t.id === input.hover);
  const tipOwner = tip && (scene.nodes.find((n) => n.id === tip.id)?.keyPath[1] ?? '').toLowerCase();
  if (tip && tipOwner && (TOOLTIPS[tipOwner] || entries.tooltips.has(tipOwner)))
    scene = withTooltip(input, scene, nameOf(source, entries.tooltips, tipOwner, tip), tip.rect);
  return { scene, targets, shows: { rankmodel: { ...rankBadge(input.rank), play: input.medal } } };
}

const friendAt = (targets: readonly FlowTarget[], t: FlowTarget) => targets.filter((o) => o.file === FRIEND_FILE).indexOf(t);

/** Whether the file has a background of its own for the holiday. */
function dressed(source: SceneSource, menu: string, conditions: ReadonlySet<string>): boolean {
  const top = parseCached(menu).roots.find((n) => n.children);
  const block = top ? childBlock(top, source.env, 'background') : undefined;
  if (!block) return false;
  const image = (b: KvNode) => propsOf(b, { env: source.env }).get('image');
  if (image(block)) return true;
  return activeEntries(block, source.env).some((c) => c.children && conditions.has(c.key.text.toLowerCase()) && !!image(c));
}

function nameOf(source: SceneSource, tooltips: ReadonlyMap<string, string>, owner: string, t: FlowTarget): string {
  const own = tooltips.get(owner);
  if (own) return own.startsWith('#') ? text(source, own.slice(1), own.slice(1)) : own;
  const known = TOOLTIPS[owner] ?? (t.action.kind === 'command' ? NAMES[t.action.command] : undefined);
  return known ? text(source, ...known) : t.name;
}

/** `CMainMenuToolTip`: `TooltipPanel` sized to its words, by the button (the game: by the pointer). */
function withTooltip(input: MainMenuInput, scene: Scene, words: string, by: Rect): Scene {
  const { source, screen } = input;
  const label = blockProps(source.readText(MAIN_MENU_FILE) ?? '', source, 'TipLabel');
  const scale = screenScale(screen);
  const px = pickFont(source.scheme, label?.get('font') ?? 'HudFontSmallBold', screen.h)?.px ?? 14 * scale;
  const font = pickFont(source.scheme, label?.get('font') ?? 'HudFontSmallBold', screen.h);
  // The measure is a guess until the font has loaded: never under half a letter's height a letter.
  const drawn = font ? lineWidthOf(words, { fontName: font.def.name, px: font.px, weight: font.def.weight }) : 0;
  const wide = Math.ceil(Math.max(drawn * 1.04, words.length * px * 0.5) / scale) + 2;
  const pad = label?.num('xpos', 20) ?? 20;
  const w = wide + pad * 2;
  const h = (label?.num('tall', 30) ?? 30) + (label?.num('ypos', 5) ?? 5) * 2;
  const x = Math.max(0, Math.min((by.x + by.w / 2) / scale - w / 2, screen.w / scale - w));
  const y = Math.max(0, by.y / scale - h - 2);
  const fill = newFill();
  fill.gate.set(at(MAIN_MENU_FILE, 'TooltipPanel'), true);
  fill.set.set(at(MAIN_MENU_FILE, 'TooltipPanel'), { xpos: String(Math.round(x)), ypos: String(Math.round(y)), wide: String(w), tall: String(h) });
  fill.set.set(at(MAIN_MENU_FILE, 'TipLabel'), { wide: String(wide) });
  fill.vars.set('tiptext', words);
  fill.vars.set('tipsubtext', '');
  const alone = build(input, [MAIN_MENU_FILE], fill).nodes.filter((n) => (n.keyPath[1] ?? '').toLowerCase() === 'tooltippanel');
  return { ...scene, nodes: [...scene.nodes, ...alone.map((n) => ({ ...n, id: `${n.id}~tip` }))] };
}

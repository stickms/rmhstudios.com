/**
 * What the main menu's buttons open, drawn from the HUD's own files as TF2's classes fill them:
 *
 *   - Items: `CCharacterInfoPanel` (charinfopanel.res) with its class picker (charinfoloadoutsubpanel.res),
 *     and from there the backpack (econ/backpackpanel.res), crafting (craftingpanel.res), the Mann Co.
 *     Catalog (charinfoarmorysubpanel.res) and trading (econ/tradingstartdialog.res), and a class's own
 *     loadout (`CClassLoadoutPanel`, classloadoutpanel.res), whose items and class model the page lays over it;
 *   - Shop: `CTFStorePanel2` (econ/store/v2): the front page, the pages of items, and the cart;
 *   - Quit: `CTFGenericConfirmDialog` (econ/confirmdialog.res).
 *
 * The items are real ones from the game's schema, picked for the look of it: a browser cannot read a Steam
 * account's inventory, and prices are samples. `openMenu` and `menuStep` are the behaviour, `buildMenuScreen`
 * the picture, with the icons (which the HUD's files do not have) as a list for the page to lay over it.
 * Pure; tested in menu-screens.test.ts.
 */

import { parseCached, TEXT_KEY, type SceneEmbed } from '@/lib/tf2-hud/scene/build';
import { lineWidthOf } from '@/lib/tf2-hud/scene/paint';
import { kvAt } from '@/lib/tf2-hud/kv/query';
import type { KvNode } from '@/lib/tf2-hud/kv/types';
import { propsOf, type Props } from '@/lib/tf2-hud/kv/props';
import { screenScale, type Rect } from '@/lib/tf2-hud/layout/geometry';
import { pickFont } from '@/lib/tf2-hud/scheme/scheme';
import { classBit, TF_CLASSES, type CatalogItem, type Quality, type TfClass } from '@/lib/tf2-loadout/catalog-types';
import type { SceneSource } from '../custom-hud/scene';
import { at, build, newFill, targetsOf, text, type Common, type Fill, type FlowScene, type FlowTarget, type Runtime, tickIn } from './flow-scene';
import { borderShows, comboItems, combosOf, comboWords, listBackpack, listCatalog, listingStep, listStore, type Listing, type Owned } from './listing';
import { POPUP_FILE, popupFile } from './popup';
import { slotPositions } from '../menus/loadout-layout';
import { STATS_EMBEDDED_FILE } from './loading-files';
import { fillStats, fillTip } from './stats-scene';
import {
  buildOther,
  closesOther,
  CONTRACTS_FILE,
  fillContracts,
  fillWorkshop,
  OTHER_COMMANDS,
  OTHER_SCREEN_FILES,
  noReplays,
  REPLAYS_FILE,
  REPLAYS_PAGE_FILE,
  WORKSHOP_FILE,
  type OtherKind,
} from './other-screens';
import {
  fillPlayers,
  isPlayerView,
  PLAYER_COMMANDS,
  PLAYER_DIALOG_FILES,
  playerStep,
  reasons,
  withPlayers,
  type DialogPlayer,
  type PlayerView,
} from './player-dialogs';
import { explanationStep, fillExplanation, inExplanation, withTail } from './explanations';

const ui = (name: string) => `resource/ui/${name}.res`;
const INFO_FILE = ui('charinfopanel');
const CLASSES_FILE = ui('charinfoloadoutsubpanel');
const CLASS_LOADOUT_FILE = ui('classloadoutpanel');
const PRESET_FILE = ui('loadoutpresetpanel');
const BACKPACK_FILE = ui('econ/backpackpanel');
const CRAFTING_FILE = ui('craftingpanel');
const ARMORY_FILE = ui('charinfoarmorysubpanel');
const TRADING_FILE = ui('econ/tradingstartdialog');
const STORE_FILE = ui('econ/store/v2/storepanel');
const STORE_HOME_FILE = ui('econ/store/v2/storehome_premium');
const STORE_HOME_BASE = ui('econ/store/v2/storehome_base');
const STORE_PAGE_FILE = ui('econ/store/v2/storepage_items');
const STORE_PAGE_BASE = ui('econ/store/v2/storepage');
const CART_FILE = ui('econ/store/v2/storeviewcartpanel');
const PRICE_FILE = ui('econ/store/v1/storeprice');
const CONFIRM_FILE = ui('econ/confirmdialog');

/** Panels the code makes, in files of their own (never read from disk). */
const TABS = ui('_rmh_menu_tabs');
const CELLS = ui('_rmh_menu_cells');
const NAV = ui('_rmh_menu_nav');
const POPUP = ui('_rmh_menu_popup');

export const MENU_SCREEN_FILES: readonly string[] = [
  ...OTHER_SCREEN_FILES,
  ...PLAYER_DIALOG_FILES,
  INFO_FILE,
  CLASSES_FILE,
  CLASS_LOADOUT_FILE,
  PRESET_FILE,
  BACKPACK_FILE,
  CRAFTING_FILE,
  ARMORY_FILE,
  TRADING_FILE,
  STORE_FILE,
  STORE_HOME_FILE,
  STORE_HOME_BASE,
  STORE_PAGE_FILE,
  STORE_PAGE_BASE,
  CART_FILE,
  PRICE_FILE,
  CONFIRM_FILE,
];

/* ───────────────────────── behaviour ───────────────────────── */

export type StoreTab = 'home' | 'weapons' | 'cosmetics' | 'taunts' | 'tools' | 'maps' | 'bundles';
export const STORE_TABS: readonly StoreTab[] = ['home', 'weapons', 'cosmetics', 'taunts', 'tools', 'maps', 'bundles'];

export interface StoreView extends Listing {
  kind: 'store';
  tab: StoreTab;
  /** The front page's list: featured items or starter packs. */
  sub: number;
  /** The class filter: 0 for all, then `TF_CLASSES` from 1. */
  cls: number;
  page: number;
  /** Item ids, in the order they were added. */
  cart: readonly number[];
  checkout: boolean;
}
export type MenuView =
  /** `help`: the open bubble of its "?", by number. */
  | { kind: 'items'; help?: number }
  /** The ConTracker: its introduction, or its map and rewards, which wait for a connection. */
  | { kind: 'contracts'; screen: 'intro' | 'map' | 'store' }
  | { kind: 'stats'; tip: number }
  | ({ kind: 'backpack'; page: number } & Listing)
  | { kind: 'crafting'; filter: number; recipe: number }
  | ({ kind: 'armory'; page: number; pick: number } & Listing)
  | { kind: 'trading' }
  | { kind: 'loadout'; cls: number; taunts: boolean }
  | { kind: 'quit' }
  | { kind: Exclude<OtherKind, 'contracts'> }
  | PlayerView
  | StoreView;

export const STORE: StoreView = { kind: 'store', tab: 'home', sub: 0, cls: 0, page: 0, cart: [], checkout: false };

/** The screen a main menu command opens (`plainCommand`), when it is one of these. */
export function openMenu(command: string): MenuView | null {
  const players = PLAYER_COMMANDS[command];
  if (players) return players;
  switch (command) {
    case 'open_charinfo':
    case 'open_charinfo_direct':
      return { kind: 'items' };
    case 'open_charinfo_backpack':
      return { kind: 'backpack', page: 0 };
    case 'open_charinfo_crafting':
      return { kind: 'crafting', filter: 0, recipe: 0 };
    case 'open_charinfo_armory':
      return { kind: 'armory', page: 0, pick: 0 };
    case 'open_store':
      return STORE;
    case 'quit':
    case 'quitnoconfirm':
      return { kind: 'quit' };
    default: {
      const kind = OTHER_COMMANDS[command];
      if (kind === 'contracts') return { kind, screen: 'intro' };
      return kind ? { kind } : null;
    }
  }
}

const START = { backpack: { page: 0 }, armory: { page: 0, pick: 0 }, store: { page: 0 } } as const;

/** What a press does: the next screen, null when it closes, undefined when it does nothing here. */
export function menuStep(view: MenuView, command: string, items: readonly CatalogItem[]): MenuView | null | undefined {
  const [verb = '', raw = ''] = command.split(' ');
  const n = Number(raw) || 0;
  if (isPlayerView(view)) return playerStep(view, command);
  if (view.kind === 'items' && view.help !== undefined) {
    const step = command === 'back' ? null : explanationStep(command, view.help);
    if (step !== undefined) return step === null ? { kind: 'items' } : { ...view, help: step };
  }
  if (view.kind === 'backpack' || view.kind === 'armory' || view.kind === 'store') {
    const list = listingStep(view.kind, view, command);
    // Another list starts on its first page; opening a drop-down leaves it where it is.
    if (list) return { ...view, ...list, ...(/^_(search|stock|pick)\b/.test(command) ? START[view.kind] : {}) } as MenuView;
  }
  if (command === 'back' || command === 'close' || command === 'cancel') {
    if (view.kind === 'store' && view.checkout) return { ...view, checkout: false };
    return view.kind === 'loadout' || view.kind === 'backpack' || view.kind === 'crafting' || view.kind === 'armory' || view.kind === 'trading' ? { kind: 'items' } : null;
  }
  if (verb === '_tab' && view.kind !== 'store') return n ? { kind: 'stats', tip: 0.37 } : { kind: 'items' };
  switch (view.kind) {
    case 'items':
      if (command === 'backpack') return { kind: 'backpack', page: 0 };
      if (command === 'crafting') return { kind: 'crafting', filter: 0, recipe: 0 };
      if (command === 'armory') return { kind: 'armory', page: 0, pick: 0 };
      if (command === 'trading') return { kind: 'trading' };
      if (command === 'show_explanations') return { kind: 'items', help: 0 };
      return undefined;
    case 'loadout':
      if (verb === '_preset') return view;
      if (command === 'characterloadout' || command === 'tauntloadout') return { ...view, taunts: command === 'tauntloadout' };
      return undefined;
    case 'stats':
      return command === 'nexttip' ? { ...view, tip: (view.tip + 0.6180339887) % 1 } : undefined;
    case 'backpack': {
      const last = BACKPACK_PAGES - 1;
      if (verb.startsWith('goto_page_')) return { ...view, page: Math.min(last, Number(verb.slice(10)) || 0) };
      if (command === 'nextpage') return { ...view, page: view.page === last ? 0 : view.page + 1 };
      if (command === 'prevpage') return { ...view, page: view.page === 0 ? last : view.page - 1 };
      return undefined;
    }
    case 'crafting':
      if (verb === '_filter') return { kind: 'crafting', filter: n, recipe: 0 };
      if (verb === '_recipe') return { ...view, recipe: n };
      return undefined;
    case 'armory': {
      const last = Math.max(0, Math.ceil(listCatalog(armoryItems(items), view).length / ARMORY_CELLS) - 1);
      const to = (page: number) => ({ ...view, page: Math.max(0, Math.min(last, page)), pick: 0 });
      if (verb === '_cell') return { ...view, pick: n };
      if (command === 'nextpage') return to(view.page + 1);
      if (command === 'prevpage') return to(view.page - 1);
      if (command === 'nextpageskip') return to(view.page + 10);
      if (command === 'prevpageskip') return to(view.page - 10);
      if (command === 'skiptostart') return to(0);
      if (command === 'skiptoend') return to(last);
      return undefined;
    }
    case 'contracts':
      if (command === 'endintro') return { kind: 'contracts', screen: 'map' };
      // Behind the introduction the two buttons beside the screen change nothing yet.
      if (command === 'view_map' || command === 'rewards_store')
        return view.screen === 'intro' ? view : { kind: 'contracts', screen: command === 'view_map' ? 'map' : 'store' };
      if (verb === '_stage') return view;
      return closesOther(command) ? null : undefined;
    case 'store': {
      if (verb === '_tab') return { ...STORE, cart: view.cart, tab: STORE_TABS[n] ?? 'home' };
      if (verb === '_nav') return view.tab === 'home' ? { ...view, sub: n, page: 0 } : { ...view, cls: n, page: 0 };
      if (verb === '_buy') return { ...view, cart: [...view.cart, n].slice(-CART_MAX) };
      if (verb === '_remove') return { ...view, cart: view.cart.filter((_, i) => i !== n) };
      if (command === 'viewcart' || command === 'checkout') return view.checkout ? undefined : { ...view, checkout: true };
      const last = Math.max(0, Math.ceil(storeItems(items, view).length / storeGrid(view).count) - 1);
      if (command === 'nextpage') return { ...view, page: Math.min(last, view.page + 1) };
      if (command === 'prevpage') return { ...view, page: Math.max(0, view.page - 1) };
      return undefined;
    }
    default:
      return closesOther(command) ? null : undefined;
  }
}

/* ───────────────────────── sample account ───────────────────────── */

const BACKPACK_PAGES = 6;
const PAGE_CELLS = 50;
const BACKPACK_ITEMS = 137;
const ARMORY_CELLS = 16;
const CART_MAX = 8;

const byCatalog = new WeakMap<readonly CatalogItem[], Map<string, readonly CatalogItem[]>>();
function listOf(items: readonly CatalogItem[], key: string, make: () => readonly CatalogItem[]): readonly CatalogItem[] {
  let lists = byCatalog.get(items);
  if (!lists) byCatalog.set(items, (lists = new Map()));
  let list = lists.get(key);
  if (!list) lists.set(key, (list = make()));
  return list;
}

const isWeapon = (i: CatalogItem) => i.s === 'primary' || i.s === 'secondary' || i.s === 'melee';
const isCosmetic = (i: CatalogItem) => i.s === 'head' || i.s === 'misc';
/** `count` of a list, spread evenly over it. */
const spread = <T>(list: readonly T[], count: number): T[] =>
  list.length <= count ? [...list] : Array.from({ length: count }, (_, i) => list[Math.floor((i * list.length) / count)]);

/** Two pages and a bit of a backpack: weapons first, then cosmetics, taunts and action items. */
export const backpackItems = (items: readonly CatalogItem[]) =>
  listOf(items, 'backpack', () => {
    const own = items.filter((i) => i.q !== 'normal');
    const pick = (test: (i: CatalogItem) => boolean, n: number) => spread(own.filter(test), n);
    return [
      ...pick((i) => isWeapon(i) && i.q !== 'decorated', 58),
      ...pick((i) => isWeapon(i) && i.q === 'decorated', 12),
      ...pick(isCosmetic, 48),
      ...pick((i) => i.s === 'taunt', 12),
      ...pick((i) => i.s === 'action', 7),
    ].slice(0, BACKPACK_ITEMS);
  });

const armoryItems = (items: readonly CatalogItem[]) => listOf(items, 'armory', () => items.filter((i) => i.q !== 'normal'));

/** The quality a sample item shows: some of what one owns is Strange, Vintage or Genuine. */
const sampleQuality = (item: CatalogItem, i: number): Quality =>
  item.q !== 'unique' ? item.q : i % 7 === 3 ? 'strange' : i % 23 === 5 ? 'vintage' : i % 31 === 9 ? 'genuine' : 'unique';

/** What is owned, in the qualities it is owned in; and the stock weapons, one of each. */
const ownedItems = (items: readonly CatalogItem[]): readonly Owned[] =>
  backpackItems(items).map((item, i) => ({ item, quality: sampleQuality(item, i) }));
const stockItems = (items: readonly CatalogItem[]): readonly Owned[] =>
  listOf(items, 'stock', () => items.filter((i) => i.q === 'normal')).map((item) => ({ item, quality: 'normal' }));

function storeItems(items: readonly CatalogItem[], view: StoreView): readonly CatalogItem[] {
  const tab = listOf(items, `store-${view.tab}-${view.tab === 'home' ? view.sub : ''}`, () => {
    const sold = items.filter((i) => i.q === 'unique');
    switch (view.tab) {
      case 'home': {
        const featured = [...spread(sold.filter(isCosmetic), 8), ...spread(sold.filter((i) => i.s === 'taunt'), 4)];
        return view.sub ? spread(sold.filter(isWeapon), 9) : featured;
      }
      case 'weapons':
        return sold.filter(isWeapon);
      case 'cosmetics':
        return sold.filter(isCosmetic);
      case 'taunts':
        return sold.filter((i) => i.s === 'taunt');
      case 'tools':
        return sold.filter((i) => i.s === 'action');
      default:
        return [];
    }
  });
  const cls = view.tab === 'home' ? undefined : TF_CLASSES[view.cls - 1];
  const page = cls ? listOf(items, `store-${view.tab}-${cls}`, () => tab.filter((i) => i.c & classBit(cls))) : tab;
  return view.tab === 'home' ? page : listStore(page, view, cents);
}

/** A price in the shop's range for the kind of item. */
const cents = (i: CatalogItem): number =>
  isWeapon(i) ? [49, 99, 199, 249][i.id % 4] : i.s === 'taunt' ? [599, 799, 999][i.id % 3] : isCosmetic(i) ? [299, 499, 699, 999, 1499][i.id % 5] : 99;
const money = (c: number) => `$${(c / 100).toFixed(2)}`;

/* ───────────────────────── building ───────────────────────── */

export interface MenuScreenInput extends Common {
  view: MenuView;
  /** The game's items; empty until they have loaded. */
  items: readonly CatalogItem[];
  /** The loadout page's preset in use, 0 to 3. */
  preset?: number;
  /** The slots of the class the loadout page shows, in any order, with what is in them. */
  worn?: readonly { key: string; label: string; item?: CatalogItem; quality?: Quality }[];
  /** The match's players; two samples without one. */
  players?: readonly DialogPlayer[];
  /** Whether the player is alive in a match ("changes apply when you respawn"). */
  inGame: boolean;
}

export interface MenuScene extends FlowScene {
  /** Item icons to lay over the picture. */
  icons: { item: CatalogItem; rect: Rect }[];
  /** Its search box, for a field to type in. */
  field?: Rect;
}

const quoted = (s: string) => `"${s.replace(/["\\\r]/g, ' ').replace(/\n/g, ' ')}"`;
const block = (name: string, props: Runtime, inner = '') =>
  `${quoted(name)} { ${Object.entries(props)
    .map(([k, v]) => `"${k}" ${quoted(v)}`)
    .join(' ')} ${inner} }`;

/** A file's block with `#base` files after it, by its path under the root. */
function find(source: SceneSource, files: readonly string[], ...path: string[]): { node: KvNode; inner: string; props: Props } | undefined {
  for (const file of files) {
    const src = source.readText(file);
    const root = src === undefined ? undefined : parseCached(src).roots.find((r) => r.children);
    const node = root && kvAt(root, path);
    if (src === undefined || !node?.children || !node.open || !node.close) continue;
    return { node, inner: src.slice(node.open.end, node.close.start), props: propsOf(node, { env: source.env }) };
  }
  return undefined;
}

interface Page {
  fill: Fill;
  /** The files the code makes, by path. */
  made: Map<string, string[]>;
  /** Where each made cell is, to lay an icon in it: [file, block, inset in units, item]. */
  icons: { name: string; inset: Rect; item: CatalogItem }[];
}

const newPage = (): Page => ({ fill: newFill(), made: new Map(), icons: [] });
const add = (p: Page, file: string, ...blocks: string[]) => p.made.set(file, [...(p.made.get(file) ?? []), ...blocks]);

const units = (input: Common, px: number) => px / screenScale(input.screen);
/** A line's width in the file's units, in the font a panel names. */
function wide(input: Common, words: string, font: string): number {
  const f = pickFont(input.source.scheme, font, input.screen.h);
  return f ? units(input, lineWidthOf(words, { fontName: f.def.name, px: f.px, weight: f.def.weight })) : words.length * 6;
}
const lineTall = (input: Common, font: string) => units(input, pickFont(input.source.scheme, font, input.screen.h)?.px ?? 12);

/**
 * `PropertySheet`: the tabs in a row, the active one two pixels taller, and its page under them. Returns the
 * page's top (units).
 */
function fillSheet(input: Common, p: Page, file: string, tabs: readonly string[], active: number, pages: readonly SceneEmbed[]): void {
  const { source } = input;
  const sheet = find(source, [file], 'Sheet');
  const num = (k: string, d: number) => sheet?.props.num(k, d) ?? d;
  const kv = find(source, [file], 'Sheet', 'tabskv');
  const px = units(input, 1);
  const tall = num('tabheight', 20);
  const y = num('yoffset', 0);
  const inset = kv?.props.num('textinsetx', 0) ?? 0;
  const font = kv?.props.get('font') ?? 'Default';
  let x = num('tabxindent', 0);
  tabs.forEach((words, i) => {
    const on = i === active;
    const content = wide(input, words, font) + units(input, inset);
    const w = sheet?.props.bool('tabxfittotext', false)
      ? content + units(input, inset * 2)
      : Math.max(num('tabwidth', 64), content + px * 10);
    add(
      p,
      TABS,
      block(
        `Tab${i}`,
        {
          controlname: 'CExButton',
          labeltext: words,
          command: `_tab ${i}`,
          xpos: String(x),
          ypos: String(y + (on ? 2 : 4) * px),
          wide: String(w),
          tall: String(tall - (on ? 1 : 3) * px),
          zpos: on ? '100' : '0',
          border_default: kv?.props.get(on ? 'activeborder_override' : 'normalborder_override') ?? (on ? 'TabActiveBorder' : 'TabBorder'),
          border_armed: kv?.props.get(on ? 'activeborder_override' : 'normalborder_override') ?? (on ? 'TabActiveBorder' : 'TabBorder'),
          defaultfgcolor_override: kv?.props.get(on ? 'selectedcolor' : 'unselectedcolor') ?? 'TanLight',
          armedfgcolor_override: kv?.props.get(on ? 'selectedcolor' : 'unselectedcolor') ?? 'TanLight',
          textalignment: 'west',
          textinsetx: String(inset),
          paintbackground: '0',
        },
        kv?.inner,
      ),
    );
    x += w + px + num('tabxdelta', 0);
  });
  const w = units(input, input.screen.w);
  p.fill.set.set(at(file, 'Sheet'), { xpos: '0', ypos: '0', wide: 'f0', tall: '480', visible: '1' });
  // The page keeps the height its file gives it while its panels are placed, then the sheet cuts it off.
  const area = { x: 0, y: y + tall, w, h: 480 };
  p.fill.embeds.set(at(file, 'Sheet'), [...pages.map((e) => ({ ...e, at: area })), { file: TABS, at: { x: 0, y: 0, w, h: 480 } }]);
}

/** A page's own frame, moved to the top of the sheet and behind everything in it. */
const framed = (name: string, extra: Runtime = {}): SceneEmbed['panels'] => ({
  [name.toLowerCase()]: { xpos: '0', ypos: '0', wide: 'f0', tall: '480', visible: '1', zpos: '-10000', ...extra },
});

/** Where a `CItemModelPanel` puts its icon (`model_*`). */
function iconInset(cell: Props | undefined): Rect {
  const n = (k: string, d: number) => cell?.num(k, d) ?? d;
  const w = n('wide', 54);
  const h = n('tall', 42);
  const mw = Math.min(n('model_wide', w), w);
  const mh = Math.min(n('model_tall', h), h);
  return { x: cell?.has('model_xpos') ? n('model_xpos', 0) : (w - mw) / 2, y: n('model_ypos', 0), w: mw, h: mh };
}

const RARITY: Readonly<Record<string, string>> = {
  common: 'RarityCommon',
  uncommon: 'RarityUncommon',
  rare: 'RarityRare',
  mythical: 'RarityMythical',
  legendary: 'RarityLegendary',
  ancient: 'RarityAncient',
};
/** `g_szItemBorders`. */
const BORDER: Readonly<Record<Quality, string>> = {
  normal: '',
  unique: '_Unique',
  genuine: '_1',
  vintage: '_Vintage',
  unusual: '_4',
  community: '_Community',
  valve: '_Developer',
  selfmade: '_SelfMade',
  strange: '_Strange',
  haunted: '_Haunted',
  collectors: '_Collectors',
  decorated: '_RarityDefault',
};
const COLOR: Readonly<Record<Quality, string>> = {
  normal: 'QualityColorNormal',
  unique: 'QualityColorUnique',
  genuine: 'QualityColorrarity1',
  vintage: 'QualityColorVintage',
  unusual: 'QualityColorrarity4',
  community: 'QualityColorCommunity',
  valve: 'QualityColorDeveloper',
  selfmade: 'QualityColorSelfMade',
  strange: 'QualityColorStrange',
  haunted: 'QualityColorHaunted',
  collectors: 'QualityColorCollectors',
  decorated: 'QualityColorPaintkitWeapon',
};
const suffixOf = (item: CatalogItem, q: Quality) => (q === 'decorated' && item.rt ? `_${RARITY[item.rt] ?? 'RarityDefault'}` : BORDER[q]);
const colorOf = (item: CatalogItem, q: Quality) => (item.rt && RARITY[item.rt] ? `Item${RARITY[item.rt]}` : COLOR[q]);

/** The cell the pointer is on. */
const hovered = (input: Common): string | null => {
  const m = new RegExp(`^${CELLS.replace(/[.]/g, '\\.')}#(?:.*/)?(\\w+)$`).exec(input.hover?.replace(/~.*$/, '') ?? '');
  return m ? m[1] : null;
};

interface Cell {
  name: string;
  item?: CatalogItem;
  quality?: Quality;
  /** In the page's units, `x` from its centre. */
  x: number;
  y: number;
  props: Runtime;
  command?: string;
}

/** An item's cell: the file's template with what the code sets first (the first of two keys wins). */
function addCell(input: MenuScreenInput, p: Page, template: { inner: string; props: Props } | undefined, cell: Cell): void {
  const w = template?.props.num('wide', 54) ?? 54;
  const h = template?.props.num('tall', 42) ?? 42;
  add(
    p,
    CELLS,
    block(
      cell.name,
      {
        controlname: 'EditablePanel',
        visible: '1',
        xpos: `c${cell.x < 0 ? '' : '+'}${cell.x}`,
        ypos: String(cell.y),
        ...cell.props,
        ...(cell.command ? { command: cell.command } : {}),
      },
      template?.inner,
    ),
  );
  if (!cell.item) return;
  p.icons.push({ name: cell.name, inset: iconInset(template?.props), item: cell.item });
  if (hovered(input) === cell.name) popup(input, p, cell, w, h);
}

/** `mouseoveritempanel`: the item's name in its quality's colour and what it is, under the cell. */
function popup(input: MenuScreenInput, p: Page, cell: Cell, w: number, h: number): void {
  const { item, quality = 'unique' } = cell;
  if (!item) return;
  const name = quality === 'normal' || quality === 'unique' || quality === 'decorated' ? item.n : `${quality[0].toUpperCase()}${quality.slice(1)} ${item.n}`;
  const what = text(input.source, 'ItemTypeDesc', 'Level %s1 %s2', (item.id % 99) + 1, item.t);
  const nameTall = lineTall(input, 'ItemFontNameLarge');
  const whatTall = lineTall(input, 'ItemFontAttribLarge');
  const pw = Math.min(300, Math.max(140, wide(input, name, 'ItemFontNameLarge') + 40));
  const ph = 20 + nameTall + whatTall + 15;
  const half = units(input, input.screen.w) / 2;
  const x = Math.max(4 - half, Math.min(half - pw - 4, cell.x + w / 2 - pw / 2));
  const y = cell.y + h + 4 + ph > 420 ? cell.y - ph - 4 : cell.y + h + 4;
  const line = { controlname: 'CExLabel', xpos: '5', wide: String(pw - 10), textalignment: 'center', visible: '1' };
  add(
    p,
    POPUP,
    block(
      'ItemPopup',
      { controlname: 'EditablePanel', border: 'LoadoutItemPopupBorder', xpos: `c${x < 0 ? '' : '+'}${x}`, ypos: String(y), zpos: '20000', wide: String(pw), tall: String(ph), visible: '1' },
      block('ItemName', { ...line, ypos: '20', tall: String(nameTall), labeltext: name, font: 'ItemFontNameLarge', fgcolor: colorOf(item, quality) }) +
        block('ItemLevel', { ...line, ypos: String(20 + nameTall), tall: String(whatTall), labeltext: what, font: 'ItemFontAttribLarge', fgcolor: '117 107 94 255' }),
    ),
  );
}

/* ── items ── */

/** `g_nLoadoutClassOrder`, with the names the file and the pictures use. */
const LOADOUT_CLASSES: readonly { cls: TfClass; panel: string; name: string }[] = [
  { cls: 'scout', panel: 'scout', name: 'Scout' },
  { cls: 'soldier', panel: 'soldier', name: 'Soldier' },
  { cls: 'pyro', panel: 'pyro', name: 'Pyro' },
  { cls: 'demoman', panel: 'demoman', name: 'Demoman' },
  { cls: 'heavy', panel: 'heavyweapons', name: 'HWGuy' },
  { cls: 'engineer', panel: 'engineer', name: 'Engineer' },
  { cls: 'medic', panel: 'medic', name: 'Medic' },
  { cls: 'sniper', panel: 'sniper', name: 'Sniper' },
  { cls: 'spy', panel: 'spy', name: 'Spy' },
];
/** The class a `loadout <class>` command means, as an index into `TF_CLASSES`. */
export function loadoutClass(command: string): number {
  const name = /^loadout (\w+)$/.exec(command)?.[1];
  return name ? LOADOUT_CLASSES.findIndex((c) => c.cls === name || c.panel === name) : -1;
}

const SUB_BUTTONS: Readonly<Record<string, readonly [token: string, words: string]>> = {
  showbackpackbutton: ['Loadout_OpenBackpackDesc', '(%s1 ITEMS INSIDE)'],
  showcraftingbutton: ['Loadout_OpenCraftingDesc', 'CONSTRUCT NEW ITEMS BY\nCOMBINING ITEMS IN YOUR BACKPACK'],
  showarmorybutton: ['Loadout_OpenArmoryDesc', 'BROWSE THE ITEMS FOUND\nIN THE TF2 UNIVERSE'],
  showtradebutton: ['Loadout_OpenTradingDesc', 'TRADE ITEMS IN YOUR BACKPACK\nWITH OTHER PLAYERS'],
  showpaintkitsbutton: ['Loadout_OpenPaintkitPreview', 'BROWSE AND PREVIEW WAR PAINTS'],
};

/** `CCharInfoLoadoutSubPanel`: the classes in a row, growing under the pointer. */
function fillClasses(input: MenuScreenInput, p: Page): SceneEmbed {
  const { source } = input;
  const { fill } = p;
  const file = CLASSES_FILE;
  const frame = find(source, [file], 'CharInfoLoadoutSubPanel')?.props;
  const n = (k: string, d: number) => frame?.num(k, d) ?? d;
  const set = (name: string, props: Runtime) => fill.set.set(at(file, name), props);
  const on = input.hover?.startsWith(`${file}#`) ? (input.hover.split('/').pop() ?? input.hover).replace(/^.*#/, '').toLowerCase() : '';
  const min = { w: n('class_wide_min', 60), h: n('class_tall_min', 120) };
  const max = { w: n('class_wide_max', 100), h: n('class_tall_max', 200) };
  const step = min.w + n('class_xdelta', 5);
  const left = -(min.w * 9 + n('class_xdelta', 5) * 8) / 2;
  const over = LOADOUT_CLASSES.findIndex((c) => c.panel === on);
  const near = n('class_distance_min', 7);
  const far = n('class_distance_max', 100);
  LOADOUT_CLASSES.forEach(({ panel }, i) => {
    const props = find(source, [file], panel)?.props;
    const k = over < 0 ? 0 : Math.max(0, Math.min(1, (far - Math.abs(i - over) * step) / Math.max(1, far - near)));
    const w = min.w + (max.w - min.w) * k;
    const h = min.h + (max.h - min.h) * k;
    const x = left + i * step + min.w / 2 - w / 2;
    set(panel, {
      controlname: 'ImagePanel',
      xpos: `c${x < 0 ? '' : '+'}${x}`,
      ypos: String(n('class_ypos', 40) + min.h / 2 - h / 2),
      wide: String(w),
      tall: String(h),
      zpos: String(Math.trunc(k * 100) + 1),
      image: props?.get(i === over ? 'activeimage' : 'inactiveimage') ?? '',
    });
  });
  for (const name of Object.keys(SUB_BUTTONS)) {
    const props = find(source, [file], name)?.props;
    if (props) set(name, { controlname: 'ImagePanel', image: props.get(name === on ? 'activeimage' : 'inactiveimage') ?? '' });
  }
  const label = find(source, [file], 'ClassLabel')?.props;
  const items = find(source, [file], 'ItemsLabel')?.props;
  const count = (c: number) =>
    c === 1 ? text(source, 'ItemsFoundShortOne', '(ONE ITEM IN INVENTORY)') : text(source, 'ItemsFoundShort', '(%s1 ITEMS IN INVENTORY)', c);
  const own = backpackItems(input.items);
  if (over >= 0) {
    const { name, cls } = LOADOUT_CLASSES[over];
    const mid = left + over * step + min.w / 2;
    const cx = (w: number) => `c${mid - w / 2 < 0 ? '' : '+'}${mid - w / 2}`;
    set('ClassLabel', { visible: '1', xpos: cx(label?.num('wide', 300) ?? 300), labeltext: text(source, `TF_Class_Name_${name}`, name) });
    set('ItemsLabel', {
      visible: '1',
      xpos: cx(items?.num('wide', 300) ?? 300),
      labeltext: count(own.filter((i) => i.c & classBit(cls)).length),
      fgcolor_override: frame?.get('itemcountcolor') ?? '200 80 60 255',
    });
  } else if (SUB_BUTTONS[on]) {
    const b = find(source, [file], on)?.props;
    const w = items?.num('wide', 300) ?? 300;
    const bx = Number(/^c([+-]?[\d.]+)/i.exec(b?.get('xpos') ?? '')?.[1] ?? 0) + (b?.num('wide', 60) ?? 60) / 2 - w / 2;
    set('ItemsLabel', {
      visible: '1',
      xpos: `c${bx < 0 ? '' : '+'}${bx}`,
      ypos: String((b?.num('ypos', 235) ?? 235) + (b?.num('tall', 60) ?? 60) + 5 + (items?.num('ypos', 215) ?? 215) - (label?.num('ypos', 200) ?? 200)),
      labeltext: text(source, ...SUB_BUTTONS[on], own.length),
      fgcolor_override: frame?.get('itemcountcolor') ?? '200 80 60 255',
    });
  }
  set('SelectLabel', { visible: '1', ypos: String(input.inGame ? n('selectlabely_onchanges', 15) : n('selectlabely_default', 25)) });
  fill.gate.set(at(file, 'LoadoutChangesLabel'), input.inGame);
  for (const name of ['class_loadout_panel', 'backpack_panel', 'armory_panel', 'InspectionPanel']) fill.gate.set(at(file, name), false);
  return { file, panels: framed('CharInfoLoadoutSubPanel') };
}

/** `CBackpackPanel`. */
const ACTIVE: Runtime = {
  defaultbgcolor_override: 'Econ.Button.PresetDefaultColorBg',
  defaultfgcolor_override: 'Econ.Button.PresetDefaultColorFg',
  armedbgcolor_override: 'Econ.Button.PresetArmedColorBg',
  armedfgcolor_override: 'Econ.Button.PresetArmedColorFg',
};

/** `g_szLoadoutStringsForDisplay`: what an empty slot says. */
const slotString = (key: string): string =>
  key.startsWith('cosmetic') ? 'Misc' : key === 'taunt1' ? 'Taunt' : key.startsWith('pda') ? key : key[0].toUpperCase() + key.slice(1);

function fillLoadout(input: MenuScreenInput, p: Page, view: MenuView & { kind: 'loadout' }): SceneEmbed {
  const { source, worn = [] } = input;
  const { fill } = p;
  const file = CLASS_LOADOUT_FILE;
  const frame = find(source, [file], 'class_loadout_panel')?.props;
  const n = (k: string, d: number) => frame?.num(k, d) ?? d;
  const template = find(source, [file], 'class_loadout_panel', 'modelpanels_kv');
  const w = template?.props.num('wide', 140) ?? 140;
  const cls = LOADOUT_CLASSES[view.cls] ?? LOADOUT_CLASSES[0];
  const positions = slotPositions(cls.cls);
  const nameY = template?.props.num('text_ypos', 54) ?? 54;
  for (const slot of worn) {
    const taunt = /^taunt(\d+)$/.exec(slot.key);
    if (!!taunt !== view.taunts) continue;
    const place = (taunt ? Number(taunt[1]) : (positions[slot.key] ?? 0)) - 1;
    if (place < 0) continue;
    const column = Math.floor(place / 4);
    const quality = slot.quality ?? 'unique';
    const name = `Slot_${slot.key}`;
    const over = hovered(input) === name;
    // Columns past the second step 200 pixels, whatever the screen's height.
    const x = column === 0 ? n('item_xpos_offcenter_a', -310) : n('item_xpos_offcenter_b', 165) + (column - 1) * units(input, 200);
    const y = n('item_ypos', 60) + n('item_ydelta', 75) * (place % 4);
    addCell(input, p, template, {
      name,
      item: slot.item,
      quality,
      x,
      y,
      props: { border: `BackpackItem${over ? 'MouseOver' : ''}Border${slot.item ? suffixOf(slot.item, quality) : ''}` },
      command: `_slot ${slot.key}`,
    });
    add(
      p,
      CELLS,
      block(`Name_${slot.key}`, {
        controlname: 'CExLabel',
        visible: '1',
        xpos: `c${x < 0 ? '' : '+'}${x}`,
        ypos: String(slot.item ? y + nameY : y),
        wide: String(w),
        tall: String(slot.item ? 14 : (template?.props.num('tall', 70) ?? 70)),
        zpos: '2',
        textalignment: 'center',
        font: 'ItemFontNameSmall',
        labeltext: slot.item ? slot.item.n : `#LoadoutSlot_${slotString(slot.key)}`,
        fgcolor: slot.item ? colorOf(slot.item, quality) : (template?.props.get('noitem_textcolor') ?? '117 107 94 255'),
      }),
    );
  }
  // `CLoadoutPresetPanel`: the four presets, the one in use lit.
  const preset = find(source, [PRESET_FILE], 'loadout_preset_panel', 'presetbutton_kv');
  const gap = (2 * units(input, input.screen.w)) / 640;
  const bw = preset?.props.num('wide', 25) ?? 25;
  for (let i = 0; i < 4 && preset; i++) {
    const x = -2 * (bw + gap) + i * (bw + gap);
    add(
      p,
      CELLS,
      block(
        `Preset${i}`,
        {
          controlname: 'CExButton',
          visible: '1',
          xpos: `c${x < 0 ? '' : '+'}${x}`,
          ypos: String(n('item_ypos', 60)),
          labeltext: 'ABCD'[i],
          command: `_preset ${i}`,
          ...(i === (input.preset ?? 0) ? ACTIVE : {}),
        },
        preset.inner,
      ),
    );
  }
  for (const name of ['TauntCaratLabel', 'TauntLabel', 'TauntHintLabel']) fill.gate.set(at(file, name), view.taunts);
  for (const name of ['PresetsExplanation', 'TauntsExplanation', 'ItemOptionsPanel', 'loadout_preset_panel']) fill.gate.set(at(file, name), false);
  // `UpdatePageButtonColor`: the open page's button in the preset colours.
  fill.set.set(at(file, view.taunts ? 'TauntLoadoutButton' : 'CharacterLoadoutButton'), ACTIVE);
  fill.vars.set('loadoutclass', text(source, `TF_Class_Name_${cls.name}`, cls.name));
  fill.vars.set('taunt', 'G');
  if (!source.strings.has('classbeingequipped')) fill.set.set(at(file, 'ClassLabel'), { labeltext: '%loadoutclass%' });
  return { file, panels: framed('class_loadout_panel') };
}

/** The words in the page's drop-downs and its search box (the page lays a field over it to type in). */
function fillCombos({ source }: Common, fill: Fill, file: string, view: ListView): void {
  for (const name of combosOf(view.kind))
    fill.set.set(at(file, name), { [TEXT_KEY]: text(source, ...comboWords(view.kind, view, name)), command: `_drop ${name}` });
  fill.set.set(at(file, 'NameFilterTextEntry'), { [TEXT_KEY]: '' });
}
type ListView = MenuView & { kind: 'backpack' | 'armory' | 'store' };
const isList = (view: MenuView): view is ListView => view.kind === 'backpack' || view.kind === 'armory' || view.kind === 'store';

function fillBackpack(input: MenuScreenInput, p: Page, view: MenuView & { kind: 'backpack' }): SceneEmbed {
  const { source } = input;
  const { page } = view;
  const { fill } = p;
  const file = BACKPACK_FILE;
  const frame = find(source, [file], 'backpack_panel')?.props;
  const n = (k: string, d: number) => frame?.num(k, d) ?? d;
  const template = find(source, [file], 'backpack_panel', 'modelpanels_kv');
  const w = template?.props.num('wide', 54) ?? 54;
  const h = template?.props.num('tall', 42) ?? 42;
  const own = listBackpack(ownedItems(input.items), stockItems(input.items), view);
  const left = n('item_backpack_offcenter_x', -288);
  for (let i = 0; i < PAGE_CELLS; i++) {
    const index = page * PAGE_CELLS + i;
    const { item, quality } = own[index] ?? { quality: 'normal' as const };
    const name = `Cell${i}`;
    addCell(input, p, template, {
      name,
      item,
      quality,
      x: left + (i % 10) * (w + n('item_backpack_xdelta', 4)),
      y: n('item_ypos', 60) + Math.floor(i / 10) * (h + n('item_backpack_ydelta', 3)),
      props: { border: `BackpackItem${item && hovered(input) === name ? 'MouseOver' : ''}Border${item && borderShows(view, quality) ? suffixOf(item, quality) : ''}` },
      command: item ? `_cell ${index}` : undefined,
    });
  }
  // The row of page buttons under it, coloured by how full their page is.
  const perRow = Math.max(1, n('page_button_per_row', 20));
  const dx = n('page_button_x_delta', 3);
  const bw = Math.trunc((2 * Math.abs(left) - (perRow - 1) * dx) / perRow);
  const bh = n('page_button_height', 13);
  const button = find(source, [file], 'backpack_panel', 'pagebuttons_kv', 'Button');
  for (let i = 0; i < BACKPACK_PAGES; i++) {
    const held = Math.max(0, Math.min(PAGE_CELLS, own.length - i * PAGE_CELLS));
    const x = left + (i % perRow) * (bw + dx);
    const color = held === PAGE_CELLS ? 'TanLight' : held ? '170 161 137 255' : 'TanDarker';
    add(
      p,
      CELLS,
      block(
        `Page${i}`,
        {
          controlname: 'CExButton',
          xpos: `c${x < 0 ? '' : '+'}${x}`,
          ypos: String(n('page_button_y', 288) + Math.floor(i / perRow) * (bh + n('page_button_y_delta', 3))),
          wide: String(bw),
          tall: String(bh),
          labeltext: String(i + 1),
          command: `goto_page_${i}`,
          defaultfgcolor_override: color,
          armedfgcolor_override: color,
          ...(i === page ? { defaultbgcolor_override: 'TFOrange' } : {}),
        },
        // Its own bgcolor_override is not a button's colour (`CExButton` paints its default one).
        button?.inner.replace(/"bgcolor_override"/gi, '"_bgcolor"'),
      ),
    );
  }
  fill.set.set(at(file, 'ClassLabel'), { labeltext: '#BackpackTitle' });
  fillCombos(input, fill, file, view);
  fill.set.set(at(file, 'ShowBaseItemsCheckbox'), { command: '_stock' });
  fill.vars.set('backpackpage', `${page + 1}/${BACKPACK_PAGES}`);
  return { file, panels: framed('backpack_panel') };
}

/** `g_CraftFilters`, and a few of each kind's blueprints: [verb token, verb, thing token, thing, how many it takes]. */
const FILTERS = ['crafting_items', 'common_items', 'rare_items', 'special_blueprints'] as const;
type Recipe = readonly [verb: string, words: string, thing: string, name: string, takes: number];
const RECIPES: readonly (readonly Recipe[])[] = [
  [
    ['RT_MP_A', 'Smelt %s1', 'RI_Cw', 'class weapons', 2],
    ['RT_C_A', 'Combine %s1', 'TF_Item_Metal_Scrap', 'Scrap Metal', 3],
    ['RT_C_A', 'Combine %s1', 'TF_Item_Metal_Reclaimed', 'Reclaimed Metal', 3],
  ],
  [
    ['RT_F_A', 'Fabricate %s1', 'RI_Cw', 'class weapons', 3],
    ['RT_RB_A', 'Rebuild %s1', 'RI_Hg', 'headgear', 2],
  ],
  [
    ['RT_F_A', 'Fabricate %s1', 'RI_Hg', 'headgear', 3],
    ['RT_F_A', 'Fabricate %s1', 'RI_Ch', 'class headgear', 4],
  ],
  [],
];

/** `CCraftingPanel`. */
function fillCrafting(input: MenuScreenInput, p: Page, view: MenuView & { kind: 'crafting' }): SceneEmbed {
  const { source } = input;
  const { fill } = p;
  const file = CRAFTING_FILE;
  const frame = find(source, [file], 'crafting_panel')?.props;
  const n = (k: string, d: number) => frame?.num(k, d) ?? d;
  const filterKv = find(source, [file], 'crafting_panel', 'recipefilterbuttons_kv');
  FILTERS.forEach((icon, i) => {
    const x = n('filter_xoffset', -290) + i * ((filterKv?.props.num('wide', 30) ?? 30) + n('filter_xdelta', 10));
    add(
      p,
      CELLS,
      block(
        `Filter${i}`,
        {
          controlname: 'ImagePanel',
          image: `crafticon_${icon}${i === view.filter || hovered(input) === `Filter${i}` ? '_over' : ''}`,
          command: `_filter ${i}`,
          xpos: `c${x}`,
          ypos: String(n('filter_ypos', 30)),
        },
        filterKv?.inner,
      ),
    );
  });
  const named = ([verb, words, thing, name]: Recipe) => text(source, verb, words, text(source, thing, name));
  const custom = view.filter === 3 ? [text(source, 'Craft_Recipe_Custom', 'Custom Blueprint')] : [];
  const list = [...(RECIPES[view.filter] ?? []).map(named), ...custom];
  const rowKv = find(source, [file], 'crafting_panel', 'recipebuttons_kv');
  const rowTall = (rowKv?.props.num('tall', 13) ?? 13) + 2;
  list.forEach((words, i) =>
    add(
      p,
      NAV,
      block(
        `Recipe${i}`,
        {
          controlname: 'CExButton',
          labeltext: words,
          command: `_recipe ${i}`,
          ypos: String(i * rowTall),
          paintborder: '0',
          ...(i === view.recipe ? { defaultfgcolor_override: rowKv?.props.get('armedfgcolor_override') ?? 'TanLight' } : {}),
        },
        rowKv?.inner,
      ),
    ),
  );
  fill.embeds.set(at(file, 'recipecontainerscroller'), [{ file: NAV }]);
  fill.gate.set(at(file, 'recipecontainer'), false);

  const recipe = RECIPES[view.filter]?.[view.recipe];
  const takes = recipe?.[4] ?? 12;
  const cellKv = find(source, [file], 'crafting_panel', 'modelpanels_kv');
  const cw = cellKv?.props.num('wide', 70) ?? 70;
  const ch = cellKv?.props.num('tall', 45) ?? 45;
  const cell = (name: string, i: number, top: number, words: string) => {
    const x = n('item_crafting_offcenter_x', 0) + (i % 4) * (cw + n('item_backpack_xdelta', 2));
    const y = top + Math.floor(i / 4) * (ch + n('item_backpack_ydelta', 4));
    const base = { xpos: `c${x < 0 ? '' : '+'}${x}`, ypos: String(y), wide: String(cw), tall: String(ch), visible: '1' };
    add(
      p,
      CELLS,
      block(
        name,
        { controlname: 'EditablePanel', ...base, zpos: '6', border: 'BackpackItemBorder' },
        block('Need', {
          controlname: 'CExLabel',
          xpos: '4',
          ypos: '0',
          wide: String(cw - 8),
          tall: String(ch),
          labeltext: words,
          font: 'ItemFontNameSmallest',
          textalignment: 'center',
          centerwrap: '1',
          fgcolor: cellKv?.props.get('noitem_textcolor') ?? '117 107 94 255',
        }),
      ),
    );
  };
  const what = recipe ? text(source, recipe[2], recipe[3]) : text(source, 'SelectNoItemSlot', 'Empty');
  for (let i = 0; i < takes; i++) cell(`In${i}`, i, n('item_ypos', 85), what);
  if (recipe) cell('Out0', 0, n('output_item_ypos', 255), text(source, 'RD_RND', 'random'));
  const inside = (name: string, on: boolean) => fill.gate.set(at(file, name), on);
  inside('FreeAccountLabel', false);
  inside('UpgradeButton', false);
  inside('mousedragitempanel', false);
  inside('mouseoveritempanel', false);
  inside('TooltipPanel', false);
  inside('OutputLabel', !!recipe);
  fill.vars.set('recipetitle', recipe ? named(recipe) : custom[0] ?? '');
  fill.vars.set(
    'recipeinputstring',
    recipe ? text(source, 'RDI_AB', 'Requires: %s1 %s2', recipe[4], what) : text(source, 'Craft_Recipe_CustomDesc', ''),
  );
  return { file, panels: framed('crafting_panel') };
}

/** `CArmoryPanel`: the Mann Co. Catalog. */
function fillArmory(input: MenuScreenInput, p: Page, view: MenuView & { kind: 'armory' }): SceneEmbed {
  const { source } = input;
  const { fill } = p;
  const file = ARMORY_FILE;
  const frame = find(source, [file], 'armory_panel')?.props;
  const n = (k: string, d: number) => frame?.num(k, d) ?? d;
  const template = find(source, [file], 'armory_panel', 'thumbnail_modelpanels_kv');
  const w = template?.props.num('wide', 70) ?? 70;
  const h = template?.props.num('tall', 49) ?? 49;
  const columns = Math.max(1, n('thumbnails_columns', 4));
  const all = listCatalog(armoryItems(input.items), view);
  const left = Number(/^c([+-]?[\d.]+)/i.exec(frame?.get('thumbnails_x') ?? '')?.[1] ?? -300);
  const page = all.slice(view.page * ARMORY_CELLS, (view.page + 1) * ARMORY_CELLS);
  page.forEach((item, i) => {
    const name = `Cell${i}`;
    const bg = i === view.pick ? 'thumbnail_bgcolor_selected' : hovered(input) === name ? 'thumbnail_bgcolor_mouseover' : 'thumbnail_bgcolor';
    addCell(input, p, template, {
      name,
      item,
      quality: item.q,
      x: left + (i % columns) * (w + n('thumbnails_delta_x', 5)),
      y: n('thumbnails_y', 60) + Math.floor(i / columns) * (h + n('thumbnails_delta_y', 5)),
      props: { bgcolor_override: frame?.get(bg) ?? '51 47 46 255' },
      command: `_cell ${i}`,
    });
  });
  const item = page[view.pick];
  const pages = Math.max(1, Math.ceil(all.length / ARMORY_CELLS));
  fill.vars.set('thumbnailpage', `${view.page + 1}/${pages}`);
  fillCombos(input, fill, file, view);
  fill.set.set(at(file, 'Data_TextRichText'), { controlname: 'CExLabel', labeltext: item ? `${item.n}: ${item.t}` : '', wrap: '1' });
  if (item) {
    const line = { controlname: 'CExLabel', xpos: '0', wide: '260', textalignment: 'center', centerwrap: '1', visible: '1' };
    const nameTall = lineTall(input, 'ItemFontNameLarge') * 2;
    add(
      p,
      NAV,
      block('ItemName', { ...line, ypos: '35', tall: String(nameTall), labeltext: item.n, font: 'ItemFontNameLarge', fgcolor: colorOf(item, item.q) }),
      block('ItemLevel', {
        ...line,
        ypos: String(35 + nameTall),
        tall: String(lineTall(input, 'ItemFontAttribLarge')),
        labeltext: text(source, 'ItemTypeDesc', 'Level %s1 %s2', (item.id % 99) + 1, item.t),
        font: 'ItemFontAttribLarge',
        fgcolor: '117 107 94 255',
      }),
    );
    fill.set.set(at(file, 'SelectedItemModelPanel'), { controlname: 'EditablePanel' });
    fill.embeds.set(at(file, 'SelectedItemModelPanel'), [{ file: NAV }]);
  }
  fill.gate.set(at(file, 'ViewSetButton'), false);
  return { file, panels: framed('armory_panel') };
}

/* ── the shop ── */

const STORE_WORDS: Readonly<Record<StoreTab, readonly [token: string, words: string]>> = {
  home: ['Store_Home', 'Home'],
  weapons: ['Store_Weapons', 'Weapons'],
  cosmetics: ['Store_Cosmetics', 'Cosmetics'],
  taunts: ['Store_Taunts', 'Taunts'],
  tools: ['Store_Tools', 'Tools'],
  maps: ['Store_Maps', 'Maps'],
  bundles: ['Store_Bundles', 'Bundles'],
};
const HOME_TABS: readonly (readonly [token: string, words: string])[] = [
  ['Store_Featured', 'Featured'],
  ['Store_Class_Bundles', 'Starter Packs'],
];
const storeGrid = (view: StoreView) => (view.tab === 'home' ? { count: 12, columns: 4 } : { count: 15, columns: 5 });

/** `CNavigationPanel`: a row of its `ButtonSettings`, as tall as the panel. */
function fillNav(input: Common, p: Page, files: readonly string[], name: string, buttons: readonly { inner?: string; props: Runtime }[], active: number): void {
  const nav = find(input.source, files, name);
  const settings = find(input.source, files, name, 'ButtonSettings');
  const tall = nav?.props.num('tall', 19) ?? 19;
  const w = ((settings?.props.num('wide', 19) ?? 19) * tall) / Math.max(1, settings?.props.num('tall', tall) ?? tall);
  const gap = nav?.props.num('auto_layout_horizontal_buffer', 0) ?? 0;
  const picture = find(input.source, files, name, 'ButtonSettings', 'SubImage');
  buttons.forEach((b, i) => {
    const on = i === active;
    const color = (key: string) => (on ? settings?.props.get(`selected${key}`) : undefined);
    const bg = color('bgcolor_override');
    const fg = color('fgcolor_override');
    add(
      p,
      NAV,
      block(
        `Nav${i}`,
        {
          controlname: picture ? 'CExImageButton' : 'CExButton',
          xpos: String(i * (w + units(input, gap))),
          ypos: '0',
          wide: String(w),
          tall: String(tall),
          command: `_nav ${i}`,
          ...(bg ? { defaultbgcolor_override: bg, armedbgcolor_override: bg } : {}),
          ...(fg ? { defaultfgcolor_override: fg, armedfgcolor_override: fg } : {}),
          ...b.props,
        },
        b.inner ?? settings?.inner,
      ),
    );
  });
  for (const f of files) {
    p.fill.set.set(at(f, name), { controlname: 'EditablePanel', paintbackground: '0' });
    p.fill.embeds.set(at(f, name), [{ file: NAV }]);
  }
}

/** The price over a cell (`CStorePricePanel`): each label as wide as its words, against the right edge. */
function priceTag(input: Common, p: Page, cell: string, w: number, h: number, price: string, isNew: boolean): void {
  const label = find(input.source, [PRICE_FILE], 'Price')?.props;
  const fresh = find(input.source, [PRICE_FILE], 'New')?.props;
  const size = (props: Props | undefined, words: string) =>
    wide(input, words, props?.get('font') ?? 'FontStorePrice') + units(input, (props?.num('textinsetx', 4) ?? 4) * 2);
  const pw = size(label, price);
  const newWords = text(input.source, 'Store_Price_New', 'NEW!');
  const nw = size(fresh, newWords);
  const off = { visible: '0' };
  p.fill.embeds.set(at(CELLS, cell), [
    {
      file: PRICE_FILE,
      vars: { price },
      panels: {
        price: { xpos: String(w - pw), ypos: String(h - (label?.num('tall', 12) ?? 12)), wide: String(pw) },
        new: isNew ? { visible: '1', xpos: String(w - nw), ypos: '0', wide: String(nw) } : off,
        og_price: off,
        og_price_crossout: off,
        discount: off,
        highlighted: off,
        sale: off,
        storepriceborder: off,
        limited: off,
      },
    },
  ]);
}

/** `CTFStorePage2`: the front page, or a page of a category. */
function fillStorePage(input: MenuScreenInput, p: Page, view: StoreView): SceneEmbed {
  const { source } = input;
  const { fill } = p;
  const home = view.tab === 'home';
  const files = home ? [STORE_HOME_FILE, STORE_HOME_BASE] : [STORE_PAGE_FILE, STORE_PAGE_BASE];
  const frame = find(source, files, 'StorePage')?.props;
  const n = (k: string, d: number) => frame?.num(k, d) ?? d;
  // Panels written in a `#base` file are set by the file that loads it.
  const show = (name: string, on: boolean) => files.forEach((f) => fill.gate.set(at(f, name), on));
  const template = find(source, files, 'StorePage', 'modelpanels_kv');
  const w = template?.props.num('wide', 111) ?? 111;
  const h = template?.props.num('tall', 62) ?? 62;
  const { columns: wantColumns, count: wantCount } = storeGrid(view);
  const columns = Math.max(1, n('item_columns', wantColumns));
  const count = Math.max(1, n('item_panels', wantCount));
  const left = n('item_offcenter_x', -230) + n('item_xpos', 0);
  const place = (i: number) => ({
    x: left + (i % columns) * (w + n('item_xdelta', 8)),
    y: n('item_ypos', 40) + Math.floor(i / columns) * (h + n('item_ydelta', 8)),
  });
  const all = storeItems(input.items, view);
  const pages = Math.max(1, Math.ceil(all.length / count));
  const page = Math.min(view.page, pages - 1);
  if (n('show_item_backdrop', 0)) {
    const a = place(0);
    const b = place(count - 1);
    const x = a.x - n('item_backdrop_left_margin', 0);
    const y = a.y - n('item_backdrop_top_margin', 0);
    add(
      p,
      CELLS,
      block('Backdrop', {
        controlname: 'EditablePanel',
        xpos: `c${x}`,
        ypos: String(y),
        wide: String(b.x + w + n('item_backdrop_right_margin', 0) - x),
        tall: String(b.y + h + n('item_backdrop_bottom_margin', 0) - y),
        zpos: String(n('item_backdrop_zpos', 0)),
        bgcolor_override: frame?.get('item_backdrop_color') ?? '24 22 20 255',
        paintbackgroundtype: String(n('item_backdrop_paintbackgroundtype', 0)),
      }),
    );
  }
  for (let i = 0; i < count; i++) {
    const item = all[page * count + i];
    const name = `Cell${i}`;
    const bg = item && hovered(input) === name ? 'item_panel_bgcolor_mouseover' : 'item_panel_bgcolor';
    addCell(input, p, template, {
      name,
      item,
      quality: item?.q,
      ...place(i),
      props: { bgcolor_override: frame?.get(bg) ?? '51 47 46 255' },
      command: item ? `_buy ${item.id}` : undefined,
    });
    if (item) priceTag(input, p, name, w, h, money(cents(item)), home && !view.sub && i < 4);
  }
  if (home) {
    fillNav(
      input,
      p,
      files,
      'ItemCategoryTabs',
      HOME_TABS.map(([token, words]) => ({ props: { labeltext: text(source, token, words) } })),
      view.sub,
    );
  } else {
    const names = ['all', 'scout', 'soldier', 'pyro', 'demo', 'heavy', 'engineer', 'medic', 'sniper', 'spy'];
    const sub = find(source, files, 'ClassFilterNavPanel', 'ButtonSettings', 'SubImage');
    fillNav(
      input,
      p,
      files,
      'ClassFilterNavPanel',
      names.map((name, i) => {
        const own = find(source, files, 'ClassFilterNavPanel', 'Buttons', name)?.props;
        const image = own?.get(i === view.cls ? 'image_selected' : 'image_default') ?? `class_icons/filter_${name}`;
        return {
          props: { labeltext: '', paintbackground: '0', paintborder: '0', _name: own?.get('tooltiptext') ?? name },
          inner: block('SubImage', { controlname: 'ImagePanel', image, scaleimage: '1' }, sub?.inner),
        };
      }),
      view.cls,
    );
    for (const f of files) fillCombos(input, fill, f, view);
    show('SubcategoryFilterComboBox', view.tab === 'weapons');
    show('SubcategoryFiltersLabel', view.tab === 'weapons');
  }
  for (const name of ['CurPageLabel', 'PrevPageButton', 'NextPageButton']) show(name, pages > 1);
  show('ReloadSchemeButton', false);
  show('CartFeaturedItemSymbol', false);
  fill.vars.set('backpackpage', `${page + 1}/${pages}`);
  const free = BACKPACK_PAGES * PAGE_CELLS - backpackItems(input.items).length;
  fill.vars.set('freebackpackspace', text(source, 'Store_FreeBackpackSpace', 'Empty Backpack Slots: %s1', free));

  // The cart's first items beside its button.
  const button = find(source, files, 'CartButton')?.props;
  const mini = find(source, files, 'StorePage', 'cart_modelpanels_kv');
  const bx = Number(/^c([+-]?[\d.]+)/i.exec(button?.get('xpos') ?? '')?.[1] ?? -238) + (button?.num('wide', 56) ?? 56);
  const mw = mini?.props.num('wide', 32) ?? 32;
  view.cart.slice(0, n('max_cart_model_panels', 8)).forEach((id, i) => {
    const item = input.items.find((x) => x.id === id);
    addCell(input, p, mini, {
      name: `Cart${i}`,
      item,
      quality: item?.q,
      x: bx + 4 * (i + 1) + mw * i,
      y: button?.num('ypos', 305) ?? 305,
      props: { bgcolor_override: frame?.get('item_panel_bgcolor') ?? '51 47 46 255' },
    });
  });
  return { file: files[0], panels: framed('StorePage') };
}

/** `CStoreViewCartPanel`. */
function fillCart(input: MenuScreenInput, p: Page, view: StoreView): void {
  const { source } = input;
  const { fill } = p;
  const file = CART_FILE;
  const row = find(source, [file], 'store_viewcart_panel', 'item_entry_kv');
  const itemKv = find(source, [file], 'store_viewcart_panel', 'item_entry_kv', 'itempanel');
  const tall = row?.props.num('tall', 60) ?? 60;
  let total = 0;
  view.cart.forEach((id, i) => {
    const item = input.items.find((x) => x.id === id);
    if (!item) return;
    total += cents(item);
    const name = `Row${i}`;
    add(p, CELLS, block(name, { controlname: 'EditablePanel', xpos: '0', ypos: String(i * tall), visible: '1' }, row?.inner));
    const inset = iconInset(itemKv?.props);
    p.icons.push({ name, inset, item });
    const nameTall = lineTall(input, 'ItemFontNameLarge');
    fill.set.set(at(CELLS, `${name}/itempanel`), { controlname: 'CExLabel', labeltext: item.n, font: 'ItemFontNameLarge', textalignment: 'west', textinsetx: String((inset.x + inset.w + 10) * screenScale(input.screen)), fgcolor: colorOf(item, item.q), tall: String(Math.max(tall - 2, nameTall)) });
    fill.set.set(at(CELLS, `${name}/quantitylabel`), { labeltext: '1' });
    fill.set.set(at(CELLS, `${name}/PriceLabel`), { labeltext: money(cents(item)) });
    fill.set.set(at(CELLS, `${name}/RemoveButton`), { command: `_remove ${i}` });
    fill.set.set(at(CELLS, `${name}/PreviewItemLabel`), { visible: '0' });
  });
  fill.embeds.set(at(file, 'ItemListContainer'), p.made.has(CELLS) ? [{ file: CELLS }] : []);
  fill.set.set(at(file, 'ItemListContainer'), { wide: 'f0', tall: '1000' });
  fill.set.set(at(file, 'PurchaseFooter'), { ypos: String(view.cart.length * tall) });
  fill.gate.set(at(file, 'FeaturedItemSymbol'), false);
  fill.gate.set(at(file, 'WashingtonStateSalesTaxLabel'), false);
  fill.vars.set('totalprice', money(total));
}

/* ───────────────────────── the screen ───────────────────────── */

/** Null when the HUD's files have no such screen. */
/** Mute Players, Report Player and Vote Setup. */
function buildPlayers(input: MenuScreenInput, view: PlayerView): MenuScene | null {
  const { source, screen } = input;
  const { file, fill, combo } = fillPlayers(input, view);
  if (source.readText(file) === undefined) return null;
  let scene = build(input, [file], fill);
  const open = 'drop' in view && view.drop ? scene.nodes.find((n) => n.shown && n.name.toLowerCase() === combo)?.rect : undefined;
  if (open) {
    const items = reasons(view).map((words, i) => ({ label: text(source, ...words), command: `_reason ${i}` }));
    const menu = popupFile(input, items, open, { font: 'HudFontSmallest', row: 14, under: true });
    scene = build({ ...input, source: { ...source, readText: (path) => (path === POPUP_FILE ? menu : source.readText(path)) } }, [file, POPUP_FILE], fill);
  }
  scene = withPlayers(input, view, scene, input.players);
  const targets = targetsOf(scene, screen, (_n, command) => ({ kind: 'command', command })).filter((t) => !open || t.file === POPUP_FILE);
  for (const t of targets) {
    const { command } = t.action as { command: string };
    if (command === '_reason_open') {
      t.expanded = false;
      t.label = text(source, ...(reasons(view)[view.kind === 'mute' ? 0 : view.reason] ?? ['', '']));
    }
    if (/^_(player|issue) /.test(command)) t.checked = Number(command.split(' ')[1]) === (command.startsWith('_issue') && view.kind === 'vote' ? view.issue : view.pick);
  }
  return { scene, targets, icons: [] };
}

export function buildMenuScreen(input: MenuScreenInput): MenuScene | null {
  const { view, source, screen } = input;
  const own = buildOther(input, view.kind);
  if (own === null) return null;
  if (own) return { scene: own, targets: targetsOf(own, screen, (_n, command) => ({ kind: 'command', command })), icons: [] };
  if (isPlayerView(view)) return buildPlayers(input, view);
  const p = newPage();
  if (view.kind === 'contracts') p.fill = fillContracts(input.hover, view.screen);
  else if (view.kind === 'workshop') p.fill = fillWorkshop();
  const { fill } = p;
  const made = [{ file: CELLS }, { file: POPUP }];
  let files: string[];
  /** The open help bubble's panel. */
  let bubble: string | null = null;
  if (view.kind === 'store') {
    const count = text(source, 'Store_Cart', '(%s1)', view.cart.length);
    fill.vars.set('storecart', view.checkout ? text(source, 'Store_CartItems', '%s1 items in your cart', view.cart.length) : count);
    if (view.checkout) {
      files = [CART_FILE];
      fillCart(input, p, view);
    } else {
      files = [STORE_FILE];
      const page = fillStorePage(input, p, view);
      fillSheet(input, p, STORE_FILE, STORE_TABS.map((t) => text(source, ...STORE_WORDS[t])), STORE_TABS.indexOf(view.tab), [page, ...made]);
      for (const name of ['SupportCommunityMapMakersCheckButton', 'SupportCommunityMapMakersLabel', 'armory_panel', 'NotificationsPresentPanel'])
        fill.gate.set(at(STORE_FILE, name), false);
    }
  } else if (view.kind === 'contracts') files = [CONTRACTS_FILE];
  else if (view.kind === 'workshop') files = [WORKSHOP_FILE];
  else if (view.kind === 'replays') {
    files = [REPLAYS_FILE];
    noReplays(input).forEach((words, i) => {
      // Its line breaks stay (a made block's text is one line).
      fill.set.set(at(CELLS, `NoReplayItemsLabel${i}`), { labeltext: words });
      add(
        p,
        CELLS,
        block(`NoReplayItemsLabel${i}`, {
          controlname: 'CExLabel',
          font: 'ReplayMediumSmall',
          textalignment: 'center',
          centerwrap: '1',
          xpos: 'c-200',
          ypos: String(65 + i * 80),
          wide: '400',
          tall: '40',
          zpos: '5',
          fgcolor_override: '117 107 94 255',
        }),
      );
    });
    fillSheet(input, p, REPLAYS_FILE, [text(source, 'Replay_MyReplays', 'REPLAYS')], 0, [
      { file: REPLAYS_PAGE_FILE, panels: { ...framed('BasePage', { controlname: 'EditablePanel' }), searchtextentry: { visible: '0' } } },
      { file: CELLS },
    ]);
    fill.set.set(at(REPLAYS_FILE, 'BackButton'), { labeltext: text(source, 'Replay_BackCarat', '<< BACK') });
  } else if (view.kind === 'quit' || view.kind === 'coach') {
    const coach = view.kind === 'coach';
    files = [CONFIRM_FILE];
    // CConfirmDialog::ApplySchemeSettings gives it its border; CTFGenericConfirmDialog keeps it in the middle.
    const size = find(source, files, 'ConfirmDialog')?.props;
    fill.set.set(at(CONFIRM_FILE, 'ConfirmDialog'), {
      controlname: 'EditablePanel',
      border: 'EconItemBorder',
      ypos: String((480 - (size?.num('tall', 200) ?? 200)) / 2),
    });
    fill.set.set(at(CONFIRM_FILE, 'TitleLabel'), { labeltext: coach ? text(source, 'TF_Coach_AddCoach_Title', 'Volunteer?') : text(source, 'MMenu_PromptQuit_Title', 'Quit') });
    fill.set.set(at(CONFIRM_FILE, 'ConfirmButton'), { labeltext: text(source, 'TF_Coach_Yes', 'Yes') });
    fill.set.set(at(CONFIRM_FILE, 'CancelButton'), { labeltext: text(source, 'TF_Coach_No', 'No') });
    fill.vars.set(
      'text',
      coach
        ? text(source, 'TF_Coach_AddCoach_Text', 'Would you like to volunteer to coach other players and teach them how to play\nTeam Fortress 2?')
        : text(source, 'MMenu_PromptQuit_Body', 'Are you sure you want to quit?'),
    );
  } else {
    files = [INFO_FILE];
    let page: SceneEmbed;
    if (view.kind === 'backpack') page = fillBackpack(input, p, view);
    else if (view.kind === 'loadout') page = fillLoadout(input, p, view);
    else if (view.kind === 'crafting') page = fillCrafting(input, p, view);
    else if (view.kind === 'armory') page = fillArmory(input, p, view);
    else if (view.kind === 'stats') {
      fillStats(input, fill, STATS_EMBEDDED_FILE);
      fillTip(input, fill, STATS_EMBEDDED_FILE, view.tip);
      page = { file: STATS_EMBEDDED_FILE, panels: framed('TFStatsSummary') };
    } else page = fillClasses(input, p);
    if (view.kind === 'items' && view.help !== undefined) bubble = fillExplanation(input, fill, CLASSES_FILE, 'StartExplanation', view.help);
    fill.gate.set(at(INFO_FILE, 'NotificationsPresentPanel'), false);
    const tabs = [text(source, 'Loadout', 'LOADOUT'), text(source, 'Stats', 'STATS')];
    fillSheet(input, p, INFO_FILE, tabs, view.kind === 'stats' ? 1 : 0, [page, ...made]);
    if (view.kind === 'trading') {
      files.push(TRADING_FILE);
      for (const i of [1, 2, 3]) fill.gate.set(at(TRADING_FILE, `StatePanel${i}`), false);
      fill.gate.set(at(TRADING_FILE, 'PlayerListScroller'), false);
    }
  }
  if (source.readText(files[0]) === undefined) return null;
  const text_ = new Map([...p.made].map(([file, blocks]) => [file, `"${file}" { ${blocks.join('\n')} }`]));
  const from: Common = { ...input, source: { ...source, readText: (path) => text_.get(path) ?? source.readText(path) } };
  let scene = build(from, files, fill);
  const drop = isList(view) ? view.drop : undefined;
  if (isList(view) && drop) {
    const box = scene.nodes.find((n) => n.shown && n.name.toLowerCase() === drop)?.rect;
    const items = comboItems(view.kind, drop).map(([token, words], i) => ({ label: text(source, token, words), command: `_pick ${drop} ${i}` }));
    if (box) {
      text_.set(POPUP_FILE, popupFile(input, items, box, { font: 'HudFontSmallest', row: 14, under: true }));
      scene = build(from, [...files, POPUP_FILE], fill);
    }
  }
  if (view.kind === 'backpack' && view.stock) scene = { ...scene, nodes: scene.nodes.map((n) => (n.command === '_stock' ? tickIn(input, n) : n)) };
  if (bubble) scene = withTail(input, scene, CLASSES_FILE, bubble);
  const targets = targetsOf(scene, screen, (_n, command) => ({ kind: 'command', command })).filter(
    // Behind the trading prompt or a help bubble nothing can be pressed.
    (t) => (drop ? t.file === POPUP_FILE : bubble ? inExplanation(t, scene, CLASSES_FILE, bubble) : view.kind !== 'trading' || t.file === TRADING_FILE),
  );
  const scale = screenScale(screen);
  const icons: MenuScene['icons'] = [];
  const byName = new Map(p.icons.map((i) => [i.name.toLowerCase(), i]));
  const box = scene.nodes.find((n) => n.file === POPUP && n.name === 'ItemPopup')?.rect;
  const list = scene.nodes.find((n) => n.name === 'ItemListContainerScroller')?.rect;
  const dropped = scene.nodes.find((n) => n.file === POPUP_FILE)?.rect;
  for (const node of scene.nodes) {
    const icon = node.file === CELLS && node.shown ? byName.get(node.name.toLowerCase()) : undefined;
    if (!icon) continue;
    const { inset } = icon;
    const rect = { x: node.rect.x + inset.x * scale, y: node.rect.y + inset.y * scale, w: inset.w * scale, h: inset.h * scale };
    // The icons lie over the picture: none where the popup covers them, or past the cart's list.
    const hit = (r: Rect) => rect.x < r.x + r.w && r.x < rect.x + rect.w && rect.y < r.y + r.h && r.y < rect.y + rect.h;
    if ((box && hit(box)) || (dropped && hit(dropped)) || (list && rect.y + rect.h > list.y + list.h)) continue;
    icons.push({ item: icon.item, rect });
  }
  for (const t of targets) {
    nameTarget(input, p, t);
    const command = t.action.kind === 'command' ? t.action.command : '';
    if (command === '_stock' && view.kind === 'backpack') t.checked = !!view.stock;
    if (command.startsWith('_drop ')) t.expanded = false;
    if (isList(view) && command.startsWith('_drop ')) t.label = text(source, ...comboWords(view.kind, view, command.slice(6)));
  }
  const field = isList(view) && !drop ? scene.nodes.find((n) => n.shown && n.name.toLowerCase() === 'namefiltertextentry')?.rect : undefined;
  return { scene, targets, icons, field };
}

const NAMES: Readonly<Record<string, readonly [token: string, words: string]>> = {
  backpack: ['BackpackTitle', 'BACKPACK'],
  crafting: ['CraftingExplanation_Title', 'Crafting'],
  armory: ['Armory', 'Mann Co. Catalog'],
  trading: ['TradingExplanation_Title', 'Trading'],
  paintkit_preview: ['PaintkitTitle', 'War Paints'],
  viewcart: ['Store_ViewCart', 'View Cart'],
  characterloadout: ['Loadout', 'Loadout'],
  tauntloadout: ['TF_Taunt', 'Taunt'],
};
const FILTER_NAMES = [
  ['RecipeFilter_Crafting', 'Crafting Items'],
  ['RecipeFilter_CommonItems', 'Common Items'],
  ['RecipeFilter_RareItems', 'Rare Items'],
  ['RecipeFilter_Special', 'Special'],
] as const;

/** What a picture button is called, for screen readers and a phone's list. */
function nameTarget(input: MenuScreenInput, p: Page, t: FlowTarget): void {
  const { source } = input;
  const command = t.action.kind === 'command' ? t.action.command : '';
  const [verb, raw = ''] = command.split(' ');
  const cell = p.icons.find((i) => i.name.toLowerCase() === t.name.toLowerCase());
  if (verb === '_cell' || verb === '_buy') {
    t.label = cell?.item.n ?? t.label;
    t.minor = true;
  } else if (verb === '_slot') {
    const slot = input.worn?.find((s) => s.key === raw);
    if (slot) t.label = slot.item ? `${slot.label}: ${slot.item.n}` : slot.label;
  } else if (verb === 'loadout') {
    const c = LOADOUT_CLASSES[loadoutClass(command)];
    if (c) t.label = text(source, `TF_Class_Name_${c.name}`, c.name);
  } else if (verb === '_filter') {
    const [token, words] = FILTER_NAMES[Number(raw)] ?? FILTER_NAMES[0];
    t.label = text(source, token, words);
  }
  else if (verb === '_nav' && !t.label) {
    const c = LOADOUT_CLASSES[Number(raw) - 1];
    t.label = c ? text(source, `TF_Class_Name_${c.name}`, c.name) : text(source, 'Store_ClassFilter_None', 'All Items');
  } else if (NAMES[command]) t.label = text(source, ...NAMES[command]);
  if (command.startsWith('goto_page_')) t.minor = true;
}


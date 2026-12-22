/** The main menu, the screens its buttons open and the loading screen, from the base HUD's own files. */
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { PC_ENV } from '@/lib/tf2-hud/scheme/cond';
import { parseScheme } from '@/lib/tf2-hud/scheme/scheme';
import type { CatalogItem } from '@/lib/tf2-loadout/catalog-types';
import type { SceneSource } from '../custom-hud/scene';
import type { FlowScene } from './flow-scene';
import { menuLook } from './holiday';
import { buildLoading } from './loading-screen';
import { buildMainMenu, plainCommand } from './main-menu';
import { buildMenuScreen, MENU_SCREEN_FILES, menuStep, openMenu, STORE, type MenuScreenInput, type MenuView } from './menu-screens';
import { OTHER_COMMANDS, OTHER_SCREEN_FILES } from './other-screens';

const BASE = path.resolve(import.meta.dirname, '../../../../public/tf2-hud/base');
const readText = (p: string): string | undefined => {
  const f = path.join(BASE, p);
  return existsSync(f) ? readFileSync(f, 'utf8') : undefined;
};
const source: SceneSource = {
  readText,
  scheme: parseScheme(readText('resource/clientscheme.res')!, PC_ENV),
  env: PC_ENV,
  minmode: false,
  strings: new Map(),
};
/** Files only the asset sync publishes; the copy in the repository is without them. */
const SYNCED = /\/replaybrowser\/|buguipanel_public|econ\/confirmdialog/;
const SYNCED_KINDS = ['replays', 'bug', 'quit', 'coach'];
const screen = { w: 1280, h: 720 };
const ITEMS: CatalogItem[] = Array.from({ length: 60 }, (_, i) => ({ id: i + 1, n: `Item ${i + 1}`, t: 'Shotgun', q: 'unique', s: 'primary', c: 511 }));

const commands = (f: FlowScene | null) => (f?.targets ?? []).flatMap((t) => (t.action.kind === 'command' ? [plainCommand(t.action.command)] : []));
const open = (view: MenuView, over: Partial<MenuScreenInput> = {}) =>
  buildMenuScreen({ source, screen, view, items: ITEMS, inGame: false, ...over });
const words = (f: FlowScene | null) =>
  (f?.scene.nodes ?? []).flatMap((n) => n.ops.flatMap((o) => (o.t === 'text' ? [o.text] : [])));

const menu = (over: Partial<Parameters<typeof buildMainMenu>[0]> = {}) =>
  buildMainMenu({
    source,
    screen,
    inGame: false,
    look: menuLook(undefined, new Date('2026-03-10T12:00:00Z'), () => 0),
    background: 'background_upward',
    ad: 0,
    news: null,
    ...over,
  });

describe('the main menu', () => {
  it('has buttons that open Items and the Shop', () => {
    const all = commands(menu());
    expect(all).toEqual(expect.arrayContaining(['open_charinfo', 'open_store']));
    for (const c of ['open_charinfo', 'open_store']) expect(openMenu(c)).not.toBeNull();
  });

  it('gives every button it draws a place on the screen', () => {
    for (const t of menu()!.targets) {
      expect(t.rect.w * t.rect.h, t.id).toBeGreaterThan(0);
      expect(t.rect.x, t.id).toBeLessThan(screen.w);
      expect(t.rect.y, t.id).toBeLessThan(screen.h);
    }
  });

  it('wears the holiday: Smissmas in December, nothing in March', () => {
    const on = (d: string) => menuLook(undefined, new Date(d), () => 0).conditions;
    expect(on('2026-12-22T12:00:00Z')).toContain('if_christmas');
    expect(on('2026-03-10T12:00:00Z')).toEqual([]);
  });
});

describe('the screens its buttons open', () => {
  it('every file is in the base HUD', () => {
    for (const f of [...MENU_SCREEN_FILES, ...OTHER_SCREEN_FILES].filter((x) => !SYNCED.test(x))) expect(readText(f), f).toBeDefined();
  });

  it('each one is drawn and has a way out', () => {
    const views: MenuView[] = [
      ...['open_charinfo', 'open_charinfo_backpack', 'open_charinfo_crafting', 'open_charinfo_armory', 'open_store', 'quit', ...Object.keys(OTHER_COMMANDS)].map(
        (c) => openMenu(c)!,
      ),
      { kind: 'stats', tip: 0 },
      { kind: 'trading' },
      { kind: 'loadout', cls: 2, taunts: false },
    ];
    for (const view of views) {
      const built = open(view);
      if (SYNCED_KINDS.includes(view.kind)) continue;
      expect(built?.scene.nodes.length, view.kind).toBeGreaterThan(0);
      const steps = commands(built).map((c) => menuStep(view, c, ITEMS));
      expect(steps.some((s) => s === null || (!!s && s.kind === 'items')), view.kind).toBe(true);
    }
  });

  it('the Shop puts an item in the cart, shows the cart, and keeps it on the way back', () => {
    let v: MenuView = menuStep(STORE, '_buy 3', ITEMS)!;
    v = menuStep(v, 'viewcart', ITEMS)!;
    expect(v).toMatchObject({ kind: 'store', cart: [3], checkout: true });
    v = menuStep(v, 'back', ITEMS)!;
    expect(v).toMatchObject({ kind: 'store', cart: [3], checkout: false });
    expect(menuStep(v, 'back', ITEMS)).toBeNull();
  });

  it('the backpack pages go round', () => {
    const first = menuStep({ kind: 'backpack', page: 0 }, 'prevpage', ITEMS)!;
    expect(first).not.toMatchObject({ page: 0 });
    expect(menuStep(first, 'nextpage', ITEMS)).toEqual({ kind: 'backpack', page: 0 });
  });
});

describe('the class loadout', () => {
  const worn = [
    { key: 'primary', label: 'Primary', item: ITEMS[0] },
    { key: 'cosmetic1', label: 'Cosmetic 1' },
    { key: 'taunt1', label: 'Taunt 1' },
  ];
  const slots = (taunts: boolean) => {
    const built = open({ kind: 'loadout', cls: 2, taunts }, { worn });
    return { built, slots: built!.targets.filter((t) => t.action.kind === 'command' && t.action.command.startsWith('_slot')) };
  };

  it('puts weapons left of the class and cosmetics right, and names what is in a slot', () => {
    const { built, slots: s } = slots(false);
    expect(s.map((t) => t.label)).toEqual(['Primary: Item 1', 'Cosmetic 1']);
    expect(s[0].rect.x + s[0].rect.w).toBeLessThan(screen.w / 2);
    expect(s[1].rect.x).toBeGreaterThan(screen.w / 2);
    expect(words(built).map((w) => w.toLowerCase())).toContain('item 1');
  });

  it('shows the taunts on their own page', () => {
    expect(slots(true).slots.map((t) => t.label)).toEqual(['Taunt 1']);
    expect(menuStep({ kind: 'loadout', cls: 2, taunts: false }, 'tauntloadout', ITEMS)).toMatchObject({ taunts: true });
  });
});

describe('the loading screen', () => {
  const load = (over = {}) =>
    buildLoading({ source, screen, map: 'ctf_turbine', title: 'Turbine', mode: 'ctf', mvm: false, fraction: 0.5, stage: 'Initializing world...', pick: 0, ...over })!;
  const images = (f: FlowScene) => f.scene.nodes.flatMap((n) => n.ops.flatMap((o) => (o.t === 'image' ? [o.path] : []))).join(' ');

  it('names the map over its photos, with the engine dialog in front', () => {
    const built = load();
    expect(words(built).map((w) => w.toLowerCase())).toEqual(expect.arrayContaining(['turbine', 'initializing world...']));
    expect(images(built)).toContain('stamp_background_map');
    expect(images(built)).toContain('menu_photos_ctf_turbine');
  });

  it('is the robots’ own in Mann vs. Machine', () => {
    expect(images(load({ mvm: true, mode: null }))).toContain('mvm_background_map');
  });
});

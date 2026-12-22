/** What the game draws over the view and the menus of the PDAs, laid out from the base files. */
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { PC_ENV } from '@/lib/tf2-hud/scheme/cond';
import { parseScheme } from '@/lib/tf2-hud/scheme/scheme';
import type { ImageOp, PanelNode, TextOp } from '@/lib/tf2-hud/scene/types';
import { TF_COND } from '../../sim/conditions';
import {
  emptyAmmo,
  emptyConditions,
  emptyEngineer,
  emptyHudState,
  emptyMeters,
  type HudLocalPlayer,
  type HudState,
  type HudWeaponSlot,
} from '../hud-state';
import { liveVars, toTestState } from './adapter';
import { ALL_INGAME_FILES, bindingsFor, EMBEDDED_INGAME_FILES, inGameFiles } from './bindings';
import { NO_TIMES, NO_UI, type ElementEnv, type HudElement, type HudPda, type HudUi } from './elements';
import { itemIconPath } from './item-icons';
import { readMenuText } from './menus';
import { MOD_TEXTURES_FILE, modTextures } from './mod-textures';
import { PDA_FILES } from './pda-menus';
import { InGameScene, type SceneSource } from './scene';
import { chargeEdge, viewElements } from './view-elements';
import { weaponElement } from './weapon-panel';

const BASE = path.resolve(import.meta.dirname, '../../../../public/tf2-hud/base');
const readBase = (p: string): string | undefined => {
  const f = path.join(BASE, p);
  return existsSync(f) ? readFileSync(f, 'utf8') : undefined;
};
const scheme = parseScheme(readBase('resource/clientscheme.res')!, PC_ENV);
const source: SceneSource = { readText: readMenuText(readBase), scheme, env: PC_ENV, minmode: false, strings: new Map() };
const screen = { w: 1920, h: 1080 };

const player = (over: Partial<HudLocalPlayer> = {}): HudLocalPlayer => ({
  id: 1,
  name: 'me',
  team: 2,
  cls: 3,
  alive: true,
  health: 200,
  maxHealth: 200,
  maxBuffedHealth: 300,
  ammo: emptyAmmo(),
  activeSlot: 0,
  activeWeapon: null,
  slots: [],
  meters: emptyMeters(),
  conditions: emptyConditions(),
  engineer: null,
  respawnIn: null,
  spectating: null,
  ...over,
});

const VIEW: HudUi['view'] = { crosshair: { style: 'default', color: 'rgb(200 200 200)', scale: 1 }, damageNumbers: true };

function env(local: Partial<HudLocalPlayer>, more: Partial<HudState> = {}, over: { ui?: Partial<HudUi>; missing?: RegExp; still?: boolean } = {}): ElementEnv {
  return {
    state: { ...emptyHudState(), local: player(local), ...more },
    ui: { ...NO_UI, view: VIEW, ...over.ui },
    uiAt: NO_TIMES,
    source,
    chatScheme: scheme,
    icons: modTextures(source.readText(MOD_TEXTURES_FILE)),
    screen,
    textWidth: (t, f) => t.length * f.px * 0.5,
    images: { get: (p: string) => (over.missing?.test(p) ? null : { width: 256, height: 256, additive: false, alpha: 1 }) } as unknown as ElementEnv['images'],
    anim: new Map() as unknown as ElementEnv['anim'],
    still: over.still ?? false,
  };
}
const drawn = (els: (HudElement | null)[], id: string): PanelNode[] =>
  els.filter((e) => e !== null).filter((e) => e.id.startsWith(id)).flatMap((e) => e.build());
const images = (nodes: PanelNode[]) => nodes.flatMap((n) => n.ops.filter((o): o is ImageOp => o.t === 'image'));
const texts = (nodes: PanelNode[]) => nodes.flatMap((n) => n.ops.filter((o): o is TextOp => o.t === 'text')).map((o) => o.text);

describe('over the view', () => {
  it('covers the screen with a condition’s overlay, the ÜberCharge over all others', () => {
    const cond = (over: Partial<HudLocalPlayer['conditions']>) => env({ conditions: { ...emptyConditions(), ...over } });
    const of = (e: ElementEnv) => images(drawn(viewElements(e), 'ScreenOverlay')).map((o) => o.path);
    expect(of(cond({}))).toEqual([]);
    expect(of(cond({ active: [TF_COND.BURNING] }))).toEqual(['materials/effects/imcookin']);
    expect(of(cond({ active: [TF_COND.BURNING], ubered: true }))).toEqual(['materials/effects/invuln_overlay_red']);
    // A texture the pack lacks is left out, not drawn as a checkerboard over the game.
    expect(of(env({ conditions: { ...emptyConditions(), ubered: true } }, {}, { missing: /effects/ }))).toEqual([]);
  });

  it('draws the scope as four corners of a 4:3 middle, black beside it, and no crosshair', () => {
    const zoomed = { conditions: { ...emptyConditions(), zoomed: true }, meters: { ...emptyMeters(), sniperCharge: 0.5 } };
    const els = viewElements(env(zoomed));
    const [scope] = drawn(els, 'HudScope');
    const corners = images([scope]);
    expect(corners.map((c) => [c.rect.x, c.rect.y, c.rotate])).toEqual([
      [240, 0, undefined],
      [960, 0, 1],
      [960, 540, 3],
      [240, 540, 2],
    ]);
    expect(scope.ops.filter((o) => o.t === 'rect').map((o) => o.rect)).toEqual([
      { x: 0, y: 0, w: 240, h: 1080 },
      { x: 1680, y: 0, w: 240, h: 1080 },
    ]);
    expect(drawn(els, 'HudCrosshair')).toEqual([]);
    // Half a charge: what is lit ends where the ramp of the material does.
    const [lit, dim] = drawn(els, 'HudScopeCharge');
    expect(lit.rect.w / 144).toBeCloseTo(chargeEdge(0.5), 2);
    expect(dim.alpha).toBeLessThan(0.5);
    expect(drawn(viewElements(env({ ...zoomed, meters: { ...emptyMeters(), sniperCharge: 1 } })), 'HudScopeCharge')).toHaveLength(1);
  });

  it('draws the weapon’s crosshair from the sprite sheet, tinted, and a plain one without it', () => {
    const [cross] = drawn(viewElements(env({})), 'HudCrosshair');
    expect(images([cross])[0]).toMatchObject({ path: 'materials/sprites/crosshairs', tint: { r: 200, g: 200, b: 200 } });
    expect(cross.clip).toEqual({ x: 944, y: 524, w: 32, h: 32 });
    const [plain] = drawn(viewElements(env({}, {}, { missing: /crosshairs/ })), 'HudCrosshair');
    expect(plain.ops.map((o) => o.t)).toEqual(['rect', 'rect', 'rect', 'rect']);
    // A style of our own is the page's to draw.
    const own = env({}, {}, { ui: { view: { ...VIEW!, crosshair: { style: 'dot', color: '#fff', scale: 1 } } } });
    expect(drawn(viewElements(own), 'HudCrosshair')).toEqual([]);
  });

  it('points a wedge at each attacker, longer lived for more damage', () => {
    const hurt = (amount: number) => ({ id: amount, at: 0, amount, dir: { x: 0, y: 0 }, angle: 90 });
    const at = (now: number) => drawn(viewElements(env({}, { now, hurts: [hurt(10), hurt(100)] })), 'HudDamageIndicator');
    const [small, big] = at(0.5);
    expect(small.rect.x + small.rect.w / 2).toBeGreaterThan(screen.w / 2);
    expect(Math.abs(small.rect.y + small.rect.h / 2 - screen.h / 2)).toBeLessThan(2);
    expect(images([small])[0].angle).toBe(90);
    expect(big.rect.w).toBeGreaterThan(small.rect.w);
    expect(at(1.5)).toHaveLength(1);
  });

  it('raises damage and metal numbers, and leaves the first out when they are turned off', () => {
    const more: Partial<HudState> = {
      now: 1,
      damageNumbers: [{ id: 1, at: 1, amount: 48, crit: 0, screen: { x: 0.25, y: 0.5 }, world: null }],
      metalDeltas: [{ id: 2, at: 1, amount: -130 }],
    };
    const els = viewElements(env({}, more));
    const [n] = drawn(els, 'CDamageAccountPanel');
    expect([texts([n]), n.rect.x, n.rect.y]).toEqual([['-48'], 480, 540]);
    expect(texts(drawn(els, 'CHudAccountPanel'))).toEqual(['-130']);
    const off = viewElements(env({}, more, { ui: { view: { ...VIEW!, damageNumbers: false } } }));
    expect(drawn(off, 'CDamageAccountPanel')).toEqual([]);
  });

  it('puts a caller out of sight on the ring, with the arrow on his side', () => {
    const caller = { id: 4, screen: null, angle: 90, scale: 1, hurt: 0.5, burning: false, bleeding: false };
    const right = drawn(viewElements(env({ cls: 5 }, { callers: [caller] })), 'MedicCallerPanel');
    const left = drawn(viewElements(env({ cls: 5 }, { callers: [{ ...caller, angle: -90 }] })), 'MedicCallerPanel');
    const arrow = (nodes: PanelNode[]) => nodes.find((n) => images([n])[0]?.path.includes('medic_arrow'))!.rect.x;
    const middle = (nodes: PanelNode[]) => nodes[0].rect.x + nodes[0].rect.w / 2;
    expect(arrow(right)).toBeGreaterThan(middle(right));
    expect(middle(right)).toBeGreaterThan(screen.w / 2);
    expect(arrow(left)).toBeLessThan(middle(left));
    expect(middle(left)).toBeLessThan(screen.w / 2);
  });
});

describe('the row of weapons', () => {
  const weapons: HudWeaponSlot[] = ['Scattergun', 'Pistol', 'Bat'].map((name, slot) => ({ slot, defindex: 13 + slot, name, active: slot === 0 }));
  const row = (over: { demo?: boolean; weapons?: HudWeaponSlot[] } = {}) =>
    drawn([weaponElement(env({ team: 3 }, { weaponSelection: { selected: 1, demo: false, weapons, ...over } }))], 'HudWeaponSelection');

  it('stands down the right edge, the marked one larger and on the team’s colour', () => {
    const nodes = row();
    // hudlayout.res: 72×54 and 110×77 units with 4 between, the row centred.
    expect(nodes.map((n) => n.rect.w)).toEqual([162, 247, 162]);
    expect(nodes.every((n) => n.rect.x + n.rect.w <= screen.w - 8)).toBe(true);
    expect(Math.abs((nodes[0].rect.y + nodes[2].rect.y + nodes[2].rect.h) / 2 - screen.h / 2)).toBeLessThan(3);
    const plates = nodes.map((n) => images([n])[0].path);
    expect(plates).toEqual(['color_panel_brown', 'color_panel_blu', 'color_panel_brown'].map((p) => `materials/hud/${p}`));
    expect(images([nodes[1]])[1].path).toBe(itemIconPath(14));
    expect(texts([nodes[1]])).toEqual(['Pistol', '2']);
  });

  it('says when the marked one is out of ammo, and shows no keys while it runs by itself', () => {
    const dry = weapons.map((w) => ({ ...w, empty: w.slot === 1 }));
    expect(texts([row({ weapons: dry })[1]])).toEqual(['Pistol', 'OUT OF AMMO', '2']);
    expect(row({ demo: true }).flatMap((n) => texts([n]))).toEqual(['Scattergun', 'Pistol', 'Bat']);
  });
});

describe('the PDAs’ menus', () => {
  function menu(kind: HudPda['kind'], local: Partial<HudLocalPlayer>, team = 2) {
    const state: HudState = { ...emptyHudState(), local: player(local) };
    const test = toTestState(state);
    const pda = { kind, team };
    const { scene } = new InGameScene(source).build({
      files: inGameFiles(state, test, { pda }),
      test,
      vars: liveVars(state, test),
      bindings: bindingsFor(state, test, source.strings, { source, screen, pda, keys: new Map([['lastinv', 'Q']]) }),
      screen,
    });
    return scene.nodes.filter((n) => n.shown && n.file.includes('_menu/'));
  }
  const engineer = { ...emptyEngineer(), metal: 110, dispenser: { ...emptyEngineer().dispenser, exists: true } };
  /** Which file each slot of the menu shows. */
  const files = (nodes: PanelNode[]) => [...new Set(nodes.map((n) => n.file.split('/').pop()!.replace('.res', '')))].filter((f) => !/^(hudmenu|base_)/.test(f));

  it('offers what can be built: what is there already, and what the metal is short for', () => {
    const nodes = menu('build', { cls: 9, engineer });
    expect(files(nodes).sort()).toEqual(['dispenser_already_built', 'sentry_cant_afford', 'tele_entrance_active', 'tele_exit_active']);
    const labels = nodes.flatMap((n) => texts([n]));
    expect(labels).toEqual(expect.arrayContaining(['1', '2', '3', '4', '130', '50']));
    // The icons are rectangles of a sheet, which no texture is named after.
    expect(images(nodes).filter((o) => o.path.startsWith('materials/vgui/')).map((o) => o.path)).toEqual([]);
    expect(nodes.some((n) => n.control === 'Drawn')).toBe(true);
    // Up only with the PDA in the hand of a living Engineer.
    expect(menu('build', { cls: 9, engineer, alive: false })).toEqual([]);
  });

  it('tears down only what stands', () => {
    expect(files(menu('destroy', { cls: 9, engineer })).sort()).toEqual([
      'dispenser_active',
      'sentry_inactive',
      'tele_entrance_inactive',
      'tele_exit_inactive',
    ]);
  });

  it('shows the nine disguises of the chosen team', () => {
    const red = files(menu('disguise', { cls: 8 }, 2));
    expect(red).toHaveLength(9);
    expect(red.every((f) => f.endsWith('_red'))).toBe(true);
    expect(files(menu('disguise', { cls: 8 }, 3)).every((f) => f.endsWith('_blue'))).toBe(true);
  });

  it('fetches every file it reads', () => {
    for (const f of PDA_FILES) {
      expect([...ALL_INGAME_FILES, ...EMBEDDED_INGAME_FILES]).toContain(f);
      expect(readBase(f), f).toBeDefined();
    }
  });
});

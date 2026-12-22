/** The player's own panels against the game's code: meters, buildings, charge, health, disguise, target IDs. */
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { PC_ENV } from '@/lib/tf2-hud/scheme/cond';
import { parseScheme } from '@/lib/tf2-hud/scheme/scheme';
import type { ImageOp, PanelNode, RectOp, TextOp } from '@/lib/tf2-hud/scene/types';
import { TF_COND } from '../../sim/conditions';
import {
  emptyAmmo,
  emptyConditions,
  emptyEngineer,
  emptyHudState,
  emptyMeters,
  type HudItemMeter,
  type HudLocalPlayer,
  type HudState,
  type HudTarget,
} from '../hud-state';
import { liveVars, toTestState } from './adapter';
import { bindingsFor, inGameFiles } from './bindings';
import { readMenuText } from './menus';
import { InGameScene, type SceneSource } from './scene';

const BASE = path.resolve(import.meta.dirname, '../../../../public/tf2-hud/base');
const readBase = (p: string): string | undefined => {
  const f = path.join(BASE, p);
  return existsSync(f) ? readFileSync(f, 'utf8') : undefined;
};
const source: SceneSource = {
  readText: readMenuText(readBase),
  scheme: parseScheme(readBase('resource/clientscheme.res')!, PC_ENV),
  env: PC_ENV,
  minmode: false,
  strings: new Map([['building_hud_sentry_kills_assists', '%numkills% (%numassists%)']]),
};
const screen = { w: 1280, h: 720 };
const S = 1.5;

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
const stateOf = (local: Partial<HudLocalPlayer>, more: Partial<HudState> = {}): HudState => ({
  ...emptyHudState(),
  local: player(local),
  ...more,
});

function draw(state: HudState, still = false) {
  const test = toTestState(state);
  const { scene } = new InGameScene(source).build({
    files: inGameFiles(state, test),
    test,
    vars: liveVars(state, test),
    bindings: bindingsFor(state, test, source.strings, { source, screen, still }),
    screen,
  });
  const shown = scene.nodes.filter((n) => n.shown);
  return (name: string, file?: string): PanelNode[] =>
    shown.filter((n) => n.name.toLowerCase() === name && n.control !== 'Drawn' && (!file || n.id.includes(`/${file}.res#`)));
}
const op = <T extends { t: string }>(n: PanelNode | undefined, t: T['t']) => n?.ops.find((o) => o.t === t) as T | undefined;
const text = (n: PanelNode | undefined) => op<TextOp>(n, 'text')?.text;
const image = (n: PanelNode | undefined) => op<ImageOp>(n, 'image')?.path.toLowerCase();
const fill = (n: PanelNode | undefined) => {
  const f = op<RectOp>(n, 'rect')?.fill;
  return f && [f.r, f.g, f.b];
};

const meters = (items: HudItemMeter[], over: Partial<HudLocalPlayer> = {}, more = {}) =>
  stateOf({ ...over, meters: { ...emptyMeters(), items, ...more } });

describe('item meters', () => {
  it('shows every meter of the loadout, side by side, each with its own label and count', () => {
    const cleaver: HudItemMeter = { kind: 'cleaver', label: 'CLEAVER', value: 0.5 };
    const bonk: HudItemMeter = { kind: 'bonk', label: 'BONK', value: 0.25 };
    const alone = draw(meters([bonk], { cls: 1 }))('huditemeffectmeter')[0].rect;
    const both = draw(meters([bonk, cleaver], { cls: 1 }));
    expect(both('itemeffectmeterlabel').map(text).sort()).toEqual(['BONK', 'CLEAVER']);
    // Two up: each file's own x_offset moves its panel left; the place is the file's, not hudlayout.res's.
    const at = both('huditemeffectmeter', 'huditemeffectmeter_scout')[0].rect;
    expect(at.x).toBeLessThan(alone.x);
    const bars = both('itemeffectmeter', 'huditemeffectmeter_scout').map((n) => op<RectOp>(n, 'rect')!.rect.w / n.rect.w);
    expect(bars[0]).toBeCloseTo(0.25);

    const spy = draw(
      meters(
        [
          { kind: 'cloak', label: 'CLOAK', value: 1 },
          { kind: 'revolver', label: 'CRITS', value: 1, count: 3 },
          { kind: 'spycicle', label: 'KNIFE', value: 0.5 },
        ],
        { cls: 8 },
      ),
    );
    expect(spy('itemeffectmeterlabel').map(text).sort()).toEqual(['CLOAK', 'CRITS', 'KNIFE']);
    expect(spy('itemeffectmetercount').map(text)).toEqual(['3']);
  });

  it('draws two meters of one file apart, and flashes a full one red', () => {
    const s = meters(
      [
        { kind: 'jarate', label: 'JAR', value: 1 },
        { kind: 'razorback', label: 'RAZORBACK', value: 0.5, flash: true },
      ],
      { cls: 2 },
    );
    const d = draw({ ...s, now: 0.2 });
    expect(d('itemeffectmeterlabel').map(text).sort()).toEqual(['JAR', 'RAZORBACK']);
    const colors = d('itemeffectmeter').map(fill);
    expect(colors).toContainEqual([255, 255, 255]);
    expect(colors).toContainEqual([180, 0, 0]);
  });

  it('gives the Demoman his pipes or his shield charge, and the charge-up bar only while one charges', () => {
    const none = draw(meters([], { cls: 4 }, { stickyCount: 0 }));
    expect(none('nopipespresentpanel')).toHaveLength(1);
    expect(none('pipespresentpanel')).toHaveLength(0);
    expect(none('chargemeter')).toHaveLength(0);
    const up = draw(meters([], { cls: 4 }, { stickyCount: 3, chargeUp: 0.5 }));
    expect(up('pipespresentpanel')).toHaveLength(1);
    expect(up('chargemeter').map((n) => n.id.split('#')[0])).toEqual(['resource/ui/huddemomancharge.res']);
    const shield = draw(
      meters([{ kind: 'shield', label: '', value: 0.5, color: '255 0 0 255' }], { cls: 4 }, { stickyCount: 3, shieldEquipped: true }),
    );
    expect(shield('pipespresentpanel')).toHaveLength(0);
    const bar = shield('chargemeter', 'huddemomanpipes')[0];
    expect(fill(bar)).toEqual([255, 0, 0]);
    expect(op<RectOp>(bar, 'rect')!.rect.w / bar.rect.w).toBeCloseTo(0.5, 1);
  });

  it('keeps the bow’s charge beside the Jarate', () => {
    const d = draw(meters([{ kind: 'jarate', label: 'JAR', value: 1 }, { kind: 'huntsman', label: '', value: 0.7 }], { cls: 2 }));
    expect(d('chargemeter', 'hudbowcharge')).toHaveLength(1);
    expect(d('itemeffectmeterlabel').map(text)).toEqual(['JAR']);
  });
});

describe('building panels', () => {
  const engineer = () => {
    const e = emptyEngineer();
    Object.assign(e.sentry, { exists: true, level: 2, health: 40, maxHealth: 180, shells: 10, maxShells: 120, rockets: 0, maxRockets: 20, kills: 7, assists: 2, upgradeMetal: 100, upgradeMetalRequired: 200 });
    Object.assign(e.dispenser, { exists: true, level: 1, health: 150, maxHealth: 150, building: true, buildProgress: 0.5, metal: 200 });
    Object.assign(e.entrance, { exists: true, level: 3, health: 216, maxHealth: 216, recharging: true, charge: 0.25, linked: true, timesUsed: 9 });
    return e;
  };
  it('shows one state at a time, with the numbers and icons of that state', () => {
    const d = draw(stateOf({ cls: 9, team: 3, engineer: engineer() }));
    const gun = 'hud_obj_sentrygun';
    expect(text(d('killslabel', gun)[0])).toBe('7 (2)');
    expect(d('icon_sentry_2', gun)).toHaveLength(1);
    expect(d('icon_sentry_1', gun)).toHaveLength(0);
    expect([d('icon_upgrade_1', gun), d('icon_upgrade_2', gun), d('icon_upgrade_3', gun)].map((x) => x.length)).toEqual([0, 1, 0]);
    expect(d('buildingpanel', gun)).toHaveLength(0);
    expect(d('rockets', gun)).toHaveLength(0);
    expect(d('upgrade', gun)).toHaveLength(1);
    expect(fill(d('shells', gun)[0])).toEqual([255, 0, 0]);
    const box = 'hud_obj_dispenser';
    expect(d('runningpanel', box)).toHaveLength(0);
    expect(d('buildingprogress', box)).toHaveLength(1);
    expect(d('wrenchicon', box)).toHaveLength(0);
    const tele = 'hud_obj_tele_entrance';
    expect(d('chargingpanel', tele)).toHaveLength(1);
    expect(d('fullychargedpanel', tele)).toHaveLength(0);
    expect(d('upgrade', tele)).toHaveLength(0);
    expect(d('notbuiltpanel', 'hud_obj_tele_exit')).toHaveLength(1);
    // Damaged, and nearly out of shells: the tray is out with the wrench.
    expect(d('alerttray', gun)).toHaveLength(1);
    expect(d('wrenchicon', gun)).toHaveLength(1);
    expect(d('sappericon', gun)).toHaveLength(0);
    // 9 units in from the corner of the container.
    expect(d('buildingstatusitem', gun)[0].rect).toMatchObject({ x: Math.trunc((9 * 1280) / 640), y: Math.trunc(9 * S) });
  });

  it('draws the icons by their mod_textures names and the health bar in segments from the bottom', () => {
    const e = engineer();
    const s = stateOf({ cls: 9, team: 3, engineer: e });
    const test = toTestState(s);
    const nodes = new InGameScene(source).build({
      files: inGameFiles(s, test),
      test,
      vars: liveVars(s, test),
      bindings: bindingsFor(s, test, source.strings, { source, screen }),
      screen,
    }).scene.nodes;
    const drawn = (name: string) =>
      nodes.filter((n) => n.control === 'Drawn' && n.id.includes('hud_obj_sentrygun') && n.name.toLowerCase() === name);
    expect(image(drawn('icon_sentry_2')[0])).toBe('materials/hud/hud_obj_status_sentry_2');
    expect(image(drawn('background')[0])).toBe('materials/hud/eng_status_area_sentry_blue');
    const rects = drawn('health').flatMap((n) => n.ops.filter((o): o is RectOp => o.t === 'rect'));
    const lit = rects.filter((o) => o.fill.g === 0);
    expect(rects.length).toBeGreaterThan(8);
    expect(lit).toHaveLength(Math.trunc((rects.length * 40) / 180));
    expect(Math.min(...lit.map((o) => o.rect.y))).toBeGreaterThan(Math.max(...rects.filter((o) => o.fill.g).map((o) => o.rect.y)));
  });

  it('shows a Spy what his sapper sits on, and nothing without one', () => {
    const d = draw(stateOf({ cls: 8, sapper: { kind: 'dispenser', level: 1, health: 75, maxHealth: 150, own: 1 } }));
    const bar = d('targethealth', 'hud_obj_sapper')[0];
    expect(op<RectOp>(bar, 'rect')!.rect.w / bar.rect.w).toBeCloseTo(0.5, 1);
    expect(draw(stateOf({ cls: 8 }))('buildingstatusitem')).toHaveLength(0);
  });
});

describe('Medic charge', () => {
  const medic = (over: object, activeSlot = 1) =>
    draw(stateOf({ cls: 5, activeSlot, meters: { ...emptyMeters(), uber: 0.999, ...over } }));
  it('is up with the Medi Gun and the saw, not the syringe gun, and counts whole percent', () => {
    expect(medic({}, 0)('chargemeter')).toHaveLength(0);
    expect(medic({}, 2)('chargemeter')).toHaveLength(1);
    expect(medic({})('chargemeter1')).toHaveLength(0);
    const test = toTestState(stateOf({ cls: 5, meters: { ...emptyMeters(), uber: 0.999 } }));
    const s = stateOf({ cls: 5, meters: { ...emptyMeters(), uber: 0.999 } });
    expect(bindingsFor(s, test).varsFor?.('resource/ui/hudmediccharge.res')?.get('charge')).toBe('99');
  });
  it('splits the Vaccinator’s into four, full ones white', () => {
    const d = medic({ uber: 0.6, medigunType: 3 });
    expect(d('chargemeter')).toHaveLength(0);
    const bars = [1, 2, 3, 4].map((i) => d(`chargemeter${i}`)[0]);
    expect(bars.map((b) => Math.round((op<RectOp>(b, 'rect')!.rect.w / b.rect.w) * 10) / 10)).toEqual([1, 1, 0.4, 0]);
    expect(bars.map((b) => fill(b)![0])).toEqual([255, 255, 190, 190]);
  });
});

describe('health', () => {
  const at = (health: number, over: Partial<HudLocalPlayer> = {}) => draw(stateOf({ health, ...over }));
  it('grows a white plate with overheal and a red one below 49 %, and shows the maximum when hurt', () => {
    const plate = (health: number) => at(health)('playerstatushealthbonusimage')[0];
    expect(plate(200)).toBeUndefined();
    expect(plate(99)).toBeUndefined();
    const full = plate(300);
    const half = plate(250);
    // 35 real pixels each side at the most.
    expect(full.rect.w - half.rect.w).toBe(2 * (35 - Math.round(35 / 2)));
    expect(op<ImageOp>(full, 'image')!.tint).toMatchObject({ r: 255, g: 255, b: 255 });
    const low = plate(20);
    expect(op<ImageOp>(low, 'image')!.tint).toMatchObject({ r: 255, g: 0, b: 0 });
    expect(low.rect.w).toBeGreaterThan(plate(90).rect.w);
    expect(text(at(100)('playerstatusmaxhealthvalue')[0])).toBe('200');
    expect(text(at(197)('playerstatusmaxhealthvalue')[0]) ?? '').toBe('');
  });

  it('lines the status icons up 100 pixels apart, one per kind of buff, flashing', () => {
    const conditions = {
      ...emptyConditions(),
      active: [TF_COND.MEDIGUN_UBER_FIRE_RESIST, TF_COND.MEDIGUN_SMALL_FIRE_RESIST, TF_COND.BLEEDING, TF_COND.STUNNED],
    };
    const d = at(200, { conditions });
    const buff = d('playerstatus_medicuberfireresistimage')[0];
    expect(image(buff)).toBe('materials/hud/defense_buff_fire_red');
    expect(d('playerstatus_medicsmallfireresistimage')).toHaveLength(0);
    const bleed = d('playerstatusbleedimage')[0];
    const slow = d('playerstatusslowed')[0];
    expect([bleed.rect.x - buff.rect.x, slow.rect.x - bleed.rect.x]).toEqual([100, 100]);
    expect(op<ImageOp>(bleed, 'image')!.tint).toMatchObject({ g: 0, b: 0 });
    expect(d('playerstatusmilkimage')).toHaveLength(0);
  });

  it('turns the ammo plate red below 40 % of clip and reserve together, growing as it empties', () => {
    const plate = (clip: number, reserve: number) =>
      at(200, { ammo: { ...emptyAmmo(), kind: 'clip', clip, maxClip: 4, reserve, maxReserve: 20 } })('hudweaponlowammoimage')[0];
    expect(plate(4, 6)).toBeUndefined();
    expect(plate(1, 20)).toBeUndefined();
    expect(plate(4, 5)).toBeDefined();
    expect(plate(0, 0).rect.w - plate(4, 5).rect.w).toBeGreaterThanOrEqual(8);
  });
});

describe('the Spy', () => {
  const spy = (over: object) => stateOf({ cls: 8, conditions: { ...emptyConditions(), ...over } });
  it('wears his disguise in the portrait and fades with the cloak', () => {
    const portrait = (over: object) => image(draw(spy(over))('playerstatusclassimage')[0]);
    expect(portrait({})).toBe('materials/hud/class_spyred');
    expect(portrait({ disguised: true, disguiseClass: 4, disguiseTeam: 3 })).toBe('materials/hud/class_demoblue');
    expect(portrait({ invis: 0.5 })).toBe('materials/hud/class_spyred_halfcloak');
    expect(portrait({ invis: 1, disguised: true, disguiseClass: 9, disguiseTeam: 3 })).toBe('materials/hud/class_engiblue_cloak');
    expect(draw(spy({ disguised: true, disguiseClass: 4, disguiseTeam: 3 }))('playerstatusspyimage')).toHaveLength(1);
  });
  it('has the disguise panel once disguised, with the disguise’s health and weapon', () => {
    expect(draw(spy({ disguising: true }))('disguisestatusbg')).toHaveLength(0);
    const d = draw(
      spy({
        disguised: true,
        disguiseClass: 6,
        disguiseTeam: 3,
        disguise: { name: 'Heavy Bot', health: 120, maxHealth: 300, weaponName: 'Minigun' },
      }),
    );
    expect(image(d('disguisestatusbg')[0])).toBe('materials/hud/color_panel_blu');
    expect(text(d('disguisenamelabel')[0])).toBe('Heavy Bot');
    expect(text(d('weaponnamelabel')[0])).toBe('Minigun');
    expect(d('playerstatushealthvalue').map(text)).toContain('120');
  });
});

describe('target IDs', () => {
  const target = (over: Partial<HudTarget> = {}): HudTarget => ({
    id: 5,
    name: 'Bot',
    team: 2,
    cls: 3,
    health: 100,
    maxHealth: 200,
    uber: null,
    ...over,
  });
  it('floats a player’s health over his head instead of in the panel', () => {
    const d = draw(stateOf({}, { target: target({ head: { x: 0.5, y: 0.25 } }) }));
    expect(text(d('targetnamelabel')[0])).toBe('Bot');
    expect(d('spectatorguihealth', 'targetid')).toHaveLength(0);
    const icon = d('healthicon')[0];
    expect(icon.rect).toMatchObject({ x: 640 - 24, y: 180 - 48 });
    expect(draw(stateOf({}, { target: target({ head: null }) }))('healthicon')).toHaveLength(0);
    // The plate is translucent (tf_hud_target_id_alpha 100).
    expect(d('targetidbg')[0].alpha).toBeCloseTo(100 / 255);
  });
  it('reads a building by its kind, builder and upgrade, with its health in the panel', () => {
    const object = { kind: 'dispenser' as const, level: 2, upgradeMetal: 50, upgradeMetalRequired: 200 };
    const d = draw(stateOf({}, { target: target({ object }) }));
    expect(text(d('targetnamelabel')[0])).toBe('Dispenser built by Bot');
    expect(text(d('targetdatalabel')[0])).toBe('( Level 2 ) Upgrade Progress: 50 / 200');
    expect(d('spectatorguihealth')).toHaveLength(1);
    expect(d('buildingstatushealthimagebg')).toHaveLength(1);
  });
  it('puts a patient or a healer in the second panel, below the first', () => {
    const second = target({ id: 6, name: 'Medic Bot', cls: 5, uber: 0.4, heals: 'healer' });
    const d = draw(stateOf({}, { target: target(), target2: second }));
    const names = d('targetnamelabel').sort((a, b) => a.rect.y - b.rect.y);
    expect(names.map(text)).toEqual(['Bot', 'Healer: Medic Bot']);
    expect(d('targetdatalabel').map(text)).toContain('ÜberCharge: 40%');
  });
  it('tells the team what a friendly Spy is disguised as', () => {
    const d = draw(stateOf({}, { target: target({ disguisedAs: { cls: 5, enemy: true } }) }));
    expect(text(d('targetdatalabel')[0])).toBe('Disguised as enemy Medic');
  });
});

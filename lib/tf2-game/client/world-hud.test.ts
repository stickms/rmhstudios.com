/** What the HUD reads from the world around the player: who is where, what it says about them, and what it sounds. */
import { describe, expect, it } from 'vitest';
import { TF_CLASS_MEDIC, TF_CLASS_SOLDIER, TF_CLASS_SPY } from '../core/constants';
import { TF_COND } from '../sim/conditions';
import type { NetRecord } from '../sim/net-schema';
import { BuildingBeeps } from './building-beeps';
import { emptyEngineer, type HudBuilding, type HudEngineer, type HudItemMeter, type HudWeaponSlot } from './hud-state';
import { MeterBeeps } from './item-meters';
import { projectPoint, type ViewFrustum } from './project';
import { findTarget, secondTarget, type TargetBuilding, type TargetPlayer } from './target-id';
import { selectable, SELECTION_SECONDS, WeaponSelection } from './weapon-selection';
import { bearing, placeCallers, placeHurts, placeNumbers } from './world-hud';

const eye = { x: 0, y: 0, z: 68 };
/** Looking along +x. */
const ahead: ViewFrustum = { eye, angles: { x: 0, y: 0, z: 0 }, vfov: 60, aspect: 16 / 9 };
const conds = (...c: number[]) => {
  const r: Record<string, number> = {};
  for (const i of c) {
    const k = `cond${Math.floor(i / 32)}`;
    r[k] = ((r[k] ?? 0) | (1 << (i % 32))) >>> 0;
  }
  return r;
};
const record = (over: Record<string, unknown> = {}): NetRecord =>
  ({ ox: 0, oy: 0, oz: 0, team: 2, cls: TF_CLASS_SOLDIER, health: 100, maxHealth: 200, lifeState: 0, ...over }) as NetRecord;

describe('points in the world', () => {
  it('lands ahead in the middle, left of the view on the left, above it above, and nowhere behind', () => {
    expect(projectPoint(ahead, { x: 500, y: 0, z: 68 })).toEqual({ x: 0.5, y: 0.5 });
    const left = projectPoint(ahead, { x: 500, y: 100, z: 168 })!;
    expect(left.x).toBeLessThan(0.5);
    expect(left.y).toBeLessThan(0.5);
    expect(projectPoint(ahead, { x: -500, y: 0, z: 68 })).toBeNull();
    // The edge of a 60° view: half its height at tan 30°.
    expect(projectPoint(ahead, { x: 100, y: 0, z: 68 + 100 * Math.tan(Math.PI / 6) })!.y).toBeCloseTo(0);
  });

  it('raises a damage number over its life (not with Still motion) and drops one behind the player', () => {
    const d = { id: 1, at: 10, amount: 50, crit: 0 as const, screen: null, world: { x: 500, y: 0, z: 68 } };
    const y = (now: number, still = false) => placeNumbers([d], ahead, now, still)[0].screen!.y;
    expect(y(10)).toBe(0.5);
    expect(y(11)).toBeLessThan(y(10.5));
    expect(y(11, true)).toBe(0.5);
    expect(placeNumbers([{ ...d, world: { x: -500, y: 0, z: 68 } }], ahead, 10, false)).toEqual([]);
  });

  it('turns a hit’s wedge to where it came from', () => {
    expect(bearing({ x: 1, y: 0 }, 0)).toBe(0);
    // Source's yaw turns left: +y is on the left of someone who looks along +x.
    expect(bearing({ x: 0, y: 1 }, 0)).toBe(-90);
    expect(placeHurts([{ id: 1, at: 0, amount: 20, dir: { x: 0, y: -1 }, angle: 0 }], 90)[0].angle).toBe(-180);
  });

  it('points a Medic at callers he cannot see', () => {
    const me = record({ cls: TF_CLASS_MEDIC, healTarget: -1 });
    const at = (ox: number, oy: number, over = {}): TargetPlayer => ({ id: 7, record: record({ ox, oy, ...over }) });
    const ask = (p: TargetPlayer, more: { me?: NetRecord; blocked?: boolean; now?: number } = {}) =>
      placeCallers({
        calls: [{ player: 7, at: 0 }],
        players: [p],
        me: more.me ?? me,
        view: ahead,
        now: more.now ?? 1,
        blocked: () => !!more.blocked,
      });
    expect(ask(at(800, 0))).toEqual([]);
    expect(ask(at(800, 0), { blocked: true })[0].screen).not.toBeNull();
    const behind = ask(at(-800, 0))[0];
    expect(behind).toMatchObject({ screen: null, hurt: 0.5 });
    expect(Math.abs(behind.angle)).toBe(180);
    // Not for another class, five seconds later, or an enemy (unless he passes for one of ours).
    expect(ask(at(-800, 0), { me: record() })).toEqual([]);
    expect(ask(at(-800, 0), { now: 6 })).toEqual([]);
    expect(ask(at(-800, 0, { team: 3 }))).toEqual([]);
    expect(ask(at(-800, 0, { team: 3, cls: TF_CLASS_SPY, disguiseTeam: 2, ...conds(TF_COND.DISGUISED) }))).toHaveLength(1);
  });
});

describe('who the crosshair reads', () => {
  const names = new Map([
    [5, 'Owner'],
    [7, 'Them'],
    [9, 'Mask'],
  ]);
  const look = (players: TargetPlayer[], buildings: TargetBuilding[] = [], cls: number = TF_CLASS_SOLDIER) =>
    findTarget({ eye, angles: ahead.angles, localId: 1, localTeam: 2, localCls: cls, players, buildings, nameOf: (id) => names.get(id), blocked: () => false });
  const sentry = (team: number): TargetBuilding => ({
    id: 40,
    type: 'sentrygun',
    record: record({ ox: 200, oz: 30, team, owner: 5, level: 2, upgradeMetal: 50, upgradeMetalRequired: 200, maxHealth: 180 }),
  });

  it('reads the team’s buildings by their owner, and an enemy’s only for a Spy', () => {
    expect(look([], [sentry(2)])).toMatchObject({ name: 'Owner', health: 100, object: { kind: 'sentry', level: 2, upgradeMetal: 50 } });
    expect(look([], [sentry(3)])).toBeNull();
    expect(look([], [sentry(3)], TF_CLASS_SPY)).toMatchObject({ team: 3 });
  });

  it('is fooled by a disguise as one of the team, and says nothing of other enemies', () => {
    const enemy = (over = {}): TargetPlayer => ({ id: 7, record: record({ ox: 200, team: 3, ...over }) });
    expect(look([enemy()])).toBeNull();
    const spy = enemy({ cls: TF_CLASS_SPY, disguiseTeam: 2, disguiseClass: TF_CLASS_MEDIC, disguiseTarget: 9, ...conds(TF_COND.DISGUISED) });
    expect(look([spy])).toMatchObject({ name: 'Mask', team: 2, cls: TF_CLASS_MEDIC, health: 150, uber: 0 });
  });

  it('shows whom a Medic heals, or who heals the player', () => {
    const them = (over = {}): TargetPlayer => ({ id: 7, record: record(over) });
    const other = (local: NetRecord, p: TargetPlayer) => secondTarget(1, local, [p], (id) => names.get(id));
    expect(other(record({ healTarget: 7 }), them())).toMatchObject({ id: 7, heals: 'target' });
    expect(other(record(), them({ cls: TF_CLASS_MEDIC, healTarget: 1 }))).toMatchObject({ id: 7, heals: 'healer' });
    expect(other(record(), them())).toBeNull();
  });
});

describe('the HUD’s own sounds', () => {
  it('beeps twice for a building in trouble and every second under a sapper', () => {
    const base = emptyEngineer();
    const sentry: HudBuilding = { ...base.sentry, exists: true, health: 150, maxHealth: 150, shells: 100, maxShells: 100 };
    const eng = (over: Partial<HudBuilding>): HudEngineer => ({ ...base, sentry: { ...sentry, ...over } });
    const run = (e: HudEngineer, times: number[]) => {
      const beeps = new BuildingBeeps();
      return times.filter((t) => beeps.update(e, t).length > 0);
    };
    expect(run(eng({}), [0, 1, 2])).toEqual([]);
    expect(run(eng({ health: 20 }), [0, 1, 2, 3, 4, 5])).toEqual([0, 2]);
    expect(run(eng({ sapped: true }), [0, 0.5, 1, 2, 3])).toEqual([0, 1, 2, 3]);
  });

  it('sounds a meter once when it fills, not on the first sight of it', () => {
    const beeps = new MeterBeeps();
    const at = (value: number) => beeps.update(1, true, [{ kind: 'jarate', value, beep: true } as HudItemMeter]);
    expect([at(1), at(0.2), at(0.9), at(1), at(1)]).toEqual([[], [], [], ['TFPlayer.ReCharged'], []]);
  });
});

describe('weapon selection (hud_fastswitch 0)', () => {
  const weapon = (slot: number, over: Partial<HudWeaponSlot> = {}): HudWeaponSlot => ({ slot, defindex: slot, name: `w${slot}`, active: slot === 0, ...over });
  const three = [weapon(0), weapon(1), weapon(2)];

  it('marks a weapon with its key or the wheel and takes it with the fire button', () => {
    const row = new WeaponSelection();
    expect(row.update(true, 3, three, 0)).toBeNull();
    expect(row.press({ slot: 2 }, three, 0)).toBe('Player.WeaponSelectionMoveSlot');
    expect(row.update(true, 3, three, 0)).toMatchObject({ selected: 2, demo: false });
    row.press({ step: 1 }, three, 1);
    expect(row.update(true, 3, three, 1)!.selected).toBe(0);
    row.press({ step: -1 }, three, 1);
    row.press({ step: -1 }, three, 1);
    expect(row.confirm(three)).toEqual({ select: 2, sound: 'Player.WeaponSelected' });
    expect(row.isOpen).toBe(false);
    // The wheel starts from the weapon in hand.
    row.press({ step: 1 }, three, 2);
    expect(row.update(true, 3, three, 2)!.selected).toBe(1);
  });

  it('closes by itself, on death, and refuses a weapon that is out of ammo', () => {
    const row = new WeaponSelection();
    row.update(true, 3, three, 0);
    row.press({ slot: 1 }, three, 0);
    expect(row.update(true, 3, three, SELECTION_SECONDS)).not.toBeNull();
    expect(row.update(true, 3, three, SELECTION_SECONDS + 0.1)).toBeNull();
    row.press({ slot: 1 }, three, 6);
    expect(row.update(false, 3, three, 6)).toBeNull();
    const dry = [weapon(0), weapon(1, { empty: true })];
    // Its key passes it over; the wheel stops at it, and the fire button is refused.
    row.press({ slot: 1 }, dry, 7);
    expect(row.isOpen).toBe(false);
    row.press({ step: 1 }, dry, 7);
    expect(row.confirm(dry)).toEqual({ select: 0, sound: 'Player.DenyWeaponSelection' });
    expect(row.isOpen).toBe(true);
  });

  it('runs through the row a second after a change of class, without the watch', () => {
    const row = new WeaponSelection();
    const spy = selectable([weapon(0), weapon(1), weapon(2), weapon(3), weapon(4)], TF_CLASS_SPY);
    expect(spy.map((w) => w.slot)).toEqual([0, 1, 2, 3]);
    row.update(true, 3, three, 0);
    const at = (t: number) => row.update(true, TF_CLASS_SPY, spy, t)?.selected ?? null;
    expect([at(10), at(10.9), at(11), at(11.6), at(12.6), at(13)]).toEqual([null, null, 0, 1, 3, null]);
  });
});

import { describe, expect, it } from 'vitest';
import { readHudState } from './hud-state';
import {
  TOUCH_CLUSTER_HEIGHT,
  TOUCH_CLUSTER_WIDTH,
  touchButtons,
  touchSlots,
  weaponControls,
  weaponInSlot,
} from './touch-layout';

const ids = (slot: number, owned = [1, 2, 3, 4]) => touchButtons(slot, owned).map((b) => b.id);

describe('touch layout', () => {
  it('maps slots to weapons', () => {
    expect([1, 2, 3, 4, 5].map(weaponInSlot)).toEqual(['prybar', 'pulse', 'coil', 'tuner', null]);
  });

  it('gives each weapon its own controls', () => {
    expect(weaponControls('tuner')).toEqual({ fire: 'shift', secondary: 'listen', reload: false });
    expect(weaponControls('coil')).toEqual({ fire: 'fire', secondary: 'aim', reload: true });
    expect(weaponControls('pulse')).toEqual({ fire: 'fire', secondary: null, reload: true });
    expect(weaponControls('prybar')).toEqual({ fire: 'fire', secondary: null, reload: false });
    expect(weaponControls(null).fire).toBeNull();
  });

  it('labels the fire button "Shift" and the secondary "Listen" with the Tuner in hand', () => {
    const b = touchButtons(4, [1, 2, 3, 4]);
    const fire = b.find((x) => x.id === 'fire')!;
    expect(fire.label).toBe('shift');
    expect(fire.textLabel).toBe(true);
    expect(fire.hold).toBe('attack');
    expect(b.find((x) => x.id === 'secondary')).toMatchObject({ label: 'listen', hold: 'attack2' });
    expect(ids(4)).not.toContain('reload');
  });

  it('labels the coil secondary "Aim" and keeps reload', () => {
    const b = touchButtons(3, [1, 2, 3]);
    expect(b.find((x) => x.id === 'secondary')?.label).toBe('aim');
    expect(b.find((x) => x.id === 'fire')?.label).toBe('fire');
    expect(ids(3)).toContain('reload');
  });

  it('drops the secondary for the prybar and pulse', () => {
    expect(ids(1)).not.toContain('secondary');
    expect(ids(2)).not.toContain('secondary');
    expect(ids(2)).toContain('reload');
    expect(ids(1)).not.toContain('reload');
  });

  it('always has movement actions, and weapon cycling only with more than one weapon', () => {
    for (const slot of [0, 1, 2, 3, 4])
      expect(ids(slot)).toEqual(expect.arrayContaining(['jump', 'duck', 'use']));
    expect(ids(1, [1])).not.toContain('next');
    expect(ids(1, [1, 2])).toEqual(expect.arrayContaining(['next', 'prev']));
  });

  it('shows no fire controls with nothing drawn', () => {
    expect(ids(0, [])).toEqual(['jump', 'duck', 'use']);
  });

  it('keeps every button inside the thumb cluster extent and 44px or larger', () => {
    for (const slot of [0, 1, 2, 3, 4]) {
      for (const b of touchButtons(slot, [1, 2, 3, 4])) {
        expect(b.size).toBeGreaterThanOrEqual(44);
        expect(b.bottom + b.size).toBeLessThanOrEqual(TOUCH_CLUSTER_HEIGHT);
        expect(b.right + b.size).toBeLessThanOrEqual(TOUCH_CLUSTER_WIDTH);
      }
    }
  });

  it('has no two buttons overlapping', () => {
    for (const slot of [0, 1, 2, 3, 4]) {
      const b = touchButtons(slot, [1, 2, 3, 4]);
      for (let i = 0; i < b.length; i++) {
        for (let j = i + 1; j < b.length; j++) {
          const a = b[i];
          const c = b[j];
          const apart =
            a.right + a.size <= c.right ||
            c.right + c.size <= a.right ||
            a.bottom + a.size <= c.bottom ||
            c.bottom + c.size <= a.bottom;
          expect(apart, `${a.id} vs ${c.id}`).toBe(true);
        }
      }
    }
  });

  it('lists the picker with 0-based slots', () => {
    expect(touchSlots([1, 3, 4])).toEqual([
      { slot: 0, id: 'prybar' },
      { slot: 2, id: 'coil' },
      { slot: 3, id: 'tuner' },
    ]);
  });
});

describe('hud loadout', () => {
  it('copies the weapon context into the HUD state', () => {
    const hud = readHudState(
      { player: { health: 100, dead: false } },
      {
        weapons: {
          hud: () => undefined,
          weaponContext: () => ({ slots: [1, 4], active: 4 }),
        },
      },
    );
    expect(hud.loadout).toEqual({ slots: [1, 4], active: 4 });
  });
});

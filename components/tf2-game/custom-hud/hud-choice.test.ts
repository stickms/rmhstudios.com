import { describe, expect, it } from 'vitest';
import type { PreparedHud } from '@/lib/tf2-game/client/custom-hud/renderer';
import { hudFits, menusFit } from './hud-choice';

const hud = (kind: string) => ({ hud: { selection: { kind } } }) as unknown as PreparedHud;

describe('where the stock HUD gives way to the page’s own panels', () => {
  it('only for a finger: in portrait, and for menu buttons under 44 px', () => {
    const phone = { w: 390, h: 844 };
    const flat = { w: 844, h: 390 };
    expect([hudFits(hud('default'), true, phone), hudFits(hud('default'), true, flat)]).toEqual([false, true]);
    expect([menusFit(hud('default'), true, flat), menusFit(hud('default'), true, { h: 768 })]).toEqual([false, true]);
    expect([hudFits(hud('default'), false, phone), menusFit(hud('default'), false, flat)]).toEqual([true, true]);
    // A HUD the player chose is always the one drawn.
    expect([hudFits(hud('draft'), true, phone), menusFit(hud('draft'), true, flat)]).toEqual([true, true]);
  });
});

import { describe, expect, it } from 'vitest';
import {
  KEY_STEP,
  canScrollBy,
  clampTravel,
  dirSign,
  hashId,
  keyMove,
  keyTarget,
  maxScroll,
  nextStop,
  pageReach,
  panelAt,
  previousStop,
  progress,
  readoutAt,
  revealBy,
  stopIndex,
  stopTarget,
  stopTargets,
  takesWheel,
  toLogical,
  toPhysical,
  wheelPixels,
  xAt,
} from '../tape/tape-math';
import type { PanelMark } from '../tape/tape-math';
import { magnitudeOf } from '../ui/magnitude';
import { usdInWords, usdParts } from '../content/amounts';

/** Four panels 400px wide with 40px of inline padding, the third without an x, the last without a tick. */
const PANELS: PanelMark[] = [
  { start: 0, anchor: 40, width: 400, tick: '$1', x: 0, stop: true },
  { start: 400, anchor: 440, width: 400, tick: '$10', x: 1, stop: true },
  { start: 800, anchor: 840, width: 400, tick: 'Deal book', stop: true },
  { start: 1200, anchor: 1240, width: 400, stop: false },
];

describe('clamping and direction', () => {
  it('clamps into the range, and to the minimum when the range is empty', () => {
    expect(clampTravel(-5, 0, 10)).toBe(0);
    expect(clampTravel(15, 0, 10)).toBe(10);
    expect(clampTravel(5, 0, 10)).toBe(5);
    expect(clampTravel(5, 0, -1)).toBe(0);
  });

  it('reads the writing direction as a sign', () => {
    expect(dirSign('ltr')).toBe(1);
    expect(dirSign('rtl')).toBe(-1);
    expect(dirSign(undefined)).toBe(1);
  });

  it('turns an RTL scrollLeft (0 then negative) into a logical position and back', () => {
    expect(toLogical(300, 1)).toBe(300);
    expect(toLogical(-300, -1)).toBe(300);
    expect(toLogical(0, -1)).toBe(0);
    expect(toPhysical(300, -1)).toBe(-300);
    expect(toPhysical(300, 1)).toBe(300);
    // A stray positive value under RTL never becomes a negative position.
    expect(toLogical(2, -1)).toBe(0);
  });

  it('measures the travel and the progress along it', () => {
    expect(maxScroll(5000, 1280)).toBe(3720);
    expect(maxScroll(800, 1280)).toBe(0);
    expect(progress(0, 3720)).toBe(0);
    expect(progress(1860, 3720)).toBe(0.5);
    expect(progress(9999, 3720)).toBe(1);
    expect(progress(10, 0)).toBe(0);
  });
});

describe('stops', () => {
  it('puts a panel tick at the marker when the panel then fits, and never past the start', () => {
    // A 386px station on a 1280px screen with the marker at 384 and 41px padding: its tick lands on the marker.
    expect(stopTarget(2000, 386, 1280, 384, 41)).toBe(2000 - 343);
    // A panel too wide to fit beside the marker moves left just enough to fit.
    expect(stopTarget(2000, 1100, 1280, 384, 41)).toBe(2000 - 180);
    // A panel wider than the screen starts at its edge.
    expect(stopTarget(2000, 1600, 1280, 384, 41)).toBe(2000);
    expect(stopTarget(100, 386, 1280, 384, 41)).toBe(0);
  });

  it('lists stop positions in order, clamped to the travel, skipping non-stops', () => {
    const stops = stopTargets(PANELS, 1000, 300, 600);
    expect(stops).toEqual([0, 140, 540]);
    for (let i = 1; i < stops.length; i += 1) expect(stops[i]!).toBeGreaterThanOrEqual(stops[i - 1]!);
  });

  it('finds the next and previous stop, with a little slack', () => {
    const stops = [0, 400, 800];
    expect(nextStop(stops, 0, 1000)).toBe(400);
    expect(nextStop(stops, 398, 1000)).toBe(800);
    expect(nextStop(stops, 800, 1000)).toBe(1000);
    expect(previousStop(stops, 800)).toBe(400);
    expect(previousStop(stops, 402)).toBe(0);
    expect(previousStop(stops, 0)).toBe(0);
  });

  it('reads a panel wider than the screen a screen at a time instead of skipping it', () => {
    // A 3000px lead before the next stop, on a 390px phone.
    const stops = [0, 3000, 3400];
    const reach = pageReach(390);
    expect(reach).toBe(312);
    expect(nextStop(stops, 0, 5000, reach)).toBe(312);
    expect(nextStop(stops, 2800, 5000, reach)).toBe(3000);
    expect(nextStop(stops, 4900, 5000, reach)).toBe(5000);
    expect(previousStop(stops, 3000, reach)).toBe(2688);
    expect(previousStop(stops, 3200, reach)).toBe(3000);
    expect(previousStop(stops, 100, reach)).toBe(0);
    expect(keyTarget({ kind: 'next' }, 0, stops, 5000, reach)).toBe(312);
    expect(keyTarget({ kind: 'previous' }, 3000, stops, 5000, reach)).toBe(2688);
  });

  it('counts which stop the tape is at, from one', () => {
    const stops = [0, 400, 800];
    expect(stopIndex(stops, 0)).toBe(1);
    expect(stopIndex(stops, 399)).toBe(2);
    expect(stopIndex(stops, 1000)).toBe(3);
    expect(stopIndex([], 10)).toBe(1);
  });
});

describe('the readout at the marker', () => {
  it('names the last panel whose tick is at or before the marker', () => {
    expect(panelAt(PANELS, 0)).toBe(0);
    expect(panelAt(PANELS, 439)).toBe(0);
    expect(panelAt(PANELS, 440)).toBe(1);
    expect(panelAt(PANELS, 5000)).toBe(3);
    expect(panelAt([], 5)).toBe(-1);
  });

  it('interpolates x between consecutive ticks, and holds it when the next panel has none', () => {
    expect(xAt({ anchor: 40, x: 0 }, { anchor: 440, x: 1 }, 40)).toBe(0);
    expect(xAt({ anchor: 40, x: 0 }, { anchor: 440, x: 1 }, 240)).toBe(0.5);
    expect(xAt({ anchor: 40, x: 0 }, { anchor: 440, x: 1 }, 440)).toBe(1);
    expect(xAt({ anchor: 440, x: 1 }, { anchor: 840 }, 700)).toBe(1);
    expect(xAt({ anchor: 440, x: 1 }, undefined, 700)).toBe(1);
  });

  it('prints readout(x) for panels with an x, the tick otherwise, and the last tick for a panel without one', () => {
    const usd = (x: number) => `$${Math.round(10 ** x)}`;
    expect(readoutAt(PANELS, 40, usd)).toBe('$1');
    // Halfway between $1 and $10 on a log axis is $3.
    expect(readoutAt(PANELS, 240, usd)).toBe('$3');
    expect(readoutAt(PANELS, 900, usd)).toBe('Deal book');
    expect(readoutAt(PANELS, 1300, usd)).toBe('Deal book');
    // Without a readout function the tick is the readout.
    expect(readoutAt(PANELS, 240)).toBe('$1');
    expect(readoutAt([], 240)).toBe('');
  });
});

describe('wheel intent', () => {
  it('takes a mostly vertical wheel that nothing inside can scroll, and never a pinch', () => {
    expect(takesWheel({ deltaX: 0, deltaY: 100, ctrlKey: false }, false)).toBe(true);
    expect(takesWheel({ deltaX: 5, deltaY: -40, ctrlKey: false }, false)).toBe(true);
    expect(takesWheel({ deltaX: 80, deltaY: 20, ctrlKey: false }, false)).toBe(false);
    expect(takesWheel({ deltaX: 30, deltaY: 30, ctrlKey: false }, false)).toBe(false);
    expect(takesWheel({ deltaX: 0, deltaY: 100, ctrlKey: true }, false)).toBe(false);
    expect(takesWheel({ deltaX: 0, deltaY: 100, ctrlKey: false }, true)).toBe(false);
  });

  it('knows when an inner box can still scroll in the wheel direction', () => {
    expect(canScrollBy(0, 300, 900, 50)).toBe(true);
    expect(canScrollBy(0, 300, 900, -50)).toBe(false);
    expect(canScrollBy(600, 300, 900, 50)).toBe(false);
    expect(canScrollBy(600, 300, 900, -50)).toBe(true);
    expect(canScrollBy(0, 300, 300, 50)).toBe(false);
  });

  it('converts line and page deltas to pixels', () => {
    expect(wheelPixels(3, 1, 1000)).toBe(48);
    expect(wheelPixels(1, 2, 1000)).toBe(1000);
    expect(wheelPixels(120, 0, 1000)).toBe(120);
  });
});

describe('keys', () => {
  it('maps keys to moves, mirroring the horizontal arrows under RTL', () => {
    expect(keyMove('ArrowRight', false, 1)).toEqual({ kind: 'by', px: KEY_STEP });
    expect(keyMove('ArrowRight', false, -1)).toEqual({ kind: 'by', px: -KEY_STEP });
    expect(keyMove('ArrowLeft', false, -1)).toEqual({ kind: 'by', px: KEY_STEP });
    expect(keyMove('ArrowDown', false, -1)).toEqual({ kind: 'by', px: KEY_STEP });
    expect(keyMove('ArrowUp', false, 1)).toEqual({ kind: 'by', px: -KEY_STEP });
    expect(keyMove('PageDown', false, 1)).toEqual({ kind: 'next' });
    expect(keyMove(' ', false, 1)).toEqual({ kind: 'next' });
    expect(keyMove(' ', true, 1)).toEqual({ kind: 'previous' });
    expect(keyMove('PageUp', false, 1)).toEqual({ kind: 'previous' });
    expect(keyMove('Home', false, 1)).toEqual({ kind: 'start' });
    expect(keyMove('End', false, 1)).toEqual({ kind: 'end' });
    expect(keyMove('a', false, 1)).toBeNull();
  });

  it('lands each move inside the travel', () => {
    const stops = [0, 400, 800];
    expect(keyTarget({ kind: 'by', px: -160 }, 100, stops, 1000)).toBe(0);
    expect(keyTarget({ kind: 'by', px: 160 }, 950, stops, 1000)).toBe(1000);
    expect(keyTarget({ kind: 'next' }, 0, stops, 1000)).toBe(400);
    expect(keyTarget({ kind: 'previous' }, 800, stops, 1000)).toBe(400);
    expect(keyTarget({ kind: 'start' }, 800, stops, 1000)).toBe(0);
    expect(keyTarget({ kind: 'end' }, 0, stops, 1000)).toBe(1000);
  });
});

describe('width by magnitude', () => {
  it('maps dollars over thirteen decades to condensed through expanded', () => {
    expect(magnitudeOf(1)).toBe(0);
    expect(magnitudeOf(0)).toBe(0);
    expect(magnitudeOf(1e13)).toBe(1);
    expect(magnitudeOf(1e20)).toBe(1);
    expect(magnitudeOf(50)).toBeCloseTo(0.1307, 3);
    expect(magnitudeOf(955e9)).toBeGreaterThan(magnitudeOf(35e6));
  });
});

describe('the address fragment', () => {
  it('decodes an id, and reads a malformed one as it stands instead of throwing', () => {
    expect(hashId('#nvidiamd')).toBe('nvidiamd');
    expect(hashId('#caf%C3%A9')).toBe('café');
    expect(hashId('nvidiamd')).toBe('nvidiamd');
    expect(hashId('')).toBe('');
    expect(hashId('#%E0%A4%A')).toBe('%E0%A4%A');
    expect(hashId('#50%')).toBe('50%');
  });
});

describe('bringing keyboard focus into view', () => {
  it('leaves an element alone when it is on screen with the margin to spare', () => {
    expect(revealBy(100, 400, 1280, 32)).toBe(0);
    expect(revealBy(32, 1248, 1280, 32)).toBe(0);
  });

  it('moves forward just enough for an element clipped at the far side, and back for one clipped at the near side', () => {
    // 'Enter Investment Banking' at 1260..1564 on a 1280px screen: 316px forward puts its end 32px in.
    expect(revealBy(1260, 1564, 1280, 32)).toBe(316);
    expect(revealBy(-200, 100, 1280, 32)).toBe(-232);
    // A phone: a link at 364..668 on a 390px screen; its end lands 32px in.
    expect(revealBy(364, 668, 390, 32)).toBe(310);
    // Wider than the room: it shows its start.
    expect(revealBy(300, 700, 390, 32)).toBe(268);
  });

  it('keeps the margin to a quarter of a very narrow screen', () => {
    expect(revealBy(-10, 20, 80, 32)).toBe(-30);
  });
});

describe('dollars in words', () => {
  const t = (_k: string, o: { defaultValue: string; [k: string]: unknown }) =>
    o.defaultValue.replace(/\{\{(\w+)\}\}/g, (_, k: string) => String(o[k]));

  it('splits a value into a short number and a power of a thousand', () => {
    expect(usdParts(50)).toEqual({ n: 50, scale: 0 });
    expect(usdParts(3249)).toEqual({ n: 3.2, scale: 1 });
    expect(usdParts(955e9)).toEqual({ n: 955, scale: 3 });
    expect(usdParts(999_700)).toEqual({ n: 1, scale: 2 });
    expect(usdParts(6.4e12)).toEqual({ n: 6.4, scale: 4 });
  });

  it("writes the number in the reader's locale, and the sign and unit through the catalog", () => {
    expect(usdInWords(t, 50, 'en')).toBe('$50');
    expect(usdInWords(t, 3249, 'en')).toBe('$3.2 thousand');
    expect(usdInWords(t, 955e9, 'en')).toBe('$955 billion');
    expect(usdInWords(t, 3249, 'fr')).toBe('$3,2 thousand');
    expect(usdInWords(t, 3249, 'de')).toBe('$3,2 thousand');
  });
});

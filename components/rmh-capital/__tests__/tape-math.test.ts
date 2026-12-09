import { describe, expect, it } from 'vitest';
import {
  ITEM_LEAD,
  KEY_STEP,
  STOP_EPS,
  TICK_EPS,
  canScrollBy,
  chapterAt,
  chapterStopIndex,
  chapterTarget,
  clampTravel,
  cleanStop,
  currentAt,
  edgeCost,
  EDGE_GUTTER,
  itemTranslate,
  headShift,
  stackHeld,
  stackKeeps,
  endSettle,
  stackOver,
  itemFraction,
  itemStop,
  itemStops,
  revealInStack,
  stackCurrent,
  stackProgress,
  stackReadout,
  dirSign,
  engineScrolled,
  hashId,
  keyMove,
  keyTarget,
  mapFractionAt,
  maxScroll,
  nextStop,
  pageHop,
  pageReach,
  panelAt,
  panelStop,
  previousStop,
  progress,
  readoutAt,
  revealBy,
  skipsBlocks,
  sliderMove,
  stackShifts,
  stackTail,
  stackHold,
  stackAt,
  stackTravel,
  groundEdges,
  groundSnap,
  mergeStops,
  restPadding,
  nearestStop,
  groundSnaps,
  groundStrip,
  footCut,
  stopIndex,
  stopTarget,
  stopTargets,
  takesWheel,
  toLogical,
  toPhysical,
  travelDuration,
  wheelPixels,
  xAt,
} from '../tape/tape-math';
import type { Block, PanelMark, StackMark } from '../tape/tape-math';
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
    expect(panelAt(PANELS, 438)).toBe(0);
    expect(panelAt(PANELS, 440)).toBe(1);
    // A tape placed on a panel lands with its tick at the marker give or take the scroller's rounding (a cold load
    // of /rmh-capital/businesses#markets): within TICK_EPS that panel is the one read, not the one before it.
    expect(panelAt(PANELS, 440 - TICK_EPS)).toBe(1);
    expect(panelAt(PANELS, 439.4)).toBe(1);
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

/**
 * A stack at 1000px with a 600px window and four items: its run (k = 1) is long enough for the last item (top 1500)
 * to rise to the window's top less the lead, so every item has a stop of its own.
 */
const STACK: StackMark = {
  start: 1000,
  run: 1472,
  over: 1472,
  win: 600,
  items: [
    { top: 28, tick: 'One client record', x: 0 },
    { top: 628, tick: 'One risk framework', x: 1 },
    { top: 1300, tick: 'One incentive', x: 2 },
    { top: 1500, tick: 'Six businesses', x: 3 },
  ],
};

describe('stacks', () => {
  it('measures the progress through a run: 0 before, 1 after, 0 for a stack that does not pin', () => {
    expect(stackProgress(900, STACK)).toBe(0);
    expect(stackProgress(1000, STACK)).toBe(0);
    expect(stackProgress(1736, STACK)).toBe(0.5);
    expect(stackProgress(2472, STACK)).toBe(1);
    expect(stackProgress(9000, STACK)).toBe(1);
    expect(stackProgress(1600, { start: 1000, run: 0 })).toBe(0);
  });

  it('runs a column far enough for its last item to reach the window top, and not at all when it fits', () => {
    // The firm's platform at 1600x900: a 1049px column in a 662px window, items at 28/267/539/811. The old run (387)
    // left 'One incentive' and 'The three together' sharing its end.
    expect(stackOver(1049, 662, 811 - ITEM_LEAD)).toBe(811 - ITEM_LEAD);
    // A long last item: the column's foot decides.
    expect(stackOver(3000, 600, 1500 - ITEM_LEAD)).toBe(2400);
    expect(stackOver(600, 600, 400)).toBe(0);
    expect(stackOver(500, 600, 400)).toBe(0);
  });

  it('moves an item to the top far enough that the item before it has left the window when their gap is short', () => {
    // A 40px gap: the item's top at the lead, and the one before is already gone.
    expect(headShift([{ top: 28, h: 200 }, { top: 268, h: 100 }], 1)).toBe(268 - ITEM_LEAD);
    // A 12px gap (a list of capabilities): the item before must clear the top, so the item rests 11px down.
    expect(headShift([{ top: 28, h: 200 }, { top: 240, h: 100 }], 1)).toBe(229);
    // Never past the item's own top, and nothing for the first.
    expect(headShift([{ top: 28, h: 300 }, { top: 240, h: 100 }], 1)).toBe(240);
    expect(headShift([{ top: 28, h: 300 }], 0)).toBe(0);
    // Without heights: the lead alone.
    expect(headShift([{ top: 28 }, { top: 240 }], 1)).toBe(240 - ITEM_LEAD);
  });

  it('lets every item head the window until the rest fit whole, which they read together at the last stop, never two stops a lead apart', () => {
    // The firm's platform at 1600x900: a 1049px column in a 662px window, items at 28/267/539/811. The foot is 387; the
    // last two items fit the window together from item 2's stop, so they share it: the run ends there, not past the
    // foot over an empty window, and no stop starts the window inside an item.
    const geo = [28, 267, 539, 811].map((top, i, a) => ({ top, h: (a[i + 1] ?? 1049 - 56) - top - 40 }));
    const sh = stackShifts(geo, 1049, 662);
    expect(sh).toEqual([0, 239, 511, 511]);
    expect(stackHeld(sh)).toBe(true);
    const over = stackOver(1049, 662, sh[sh.length - 1]!, true);
    expect(over).toBe(511);
    const s: StackMark = { start: 0, run: over, over, win: 662, items: geo, shifts: sh };
    const st = itemStops(s);
    expect(st).toHaveLength(3);
    // The held items share a stop (merged into one rest by the tape); the others are far apart.
    expect(st[2]).toBe(st[1]);
    expect(st[1]! - st[0]!).toBeGreaterThan(100);
    for (let i = 0; i < 2; i += 1) expect(stackCurrent(s, itemStop(s, i))).toBe(i);
    // At the shared stop the later of the two held items is the current one.
    expect(stackCurrent(s, itemStop(s, 2))).toBe(3);
    // Each item's top sits at the lead at its own stop.
    for (let i = 1; i < 3; i += 1) expect(geo[i]!.top - itemTranslate(s, i)).toBe(ITEM_LEAD);
    // A column that fits: no shifts, no run.
    expect(stackShifts(geo, 600, 662)).toEqual([0, 0, 0, 0]);
    // A long column: each item's own head shift.
    expect(stackShifts([{ top: 28 }, { top: 500 }, { top: 1000 }], 3000, 600)).toEqual([0, 472, 972]);
    // Careers at 1600: five items in a 640px window whose last two would have clamped 28px apart at the foot.
    const cg = [28, 260, 492, 724, 956].map((top) => ({ top, h: 192 }));
    const csh = stackShifts(cg, 1204, 640);
    expect(csh).toEqual([0, 232, 464, 696, 696]);
  });

  it('finds the item the window foot cuts, so it can be hidden whole', () => {
    const items = [
      { top: 28, h: 200 },
      { top: 268, h: 200 },
      { top: 508, h: 200 },
    ];
    // Window 600 with a 56px foot band: the third item (508..708) is cut; its top is where the window stops showing.
    expect(footCut(items, 0, 600, 56)).toBe(508);
    // Moved 240: the second heads, the third (268..468 shown) sits whole above the band.
    expect(footCut(items, 240, 600, 56)).toBeNull();
    // An item whose bottom sits in the fade band is cut too.
    expect(footCut(items, 140, 600, 56)).toBe(368);
    // An item taller than the window is never hidden.
    expect(footCut([{ top: 28, h: 900 }], 0, 600, 56)).toBeNull();
    // An item beyond the window is not cut.
    expect(footCut([{ top: 28, h: 100 }, { top: 700, h: 100 }], 0, 600, 56)).toBeNull();
  });

  it('holds the frame after the last item is current, and gives items that shared a place a stop each', () => {
    const geo = [28, 267, 539, 811].map((top, i, a) => ({ top, h: (a[i + 1] ?? 1049 - 56) - top - 40 }));
    const sh = stackShifts(geo, 1049, 662);
    const tail = stackTail(sh);
    expect(tail).toBe(1);
    expect(stackTail([0, 100, 200, 300])).toBe(0);
    expect(stackTail([0, 100, 100, 100])).toBe(2);
    const over = stackOver(1049, 662, sh[sh.length - 1]!, true);
    const { hold, gap } = stackHold(tail, 1600, true);
    // A stage (a drawing that follows the item): a screen between the two that shared a place (the later is current for
    // the last half of it), so the run ends at the last one's stop; a stack with no shared place holds half a screen
    // after its last item. Without a stage the items that share a place are current one after another inside that half
    // screen: the run is the column's travel plus half a screen, never a screen per item.
    expect(gap).toBe(1600);
    expect(hold).toBe(1600);
    expect(stackHold(0, 1600)).toEqual({ hold: 800, gap: 0 });
    expect(stackHold(0, 1600, true)).toEqual({ hold: 800, gap: 0 });
    expect(stackHold(4, 1600)).toEqual({ hold: 800, gap: 200 });
    // A stage over a list of short rows: the trailing rows stop one row apart (never closer than 48px), not a screen.
    expect(stackHold(4, 1600, true, 92)).toEqual({ hold: 368, gap: 92 });
    expect(stackHold(4, 1600, true, 20)).toEqual({ hold: 192, gap: 48 });
    expect(stackHold(4, 1600, false, 92)).toEqual({ hold: 800, gap: 200 });
    expect(stackHold(3, 1000).hold).toBeLessThanOrEqual(500);
    const s: StackMark = { start: 1000, run: over + hold, over, win: 662, items: geo, shifts: sh, hold, tail, gap };
    expect(stackTravel(s)).toBe(over);
    // The column stops moving where the travel ends; the hold leaves it where it is.
    expect(stackProgress(1000 + over, s)).toBe(1);
    expect(stackProgress(1000 + over + 300, s)).toBe(1);
    expect(stackProgress(1000 + over / 2, s)).toBeCloseTo(0.5, 5);
    const stops = [0, 1, 2, 3].map((i) => itemStop(s, i));
    expect(stops[2]).toBe(1000 + over);
    expect(stops[3]).toBe(1000 + over + gap);
    // Four stops, each its own place, and the run ends at the last one's.
    expect(new Set(stops).size).toBe(4);
    expect(1000 + s.run).toBe(stops[3]);
    // Each item is current at its own stop: the second-to-last names itself, the last takes over after half the gap.
    for (let i = 0; i < 4; i += 1) expect(stackCurrent(s, stops[i]!)).toBe(i);
    expect(stackCurrent(s, stops[2]! + gap / 2 - 2)).toBe(2);
    expect(stackCurrent(s, stops[2]! + gap / 2)).toBe(3);
    // Held to the run's end.
    expect(stackCurrent(s, 1000 + s.run)).toBe(3);
    expect(stackReadout({ ...s, items: geo.map((g, i) => ({ ...g, tick: `t${i}` })) }, stops[2]!)).toBe('t2');
    // A readout that moves with x names the earlier of two items at its own stop, and reaches the later's value by the
    // time that item is current (halfway through their gap).
    const withX = { ...s, items: geo.map((g, i) => ({ ...g, x: 2023 + i })) };
    const yr = (x: number) => String(Math.floor(x + 0.0001));
    expect(stackReadout(withX, stops[2]!, yr)).toBe('2025');
    expect(stackReadout(withX, stops[2]! + gap / 2 - 5, yr)).toBe('2025');
    expect(stackReadout(withX, stops[2]! + gap / 2, yr)).toBe('2026');
    // A stack with no tail still holds after its last item.
    const plain: StackMark = { start: 0, run: 1000 + 800, over: 1000, win: 600, hold: 800, items: [{ top: 28 }, { top: 528 }, { top: 1028 }] };
    expect(itemStop(plain, 2)).toBe(1000);
    expect(stackCurrent(plain, 1800)).toBe(2);
  });

  it('gives the items that share a column place a stop each only where the frame shows something that follows them', () => {
    const geo = [28, 267, 539, 811].map((top, i, a) => ({ top, h: (a[i + 1] ?? 1049 - 56) - top - 40 }));
    const sh = stackShifts(geo, 1049, 662);
    const over = stackOver(1049, 662, sh[sh.length - 1]!, true);
    const { hold, gap } = stackHold(stackTail(sh), 1600, true);
    const base: StackMark = { start: 1000, run: over + hold, over, win: 662, items: geo, shifts: sh, hold, tail: 1, gap };
    // A stage (History's drawing): the later item keeps its stop a screen on, and is current halfway there.
    expect(itemStops({ ...base, stage: true })).toHaveLength(3);
    // Without one that stop is the screen already shown: it goes, the hold stays, and the item is current in it.
    const plain = itemStops(base);
    expect(plain).toHaveLength(2);
    expect(plain[1]).toBe(1000 + over);
    expect(1000 + base.run).toBe(1000 + over + gap);
    expect(stackCurrent(base, 1000 + over + gap / 2)).toBe(3);
    // A stack with no shared place has no trailing stop to drop.
    const none: StackMark = { start: 0, run: 1800, over: 1000, win: 600, hold: 800, items: [{ top: 28 }, { top: 528 }, { top: 1028 }] };
    expect(itemStops(none)).toHaveLength(2);
  });

  it('stackAt is the item index as a fraction: whole at each stop, linear between, a step where stops are equal', () => {
    const s: StackMark = { start: 1000, run: 900, over: 900, win: 600, items: [{ top: 28 }, { top: 328 }, { top: 628 }, { top: 928 }] };
    const stops = [0, 1, 2, 3].map((i) => itemStop(s, i));
    expect(stops).toEqual([1000, 1300, 1600, 1900]);
    stops.forEach((x, i) => expect(stackAt(s, x)).toBe(i));
    expect(stackAt(s, 1150)).toBeCloseTo(0.5, 6);
    expect(stackAt(s, 1450)).toBeCloseTo(1.5, 6);
    // Clamped to [0, n - 1] outside the run.
    expect(stackAt(s, 0)).toBe(0);
    expect(stackAt(s, 99999)).toBe(3);
    // It never goes backwards as the tape moves on.
    let last = -1;
    for (let p = 900; p <= 2100; p += 7) {
      const a = stackAt(s, p);
      expect(a).toBeGreaterThanOrEqual(last);
      last = a;
    }
    // Where trailing items share the column's last place the later item is taken at and after the shared stop.
    const tail: StackMark = { ...s, tail: 2, gap: 0, hold: 0, items: s.items.map((it, i) => ({ ...it, top: [28, 328, 628, 628][i]! })), shifts: [0, 300, 600, 600] };
    const ts = [0, 1, 2, 3].map((i) => itemStop(tail, i));
    expect(ts[2]).toBe(ts[3]);
    expect(stackAt(tail, ts[2]! - 1)).toBeCloseTo(2 - 1 / (ts[2]! - ts[1]!), 3);
    expect(stackAt(tail, ts[2]!)).toBe(3);
    expect(stackAt(tail, ts[2]! + 500)).toBe(3);
    // A stack of one item, and one with no items, sit at 0.
    expect(stackAt({ ...s, items: [{ top: 0 }] }, 1500)).toBe(0);
    expect(stackAt({ ...s, items: [] }, 1500)).toBe(0);
  });

  it('hold none: the run is the column\'s travel; the trailing items share one stop at its end, the last is current there', () => {
    const geo = [28, 267, 539, 811].map((top, i, a) => ({ top, h: (a[i + 1] ?? 1049 - 56) - top - 40 }));
    const sh = stackShifts(geo, 1049, 662);
    const tail = stackTail(sh);
    expect(tail).toBe(1);
    expect(stackHold(tail, 1600, true, 0, true)).toEqual({ hold: 0, gap: 0 });
    expect(stackHold(4, 1600, false, 0, true)).toEqual({ hold: 0, gap: 0 });
    expect(stackHold(0, 1600, false, 0, true)).toEqual({ hold: 0, gap: 0 });
    const over = stackOver(1049, 662, sh[sh.length - 1]!, true);
    const s: StackMark = { start: 1000, run: over, over, win: 662, items: geo.map((g, i) => ({ ...g, tick: `t${i}` })), shifts: sh, hold: 0, tail, gap: 0, stage: true };
    expect(stackTravel(s)).toBe(over);
    // Items 2 and 3 share the run's end: one stop, not two, and the stop count does not change with a stage.
    const st = itemStops(s);
    expect(st).toEqual([itemStop(s, 1), 1000 + over]);
    expect(itemStop(s, 2)).toBe(1000 + over);
    expect(itemStop(s, 3)).toBe(1000 + over);
    expect(itemStops({ ...s, stage: false })).toEqual(st);
    // The last of them is current at the end, and the readout names it; before the end the one before is.
    expect(stackCurrent(s, 1000 + over)).toBe(3);
    expect(stackCurrent(s, 1000 + over - 3)).toBe(2);
    expect(stackCurrent(s, 1000 + over + 400)).toBe(3);
    expect(stackReadout(s, 1000 + over)).toBe('t3');
    // Progress reaches 1 exactly where the run ends: nothing is held after it.
    expect(stackProgress(1000 + over, s)).toBe(1);
    // The current item never goes backwards through the run, and the readout never names an earlier one.
    let last = 0;
    for (let p = 1000; p <= 1000 + over; p += 3) {
      const c = stackCurrent(s, p);
      expect(c).toBeGreaterThanOrEqual(last);
      last = c;
    }
    // The tape's stops for the page: one at the end, no duplicate.
    const stops = stopTargets([], 1600, 0, 99999, [s]);
    expect(stops).toEqual(st);
  });

  it('merges stops closer than a quarter of a screen, keeping the one that cuts nothing, and never a stack stop', () => {
    const vw = 1600;
    // $10 million and $100 million 192px apart, showing the same two tickets: one rest.
    const tickets: Block[] = [[10300, 10640], [10700, 11040]];
    expect(mergeStops([10208, 10400], [], vw, tickets)).toEqual([10208]);
    // Both clean: the one that shows more whole stays (a note beside the tickets), not the earlier.
    expect(mergeStops([10208, 10400], [], vw, [[10500, 10800], [10900, 11200], [11850, 11950]])).toEqual([10400]);
    // Farther than a quarter of a screen apart: both stay.
    expect(mergeStops([10000, 10400], [], vw, tickets)).toEqual([10000, 10400]);
    // The one that cuts nothing stays, whichever it is.
    expect(mergeStops([10300, 10450, 20000], [], vw, [[11900, 12300]])).toEqual([10300, 20000]);
    expect(mergeStops([9000, 9200], [], vw, [[10550, 10750]])).toEqual([9200]);
    // Not where the stop given up shows a block whole that the kept one does not.
    expect(mergeStops([10000, 10200], [], vw, [[10010, 10300], [11700, 11790]])).toEqual([10000, 10200]);
    // A stack's stops are never merged away, a panel's next to one gives way to it.
    expect(mergeStops([500, 600], [500, 600], vw, [])).toEqual([500, 600]);
    expect(mergeStops([500, 600], [600], vw, [])).toEqual([600]);
    expect(mergeStops([500, 600], [500], vw, [])).toEqual([500]);
    // Only boxes (a picture, a ticket) hold a merge back: a note's line shown whole at the stop given up is read at the next ticket's.
    expect(mergeStops([10000, 10200], [], vw, [[10010, 10300], [11700, 11790]], [[10010, 10300]])).toEqual([10000]);
    expect(nearestStop([0, 800, 2400], 1000)).toBe(800);
  });

  it('moves a stop so a ticket sits the page padding from the inline start, never at the price of cut text or a lost box', () => {
    const vw = 1600;
    // A ticket whole at 8px from the edge (the gutter) moves to 51px: the stop 43px toward the start.
    const t: [number, number, number][] = [[1008, 1424, 51]];
    expect(restPadding([1000], [], vw, [[1008, 1424]], [[1008, 1424]], t)).toEqual([957]);
    // Already at the padding or beyond: left alone. A stack's stop stays.
    expect(restPadding([900], [], vw, [[1008, 1424]], [[1008, 1424]], t)).toEqual([900]);
    expect(restPadding([1000], [1000], vw, [[1008, 1424]], [[1008, 1424]], t)).toEqual([1000]);
    // Not where it would cut a line at the other edge (the block would be cut by the inline end): 2540 ends at 2590, whole at 1000, cut at 957.
    expect(restPadding([1000], [], vw, [[1008, 1424], [2550, 2590]], [[1008, 1424]], t)).toEqual([1000]);
    // Not within a quarter of a screen of the stop before, and never before the tape's start.
    expect(restPadding([800, 1000], [], vw, [[1008, 1424]], [[1008, 1424]], t)).toEqual([800, 1000]);
    expect(restPadding([0], [], vw, [[8, 424]], [[8, 424]], [[8, 424, 51]])).toEqual([0]);
  });

  it('puts the one ticket on a phone screen exactly the padding in from both edges', () => {
    // 390 wide, a 350 ticket at 3857: the clean place left it 32px in and 8px from the end; the rest moves 12px on.
    const ph: [number, number, number][] = [[3857, 4207, 20]];
    const blocks: Block[] = [[3857, 4207]];
    expect(restPadding([3120, 3825], [], 390, blocks, blocks, ph)).toEqual([3120, 3837]);
    // Already there; or the next stop is within a quarter of a screen of the moved one; or a second ticket is on screen.
    expect(restPadding([3837], [], 390, blocks, blocks, ph)).toEqual([3837]);
    expect(restPadding([3825, 3900], [], 390, blocks, blocks, ph)).toEqual([3825, 3900]);
    expect(restPadding([3825], [], 390, blocks, blocks, [...ph, [3870, 3900, 20]])).toEqual([3825]);
  });

  it('never hides an item that fills the room the window leaves', () => {
    // 600 window, 56 foot, 28 lead: room 516. An item of exactly 516 is whole or nothing.
    expect(footCut([{ top: 28, h: 100 }, { top: 300, h: 516 }], 0, 600, 56)).toBeNull();
    expect(footCut([{ top: 28, h: 100 }, { top: 300, h: 515 }], 0, 600, 56)).toBe(300);
  });

  it('eases a wheel move that went idle off any strip of one ground narrower than a third of the screen, at either edge', () => {
    expect(groundEdges([0, 1000, 3000, 4000], [false, true, true, false])).toEqual([1000, 4000]);
    // Moving on, the ground left is a strip at the inline start (100px of it at 900, boundary 1000): the boundary goes to the edge.
    expect(groundSnap(900, 1600, [1000], 9000, 1)).toBe(1000);
    // Moving on, the ground entered is a strip at the inline end (209px of the new at 5700, boundary 7091): carried on.
    expect(groundSnap(5700, 1600, [7091], 9000, 1)).toBe(7091);
    // Moving back, the ground entered is a strip at the inline start (a 10px to 300px paper strip before the deep screen):
    // carried back so the boundary is at the inline end and the whole screen shows the ground being entered.
    for (const short of [10, 100, 300]) expect(groundSnap(7200 - short, 1600, [7200], 20000, -1)).toBe(7200 - 1600);
    // Moving back, the ground left is a strip at the inline end (9px of the deep ground): the same place.
    expect(groundSnap(5500, 1600, [7091], 9000, -1)).toBe(5491);
    expect(groundSnap(5491, 1600, [7091], 9000, -1)).toBeNull();
    // Not when each ground has a third of the screen or more, or the boundary is at an edge or off the screen.
    expect(groundSnap(400, 1600, [1000], 9000, 1)).toBeNull();
    expect(groundSnap(400, 1600, [1000], 9000, -1)).toBeNull();
    expect(groundSnap(1000, 1600, [1000], 9000, 1)).toBeNull();
    expect(groundSnap(1100, 1600, [1000], 9000, 1)).toBeNull();
    // A strip exactly a third wide is not one.
    expect(groundStrip(1000 - 1600 / 3, 1600, [1000])).toBe(false);
    expect(groundStrip(1000 - 1600 / 3 + 1, 1600, [1000])).toBe(true);
    // Where the way on is outside the tape, the other whole place; where neither is, nothing.
    expect(groundSnaps(50, 1600, [100], 9000, -1)).toEqual([100]);
    expect(groundSnaps(8000, 1600, [8400], 8000, 1)).toEqual([6800]);
    expect(groundSnaps(50, 1600, [100], 0, -1)).toEqual([]);
    // The nearer of two strips is the one dealt with, and a place that leaves a strip at the other boundary is not taken.
    expect(groundSnap(900, 1600, [1000, 3000], 9000, 1)).toBe(1000);
    expect(groundSnap(900, 1600, [1000, 1300], 9000, 1)).toBeNull();
    expect(groundSnaps(8800, 1600, [9000, 9300], 20000, 1).every((c) => !groundStrip(c, 1600, [9000, 9300]))).toBe(true);
    // A reader stepping a notch at a time across a boundary goes on every time, in either direction (never back).
    const edges = [7200];
    const walk = (dir: 1 | -1, from: number, notch: number) => {
      let at = from;
      const seen: number[] = [at];
      for (let n = 0; n < 60 && (dir > 0 ? at < 9500 : at > 4500); n += 1) {
        at += dir * notch;
        at = groundSnap(at, 1600, edges, 30000, dir) ?? at;
        seen.push(at);
      }
      return seen;
    };
    for (const notch of [50, 100, 120, 250]) {
      const f = walk(1, 4500, notch);
      for (let i = 1; i < f.length; i += 1) expect(f[i]!).toBeGreaterThan(f[i - 1]!);
      const b = walk(-1, 9500, notch);
      for (let i = 1; i < b.length; i += 1) expect(b[i]!).toBeLessThan(b[i - 1]!);
    }
  });

  it('puts every item at the window top less the lead, each at a stop of its own', () => {
    expect(itemFraction(ITEM_LEAD, 1200)).toBe(0);
    expect(itemFraction(628, 1200)).toBe(0.5);
    expect(itemFraction(1500, 1200)).toBe(1);
    expect(itemFraction(500, 0)).toBe(0);
    expect(STACK.items.map((_, i) => itemTranslate(STACK, i))).toEqual([0, 600, 1272, 1472]);
    expect(itemStop(STACK, 0)).toBe(1000);
    expect(itemStop(STACK, 1)).toBe(1600);
    expect(itemStops(STACK)).toEqual([1600, 2272, 2472]);
    expect(itemStops({ ...STACK, run: 0 })).toEqual([]);
    // Every stop is distinct, so the four items are four stops.
    const st = itemStops(STACK);
    for (let i = 1; i < st.length; i += 1) expect(st[i]! - st[i - 1]!).toBeGreaterThan(STOP_EPS);
  });

  it('merges panel and item stops, sorted, one stop per item', () => {
    const panels: PanelMark[] = [
      { start: 0, anchor: 40, width: 1000, tick: 'Lead', stop: true },
      { start: 1000, anchor: 1000, width: 2752, tick: 'The platform', stop: true, stack: 0 },
      { start: 3752, anchor: 3792, width: 400, tick: 'After', stop: true },
    ];
    const stops = stopTargets(panels, 1280, 384, 5000, [STACK]);
    expect(stops).toEqual([0, 1000, 1600, 2272, 2472, 3752 - 344]);
    // Stepping through: the count never skips.
    expect(stops.map((p) => stopIndex(stops, p))).toEqual([1, 2, 3, 4, 5, 6]);
  });

  it('makes the item at the window top current at its stop, switching halfway between stops', () => {
    expect(currentAt([0, 600, 1272, 1472], 0)).toBe(0);
    expect(currentAt([0, 600, 1272, 1472], 299)).toBe(0);
    expect(currentAt([0, 600, 1272, 1472], 300)).toBe(1);
    expect(currentAt([0, 600, 1272, 1472], 1472)).toBe(3);
    for (let i = 0; i < STACK.items.length; i += 1) expect(stackCurrent(STACK, itemStop(STACK, i))).toBe(i);
    expect(stackCurrent(STACK, 1000)).toBe(0);
    expect(stackCurrent(STACK, 1900)).toBe(1);
    expect(stackCurrent(STACK, 2400)).toBe(3);
    // The careers process at 2000x1120: short items, all of which used to sit above a third of the window at the start
    // of the run, so the index marked the second while the first headed the column.
    const process: StackMark = {
      start: 0,
      run: 500,
      over: 500,
      win: 800,
      items: [28, 190, 352, 528].map((top) => ({ top })),
    };
    expect(stackCurrent(process, 0)).toBe(0);
    for (let i = 0; i < 4; i += 1) expect(stackCurrent(process, itemStop(process, i))).toBe(i);
  });

  it('names the item a native stack shows from its own scroll', () => {
    const tops = [200, 900, 1600, 2300];
    // Scrolls that put each item at the top, the last two held at the end of what the box can scroll (1900).
    const scrolls = [0, 700, 1400, 1900];
    expect(currentAt(scrolls, 0)).toBe(0);
    expect(currentAt(scrolls, 700)).toBe(1);
    expect(currentAt(scrolls, 1900)).toBe(3);
    // Through readoutAt: the stack's readout is that item's.
    const s: StackMark = { start: 400, run: 0, over: 0, win: 0, at: 2, items: tops.map((top, i) => ({ top, tick: `Item ${i}` })) };
    const panels: PanelMark[] = [
      { start: 0, anchor: 40, width: 400, tick: 'Lead', stop: true },
      { start: 400, anchor: 400, width: 400, tick: 'Stack', stop: true, stack: 0 },
    ];
    expect(readoutAt(panels, 500, undefined, [s], 100)).toBe('Item 2');
  });

  it('switches cards at the midpoints between their stops', () => {
    const cards: StackMark = {
      start: 0,
      run: 960,
      over: 960,
      win: 500,
      cards: true,
      items: [0, 1, 2].map((i) => ({ top: i * 480 + ITEM_LEAD })),
    };
    expect(stackCurrent(cards, 239)).toBe(0);
    expect(stackCurrent(cards, 241)).toBe(1);
    expect(stackCurrent(cards, 960)).toBe(2);
  });

  it('reads out the current item inside a run, or x interpolated between items by the run', () => {
    expect(stackReadout(STACK, 1000)).toBe('One client record');
    expect(stackReadout(STACK, 1700)).toBe('One risk framework');
    const fmt = (x: number) => x.toFixed(2);
    expect(stackReadout(STACK, 1000, fmt)).toBe('0.00');
    // Halfway between item 0's stop (1000) and item 1's (1600): halfway between their x.
    expect(stackReadout(STACK, 1300, fmt)).toBe('0.50');
    expect(stackReadout(STACK, 1600, fmt)).toBe('1.00');
    expect(stackReadout(STACK, 1936, fmt)).toBe('1.50');
    // Through readoutAt: a stack panel's readout is its items', from the tape position (marker less mark).
    const panels: PanelMark[] = [
      { start: 0, anchor: 40, width: 1000, tick: 'Lead', stop: true },
      { start: 1000, anchor: 1000, width: 2752, tick: 'The platform', stop: true, stack: 0 },
    ];
    expect(readoutAt(panels, 1600 + 384, undefined, [STACK], 384)).toBe('One risk framework');
    expect(readoutAt(panels, 500, undefined, [STACK], 384)).toBe('Lead');
  });

  it('brings an element into the window with a margin, showing the top of one taller than the window', () => {
    const s: StackMark = { ...STACK, run: 1200, over: 1200 };
    // At the start of the run the window shows column 0..600.
    expect(revealInStack(100, 200, s, 1000)).toBe(1000);
    // Below the window: its bottom lands 32px above the window's foot.
    expect(revealInStack(900, 1000, s, 1000)).toBe(1000 + (1000 - 568));
    // Above the window (the column moved past it): its top lands 32px below the window's top.
    expect(revealInStack(300, 400, s, 2200)).toBe(1000 + 268);
    // Taller than the window: its top.
    expect(revealInStack(700, 1500, s, 1000)).toBe(1000 + 668);
    // From outside the run, the result is inside it, so the frame is pinned on screen.
    expect(revealInStack(100, 200, s, 200)).toBe(1000);
    // A 2237px-deep link in a long column lands inside the run.
    const long: StackMark = { ...STACK, run: 3000, over: 3000 };
    const to = revealInStack(2237, 2260, long, 1000);
    expect(to - 1000 + 600 - 32).toBeGreaterThanOrEqual(2260 - 1);
    expect(to).toBeLessThanOrEqual(4000);
  });
});

describe('page moves that skip nothing', () => {
  it('goes straight on when everything between is seen whole at one end or the other', () => {
    // A 300px ticket wholly on the first screen and one wholly on the second: nothing is passed over.
    expect(skipsBlocks([[100, 400], [1500, 1800]], 0, 1000, 1000)).toBe(false);
    // A ticket between the two screens, whole on neither: the move is capped.
    expect(skipsBlocks([[900, 1200]], 0, 1000, 1000)).toBe(true);
    // A block wider than a screen is never whole anywhere and never holds a move back.
    expect(skipsBlocks([[100, 1900]], 0, 1000, 1000)).toBe(false);
    // Backwards the same.
    expect(skipsBlocks([[900, 1200]], 1000, 0, 1000)).toBe(true);
  });
});

describe('the end of a move', () => {
  it('takes a sliver left after the reach cap in the same move (the 1280 firm numbers)', () => {
    const reach = pageReach(1280);
    expect(reach).toBe(1024);
    // Before: 7766, 8790, 8895 (a 105px hop). Now straight to the stop.
    expect(nextStop([7766, 8895], 7766, 9500, reach)).toBe(8895);
    expect(previousStop([7766, 8895], 8895, reach)).toBe(7766);
    // A remainder of a third of a reach or more is still its own move.
    expect(nextStop([0, 2000], 0, 5000, reach)).toBe(1024);
    expect(nextStop([0, 1400], 0, 5000, reach)).toBe(1024);
    expect(nextStop([0, 1300], 0, 5000, reach)).toBe(1300);
  });
});

describe('axis breaks', () => {
  it('runs the readout across a break from its x to its xEnd, then on to the next panel', () => {
    const before = { start: 0, anchor: 40, width: 600, x: 1397, stop: true };
    const brk = { start: 600, anchor: 600, width: 400, x: 1400, xEnd: 1700, stop: false };
    const after = { start: 1000, anchor: 1040, width: 600, x: 1721, stop: true };
    const panels: PanelMark[] = [before, brk, after];
    const year = (x: number) => String(Math.round(x));
    expect(readoutAt(panels, 600, year)).toBe('1400');
    expect(readoutAt(panels, 800, year)).toBe('1550');
    expect(readoutAt(panels, 1000, year)).toBe('1700');
    expect(readoutAt(panels, 1020, year)).toBe('1711');
    expect(xAt(brk, after, 1040)).toBe(1721);
  });
});

describe('reading-edge stops', () => {
  it('counts a cut at the inline start worse than one at the end, and ignores a block wider than the room', () => {
    expect(edgeCost(0, 1000, [[100, 400]])).toBe(0);
    expect(edgeCost(200, 1000, [[100, 400]])).toBe(2);
    expect(edgeCost(0, 1000, [[900, 1200]])).toBe(1);
    expect(edgeCost(200, 1000, [[100, 400], [1100, 1300]])).toBe(3);
    expect(edgeCost(200, 1000, [[100, 1300]])).toBe(0);
  });

  it('counts a block one pixel past an edge as cut (its first glyph is lost), but not sub-pixel slack', () => {
    // The Insights column at 3012 with the screen at 3013 (1600x900).
    expect(edgeCost(3013, 1600, [[3012, 3588]])).toBe(2);
    expect(edgeCost(3012.3, 1600, [[3012, 3588]])).toBe(0);
    expect(cleanStop(3013, 2900, 3100, 1600, [[3012, 3588]])).toBe(3012 - 8);
  });

  it('leaves a clean stop alone', () => {
    expect(cleanStop(500, 300, 800, 1000, [[100, 400], [600, 1400]])).toBe(500);
  });

  it('moves a stop that cuts a block at the start to the nearest clean place in its range (the firm hand-over)', () => {
    // The further-reading column (7728..8188) cut at the left by the 7958 stop; the lead panel starts at 8387.
    const blocks: [number, number][] = [
      [7728, 8188],
      [8438, 9000],
    ];
    const at = cleanStop(7958, 7958 - 50, 8387, 1600, blocks);
    expect(at).toBe(8188 + EDGE_GUTTER);
    expect(edgeCost(at, 1600, blocks)).toBe(0);
  });

  it('moves a stop that cuts a block at the end back before it when that is nearer', () => {
    expect(cleanStop(1200, 900, 1400, 1000, [[2150, 2400]])).toBe(2150 - EDGE_GUTTER - 1000);
  });

  it('rests a panel that cannot be clean with the marker on it where it shows whole (a decade before the deal book)', () => {
    // Viewport 1600. The decade panel at 19472..19920 (tick at 19520); a screen-wide book starts at 20325 with its
    // heading at 20371..21500. Every place keeping the marker (480) on the decade cuts the heading at the end.
    const blocks: [number, number][] = [
      [19000, 19400],
      [19520, 19880],
      [20371, 21500],
    ];
    const near = cleanStop(19040, 19040, 19472, 1600, blocks);
    expect(edgeCost(near, 1600, blocks)).not.toBe(0);
    const at = panelStop(19040, 19040, 19472, 19920 - 1600, 19472, 1600, blocks);
    expect(at).toBe(20371 - EDGE_GUTTER - 1600);
    expect(edgeCost(at, 1600, blocks)).toBe(0);
  });

  it('keeps the near place when the whole-panel range has no clean place either, or is empty', () => {
    const blocks: [number, number][] = [[950, 1150], [20, 300]];
    expect(panelStop(50, 0, 100, 0, 100, 1000, blocks)).toBe(cleanStop(50, 0, 100, 1000, blocks));
    expect(panelStop(50, 0, 100, 200, 100, 1000, blocks)).toBe(cleanStop(50, 0, 100, 1000, blocks));
    // A clean near place is kept even where the wide range has a nearer one.
    expect(panelStop(500, 300, 800, 0, 2000, 1000, [[100, 400], [600, 1400]])).toBe(500);
  });

  it('keeps the start clean when no place is clean at both edges, else the target', () => {
    // Every place in 0..100 cuts the block at 950..1150 at the end; 12 (8px before the 20..300 block) keeps the start clean.
    expect(cleanStop(50, 0, 100, 1000, [[950, 1150], [20, 300]])).toBe(20 - EDGE_GUTTER);
    expect(cleanStop(50, 0, 100, 1000, [])).toBe(50);
    // An empty range: the target.
    expect(cleanStop(50, 100, 0, 1000, [[20, 300]])).toBe(50);
  });

  it('rests an edge in a gap narrower than two gutters when nothing else is clean (tickets side by side)', () => {
    // Two 248px tickets 4px apart on a 390px phone: the first whole, its edge in the gap, the second wholly off.
    const at = cleanStop(5226, 5140, 5400, 390, [[5416, 5664], [5668, 5916]]);
    expect(edgeCost(at, 390, [[5416, 5664], [5668, 5916]])).toBe(0);
    expect(at + 390).toBeGreaterThanOrEqual(5664);
    expect(at + 390).toBeLessThanOrEqual(5668);
  });

  it('reads the same in logical positions whatever the direction', () => {
    expect(cleanStop(1200, 900, 1400, 1000, [[2150, 2400]])).toBe(cleanStop(1200, 900, 1400, 1000, [[2150, 2400]]));
    expect(toLogical(toPhysical(42, -1), -1)).toBe(42);
  });

  it('lands a page move the reach cuts short on a clean place, never short of 40% of a reach', () => {
    const reach = pageReach(1600);
    const blocks: [number, number][] = [[1100, 1500]];
    const settle = (at: number, lo: number, hi: number) => cleanStop(at, lo, hi, 1600, blocks);
    // From 0 the cap is 1280, which cuts the 1100..1500 block at the start: back to before it.
    const to = nextStop([0, 4000], 0, 5000, reach, STOP_EPS, settle);
    expect(to).toBe(1100 - EDGE_GUTTER);
    expect(to).toBeGreaterThanOrEqual(0.4 * reach);
    // Without a clean place it keeps the cap.
    const none = nextStop([0, 4000], 0, 5000, reach, STOP_EPS, () => 1280);
    expect(none).toBe(1280);
    const back = previousStop([0, 4000], 4000, reach, STOP_EPS, (at, lo, hi) => cleanStop(at, lo, hi, 1600, [[2600, 2800]]));
    expect(back).toBe(2800 + EDGE_GUTTER);
  });

  it('lets a capped move go a whole screen to a clean place when none is in reach (a panel two screens wide)', () => {
    // Two 600px columns of text in a 1280px panel on a 640px screen: nothing up to the reach (512) is clean; 640 is.
    const blocks: [number, number][] = [[40, 600], [680, 1240]];
    const settle = (at: number, lo: number, hi: number, far?: number) => {
      const near = cleanStop(at, lo, hi, 640, blocks);
      if (far === undefined || edgeCost(near, 640, blocks) === 0) return near;
      const whole = cleanStop(at, Math.min(far, at), Math.max(far, at), 640, blocks);
      return edgeCost(whole, 640, blocks) === 0 ? whole : near;
    };
    const to = nextStop([0, 1280], 0, 5000, pageReach(640), STOP_EPS, settle);
    expect(edgeCost(to, 640, blocks)).toBe(0);
    expect(to).toBeLessThanOrEqual(640);
    expect(to).toBeGreaterThan(pageReach(640));
  });
});

describe('a panel resting at its own edge', () => {
  it("prefers the panel's start to a nudged place when the wanted place cuts", () => {
    // Insights at 1600: 800px columns from 1600. The tick at the marker (1171) cuts the columns either side; the
    // column's start at the screen's edge (1600) shows two columns whole, the text a padding in.
    const blocks: [number, number][] = [
      [600, 1550],
      [1651, 2349],
      [2451, 3149],
      [3251, 3949],
    ];
    expect(edgeCost(1171, 1600, blocks)).not.toBe(0);
    expect(panelStop(1171, 192, 1600, 192, 1600, 1600, blocks, 1600)).toBe(1600);
  });

  it('keeps a clean wanted place, and ignores an edge outside the range or one that cuts', () => {
    const blocks: [number, number][] = [[100, 400]];
    expect(panelStop(500, 300, 800, 0, 800, 1000, blocks, 700)).toBe(500);
    // The edge (900) is past hi: not taken.
    expect(panelStop(250, 0, 800, 0, 800, 1000, blocks, 900)).toBe(cleanStop(250, 0, 800, 1000, blocks));
    // The edge (250) cuts the block itself: not taken.
    expect(panelStop(250, 0, 800, 0, 800, 1000, blocks, 250)).toBe(cleanStop(250, 0, 800, 1000, blocks));
  });
});

describe('paginated columns', () => {
  // The letter at 1600x900: pitch 533.82, the article panel 0..2135, the end panel from 2135.
  const pages = { origin: 0, pitch: 533.82, end: 2135 };
  const reach = pageReach(1600);

  it('moves forward a whole number of columns, never showing part of the panel after', () => {
    // Two columns are in reach (1067.6), but there the end panel would show 533px: one column, the last place.
    expect(pageHop(1, 0, reach, 1600, pages)).toBeCloseTo(533.82);
    // From the last whole place: none ahead, the move goes to the next stop (the end panel).
    expect(pageHop(1, 533.82, reach, 1600, pages)).toBeNull();
  });

  it('moves back to the column place nearest a reach back, else the last place before', () => {
    // From the end panel (2135) the reach (855) asks for column 2, which would show the end panel: column 1.
    expect(pageHop(-1, 2135, reach, 1600, pages)).toBeCloseTo(533.82);
    expect(pageHop(-1, 533.82, reach, 1600, pages)).toBe(0);
    expect(pageHop(-1, 0, reach, 1600, pages)).toBeNull();
  });

  it('steps every whole place at 1366 (two columns a screen) and none in a panel a screen wide', () => {
    const at1366 = { origin: 0, pitch: 683.49, end: 2734 };
    const r = pageReach(1366);
    const fwd: number[] = [0];
    for (let at = pageHop(1, 0, r, 1366, at1366); at !== null; at = pageHop(1, at, r, 1366, at1366)) fwd.push(at);
    expect(fwd.map(Math.round)).toEqual([0, 683, 1367]);
    for (const at of fwd) expect(at + 1366).toBeLessThanOrEqual(at1366.end + 0.5);
    // At 2000 the article is one screen: no place inside it but its start.
    expect(pageHop(1, 0, pageReach(2000), 2000, { origin: 0, pitch: 667.33, end: 2002 })).toBeNull();
  });

  it('rounds a hop from a place a pixel off a column to the column grid', () => {
    expect(pageHop(1, 1, reach, 1600, pages)).toBeCloseTo(533.82);
    expect(pageHop(-1, 535, reach, 1600, pages)).toBe(0);
    // No pitch: no column moves.
    expect(pageHop(1, 0, reach, 1600, { origin: 0, pitch: 0, end: 5000 })).toBeNull();
  });
});

describe('chapters', () => {
  // The journey at 1600x900: where the marker enters each chapter (its first panel's tick).
  const chapters = [
    { start: 40, end: 15228 },
    { start: 15268, end: 26230 },
    { start: 26270, end: 33475 },
    { start: 33515, end: 45614 },
  ];

  it('finds the chapter under the marker: the last one it has entered', () => {
    expect(chapterAt([], 100)).toBe(-1);
    expect(chapterAt(chapters, 480)).toBe(0);
    // Before the first chapter's first tick (a gap at the start) still reads the first chapter.
    expect(chapterAt(chapters, 0)).toBe(0);
    expect(chapterAt(chapters, 15267)).toBe(0);
    expect(chapterAt(chapters, 15268)).toBe(1);
    expect(chapterAt(chapters, 33475 + 480)).toBe(3);
    // The end panel, past the last chapter, belongs to the last chapter: the address stays on Deals.
    expect(chapterAt(chapters, 47000)).toBe(3);
    // Half a pixel of rounding still counts as inside.
    expect(chapterAt(chapters, 26269.6)).toBe(2);
  });

  it('travels to a chapter at its start, held inside the travel', () => {
    expect(chapterTarget({ start: 26230, end: 33475 }, 45614)).toBe(26230);
    expect(chapterTarget({ start: 0, end: 15228 }, 45614)).toBe(0);
    // A last chapter shorter than the screen stops at the end of the travel.
    expect(chapterTarget({ start: 45000, end: 45500 }, 44800)).toBe(44800);
  });

  it('times a travel: about 0.9s for three screens, longer for further, within 0.45 to 1.5s', () => {
    expect(travelDuration(0, 1600)).toBe(0);
    expect(travelDuration(0.2, 1600)).toBe(0);
    expect(travelDuration(4800, 1600)).toBeCloseTo(0.9, 5);
    // Backward is the same as forward.
    expect(travelDuration(-4800, 1600)).toBeCloseTo(0.9, 5);
    expect(travelDuration(400, 1600)).toBe(0.45);
    expect(travelDuration(33475, 1600)).toBe(1.5);
    expect(travelDuration(9600, 1600)).toBeGreaterThan(travelDuration(4800, 1600));
  });

  it('counts the server stops through the chapters before the one the tape opens at', () => {
    // Opening 12 stops, firm 13, businesses 9, deals 12; every chapter's first panel is a stop.
    const stops = [12, 13, 9, 12];
    const leads = [true, true, true, true];
    expect(chapterStopIndex(stops, leads, 0)).toBe(1);
    expect(chapterStopIndex(stops, leads, 1)).toBe(13);
    expect(chapterStopIndex(stops, leads, 3)).toBe(35);
    // A chapter whose first panel is not a stop opens at the last stop before it; never below 1.
    expect(chapterStopIndex(stops, [true, false, true, true], 1)).toBe(12);
    expect(chapterStopIndex([0, 3], [false, true], 0)).toBe(1);
  });
});

describe('the opening hold', () => {
  it("keeps the tape's place only for the engine's own writes", () => {
    // The engine wrote 4800: its own scroll event (rounded by the browser) keeps the hold.
    expect(engineScrolled(4800, 4800)).toBe(true);
    expect(engineScrolled(4801, 4800)).toBe(true);
    // A script, the scrollbar or a restore put the tape elsewhere (seen: a scripted scrollLeft across a chapter
    // boundary, then the address change's re-measure put the tape back at 0). That is the reader's place now.
    expect(engineScrolled(9000, 4800)).toBe(false);
    expect(engineScrolled(0, 4800)).toBe(false);
    // Before the engine has written anything, every scroll is someone else's.
    expect(engineScrolled(0, Number.NaN)).toBe(false);
  });
});

describe('the slider track', () => {
  it('reads a point logically, from the inline start, under RTL too', () => {
    expect(mapFractionAt(150, 100, 400, 1)).toBe(0.125);
    expect(mapFractionAt(150, 100, 400, -1)).toBe(0.875);
    expect(mapFractionAt(50, 100, 400, 1)).toBe(0);
    expect(mapFractionAt(900, 100, 400, 1)).toBe(1);
    expect(mapFractionAt(150, 100, 0, 1)).toBe(0);
  });

  it('steps a stop with the arrows (mirrored under RTL), and goes to the ends with Home and End', () => {
    expect(sliderMove('ArrowRight', 1)).toEqual({ kind: 'next' });
    expect(sliderMove('ArrowLeft', 1)).toEqual({ kind: 'previous' });
    expect(sliderMove('ArrowRight', -1)).toEqual({ kind: 'previous' });
    expect(sliderMove('ArrowLeft', -1)).toEqual({ kind: 'next' });
    expect(sliderMove('ArrowUp', -1)).toEqual({ kind: 'next' });
    expect(sliderMove('ArrowDown', 1)).toEqual({ kind: 'previous' });
    expect(sliderMove('Home', 1)).toEqual({ kind: 'start' });
    expect(sliderMove('End', -1)).toEqual({ kind: 'end' });
    // PageUp and PageDown keep the tape's own meaning.
    expect(sliderMove('PageDown', 1)).toBeNull();
  });
});

describe('stack stops and the end panel', () => {
  // Five items of 120px with 40px between them in a 400px window (foot 32): 28 + 5*120 + 4*40 = 788.
  const items = [0, 1, 2, 3, 4].map((i) => ({ top: 28 + i * 160, h: 120 }));
  const shifts = stackShifts(items, 788 + 32, 400, 32);

  it('pages through the column: an item that is whole at a stop has none of its own', () => {
    // Window 400, foot 32: items 0 and 1 (28..148, 188..308) show whole at the start; the third (348..468) is cut.
    const keep = stackKeeps(items, shifts, 400, 32);
    expect(keep[0]).toBe(true);
    expect(keep[1]).toBe(false);
    expect(keep[2]).toBe(true);
    // Every item is whole at one of the kept stops.
    for (let i = 0; i < items.length; i += 1) {
      const whole = keep.some((k, j) => k && items[i]!.top + items[i]!.h - shifts[j]! <= 400 - 32 + 1 && items[i]!.top >= shifts[j]!);
      expect(whole).toBe(true);
    }
    // A column that fits keeps every item (nothing to page).
    expect(stackKeeps(items, items.map(() => 0), 900, 32).every(Boolean)).toBe(true);
  });

  it('gives only the kept items a stop', () => {
    const keep = [true, false, true, false, false];
    const mark: StackMark = { start: 1000, run: 800 + 300, over: 300, win: 400, items, shifts: [0, 100, 300, 300, 300], hold: 800, tail: 2, gap: 400, keep };
    const stops = itemStops(mark);
    // Item 2 is where the column ends; the items after it share that place and add no stop (no stage).
    expect(stops).toEqual([1000 + 300 - 0]);
    expect(itemStops({ ...mark, stage: true, keep: undefined }).length).toBeGreaterThan(1);
  });

  it('settles a wheel idle with part of the end panel on screen to a whole rest, either way', () => {
    const vw = 1600;
    const endStart = 8000;
    const stops = [0, 1600, 4000, 6400];
    // Forward from anywhere on the way in: the end panel.
    for (const at of [6500, 7000, 7600, 7990]) expect(endSettle(at, vw, endStart, stops, 1)).toBe(8000);
    // Backward flicks of any length: the last rest that shows none of it, never a split screen.
    for (const at of [6500, 7000, 7600, 7990]) expect(endSettle(at, vw, endStart, stops, -1)).toBe(6400);
    // Nothing of the end panel on screen, or the tape at rest on it: nothing to do.
    expect(endSettle(6400, vw, endStart, stops, 1)).toBeNull();
    expect(endSettle(8000, vw, endStart, stops, -1)).toBeNull();
    expect(endSettle(3000, vw, Number.POSITIVE_INFINITY, stops, 1)).toBeNull();
  });
});

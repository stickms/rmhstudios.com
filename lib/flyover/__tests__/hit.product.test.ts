/**
 * Hit regions (FR-8; plan §Hit regions, V-6, V-20): topmost wins, the click swallowed after a claimed gesture, a click outside
 * every region reaches the page untouched, content wins over a region on a row but not on a station or the sheet.
 */
import { describe, expect, it, vi } from 'vitest';
import { DRAG_SLOP } from '../constants';
import { createHit } from '../hit';
import { StyleSaver } from '../styles';
import type { HitRegion, PlaneKind } from '../types';
import { createWorld, type FakeElement } from './fake-dom';

interface Ev {
  target: FakeElement | null;
  clientX: number;
  clientY: number;
  preventDefault: ReturnType<typeof vi.fn>;
  stopPropagation: ReturnType<typeof vi.fn>;
}

function setup(kinds: Map<FakeElement, PlaneKind> = new Map()) {
  const w = createWorld();
  const { main, column } = w.shell();
  const row = w.el('article', { class: 'spine-item' }, { x: 260, y: 0, w: 640, h: 100 });
  const station = w.el('div', { class: 'spine-station' }, { x: 260, y: 100, w: 640, h: 30 });
  column.append(row, station);
  kinds.set(row, 'row');
  kinds.set(station, 'station');
  const lane = w.el('div', {}, { x: 0, y: 0, w: 200, h: 800 });
  w.doc.body.append(lane);
  const pointer: string[] = [];
  const sheet: string[] = [];
  const saver = new StyleSaver();
  const hit = createHit({
    win: w.win,
    doc: w.doc as unknown as Document,
    saver,
    planeKindAt: (target) => {
      let n: FakeElement | null = target as unknown as FakeElement;
      while (n) {
        const k = kinds.get(n);
        if (k) return k;
        n = n.parentElement;
      }
      return null;
    },
    onPointer: (e) => pointer.push(e.type),
    onSheetClick: (e) => sheet.push(e.type),
  });
  const ev = (target: FakeElement | null, x: number, y: number): Ev => ({
    target,
    clientX: x,
    clientY: y,
    preventDefault: vi.fn(),
    stopPropagation: vi.fn(),
  });
  const send = (type: string, e: Ev): Ev => {
    w.fakeWin.dispatch(type, e as unknown as Record<string, unknown>);
    return e;
  };
  const region = (id: string, over: Partial<HitRegion> = {}): HitRegion => ({
    id,
    cursor: 'grab',
    contains: (x, y) => x >= 0 && x <= 400 && y >= 0 && y <= 400,
    ...over,
  });
  return {
    w,
    main,
    column,
    row,
    station,
    lane,
    hit,
    pointer,
    sheet,
    saver,
    ev,
    send,
    region,
    html: w.doc.documentElement,
  };
}

describe('hit regions', () => {
  it('routes a gesture to the topmost (latest added) region under the pointer', () => {
    const s = setup();
    const lower = vi.fn(() => true);
    const upper = vi.fn(() => true);
    s.hit.add('a', s.region('lower', { onDown: lower }));
    s.hit.add('b', s.region('upper', { onDown: upper }));
    s.send('pointerdown', s.ev(s.lane, 50, 50));
    expect(upper).toHaveBeenCalledTimes(1);
    expect(lower).not.toHaveBeenCalled();
  });

  it('claims a pointerdown (preventDefault and stopPropagation) only when the region says so', () => {
    const s = setup();
    s.hit.add('a', s.region('claims', { onDown: () => true }));
    const claimed = s.send('pointerdown', s.ev(s.lane, 50, 50));
    expect(claimed.preventDefault).toHaveBeenCalled();
    expect(claimed.stopPropagation).toHaveBeenCalled();

    const t = setup();
    t.hit.add('a', t.region('declines', { onDown: () => false }));
    const declined = t.send('pointerdown', t.ev(t.lane, 50, 50));
    expect(declined.preventDefault).not.toHaveBeenCalled();
    expect(declined.stopPropagation).not.toHaveBeenCalled();
  });

  it('swallows the click after a gesture that moved more than DRAG_SLOP, and only that one', () => {
    const s = setup();
    s.hit.add('a', s.region('drag', { onDown: () => true }));
    s.send('pointerdown', s.ev(s.lane, 50, 50));
    s.send('pointermove', s.ev(s.lane, 50 + DRAG_SLOP + 4, 50));
    s.send('pointerup', s.ev(s.lane, 50 + DRAG_SLOP + 4, 50));
    const click = s.send('click', s.ev(s.lane, 62, 50));
    expect(click.preventDefault).toHaveBeenCalled();
    expect(click.stopPropagation).toHaveBeenCalled();
    const next = s.send('click', s.ev(s.lane, 62, 50));
    expect(next.preventDefault).not.toHaveBeenCalled();
  });

  it('swallows the click after a claimed tap within the slop too (17: a knock never reaches the page)', () => {
    const s = setup();
    s.hit.add('a', s.region('tap', { onDown: () => true }));
    s.send('pointerdown', s.ev(s.lane, 50, 50));
    s.send('pointermove', s.ev(s.lane, 50 + DRAG_SLOP - 3, 50));
    s.send('pointerup', s.ev(s.lane, 50, 50));
    const click = s.send('click', s.ev(s.lane, 50, 50));
    expect(click.preventDefault).toHaveBeenCalled();
    expect(click.stopPropagation).toHaveBeenCalled();
    expect(s.sheet).toEqual([]);
    // Only that one: the next click, with no claimed press before it, reaches the page.
    const next = s.send('click', s.ev(s.lane, 50, 50));
    expect(next.preventDefault).not.toHaveBeenCalled();
  });

  it('lets the click through after a press the region declined', () => {
    const s = setup();
    s.hit.add('a', s.region('declines', { onDown: () => false }));
    s.send('pointerdown', s.ev(s.lane, 50, 50));
    s.send('pointerup', s.ev(s.lane, 50, 50));
    const click = s.send('click', s.ev(s.lane, 50, 50));
    expect(click.preventDefault).not.toHaveBeenCalled();
  });

  it('delivers moves to the claiming region and ends the gesture on pointerup and pointercancel', () => {
    const s = setup();
    const onMove = vi.fn();
    const onUp = vi.fn();
    s.hit.add('a', s.region('drag', { onDown: () => true, onMove, onUp }));
    s.send('pointerdown', s.ev(s.lane, 50, 50));
    expect(s.hit.dragging()).toBe(true);
    s.send('pointermove', s.ev(s.lane, 80, 50));
    s.send('pointercancel', s.ev(s.lane, 80, 50));
    expect(onMove).toHaveBeenCalledTimes(1);
    expect(onUp).toHaveBeenCalledTimes(1);
    expect(s.hit.dragging()).toBe(false);
    // A cancelled gesture never swallows the next click.
    const click = s.send('click', s.ev(s.lane, 80, 50));
    expect(click.preventDefault).not.toHaveBeenCalled();
  });

  it('a click outside every region reaches the page untouched, and a click on the bare sheet is a sheet-click', () => {
    const s = setup();
    s.hit.add('a', s.region('r', { onDown: () => true, contains: () => false }));
    const down = s.send('pointerdown', s.ev(s.lane, 50, 50));
    const click = s.send('click', s.ev(s.html, 50, 50));
    expect(down.preventDefault).not.toHaveBeenCalled();
    expect(click.preventDefault).not.toHaveBeenCalled();
    expect(click.stopPropagation).not.toHaveBeenCalled();
    expect(s.sheet).toEqual(['click']);
    // A click on a link inside a row is neither a region's nor the sheet's.
    s.send('click', s.ev(s.row, 300, 50));
    expect(s.sheet).toEqual(['click']);
  });

  it('a click that a region took is not a sheet-click', () => {
    const s = setup();
    s.hit.add('a', s.region('r', { onDown: () => true }));
    s.send('pointerdown', s.ev(s.lane, 50, 50));
    s.send('pointerup', s.ev(s.lane, 50, 50));
    s.send('click', s.ev(s.lane, 50, 50));
    expect(s.sheet).toEqual([]);
  });

  it('content wins: a region over a row is skipped; over a station, the sheet between rows or a lane it is hit (V-20)', () => {
    const s = setup();
    const onDown = vi.fn(() => true);
    s.hit.add('a', s.region('r', { onDown, cursor: 'pointer' }));
    s.send('pointermove', s.ev(s.row, 50, 50));
    expect(s.html.style.getPropertyValue('cursor')).toBe('');
    const downRow = s.send('pointerdown', s.ev(s.row, 50, 50));
    expect(onDown).not.toHaveBeenCalled();
    expect(downRow.preventDefault).not.toHaveBeenCalled();

    s.send('pointermove', s.ev(s.station, 50, 50));
    expect(s.html.style.getPropertyValue('cursor')).toBe('pointer');
    s.send('pointerdown', s.ev(s.station, 50, 50));
    expect(onDown).toHaveBeenCalledTimes(1);

    const t = setup();
    const downSheet = vi.fn(() => true);
    t.hit.add('a', t.region('r', { onDown: downSheet }));
    t.send('pointerdown', t.ev(t.column, 50, 50));
    t.send('pointerdown', t.ev(t.lane, 50, 50));
    expect(downSheet).toHaveBeenCalledTimes(2);
  });

  it("writes the cursor on <html> only over a region (grab, grabbing while dragging, pointer) and puts the page's own back", () => {
    const s = setup();
    s.html.style.setProperty('cursor', 'default');
    s.hit.add('a', s.region('r', { onDown: () => true, cursor: 'grab' }));
    s.send('pointermove', s.ev(s.lane, 50, 50));
    expect(s.html.style.getPropertyValue('cursor')).toBe('grab');
    s.send('pointerdown', s.ev(s.lane, 50, 50));
    expect(s.html.style.getPropertyValue('cursor')).toBe('grabbing');
    s.send('pointerup', s.ev(s.lane, 50, 50));
    expect(s.html.style.getPropertyValue('cursor')).toBe('grab');
    s.send('pointermove', s.ev(s.lane, 700, 700));
    expect(s.html.style.getPropertyValue('cursor')).toBe('default');
    s.hit.dispose();
    expect(s.html.getAttribute('style')).toBe('cursor: default;');
  });

  it('tells a region when the pointer enters and leaves, and forwards every pointer event to the families', () => {
    const s = setup();
    const onHover = vi.fn();
    s.hit.add('a', s.region('r', { onHover }));
    s.send('pointermove', s.ev(s.lane, 50, 50));
    s.send('pointermove', s.ev(s.lane, 60, 50));
    s.send('pointermove', s.ev(s.lane, 900, 900));
    expect(onHover.mock.calls).toEqual([[true], [false]]);
    s.send('pointerdown', s.ev(s.lane, 900, 900));
    s.send('pointerup', s.ev(s.lane, 900, 900));
    expect(s.pointer).toEqual(['pointermove', 'pointermove', 'pointermove', 'pointerdown', 'pointerup']);
  });

  it('removes its listeners on dispose, and a region by its remover or owner', () => {
    const s = setup();
    const onDown = vi.fn(() => true);
    const off = s.hit.add('a', s.region('r', { onDown }));
    off();
    s.send('pointerdown', s.ev(s.lane, 50, 50));
    expect(onDown).not.toHaveBeenCalled();
    s.hit.add('owner', s.region('r2', { onDown }));
    s.hit.removeOwner('owner');
    s.send('pointerdown', s.ev(s.lane, 50, 50));
    expect(onDown).not.toHaveBeenCalled();
    s.hit.dispose();
    expect(s.w.fakeWin.listenerCount()).toBe(0);
  });

  it('cancels the pan of a touch a region claimed, and listens for touches only while a region exists (16)', () => {
    const s = setup();
    const base = s.w.fakeWin.listenerCount();
    const touch = () => ({ cancelable: true, preventDefault: vi.fn() });
    const off = s.hit.add('a', s.region('solid', { onDown: () => true }));
    expect(s.w.fakeWin.listenerCount()).toBe(base + 2);
    // A touch beside the drawing pans the page as ever.
    s.send('pointerdown', s.ev(s.lane, 50, 600));
    const free = touch();
    s.w.fakeWin.dispatch('touchstart', free);
    s.w.fakeWin.dispatch('touchmove', free);
    expect(free.preventDefault).not.toHaveBeenCalled();
    s.send('pointerup', s.ev(s.lane, 50, 600));
    // A touch on the drawing is the drawing's: neither its start nor its moves scroll.
    s.send('pointerdown', s.ev(s.lane, 50, 50));
    const held = touch();
    s.w.fakeWin.dispatch('touchstart', held);
    s.w.fakeWin.dispatch('touchmove', held);
    expect(held.preventDefault).toHaveBeenCalledTimes(2);
    s.send('pointerup', s.ev(s.lane, 50, 50));
    const after = touch();
    s.w.fakeWin.dispatch('touchmove', after);
    expect(after.preventDefault).not.toHaveBeenCalled();
    off();
    expect(s.w.fakeWin.listenerCount()).toBe(base);
  });
});

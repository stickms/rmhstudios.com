/**
 * The host, the layers and the tail (FR-6, FR-6a; validation V-2, V-5): the four drawing layers are hidden and inert,
 * the host and the tail are not, the live region and a hud plane sit outside every hidden subtree, `child()` refuses a
 * parent that clips and restores both elements' inline styles exactly, `measure()` runs in the read phase.
 */
import { describe, expect, it } from 'vitest';
import { flatGeometry } from '../geometry';
import { ANNOUNCE_LINGER_MS, createLayers } from '../layers';
import { createPlaneSet } from '../planes';
import { StyleSaver } from '../styles';
import type { Viewport } from '../types';
import { asHTML, createWorld, type FakeElement } from './fake-dom';

const vp: Viewport = { w: 1280, h: 800, dpr: 1, scrollY: 0, coarse: false, rtl: false, phone: false };

function hiddenAncestor(el: FakeElement | null): boolean {
  for (let n = el; n; n = n.parentElement) {
    if (n.getAttribute('aria-hidden') === 'true' || n.hasAttribute('inert') || n.hasAttribute('hidden')) return true;
  }
  return false;
}

function setup() {
  const w = createWorld();
  const parts = w.shell();
  const saver = new StyleSaver();
  const layers = createLayers({ win: w.win, doc: w.doc as unknown as Document, saver });
  return { w, ...parts, layers, saver };
}

describe('activation', () => {
  it('un-hides the host and the tail, makes four hidden inert layers, and keeps the host and the tail themselves exposed', () => {
    const { host, tail, layers, w } = setup();
    expect(host.hasAttribute('hidden')).toBe(true);
    expect(layers.activate()).toBe(true);
    expect(host.hasAttribute('hidden')).toBe(false);
    expect(tail.hasAttribute('hidden')).toBe(false);
    expect(w.doc.documentElement.hasAttribute('data-flyover-active')).toBe(true);

    for (const id of ['floor', 'under', 'margin', 'over'] as const) {
      const layer = layers.layer(id) as unknown as FakeElement;
      expect(layer.getAttribute('aria-hidden'), id).toBe('true');
      expect(layer.hasAttribute('inert'), id).toBe(true);
      expect(layer.parentElement, id).toBe(host);
    }
    expect(host.hasAttribute('aria-hidden')).toBe(false);
    expect(host.hasAttribute('inert')).toBe(false);
    expect(tail.hasAttribute('aria-hidden')).toBe(false);
    expect(tail.hasAttribute('inert')).toBe(false);
  });

  it('puts the hud layer and the one polite live region in the tail, outside every hidden subtree (V-2)', () => {
    const { tail, layers } = setup();
    layers.activate();
    const hud = layers.layer('hud') as unknown as FakeElement;
    const live = tail.querySelector('[data-fly-live]');
    expect(hud.parentElement).toBe(tail);
    expect(live?.localName).toBe('output');
    expect(live?.getAttribute('aria-live')).toBe('polite');
    expect(hiddenAncestor(hud)).toBe(false);
    expect(hiddenAncestor(live)).toBe(false);
    expect(tail.querySelectorAll('[data-fly-live]')).toHaveLength(1);
    const plane = layers.plane({ layer: 'hud', kind: 'div', rect: { x: 0, y: 0, w: 10, h: 10 } }, 'game');
    expect(hiddenAncestor(plane.el as unknown as FakeElement)).toBe(false);
    const drawn = layers.plane({ layer: 'margin', kind: 'svg', rect: { x: 0, y: 0, w: 10, h: 10 } }, 'x');
    expect(hiddenAncestor(drawn.el as unknown as FakeElement)).toBe(true);
  });

  it('returns false and writes nothing when the shell has no host or tail', () => {
    const w = createWorld();
    const layers = createLayers({ win: w.win, doc: w.doc as unknown as Document, saver: new StyleSaver() });
    const before = w.doc.documentElement.outerHTML;
    expect(layers.activate()).toBe(false);
    expect(w.doc.documentElement.outerHTML).toBe(before);
  });
});

describe('drawing planes', () => {
  it('makes an svg, a canvas whose backing store follows devicePixelRatio, and a div, anchored at a document rect and posed', () => {
    const { layers } = setup();
    layers.activate();
    const svg = layers.plane({ layer: 'floor', kind: 'svg', rect: { x: 10, y: 20, w: 300, h: 100 } }, 'grid');
    const canvas = layers.plane({ layer: 'margin', kind: 'canvas', rect: { x: 0, y: 0, w: 200, h: 80 } }, 'rulers');
    const div = layers.plane({ layer: 'over', kind: 'div', rect: { x: 5, y: 6, w: 7, h: 8 } }, 'pills');
    expect(layers.planeCount()).toBe(3);
    expect(canvas.ctx2d).not.toBeNull();
    expect(svg.ctx2d).toBeNull();
    const cv = canvas.el as unknown as FakeElement;
    expect([cv.canvasWidth, cv.canvasHeight]).toEqual([200, 80]);
    layers.layout({ ...vp, dpr: 2 }, 5000);
    expect([cv.canvasWidth, cv.canvasHeight]).toEqual([400, 160]);
    expect((layers.layer('floor') as unknown as FakeElement).style.getPropertyValue('height')).toBe('5000px');
    expect((div.el as unknown as FakeElement).style.getPropertyValue('left')).toBe('5px');

    layers.pose(flatGeometry, flatGeometry.camera(vp, 1), vp);
    expect((svg.el as unknown as FakeElement).style.getPropertyValue('transform')).toContain('matrix3d');
    div.setRect({ x: 50, y: 60, w: 70, h: 80 });
    expect((div.el as unknown as FakeElement).style.getPropertyValue('top')).toBe('60px');
    div.remove();
    expect(layers.planeCount()).toBe(2);
  });

  it('removes every node and write on deactivate: the DOM equals the DOM before', () => {
    const { w, layers } = setup();
    const before = w.doc.documentElement.outerHTML;
    layers.activate();
    layers.plane({ layer: 'floor', kind: 'canvas', rect: { x: 0, y: 0, w: 10, h: 10 } }, 'a');
    layers.layout(vp, 3000);
    expect(w.doc.documentElement.outerHTML).not.toBe(before);
    layers.deactivate(false);
    expect(w.doc.documentElement.outerHTML).toBe(before);
  });

  it('writes the document height on the new layers of a second activation', () => {
    const { layers } = setup();
    layers.activate();
    layers.layout(vp, 3000);
    layers.deactivate(false);
    layers.activate();
    layers.layout(vp, 3000);
    for (const id of ['floor', 'under', 'margin', 'over'] as const) {
      expect((layers.layer(id) as HTMLElement).style.height, id).toBe('3000px');
    }
  });

  it("removes one owner's planes", () => {
    const { layers } = setup();
    layers.activate();
    layers.plane({ layer: 'floor', kind: 'div', rect: { x: 0, y: 0, w: 1, h: 1 } }, 'a');
    layers.plane({ layer: 'floor', kind: 'div', rect: { x: 0, y: 0, w: 1, h: 1 } }, 'b');
    layers.removeOwner('a');
    expect(layers.planeCount()).toBe(1);
  });
});

describe('the live region', () => {
  it('announces politely, outlives the engine for a few seconds, then leaves the tail as it was', () => {
    const { w, tail, layers } = setup();
    const before = w.doc.documentElement.outerHTML;
    layers.activate();
    layers.deactivate(true);
    layers.announce('Flyover off');
    expect(tail.hasAttribute('hidden')).toBe(false);
    w.advance(100);
    expect(tail.querySelector('[data-fly-live]')?.textContent).toBe('Flyover off');
    w.advance(ANNOUNCE_LINGER_MS);
    expect(tail.querySelector('[data-fly-live]')).toBeNull();
    expect(w.doc.documentElement.outerHTML).toBe(before);
  });
});

describe('measure() and child() (V-5)', () => {
  function planeSet() {
    const w = createWorld();
    const parent = w.el('article', { class: 'spine-item' }, { x: 260, y: 0, w: 640, h: 200 });
    const child = w.el('button', {}, { x: 270, y: 10, w: 50, h: 30 });
    parent.append(child);
    const col = w.el('div', { 'data-slot': 'site-main-column' }, { x: 260, y: 0, w: 640, h: 220 }, [parent]);
    const saver = new StyleSaver();
    const set = createPlaneSet({
      win: w.win,
      doc: w.doc as unknown as Document,
      saver,
      probe: w.probe,
      column: () => asHTML(col),
      bandSource: () => undefined,
      onError: (e) => {
        throw e;
      },
    });
    set.measure(vp);
    set.pose(set.inWindow(vp), flatGeometry, flatGeometry.camera(vp, 1), vp);
    const plane = set.planes[0];
    if (!plane) throw new Error('a plane');
    return { w, parent, child, set, plane, saver };
  }

  it('refuses a parent whose overflow is not visible', () => {
    const { parent, child, set, plane } = planeSet();
    parent.overflow = 'hidden';
    // Overflow is read in the layout pass's read phase (a read in the write phase forces a style recalc): the next pass
    // sees it.
    set.measure(vp);
    expect(set.child(asHTML(child), plane)).toBeNull();
  });

  it('poses a child relative to its plane, sets preserve-3d on the parent only while one is posed, and restores both exactly', () => {
    const { parent, child, set, plane } = planeSet();
    parent.style.setProperty('transform-style', 'flat');
    child.style.setProperty('transform', 'translateX(3px)');
    child.style.setProperty('transform-origin', '10px 10px');
    const parentBefore = parent.outerHTML;
    // (the plane's own writes are part of "before": it is posed)
    const handle = set.child(asHTML(child), plane);
    expect(handle).not.toBeNull();
    if (!handle) return;
    expect(parent.style.getPropertyValue('transform-style')).toBe('flat');
    handle.setLocal('matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,5,5,0,1)');
    expect(parent.style.getPropertyValue('transform-style')).toBe('preserve-3d');
    expect(child.style.getPropertyValue('transform')).toContain('matrix3d');
    expect(child.style.getPropertyValue('transform-origin')).toBe('0 0');

    handle.setLocal(null);
    expect(parent.style.getPropertyValue('transform-style')).toBe('flat');
    expect(child.style.getPropertyValue('transform')).toBe('translateX(3px)');

    handle.setLocal('matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,9,9,0,1)');
    handle.release();
    expect(child.style.getPropertyValue('transform')).toBe('translateX(3px)');
    expect(child.style.getPropertyValue('transform-origin')).toBe('10px 10px');
    expect(parent.outerHTML).toBe(parentBefore);
    handle.setLocal('matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,1,1,0,1)');
    expect(child.style.getPropertyValue('transform')).toBe('translateX(3px)');
  });

  it('releases every child when its parent leaves the window and on teardown', () => {
    const { parent, child, set, plane } = planeSet();
    const handle = set.child(asHTML(child), plane);
    handle?.setLocal('matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,5,5,0,1)');
    set.pose([], flatGeometry, flatGeometry.camera(vp, 1), vp);
    expect(child.hasAttribute('style')).toBe(false);
    expect(parent.hasAttribute('style')).toBe(false);
    expect(handle?.release).toBeTypeOf('function');
    set.releaseAll();
  });

  it('runs measure() in the read phase with transforms cleared and no forced layout between writes', () => {
    const { child, parent, set, plane } = planeSet();
    const handle = set.child(asHTML(child), plane);
    handle?.setLocal('matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,5,5,0,1)');
    const seen: Array<[string, string]> = [];
    set.queue(() => seen.push([parent.style.getPropertyValue('transform'), child.style.getPropertyValue('transform')]));
    set.measure(vp);
    expect(seen).toEqual([['', '']]);
    // After the write phase the poses are back.
    set.pose(set.inWindow(vp), flatGeometry, flatGeometry.camera(vp, 1), vp);
    expect(parent.style.getPropertyValue('transform')).toContain('matrix3d');
    expect(child.style.getPropertyValue('transform')).toContain('matrix3d');
  });
});

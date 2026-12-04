/**
 * Prose planes on a reading surface (Sprint 16, 26; FR-2): the partition's `reading` branch over synthetic trees. Each
 * paragraph, list, quote, figure and code block is a plane of kind `prose`; a wrapper that holds only short prose and fits
 * `PLANE_MAX_H` is one plane (the grouping rule: a plane is one element); a tall wrapper is descended; a figure, a code
 * block and a table stay one plane of their own; headings and stations keep their kinds, and nothing is merged across them.
 * Off the reading branch the partition is what it was.
 */
import { describe, expect, it } from 'vitest';
import { PLANE_MAX_H } from '../constants';
import { PROSE_ATOM_MAX_H, partition, proseKind } from '../planes';
import { createPlaneSet } from '../planes';
import { StyleSaver } from '../styles';
import type { Viewport } from '../types';
import { asHTML, createWorld, type FakeElement } from './fake-dom';

const H = 800;
const reading = { reading: true };

/** A column holding `kids` laid out one under another, each with its own height. */
function article(spec: Array<[string, number, Record<string, string>?, FakeElement[]?]>) {
  const w = createWorld();
  let y = 0;
  const kids = spec.map(([tag, h, attrs, children]) => {
    const el = w.el(tag, attrs ?? {}, { y, w: 640, h }, children ?? ['text']);
    y += h;
    return el;
  });
  const inner = w.el('div', { class: 'rf-article spine' }, { y: 0, w: 640, h: y }, kids);
  const col = w.el('div', {}, { x: 260, y: 0, w: 640, h: y }, [inner]);
  return { w, kids, col, part: partition(asHTML(col), H, w.probe, reading) };
}

describe('prose planes', () => {
  it('makes a prose plane of each paragraph, list, quote, figure and code block, in order', () => {
    const { part, kids } = article([
      ['p', 120],
      ['ul', 160, {}, [createWorld().el('li', {}, { y: 0, w: 640, h: 160 }, ['a'])]],
      ['blockquote', 90],
      ['figure', 300, {}, [createWorld().el('img', {}, { w: 640, h: 300 })]],
      ['pre', 200],
      ['p', 100],
    ]);
    expect(part.planes.map((p) => p.kind)).toEqual(['prose', 'prose', 'prose', 'prose', 'prose', 'prose']);
    expect(part.planes.map((p) => p.el)).toEqual(kids.map((k) => k as unknown as HTMLElement));
  });

  it('keeps the section heading a station and a sub-heading a heading plane, never merged into prose', () => {
    const { part } = article([
      ['p', 200],
      ['h2', 40, { class: 'spine-station t-label' }],
      ['p', 200],
      ['h3', 30, { class: 't-heading' }],
      ['p', 200],
    ]);
    expect(part.planes.map((p) => p.kind)).toEqual(['prose', 'station', 'prose', 'heading', 'prose']);
  });

  it('makes one plane of a wrapper of short paragraphs that fits PLANE_MAX_H, and does not look inside it', () => {
    const w = createWorld();
    const paras = [0, 1, 2, 3].map((i) => w.el('p', {}, { y: i * 80, w: 640, h: 70 }, ['x']));
    const group = w.el('div', {}, { y: 0, w: 640, h: PLANE_MAX_H * H }, paras);
    const col = w.el('div', {}, { x: 260, y: 0, w: 640, h: 480 }, [group]);
    const part = partition(asHTML(col), H, w.probe, reading);
    expect(part.planes).toHaveLength(1);
    expect(part.planes[0]?.kind).toBe('prose');
    expect(part.planes[0]?.el).toBe(group as unknown as HTMLElement);
  });

  it('caps a group: a wrapper taller than PLANE_MAX_H is descended and its paragraphs are planes', () => {
    const w = createWorld();
    const paras = [0, 1, 2, 3, 4, 5].map((i) => w.el('p', {}, { y: i * 100, w: 640, h: 90 }, ['x']));
    const group = w.el('div', {}, { y: 0, w: 640, h: PLANE_MAX_H * H + 120 }, paras);
    const col = w.el('div', {}, { x: 260, y: 0, w: 640, h: 600 }, [group]);
    const part = partition(asHTML(col), H, w.probe, reading);
    expect(part.planes).toHaveLength(6);
    expect(part.planes.every((p) => p.kind === 'prose')).toBe(true);
  });

  it('keeps a figure, a code block and a table whole up to a viewport, even past PLANE_MAX_H', () => {
    const tall = PLANE_MAX_H * H + 100;
    expect(tall).toBeLessThanOrEqual(PROSE_ATOM_MAX_H * H);
    const w = createWorld();
    const inner = (n: number) => [0, 1, 2].map((i) => w.el('span', {}, { y: i * 10, w: 640, h: 10 }, [`l${n}${i}`]));
    const { part, kids } = article([
      ['pre', tall, {}, [w.el('code', {}, { w: 640, h: tall }, inner(1))]],
      ['figure', tall, {}, [w.el('img', {}, { w: 640, h: tall })]],
      ['table', tall, {}, [w.el('tbody', {}, { w: 640, h: tall })]],
    ]);
    expect(part.planes).toHaveLength(3);
    expect(part.planes.map((p) => p.el)).toEqual(kids.map((k) => k as unknown as HTMLElement));
    expect(part.planes.every((p) => p.kind === 'prose')).toBe(true);
  });

  it('descends a code block taller than a viewport rather than posing one enormous sheet', () => {
    const w = createWorld();
    const lines = [0, 1].map((i) => w.el('code', {}, { y: i * 700, w: 640, h: 700 }, ['x']));
    const col = w.el('div', {}, { x: 260, y: 0, w: 640, h: 1400 }, [
      w.el('pre', {}, { y: 0, w: 640, h: PROSE_ATOM_MAX_H * H + 600 }, lines),
    ]);
    const part = partition(asHTML(col), H, w.probe, reading);
    expect(part.planes).toHaveLength(2);
    expect(part.paints.map((p) => p.el.tagName)).toEqual([]);
  });

  it('makes the items of a descended list prose planes of their own', () => {
    const w = createWorld();
    const items = [0, 1, 2].map((i) => w.el('li', {}, { y: i * 300, w: 640, h: 280 }, ['x']));
    const col = w.el('div', {}, { x: 260, y: 0, w: 640, h: 900 }, [w.el('ul', {}, { y: 0, w: 640, h: 900 }, items)]);
    const part = partition(asHTML(col), H, w.probe, reading);
    expect(part.planes.map((p) => p.kind)).toEqual(['prose', 'prose', 'prose']);
    expect(part.planes.map((p) => p.el.tagName)).toEqual(['LI', 'LI', 'LI']);
  });

  it('leaves a spine row a row, and a station and a title what they were', () => {
    const { part } = article([
      ['h1', 50],
      ['article', 500, { class: 'spine-item' }],
      ['div', 40, { class: 'spine-station' }],
    ]);
    expect(part.planes.map((p) => p.kind)).toEqual(['title', 'row', 'station']);
  });

  it('is the old partition when the surface is not a reading surface', () => {
    const w = createWorld();
    const p = w.el('p', {}, { y: 0, w: 640, h: 100 }, ['x']);
    const col = w.el('div', {}, { x: 260, y: 0, w: 640, h: 100 }, [p]);
    expect(partition(asHTML(col), H, w.probe).planes.map((c) => c.kind)).toEqual(['row']);
    expect(partition(asHTML(col), H, w.probe, { reading: false }).planes.map((c) => c.kind)).toEqual(['row']);
  });

  it('proseKind: prose tags, list items, wrappers of prose only, anything else a row', () => {
    const w = createWorld();
    const kind = (tag: string, kids: FakeElement[] = []) => proseKind(asHTML(w.el(tag, {}, { w: 10, h: 10 }, kids)));
    for (const tag of ['p', 'ul', 'ol', 'dl', 'blockquote', 'pre', 'figure', 'table', 'details', 'li']) {
      expect(kind(tag), tag).toBe('prose');
    }
    expect(kind('div', [w.el('p'), w.el('ul')])).toBe('prose');
    expect(kind('div', [w.el('p'), w.el('span')])).toBe('row');
    expect(kind('div')).toBe('row');
    expect(kind('section', [w.el('h3')])).toBe('row');
  });
});

describe('the plane set reads the surface kind from the page', () => {
  const vp: Viewport = { w: 1280, h: H, dpr: 1, scrollY: 0, coarse: false, rtl: false, phone: false };

  function measured(marker: string | null) {
    const w = createWorld();
    const { column, main } = w.shell();
    const attrs: Record<string, string> = { class: 'rf-article spine' };
    if (marker) attrs['data-flyover-surface'] = marker;
    const paras = [0, 1, 2, 3].map((i) => w.el('p', {}, { y: i * 200, w: 640, h: 180 }, ['x']));
    const body = w.el('div', attrs, { y: 0, w: 640, h: 800 }, paras);
    column.append(body);
    void main;
    const set = createPlaneSet({
      win: w.win,
      doc: w.doc as unknown as Document,
      saver: new StyleSaver(),
      probe: w.probe,
      column: () => asHTML(column),
      bandSource: () => undefined,
      onError: (e) => {
        throw e;
      },
    });
    set.measure(vp);
    return set.planes.map((p) => p.kind);
  }

  it('gives prose planes on a reading surface and rows anywhere else', () => {
    expect(measured('reading')).toEqual(['prose', 'prose', 'prose', 'prose']);
    expect(measured('feed')).toEqual(['row', 'row', 'row', 'row']);
    expect(measured(null)).toEqual(['row', 'row', 'row', 'row']);
  });
});

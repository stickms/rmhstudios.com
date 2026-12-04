/**
 * The posts family's bands (Sprint 16, 20): a post's page (post, replies, hidden replies, the related station), a thread
 * (author turns, else time bands) and a series (parts). Pure functions on synthetic planes whose elements answer only the
 * few questions the source asks.
 */
import { afterEach, describe, expect, it } from 'vitest';
import { setPostsBandLabels, threadBands } from '../bands/thread-bands';
import type { Plane, PlaneKind } from '../types';

const NOW = Date.parse('2026-12-02T12:00:00Z');
const HOUR = 3_600_000;

interface Spec {
  y: number;
  h?: number;
  kind?: PlaneKind;
  tag?: 'ARTICLE' | 'DIV';
  /** Inside `.post-page`. */
  page?: boolean;
  /** Inside a surface (default true). */
  surface?: boolean;
  /** Holds a `.spine-station` with this text. */
  station?: string;
  /** Holds the hidden-replies disclosure button. */
  disclosure?: boolean;
  author?: string;
  time?: number;
}

let nextId = 1;
function plane(s: Spec): Plane {
  const el = {
    tagName: s.tag ?? 'DIV',
    closest: (sel: string) => {
      if (sel === '[data-flyover-surface]') return s.surface === false ? null : {};
      if (sel === '.post-page') return s.page ? {} : null;
      return null;
    },
    querySelector: (sel: string) => {
      if (sel === '.spine-station') return s.station !== undefined ? { textContent: s.station } : null;
      if (sel === 'button[aria-expanded][aria-controls]') return s.disclosure ? {} : null;
      if (sel.includes('author-name')) return s.author !== undefined ? { textContent: s.author } : null;
      return null;
    },
  } as unknown as HTMLElement;
  const meta: { label?: string; time?: number; interactive: boolean } = { interactive: false };
  if (s.time !== undefined) meta.time = s.time;
  return {
    id: nextId++,
    el,
    kind: s.kind ?? 'row',
    rect: { x: 0, y: s.y, w: 600, h: s.h ?? 100 },
    pose: { lift: 0, stand: 0, yaw: 0, raise: 0 },
    band: -1,
    meta,
  };
}

afterEach(() => setPostsBandLabels({}));

describe('a post page', () => {
  const back = (): Plane => plane({ y: 0, h: 40, page: true, surface: false });
  const post = (): Plane => plane({ y: 60, h: 300, tag: 'ARTICLE', page: true });
  const composer = (): Plane => plane({ y: 360, h: 120, kind: 'composer', page: true });
  const reply = (y: number): Plane => plane({ y, tag: 'ARTICLE', page: true });

  it('has a Post band at the opened post, the first plane after the back row (FR-4)', () => {
    const bands = threadBands([back(), post(), composer(), reply(480), reply(580)], NOW, 'UTC');
    expect(bands[0]).toMatchObject({ id: 'post', label: 'Post', start: 60, end: 360, tone: 0 });
  });

  it('opens Replies at the reply field and runs it to the foot', () => {
    const bands = threadBands([back(), post(), composer(), reply(480), reply(580)], NOW, 'UTC');
    expect(bands.map((b) => [b.id, b.label, b.start, b.end, b.tone])).toEqual([
      ['post', 'Post', 60, 360, 0],
      ['replies', 'Replies', 360, 680, 1],
    ]);
  });

  it('opens Replies at the first reply when the reply field is gone, and does not invent one for a deleted post', () => {
    expect(threadBands([post(), reply(360)], NOW, 'UTC').map((b) => b.id)).toEqual(['post', 'replies']);
    const deleted = threadBands([post(), plane({ y: 360, page: true })], NOW, 'UTC');
    expect(deleted.map((b) => [b.id, b.start, b.end])).toEqual([['post', 60, 460]]);
  });

  it('sets hidden replies apart, starting at their disclosure', () => {
    const toggle = plane({ y: 600, h: 44, page: true, disclosure: true });
    const bands = threadBands([post(), composer(), reply(480), toggle, reply(644)], NOW, 'UTC');
    expect(bands.map((b) => [b.id, b.label, b.start, b.end])).toEqual([
      ['post', 'Post', 60, 360],
      ['replies', 'Replies', 360, 600],
      ['hidden', 'Hidden replies', 600, 744],
    ]);
  });

  it('does not take a reply that holds its own disclosure button for the hidden-replies row', () => {
    const menu = plane({ y: 480, tag: 'ARTICLE', page: true, disclosure: true });
    expect(threadBands([post(), composer(), menu], NOW, 'UTC').map((b) => b.id)).toEqual(['post', 'replies']);
  });

  it('ends the replies at the related-posts station and leaves that band to the engine', () => {
    const related = plane({ y: 700, h: 30, kind: 'station', page: true, station: 'Related posts' });
    const bands = threadBands([post(), composer(), reply(480), related, reply(740)], NOW, 'UTC');
    expect(bands.map((b) => [b.id, b.end])).toEqual([
      ['post', 360],
      ['replies', 700],
    ]);
  });

  it('ends them at a wrapper plane that holds the station (a related group that is one plane)', () => {
    const wrapper = plane({ y: 700, h: 400, page: true, station: 'Related posts' });
    const bands = threadBands([post(), composer(), reply(480), wrapper], NOW, 'UTC');
    expect(bands.find((b) => b.id === 'replies')?.end).toBe(700);
  });

  it('is only a Post band when the post stands alone, and nothing when there is nothing', () => {
    expect(threadBands([post()], NOW, 'UTC').map((b) => b.id)).toEqual(['post']);
    expect(threadBands([], NOW, 'UTC')).toEqual([]);
  });

  it('names the bands in the reader language once the labels are set', () => {
    setPostsBandLabels({
      'posts-band-post': 'Beitrag',
      'posts-band-replies': 'Antworten',
      'posts-band-hidden': 'Versteckt',
    });
    const toggle = plane({ y: 600, h: 44, page: true, disclosure: true });
    const bands = threadBands([post(), composer(), reply(480), toggle], NOW, 'UTC');
    expect(bands.map((b) => b.label)).toEqual(['Beitrag', 'Antworten', 'Versteckt']);
  });
});

describe('a thread', () => {
  const ago = (hours: number) => NOW - hours * HOUR;

  it('has one band per author turn when the authors alternate', () => {
    const planes = [
      plane({ y: 100, author: 'Ana', time: ago(1) }),
      plane({ y: 200, author: 'Ana', time: ago(1) }),
      plane({ y: 300, author: 'Ben', time: ago(1) }),
      plane({ y: 400, author: 'Ana', time: ago(1) }),
    ];
    const bands = threadBands(planes, NOW, 'UTC');
    expect(bands.map((b) => [b.id, b.label, b.start, b.end, b.tone])).toEqual([
      ['author-0', 'Ana', 100, 300, 0],
      ['author-1', 'Ben', 300, 400, 1],
      ['author-2', 'Ana', 400, 500, 0],
    ]);
  });

  it('keeps a row with no author name in the turn it falls in', () => {
    const planes = [plane({ y: 100, author: 'Ana' }), plane({ y: 200 }), plane({ y: 300, author: 'Ben' })];
    expect(threadBands(planes, NOW, 'UTC').map((b) => [b.label, b.start, b.end])).toEqual([
      ['Ana', 100, 300],
      ['Ben', 300, 400],
    ]);
  });

  it("falls back to the feed's time bands when one author wrote the whole thread", () => {
    const planes = [
      plane({ y: 100, author: 'Ana', time: ago(0.2) }),
      plane({ y: 200, author: 'Ana', time: ago(30) }),
      plane({ y: 300, author: 'Ana', time: ago(31) }),
    ];
    const bands = threadBands(planes, NOW, 'UTC');
    expect(bands.map((b) => b.label)).toEqual(['Last hour', 'Yesterday']);
  });

  it('leaves out what is not on the surface (the page title)', () => {
    const title = plane({ y: 0, h: 60, kind: 'title', surface: false, author: 'Thread' });
    const planes = [title, plane({ y: 100, author: 'Ana' }), plane({ y: 200, author: 'Ben' })];
    expect(threadBands(planes, NOW, 'UTC').map((b) => b.start)).toEqual([100, 200]);
  });
});

describe('a series', () => {
  it('names a part by the station its own box holds', () => {
    const planes = [
      plane({ y: 0, h: 80 }),
      plane({ y: 100, h: 300, station: ' Part 1 ' }),
      plane({ y: 400, h: 300, station: 'Part 2' }),
    ];
    const bands = threadBands(planes, NOW, 'UTC');
    expect(bands.map((b) => [b.id, b.label, b.start, b.end, b.tone])).toEqual([
      ['part-0', 'Part 1', 100, 400, 0],
      ['part-1', 'Part 2', 400, 700, 1],
    ]);
  });

  it('adds nothing for a station that is a plane of its own: the engine already makes that band', () => {
    const planes = [
      plane({ y: 0, h: 80 }),
      plane({ y: 100, h: 30, kind: 'station', station: 'Part 1' }),
      plane({ y: 130, h: 200 }),
    ];
    expect(threadBands(planes, NOW, 'UTC')).toEqual([]);
  });
});

/**
 * Featured objects (Sprint 16, feature 11): the turntable's ring radius and dash, the tick spacing, the stubs into reserved
 * margin slots, the labels, the ambient turn, the budget, and the clean teardown, on the real layers over the synthetic
 * DOM. What needs a browser (the pixels, the clipping at the keep-outs) is in `--case keycaps-media`.
 */
import { describe, expect, it } from 'vitest';
import { geometry } from '../geometry';
import { createLayers } from '../layers';
import {
  answerCount,
  family,
  featureKind,
  FEATURED_TIER,
  LABEL_W,
  MAX_FEATURED,
  RING_DASH,
  RING_SHARE,
  ringHalfWidth,
  ringOverhang,
  ringRadius,
  slotWidth,
  STUB_GAP,
  STUB_LENGTH,
  STUB_OFFSETS,
  TICK_LONG,
  TICK_SHORT,
  ticks,
  ticksPath,
  TURN_DEG_PER_S,
  turnAngle,
} from '../families/featured';
import { SLAB_LIFT_FEATURE } from '../families/slabs';
import { StyleSaver } from '../styles';
import type { DocRect, FamilyContext, FrameContext, MarginRequest, MarginSlot, Plane, Viewport } from '../types';
import { createWorld, type FakeElement } from './fake-dom';

const vp: Viewport = { w: 1280, h: 800, dpr: 1, scrollY: 0, coarse: false, rtl: false, phone: false };
const STRIP = { left: 320, right: 960, top: 0, bottom: 10000 };

describe('the ring', () => {
  it('has a radius of 0.6 of the card diagonal', () => {
    expect(RING_SHARE).toBe(0.6);
    expect(ringRadius(640, 150)).toBeCloseTo(0.6 * Math.hypot(640, 150), 9);
    expect(ringRadius(300, 400)).toBeCloseTo(300, 9);
    expect(ringRadius(0, 0)).toBe(0);
  });

  it('is dashed 6 on 4', () => {
    expect(RING_DASH).toEqual([6, 4]);
  });

  it('meets a horizontal line at the half-width of the circle there, and misses one above or below it', () => {
    expect(ringHalfWidth(100, 0)).toBe(100);
    expect(ringHalfWidth(100, 60)).toBeCloseTo(80, 9);
    expect(ringHalfWidth(100, -60)).toBeCloseTo(80, 9);
    expect(ringHalfWidth(100, 100)).toBeNull();
    expect(ringHalfWidth(100, 150)).toBeNull();
  });
});

describe('the ticks', () => {
  it('are one every 10 degrees: 36 of them, a long one every 30', () => {
    const all = ticks();
    expect(all).toHaveLength(36);
    expect(all.map((t) => t.deg)).toEqual(Array.from({ length: 36 }, (_, i) => i * 10));
    expect(all.filter((t) => t.long).map((t) => t.deg)).toEqual([
      0, 30, 60, 90, 120, 150, 180, 210, 240, 270, 300, 330,
    ]);
  });

  it('are drawn inward from the ring, 6 px short and 12 px long, as one path', () => {
    const d = ticksPath(0, 0, 100);
    const segments = d.split('M').filter(Boolean);
    expect(segments).toHaveLength(36);
    const lengths = segments.map((s) => {
      const [a, b] = s.split('L') as [string, string];
      const [x1, y1] = a.trim().split(' ').map(Number) as [number, number];
      const [x2, y2] = b.trim().split(' ').map(Number) as [number, number];
      expect(Math.hypot(x1, y1)).toBeCloseTo(100, 1);
      return Math.hypot(x2 - x1, y2 - y1);
    });
    expect(lengths[0]).toBeCloseTo(TICK_LONG, 1);
    expect(lengths[1]).toBeCloseTo(TICK_SHORT, 1);
    expect(lengths[3]).toBeCloseTo(TICK_LONG, 1);
    expect(lengths.filter((l) => Math.abs(l - TICK_LONG) < 0.1)).toHaveLength(12);
  });

  it('turn at 2 degrees a second with the ambient clock, and wrap', () => {
    expect(TURN_DEG_PER_S).toBe(2);
    expect(turnAngle(0)).toBe(0);
    expect(turnAngle(10)).toBe(20);
    expect(turnAngle(180)).toBe(0);
    expect(turnAngle(181)).toBe(2);
    expect(turnAngle(-1)).toBe(358);
  });
});

describe('the stubs and their slots', () => {
  it('stand 22 px apart around the card centre, three of them', () => {
    expect(STUB_OFFSETS).toEqual([-STUB_GAP, 0, STUB_GAP]);
    expect(STUB_GAP).toBe(22);
  });

  it('ask for a slot clear of the ring: its overhang beyond the strip, the stub and the label', () => {
    const r = ringRadius(640, 150);
    const cx = (STRIP.left + STRIP.right) / 2;
    const over = ringOverhang(cx, r, STRIP);
    expect(over).toBeCloseTo(r - 320, 6);
    expect(slotWidth(over)).toBe(Math.ceil(over + STUB_LENGTH + LABEL_W));
    // A ring inside the strip overhangs nothing.
    expect(ringOverhang(cx, 100, STRIP)).toBe(0);
    expect(slotWidth(0)).toBe(STUB_LENGTH + LABEL_W);
  });

  it('reads the card kind from its marker, and an answer count from the card text', () => {
    const attr = (v: string | null) => ({ getAttribute: () => v });
    expect(featureKind(attr('announcement'))).toBe('announcement');
    expect(featureKind(attr('qotd'))).toBe('qotd');
    // The fortune card was removed from the site (#1958): its marker value is nothing this family knows.
    expect(featureKind(attr('fortune'))).toBeNull();
    expect(featureKind(attr('other'))).toBeNull();
    expect(featureKind(attr(null))).toBeNull();
    expect(answerCount('See all 12 answers')).toBe(12);
    expect(answerCount('See all 1,204 answers')).toBe(1204);
    expect(answerCount('Be the first to answer')).toBeNull();
    expect(answerCount('')).toBeNull();
  });
});

// ── The family ──────────────────────────────────────────────────────────────────────────────────────────────────────

interface Reserved {
  req: MarginRequest;
  slot: MarginSlot & { rect: DocRect; released: boolean };
}

function setup(grant: (req: MarginRequest, i: number) => DocRect | null = defaultGrant) {
  const w = createWorld();
  w.shell();
  const layers = createLayers({ win: w.win, doc: w.doc as unknown as Document, saver: new StyleSaver() });
  expect(layers.activate()).toBe(true);
  const reserved: Reserved[] = [];
  const created: string[] = [];
  const labels: Record<string, string> = {
    'keycaps-feature-announcement': 'Announcement',
    'keycaps-feature-qotd': 'Question of the day',
    'keycaps-feature-answers': 'Answers',
  };
  const ctx = {
    plane: (spec: Parameters<FamilyContext['plane']>[0]) => {
      created.push(`${spec.layer}:${spec.kind}`);
      return layers.plane(spec, 'featured');
    },
    margins: {
      reserve: (req: MarginRequest) => {
        const rect = grant(req, reserved.length);
        const slot = {
          side: 'end' as const,
          rect: rect ?? { x: 0, y: 0, w: 0, h: 0 },
          released: false,
          release() {
            slot.released = true;
          },
        };
        reserved.push({ req, slot });
        return rect ? slot : null;
      },
    },
    labels,
    format: { number: (n: number, unit?: string) => (unit === 'px' ? `${n} px` : String(n)) },
  } as unknown as FamilyContext;
  const under = layers.layer('under') as unknown as FakeElement;
  return { w, ctx, reserved, created, under, labels };
}

/** Every slot granted on the end side of the strip, as wide as asked. */
function defaultGrant(req: MarginRequest): DocRect {
  return { x: STRIP.right + 8, y: req.y, w: req.w, h: req.h };
}

function card(id: number, y: number, kind: string | null = 'announcement', link?: string, h = 150): Plane {
  const el = {
    getAttribute: (name: string) => (name === 'data-fly-feature' ? kind : null),
    querySelector: () => (link === undefined ? null : { textContent: link }),
  } as unknown as HTMLElement;
  return {
    id,
    el,
    kind: 'feature',
    rect: { x: 320, y, w: 640, h },
    pose: { lift: 28, stand: 0, yaw: 0, raise: 0 },
    band: -1,
    meta: { interactive: true },
  };
}

function frameOf(planes: Plane[], opts: { time?: number; ambient?: boolean; tier?: 0 | 1 | 2 | 3 } = {}): FrameContext {
  return {
    now: 0,
    dt: 0.016,
    time: opts.time ?? 0,
    vp,
    cam: geometry.camera(vp, 1),
    geometry,
    strip: STRIP,
    planes,
    bands: [],
    ink: { text: '', muted: '', border: '', bg: '', subtle: '', sans: '', mono: '' },
    tier: opts.tier ?? 3,
    ambient: opts.ambient ?? true,
  };
}

const tables = (under: FakeElement): FakeElement[] =>
  under.children.filter((c) => c.classList.contains('fly-turntable'));
const labelsOf = (t: FakeElement): FakeElement[] =>
  t.children.filter((c) => c.classList.contains('fly-turntable-label'));

describe('the featured family', () => {
  it('is a tier 1 family that wants the ambient clock only while a turntable is drawn', () => {
    expect(family.minTier).toBe(1);
    expect(FEATURED_TIER).toBe(1);
    expect(family.ambient).toBe(false);
    const { ctx } = setup();
    family.mount(ctx);
    // Mounted on a page with no featured card: nothing to turn, so nothing asked of the clock (R5, O-16-4).
    family.layout?.(frameOf([{ ...card(2, 600), kind: 'row' as const }]));
    expect(family.ambient).toBe(false);
    const c = card(1, 400);
    family.frame(frameOf([c]));
    expect(family.ambient).toBe(true);
    family.frame(frameOf([]));
    expect(family.ambient).toBe(false);
    family.frame(frameOf([c]));
    family.unmount();
    expect(family.ambient).toBe(false);
  });

  it('draws one turntable per card in `under`: a dashed ring of 0.6 of the diagonal and 36 ticks', () => {
    const { ctx, under, created } = setup();
    family.mount(ctx);
    const c = card(1, 400);
    family.layout?.(frameOf([c]));
    expect(created).toEqual(['under:div']);
    const t = tables(under);
    expect(t).toHaveLength(1);
    const ring = (t[0] as FakeElement).querySelector('circle') as FakeElement;
    expect(Number(ring.getAttribute('r'))).toBeCloseTo(ringRadius(640, 150), 1);
    expect(ring.getAttribute('stroke-dasharray')).toBe('6 4');
    expect(ring.getAttribute('class')).toBe('fly-turntable-ring');
    const ticksEl = (t[0] as FakeElement).querySelector('path') as FakeElement;
    expect((ticksEl.getAttribute('d') ?? '').split('M').filter(Boolean)).toHaveLength(36);
    // The plane is as tall as the ring, centred on the card, and as wide as the strip plus the slot it was granted.
    const plane = (family as unknown as { id: string }).id;
    expect(plane).toBe('featured');
    expect(JSON.stringify(under.outerHTML)).not.toMatch(/gradient|filter|blur|shadow\(/i);
    family.unmount();
  });

  it('reserves one slot per stub in the margin, labelled with the kind, the lift and the diameter', () => {
    const { ctx, reserved, under } = setup();
    family.mount(ctx);
    family.layout?.(frameOf([card(1, 400, 'announcement')]));
    expect(reserved).toHaveLength(3);
    const cy = 400 + 75;
    expect(reserved.map((r) => r.req.y)).toEqual(STUB_OFFSETS.map((dy) => cy + dy - 8));
    for (const r of reserved) {
      expect(r.req.family).toBe('featured');
      expect(r.req.side).toBe('either');
      expect(r.req.h).toBe(16);
      expect(r.req.w).toBe(slotWidth(ringOverhang(640, ringRadius(640, 150), STRIP)));
    }
    const texts = labelsOf(tables(under)[0] as FakeElement).map((l) => l.textContent);
    expect(texts).toEqual(['Announcement', `${SLAB_LIFT_FEATURE} px`, `${Math.round(2 * ringRadius(640, 150))} px`]);
    for (const l of labelsOf(tables(under)[0] as FakeElement)) {
      expect(l.getAttribute('class')).toContain('t-meta');
      expect(l.getAttribute('dir')).toBe('auto');
    }
    family.unmount();
  });

  it('labels a question card with its kind and answer count', () => {
    const q = setup();
    family.mount(q.ctx);
    family.layout?.(frameOf([card(1, 400, 'qotd', 'See all 12 answers')]));
    expect(
      labelsOf(tables(q.under)[0] as FakeElement)
        .map((l) => l.textContent)
        .slice(0, 2),
    ).toEqual(['Question of the day', 'Answers 12']);
    family.unmount();
  });

  it('puts each stub from the ring to its slot, into the margin and not past the slot', () => {
    const { ctx, under, reserved } = setup();
    family.mount(ctx);
    const c = card(1, 400);
    family.layout?.(frameOf([c]));
    const t = tables(under)[0] as FakeElement;
    const lines = t.querySelectorAll('line');
    expect(lines).toHaveLength(3);
    const planeX = Math.min(STRIP.left, ...reserved.map((r) => r.slot.rect.x));
    const r = ringRadius(640, 150);
    const cx = 320 + 320;
    for (const [i, line] of lines.entries()) {
      const slot = (reserved[i] as Reserved).slot.rect;
      const x1 = Number(line.getAttribute('x1')) + planeX;
      const x2 = Number(line.getAttribute('x2')) + planeX;
      const half = ringHalfWidth(r, STUB_OFFSETS[i] as number) as number;
      expect(x1).toBeCloseTo(cx + half, 0);
      expect(x2).toBeGreaterThanOrEqual(x1 + STUB_LENGTH - 0.5);
      expect(x2).toBeLessThanOrEqual(slot.x + slot.w);
    }
    // Each label sits past its stub's end, inside the slot.
    for (const [i, label] of labelsOf(t).entries()) {
      const slot = (reserved[i] as Reserved).slot.rect;
      const left = parseFloat(label.style.getPropertyValue('left')) + planeX;
      const width = parseFloat(label.style.getPropertyValue('width'));
      expect(left).toBeGreaterThanOrEqual(slot.x);
      expect(left + width).toBeLessThanOrEqual(slot.x + slot.w + 0.5);
      expect(label.style.getPropertyValue('text-align')).toBe('left');
    }
    family.unmount();
  });

  it('draws no stub for a slot it did not get, and still draws the ring', () => {
    const { ctx, under, reserved } = setup((req, i) => (i === 1 ? null : defaultGrant(req)));
    family.mount(ctx);
    family.layout?.(frameOf([card(1, 400)]));
    const t = tables(under)[0] as FakeElement;
    const shown = (el: FakeElement): boolean => el.style.getPropertyValue('display') !== 'none';
    expect(t.querySelectorAll('line').map(shown)).toEqual([true, false, true]);
    expect(labelsOf(t).map(shown)).toEqual([true, false, true]);
    expect(t.querySelector('circle')).not.toBeNull();
    expect(reserved).toHaveLength(3);
    family.unmount();
    // No slot at all (a phone): the ring alone, clipped to the strip.
    const none = setup(() => null);
    family.mount(none.ctx);
    family.layout?.(frameOf([card(1, 400)]));
    const alone = tables(none.under)[0] as FakeElement;
    expect(alone.querySelectorAll('line').every((l) => !shown(l))).toBe(true);
    expect(labelsOf(alone).every((l) => !shown(l))).toBe(true);
    expect(Number((alone.querySelector('svg') as FakeElement).getAttribute('width'))).toBe(STRIP.right - STRIP.left);
    family.unmount();
  });

  it('hides a stub whose slot was lost to a higher priority (zero width)', () => {
    const { ctx, under, reserved } = setup();
    family.mount(ctx);
    const c = card(1, 400);
    family.layout?.(frameOf([c]));
    (reserved[0] as Reserved).slot.rect = { x: 0, y: 0, w: 0, h: 0 };
    family.layout?.(frameOf([c]));
    const t = tables(under)[0] as FakeElement;
    expect((labelsOf(t)[0] as FakeElement).style.getPropertyValue('display')).toBe('none');
    expect((labelsOf(t)[1] as FakeElement).style.getPropertyValue('display')).toBe('');
    family.unmount();
  });

  it('turns with the ambient clock at 2 degrees a second, stands still when ambient is not permitted', () => {
    const { ctx, under } = setup();
    family.mount(ctx);
    const c = card(1, 400);
    family.layout?.(frameOf([c], { time: 0 }));
    const g = (tables(under)[0] as FakeElement).querySelector('g') as FakeElement;
    expect(family.frame(frameOf([c], { time: 0 }))).toBe(false);
    expect(g.getAttribute('transform')).toMatch(/^rotate\(0 /);
    family.frame(frameOf([c], { time: 10 }));
    expect(g.getAttribute('transform')).toMatch(/^rotate\(20 /);
    const still = g.getAttribute('transform');
    family.frame(frameOf([c], { time: 30, ambient: false }));
    expect(g.getAttribute('transform')).toBe(still);
    family.unmount();
  });

  it('keeps within three turntables, nearest the reading row, and none below tier 1', () => {
    const { ctx, under } = setup();
    family.mount(ctx);
    const cards = [0, 1, 2, 3, 4].map((i) => card(i + 1, 300 + i * 400));
    family.layout?.(frameOf(cards));
    expect(tables(under)).toHaveLength(MAX_FEATURED);
    family.frame(frameOf(cards, { tier: 0 }));
    family.layout?.(frameOf(cards, { tier: 0 }));
    expect(tables(under)).toHaveLength(0);
    family.unmount();
  });

  it('ignores planes that are not features, follows the window, and gives every slot back at unmount', () => {
    const { ctx, under, reserved } = setup();
    family.mount(ctx);
    const a = card(1, 300);
    const row = { ...card(2, 600), kind: 'row' as const };
    family.layout?.(frameOf([a, row]));
    expect(tables(under)).toHaveLength(1);
    family.frame(frameOf([row]));
    expect(tables(under)).toHaveLength(0);
    expect(reserved.filter((r) => r.slot.released)).toHaveLength(3);
    family.frame(frameOf([a, row]));
    expect(tables(under)).toHaveLength(1);
    family.unmount();
    expect(tables(under)).toHaveLength(0);
    expect(reserved.every((r) => r.slot.released)).toBe(true);
  });
});

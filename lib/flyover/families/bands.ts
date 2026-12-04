/**
 * The bands (Sprint 16, feature 05; REF-F19).
 *
 * Each band (a station's run, or a time band a surface derives) tints the strip's tiles alternately `--site-bg` and
 * `--site-bg-subtle` and starts with a 1px `--site-text-muted` rule across the whole sheet; a band changes at the
 * midpoint between its last row and the next band's first. This family reads `FrameContext.bands`, publishes the layout
 * for the ribbon (`ctx.share('bands', …)`: the strip's tiles take their tone and their piece of each rule from it) and
 * draws the rest of each rule, across the floor beyond the strip, as a thin SVG plane as wide as the projected sheet.
 */
import type { Band, DrawingFamily, DrawingPlane, FamilyContext, FrameContext } from '../types';
import { SEGMENTS, WINDOW_ABOVE, WINDOW_BELOW } from '../constants';
import { bandLayout, halfReach, type BandLayout } from './floor-math';
import type { BandsShare } from './ribbon';

const SVG_NS = 'http://www.w3.org/2000/svg';

interface Rule {
  plane: DrawingPlane;
  line: Element;
  reach: number;
}

const bandsKey = (bands: readonly Band[]): string =>
  bands.map((b) => `${b.id}:${b.start}:${b.end}:${b.tone}`).join('|');

export function createBands(): DrawingFamily {
  const rules = new Map<number, Rule>();
  let ctx: FamilyContext | null = null;
  let share: BandsShare = { version: 0, layout: { boundaries: [], tones: [], end: 0 } };
  let key = '';
  let seen = '';

  function publish(layout: BandLayout): void {
    share = { version: share.version + 1, layout };
    ctx?.share('bands', share);
  }

  function makeRule(c: FamilyContext, y: number, w: number, x: number): Rule {
    const plane = c.plane({ layer: 'floor', kind: 'svg', rect: { x, y: y - 1, w, h: 2 } });
    const svg = plane.el as unknown as Element;
    svg.setAttribute('class', 'fly-plane fly-band');
    const line = svg.ownerDocument.createElementNS(SVG_NS, 'line');
    line.setAttribute('class', 'fly-band-rule');
    line.setAttribute('y1', '1');
    line.setAttribute('y2', '1');
    line.setAttribute('x1', '0');
    svg.appendChild(line);
    return { plane, line, reach: 0 };
  }

  function draw(c: FamilyContext, f: FrameContext): void {
    const lo = f.vp.scrollY - WINDOW_ABOVE * f.vp.h;
    const hi = f.vp.scrollY + WINDOW_BELOW * f.vp.h;
    const live = new Set<number>();
    share.layout.boundaries.forEach((b, i) => {
      if (b < lo || b > hi) return;
      live.add(i);
      const p = f.geometry.project(f.vp.w / 2, b, 0, f.cam, f.vp);
      if (!p.visible || !(p.scale > 0)) return;
      const reach = halfReach(f.vp.w, p.scale);
      let rule = rules.get(i);
      if (!rule) {
        if (rules.size >= SEGMENTS) return;
        rule = makeRule(c, b, reach * 2, f.vp.w / 2 - reach);
        rules.set(i, rule);
        rule.reach = 0;
      }
      if (rule.reach !== reach || rule.plane.rect.y !== b - 1) {
        rule.reach = reach;
        rule.plane.setRect({ x: f.vp.w / 2 - reach, y: b - 1, w: reach * 2, h: 2 });
        rule.line.setAttribute('x2', String(reach * 2));
      }
      rule.line.setAttribute('stroke', f.ink.muted);
    });
    for (const [i, rule] of rules) {
      if (live.has(i)) continue;
      rule.plane.remove();
      rules.delete(i);
    }
  }

  return {
    id: 'bands',
    minTier: 0,
    mount(c) {
      ctx = c;
      key = '';
      seen = '';
      share = { version: 0, layout: { boundaries: [], tones: [], end: 0 } };
      c.share('bands', share);
    },
    layout() {
      seen = '';
    },
    frame(f) {
      if (!ctx) return false;
      const next = bandsKey(f.bands);
      if (next !== key) {
        key = next;
        publish(bandLayout(f.bands));
        ctx.request('layout');
        seen = '';
      }
      const state = [share.version, f.vp.scrollY, f.vp.w, f.vp.h, f.cam.progress, f.ink.muted].join('|');
      if (state === seen) return false;
      seen = state;
      draw(ctx, f);
      return false;
    },
    unmount() {
      for (const r of rules.values()) r.plane.remove();
      rules.clear();
      ctx?.share('bands', undefined);
      ctx = null;
    },
  };
}

export const family: DrawingFamily = createBands();

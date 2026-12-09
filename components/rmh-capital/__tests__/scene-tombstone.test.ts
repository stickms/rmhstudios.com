// @vitest-environment node
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { createElement } from 'react';
import { renderToString } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import {
  BLOCK,
  CAMERA,
  ENTRY_DEG,
  FACE,
  FACE_GAP,
  FACE_H,
  TILT_DEG,
  TIP_DEG,
  TYPE,
  chamferOutline,
  deg,
  dotTravel,
  faceInsets,
  faceLayout,
  fitWrapped,
  project,
  tiltFor,
  wrapLines,
} from '../scene/tombstone/tombstone-math';
import type { FaceText, Measure } from '../scene/tombstone/tombstone-math';
import { TOMBSTONE_QUERY, Tombstone } from '../scene/tombstone/Tombstone';
import { TombstoneStill, estimateMeasure } from '../scene/tombstone/TombstoneStill';

const DIR = join(__dirname, '..');
const read = (p: string) => readFileSync(join(DIR, p), 'utf8');

/** The four deals as their pages print them. */
const DEALS: Record<string, FaceText> = {
  nvidiamd: {
    title: 'AMD and Nvidia',
    amount: '$955',
    unit: 'billion',
    what: 'All-stock combination to form NvidiAMD',
    firm: 'RMH Capital',
    role: 'Lead financial advisor',
    date: 'November 13, 2026',
    scale: { position: Math.log10(955e9) / 13, from: '$1', to: '$10 trillion' },
  },
  tibet: {
    title: 'Bain Capital’s acquisition of Tibetan Buddhism',
    amount: '$35',
    unit: 'million',
    what: 'Senior Secured Enlightenment Facility',
    firm: 'RMH Capital',
    role: 'Lead left bookrunner',
    date: 'November 7, 2026',
    scale: { position: Math.log10(35e6) / 13, from: '$1', to: '$10 trillion' },
  },
  minnesota: {
    title: 'University of Minnesota',
    amount: '$225',
    unit: 'million',
    what: 'Two-year operating budget reduction',
    firm: 'RMHcKinsey',
    role: 'Strategic advisor',
    date: 'September 24, 2026',
    scale: { position: Math.log10(225e6) / 13, from: '$1', to: '$10 trillion' },
  },
  studios: {
    title: 'RMH Studios',
    amount: '$50',
    what: 'Private investment in public equity',
    firm: 'RMHCombinator',
    role: 'Lead investor',
    date: 'November 19, 2026',
    scale: { position: Math.log10(50) / 13, from: '$1', to: '$10 trillion' },
  },
};

/** A wide measure (every glyph 0.7em): the worst case a real face will not reach. */
const wide: Measure = (s, size, _w, figure) => s.length * (figure ? 0.74 : 0.7) * size;

function topFoot(layout: ReturnType<typeof faceLayout>) {
  const top = layout.runs.filter((r) => r.kind === 'title' || r.kind === 'amount' || r.kind === 'unit' || r.kind === 'what');
  return Math.max(...top.map((r) => r.y + r.size * 0.25));
}

describe('block', () => {
  it('cuts the four corners at 45 degrees', () => {
    const pts = chamferOutline(2, 3, 0.2);
    expect(pts).toHaveLength(8);
    for (let i = 0; i < 8; i++) {
      const [ax, ay] = pts[i];
      const [bx, by] = pts[(i + 1) % 8];
      const dx = Math.abs(bx - ax);
      const dy = Math.abs(by - ay);
      // Every edge is either axis-aligned or a 45 degree cut of length c.
      if (dx > 1e-9 && dy > 1e-9) {
        expect(dx).toBeCloseTo(0.2, 9);
        expect(dy).toBeCloseTo(0.2, 9);
      }
    }
    expect(Math.max(...pts.map((p) => p[0]))).toBeCloseTo(1, 9);
    expect(Math.max(...pts.map((p) => p[1]))).toBeCloseTo(1.5, 9);
  });

  it('winds counter-clockwise (a front face toward +z)', () => {
    const pts = chamferOutline(2, 2.5, 0.1);
    let area = 0;
    pts.forEach(([x, y], i) => {
      const [nx, ny] = pts[(i + 1) % pts.length];
      area += x * ny - nx * y;
    });
    expect(area).toBeGreaterThan(0);
  });

  it('never cuts past the middle', () => {
    const pts = chamferOutline(1, 1, 5);
    expect(pts.every(([x, y]) => Math.abs(x) <= 0.5 && Math.abs(y) <= 0.5)).toBe(true);
  });

  it('keeps the face inside the chamfers', () => {
    expect(FACE.w).toBeCloseTo(BLOCK.w - 2 * BLOCK.chamfer, 9);
    expect(FACE_H).toBeCloseTo((100 * FACE.h) / FACE.w, 9);
  });
});

describe('tilt', () => {
  it('turns toward the pointer by at most TILT_DEG, and tips by at most TIP_DEG', () => {
    expect(tiltFor({ x: 0, y: 0 })).toEqual({ x: -0, y: 0 });
    const right = tiltFor({ x: 1, y: 0 });
    expect(right.y).toBeCloseTo(deg(TILT_DEG), 9);
    const up = tiltFor({ x: 0, y: 1 });
    expect(up.x).toBeCloseTo(-deg(TIP_DEG), 9);
    const far = tiltFor({ x: 9, y: -9 });
    expect(far.y).toBeCloseTo(deg(TILT_DEG), 9);
    expect(far.x).toBeCloseTo(deg(TIP_DEG), 9);
    expect(TILT_DEG).toBeLessThanOrEqual(10);
  });
});

describe('the dot on the scale', () => {
  it('runs from $1 to its place as the block settles, never past it', () => {
    expect(dotTravel(1)).toBe(0);
    expect(dotTravel(0)).toBe(1);
    expect(dotTravel(-0.2)).toBe(1);
    let prev = -1;
    for (let left = 1; left >= 0; left -= 0.05) {
      const v = dotTravel(left);
      expect(v).toBeGreaterThanOrEqual(prev);
      expect(v).toBeLessThanOrEqual(1);
      prev = v;
    }
    // The entry turn starts from a real angle, so there is something to settle from.
    expect(Math.abs(ENTRY_DEG)).toBeGreaterThan(0);
  });
});

describe('wrapping', () => {
  const m = (s: string) => s.length;
  it('fills lines greedily and keeps a long word whole', () => {
    expect(wrapLines('aa bb cc', 5, m)).toEqual(['aa bb', 'cc']);
    expect(wrapLines('abcdefgh ij', 5, m)).toEqual(['abcdefgh', 'ij']);
    expect(wrapLines('  ', 5, m)).toEqual([]);
  });

  it('fits the largest size that keeps to the line count', () => {
    const fit = fitWrapped('one two three four', 40, (s, size) => s.length * size * 0.5, { max: 8, min: 3, lines: 2 });
    expect(fit.lines.length).toBeLessThanOrEqual(2);
    expect(fit.lines.every((l) => l.length * fit.size * 0.5 <= 40)).toBe(true);
    const bigger = Math.round((fit.size + 0.2) * 100) / 100;
    if (bigger <= 8) {
      const at = wrapLines('one two three four', 40, (s) => s.length * bigger * 0.5);
      expect(at.length > 2 || at.some((l) => l.length * bigger * 0.5 > 40)).toBe(true);
    }
  });
});

describe('face layout', () => {
  for (const [id, text] of Object.entries(DEALS)) {
    for (const [name, measure] of [
      ['estimate', estimateMeasure],
      ['wide', wide],
    ] as const) {
      it(`${id} (${name} measure): no run passes the padding, and the top clears the foot`, () => {
        const layout = faceLayout(text, measure);
        const inner = 100 - TYPE.pad;
        for (const r of layout.runs) {
          const w = measure(r.text, r.size, r.weight, r.wide);
          const x0 = r.alignEnd ? r.x - w : r.x;
          expect(x0).toBeGreaterThanOrEqual(TYPE.pad - 1e-6);
          expect(x0 + w).toBeLessThanOrEqual(inner + 0.05);
          expect(r.y).toBeLessThanOrEqual(FACE_H - TYPE.pad + 1e-6);
          expect(r.y - r.size).toBeGreaterThanOrEqual(TYPE.pad);
        }
        expect(topFoot(layout) + FACE_GAP).toBeLessThanOrEqual(layout.rule.y + 1e-6);
        expect(layout.shrink).toBeGreaterThan(0.59);
      });
    }

    it(`${id}: says exactly the page's strings`, () => {
      const layout = faceLayout(text, estimateMeasure);
      const said = layout.runs.map((r) => r.text);
      const joined = (kind: string) =>
        layout.runs
          .filter((r) => r.kind === kind)
          .map((r) => r.text)
          .join(' ');
      expect(joined('title')).toBe(text.title);
      expect(joined('amount')).toBe(text.amount);
      if (text.what) expect(joined('what')).toBe(text.what);
      expect(said).toContain(text.role);
      expect(said).toContain(text.date);
      if (text.firm) expect(said).toContain(text.firm);
      if (text.unit) expect(said).toContain(text.unit);
    });
  }

  it('sets the amount and its unit at the figure token, in the four site weights', () => {
    const l = faceLayout(DEALS.nvidiamd, estimateMeasure);
    for (const kind of ['amount', 'unit']) expect(l.runs.find((r) => r.kind === kind)?.wide).toBe(true);
    expect(l.runs.find((r) => r.kind === 'amount')?.weight).toBe(560);
    for (const r of l.runs) expect([400, 500, 560, 600]).toContain(r.weight);
    const css = read('styles/scene-tombstone.css');
    expect(css).toMatch(/\.rc-tomb-n \{[^}]*font-stretch: var\(--rc-wdth-figure\)/);
    expect(css).toMatch(/\.rc-tomb-n \{[^}]*font-variant-numeric: lining-nums proportional-nums/);
    expect(css).not.toMatch(/tabular-nums|font-weight: (430|650)/);
  });

  it('puts the dot at the deal place on the scale', () => {
    const l = faceLayout(DEALS.nvidiamd, estimateMeasure);
    const s = l.scale;
    expect(s).toBeDefined();
    if (!s) return;
    expect(s.ticks).toHaveLength(14);
    expect(s.dot).toBeCloseTo(s.x0 + (s.x1 - s.x0) * (Math.log10(955e9) / 13), 6);
    // Above the foot's lines: the strip sits under the date.
    const date = l.runs.find((r) => r.kind === 'date');
    expect(date && date.y < s.y).toBe(true);
  });

  it('shrinks the top group for a long title and a long description instead of running into the foot', () => {
    const long: FaceText = {
      ...DEALS.tibet,
      title: 'The Regents of the University of Minnesota and the Minnesota State Legislature',
      what: 'A senior secured enlightenment facility with a delayed draw tranche and an accordion feature',
    };
    const l = faceLayout(long, wide);
    expect(l.shrink).toBeLessThan(1);
    expect(topFoot(l) + FACE_GAP).toBeLessThanOrEqual(l.rule.y + 1e-6);
  });

  it('leaves a short face at full size', () => {
    expect(faceLayout(DEALS.studios, estimateMeasure).shrink).toBe(1);
  });
});

describe('framing', () => {
  it('projects the camera target to the middle of the host', () => {
    const p = project([...CAMERA.target] as [number, number, number]);
    expect(p.x).toBeCloseTo(0.5, 6);
    expect(p.y).toBeCloseTo(0.5, 6);
  });

  it('puts the face inside the host with room for the floor shadow', () => {
    const i = faceInsets();
    for (const v of [i.left, i.top, i.right, i.bottom]) {
      expect(v).toBeGreaterThan(3);
      expect(v).toBeLessThan(40);
    }
    // Centred, give or take perspective (the left edge is read at the top corner, the right at the bottom one).
    expect(Math.abs(i.left - i.right)).toBeLessThan(3);
    expect(i.bottom).toBeGreaterThan(5);
  });
});

describe('wrapper and still', () => {
  it('renders the flat card on the server, with the strings in the DOM and no canvas', () => {
    const t = DEALS.nvidiamd;
    const html = renderToString(createElement(Tombstone, { ...t, iso: '2026-11-13', tone: 'deep' }));
    expect(html).toContain('data-rc-scene="tombstone"');
    expect(html).toContain('rc-tomb-still');
    expect(html).toContain('data-tone="deep"');
    expect(html).toContain('<time dateTime="2026-11-13">November 13, 2026</time>');
    for (const s of [t.title, t.amount, t.unit, t.what, t.firm, t.role]) expect(html).toContain(String(s));
    expect(html).not.toContain('<canvas');
    // Unarmed on the server: the dot already stands at its place without JS.
    expect(html).not.toContain('data-rc-armed');
  });

  it('hides a decorative card from assistive tech', () => {
    const html = renderToString(createElement(TombstoneStill, { ...DEALS.studios, decorative: true }));
    expect(html).toMatch(/class="rc-tomb-still"[^>]*aria-hidden="true"/);
  });

  it('keeps the CSS flat-card rule in step with the wrapper query', () => {
    const css = read('styles/scene-tombstone.css');
    expect(css).toContain(`@media not (${TOMBSTONE_QUERY})`);
    expect(TOMBSTONE_QUERY).toContain('(pointer: fine)');
  });
});

describe('source rules', () => {
  const files = ['scene/tombstone/Tombstone.tsx', 'scene/tombstone/TombstoneStill.tsx', 'scene/tombstone/tombstone-math.ts'];

  it('keeps three out of the wrapper, the still and the maths', () => {
    for (const f of files) {
      const src = read(f);
      expect(src, f).not.toMatch(/from ['"](three|@react-three\/[\w-]+)/);
    }
  });

  it('loads the scene only through a module-level dynamic import', () => {
    const src = read('scene/tombstone/Tombstone.tsx');
    expect(src).toMatch(/^const loadTombstone = \(\) => import\('\.\/TombstoneScene'\);$/m);
    expect(src).not.toMatch(/import .* from '\.\/TombstoneScene'/);
  });

  it('never writes requestAnimationFrame', () => {
    for (const f of [...files, 'scene/tombstone/TombstoneScene.tsx']) {
      expect(read(f), f).not.toContain('requestAnimationFrame');
    }
  });

  it('disposes what the scene creates', () => {
    const src = read('scene/tombstone/TombstoneScene.tsx');
    const created = [...src.matchAll(/new (ExtrudeGeometry|PlaneGeometry|CircleGeometry|BoxGeometry|MeshPhysicalMaterial|MeshBasicMaterial|CanvasTexture|PMREMGenerator)\(/g)].length;
    const disposed = [...src.matchAll(/\.dispose\(\)/g)].length;
    expect(created).toBeGreaterThan(0);
    expect(disposed).toBeGreaterThanOrEqual(created);
  });

  it('uses the signal colour once, for the deal dot', () => {
    const src = read('scene/tombstone/TombstoneScene.tsx');
    expect(src.match(/#e8430a/gi)).toHaveLength(1);
  });
});

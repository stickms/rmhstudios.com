// @vitest-environment node
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { CAMPUS_COORDS as SOURCE_COORDS } from '@/lib/datacenter/network';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import { FIELDS } from '@/lib/rmh-research/fields';
import { VERTICALS } from '@/lib/verticals';
import { SERVICES, SERVICE_TABS, VENTURES, VENTURE_TABS } from '../identities';
import { REBAR_DIAMETERS_MM } from '../motifs';
import { CAMPUS_COORDS, FIELD_CODES } from '../data';
import { actionPotential, hemicycle, raster } from '../scenes';

const root = join(__dirname, '..');
const css = readFileSync(join(root, 'hubs.css'), 'utf8');

const lin = (c: number) => {
  const s = c / 255;
  return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
};
const lum = (hex: string) => {
  const n = parseInt(hex.slice(1), 16);
  return 0.2126 * lin((n >> 16) & 255) + 0.7152 * lin((n >> 8) & 255) + 0.0722 * lin(n & 255);
};
const ratio = (a: string, b: string) => {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi! + 0.05) / (lo! + 0.05);
};

function chips(): Record<string, Record<string, string>> {
  const out: Record<string, Record<string, string>> = {};
  for (const m of css.matchAll(/\[data-chip='([a-z-]+)'\]\s*\{([^}]*)\}/g)) {
    const vars: Record<string, string> = {};
    for (const v of m[2]!.matchAll(/--chip-([a-z]+):\s*([^;]+);/g)) vars[v[1]!] = v[2]!.trim();
    out[m[1]!] = vars;
  }
  return out;
}

describe('hub identity registry', () => {
  const all = chips();

  it('has a chip for every destination of both hubs', () => {
    for (const e of [...VENTURES, ...SERVICES]) expect(all[e.chip], e.chip).toBeTruthy();
    expect(Object.keys(all)).toHaveLength(VENTURES.length + SERVICES.length);
  });

  it('keeps ink, accent and muted text at 4.5:1 on every ground', () => {
    for (const [id, c] of Object.entries(all)) {
      for (const k of ['ink', 'accent', 'muted'] as const) {
        expect(ratio(c[k]!, c.bg!), `${id} ${k} on bg`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it('names a wordmark face file that exists for every chip that sets one', () => {
    for (const m of css.matchAll(/url\('\/hubs\/wordmarks\/([a-z-]+\.woff2)'\)/g)) {
      expect(() => readFileSync(join(root, '../../public/hubs/wordmarks', m[1]!)), m[1]).not.toThrow();
    }
  });

  it('keeps the hubs in step with the vertical registry and the tab lists', () => {
    for (const hub of ['ventures', 'services'] as const) {
      const hrefs = new Set((hub === 'ventures' ? VENTURES : SERVICES).map((e) => e.href));
      for (const v of VERTICALS.filter((x) => x.hub === hub)) expect(hrefs.has(v.base), v.base).toBe(true);
    }
    expect(VENTURES.map((v) => v.id).sort()).toEqual([...VENTURE_TABS].sort());
    for (const t of SERVICE_TABS) expect(SERVICES.some((s) => s.id === t), t).toBe(true);
    expect(SERVICES.some((s) => s.id === 'medschools')).toBe(true);
  });

  it('alternates dark and light folders so neighbours never merge', () => {
    const l = VENTURES.map((v) => lum(all[v.chip]!.bg!) > 0.2);
    l.slice(1).forEach((x, i) => expect(x === l[i], `${VENTURES[i + 1]!.id} beside ${VENTURES[i]!.id}`).toBe(false));
  });
});

describe('scene data is the brand facts', () => {
  it('draws the six campuses at their real coordinates', () => {
    expect(CAMPUS_COORDS).toEqual(SOURCE_COORDS);
  });
  it('draws a hundred seats, fifty a side', () => {
    const seats = hemicycle();
    expect(seats).toHaveLength(100);
    expect(seats.filter((s) => s.left)).toHaveLength(50);
  });
  it('draws an action potential of 120 samples, resting at -70 mV and peaking at +40', () => {
    const v = actionPotential();
    expect(v).toHaveLength(120);
    expect(v[0]).toBe(-70);
    expect(Math.max(...v)).toBe(40);
  });
  it('draws eight raster channels, the same every time', () => {
    expect(raster()).toHaveLength(8);
    expect(raster()).toEqual(raster());
  });
  it('shows the nine courses at their real diameters', () => {
    expect([...REBAR_DIAMETERS_MM]).toEqual(COURSES.map((c) => c.diameterMm));
  });
  it('has twelve fields to draw', () => {
    expect([...FIELD_CODES]).toEqual(FIELDS.map((f) => f.code));
  });
});


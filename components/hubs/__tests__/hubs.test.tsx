// @vitest-environment node
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { CAMPUS_IDS } from '@/lib/datacenter/campus-ids';
import { COURSES } from '@/lib/rebar-rutabaga/menu';
import { FIELDS } from '@/lib/rmh-research/scholar/fields';
import { VERTICALS } from '@/lib/verticals';
import { SERVICES, SERVICE_TABS, VENTURES, VENTURE_TABS, type ChipId } from '../identities';
import { WORDMARK_OUTLINES } from '../wordmarks/outlines.gen';
import { REBAR_DIAMETERS_MM } from '../things';
import { CAMPUS_COORDS, FIELD_CODES } from '../data';
import { actionPotential, hemicycle, raster } from '../scenes';
import { shutOnTheWay } from '../use-drawer';

const root = join(__dirname, '..');
const css = readFileSync(join(root, '../../app/styles/hub-chips.css'), 'utf8');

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
    // A chip may have more than one block (Rebar & Rutabaga's palette is a second one): they add up.
    const vars: Record<string, string> = (out[m[1]!] ??= {});
    for (const v of m[2]!.matchAll(/--chip-([a-z]+):\s*([^;]+);/g)) vars[v[1]!] = v[2]!.trim();
  }
  return out;
}

describe('hub identity registry', () => {
  const all = chips();

  it('has a chip for every destination of both hubs', () => {
    for (const e of [...VENTURES, ...SERVICES]) expect(all[e.chip], e.chip).toBeTruthy();
    expect(Object.keys(all)).toHaveLength(VENTURES.length + SERVICES.length);
  });

  // `link` and `mark` default to the accent (hubs.css `[data-chip]`).
  const val = (c: Record<string, string>, k: string): string => {
    const v = c[k] ?? c.accent!;
    return v === 'var(--chip-ink)' ? c.ink! : v === 'var(--chip-accent)' ? c.accent! : v;
  };

  it('keeps ink, link and muted text at 4.5:1 on every ground', () => {
    for (const [id, c] of Object.entries(all)) {
      for (const k of ['ink', 'link', 'muted'] as const) {
        expect(ratio(val(c, k), c.bg!), `${id} ${k} on bg`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });

  it('draws every name rule at 3:1, or as a band the ink reads on at 4.5:1', () => {
    for (const [id, c] of Object.entries(all)) {
      const mark = val(c, 'mark');
      const ok = ratio(mark, c.bg!) >= 3 || ratio(c.ink!, mark) >= 4.5;
      expect(ok, `${id} mark`).toBe(true);
    }
  });

  /*
   * A chip is evidence: its ground is the destination's page ground, read from that site's own stylesheet, so a site
   * that changes its ground fails here instead of leaving the hub showing the wrong door. Two schemes have not landed
   * on main yet (Adaptive Intelligence, Cars and Rideshare); their stylesheet may still hold the value before the
   * scheme, named here, and fails once it holds anything else. A ground that is one theme's of several is read after
   * that theme's block (`after`).
   */
  const GROUNDS: Record<string, { file: string; token: string; before?: string; after?: string }> = {
    capital: { file: 'components/rmh-capital/styles/core.css', token: '--rc-paper' },
    adaptive: { file: 'components/rmhtech/shell.css', token: '--ai-paper' },
    datacenter: { file: 'components/rmh-datacenter/theme.css', token: '--dc-graphite' },
    research: { file: 'components/rmh-research/paper/paper.css', token: '--pp-paper' },
    // The clinic's page ground is light, and so are both of its neighbours on the hub. Its folder takes the graphite of
    // the clinic's dark readouts, which is the site's own second ground, so the folders still alternate.
    deeplink: { file: 'components/deeplink/deeplink.css', token: '--dl-enamel' },
    elections: { file: 'components/elections/chrome.css', token: '--el-paper' },
    homes: { file: 'components/homes/homes.css', token: '--hm-survey' },
    ladder: { file: 'components/rmhladder/rmhladder.css', token: '--lxs-paper' },
    // Since the maximalist redesign (2026-12-17) the restaurant's ground is its deep violet, `--rr-c-ground`.
    rebar: { file: 'components/rebar-rutabaga/rebar-rutabaga.css', token: '--rr-c-ground' },
    cars: { file: 'components/rmh-cars/rmh-cars.css', token: '--c-lacquer', before: '#14070a' },
    rideshare: { file: 'components/rmh-cars/rmh-cars.css', token: '--c-lacquer', before: '#14070a' },
    fashion: { file: 'components/rmhfashion/site/fashion-house.css', token: '--f-blush' },
    // RMexcHange draws in the site's tokens; its folder is Night's page, read in the Night block.
    exchange: { file: 'app/globals/tokens-themes.css', token: '--site-bg', after: '/* Night (§2).' },
  };

  it("takes each chip's ground from that site's own stylesheet", () => {
    for (const [id, g] of Object.entries(GROUNDS)) {
      const whole = readFileSync(join(root, '../..', g.file), 'utf8');
      const at = g.after ? whole.indexOf(g.after) : 0;
      expect(at, `${g.after} in ${g.file}`).toBeGreaterThanOrEqual(0);
      const src = whole.slice(at);
      const m = src.match(new RegExp(`${g.token}:\\s*(#[0-9a-fA-F]{6})`));
      expect(m, `${g.token} in ${g.file}`).toBeTruthy();
      const site = m![1]!.toLowerCase();
      const allowed = [all[id]!.bg!.toLowerCase(), ...(g.before ? [g.before] : [])];
      expect(allowed, `${id}: ${g.file} ${g.token} is ${site}`).toContain(site);
    }
  });

  it('draws every chip a wordmark outline and loads no font of its own', () => {
    for (const id of Object.keys(all)) {
      const m = WORDMARK_OUTLINES[id as ChipId];
      expect(m?.w, id).toBeGreaterThan(0);
      expect(m?.d, id).toMatch(/^M-?\d/);
    }
    const hubCss = readFileSync(join(root, 'hubs.css'), 'utf8') + css;
    expect(hubCss).not.toMatch(/@font-face|woff2/);
  });

  it('keeps the hubs in step with the vertical registry and the tab lists', () => {
    for (const hub of ['ventures', 'services'] as const) {
      const hrefs = new Set((hub === 'ventures' ? VENTURES : SERVICES).map((e) => e.href));
      for (const v of VERTICALS.filter((x) => x.hub === hub)) expect(hrefs.has(v.base), v.base).toBe(true);
    }
    expect(VENTURES.map((v) => v.id).sort()).toEqual([...VENTURE_TABS].sort());
    for (const t of SERVICE_TABS)
      expect(
        SERVICES.some((s) => s.id === t),
        t,
      ).toBe(true);
    expect(SERVICES.some((s) => s.id === 'medschools')).toBe(true);
  });

  it('alternates dark and light folders so neighbours never merge', () => {
    const l = VENTURES.map((v) => lum(all[v.chip]!.bg!) > 0.2);
    l.slice(1).forEach((x, i) => expect(x === l[i], `${VENTURES[i + 1]!.id} beside ${VENTURES[i]!.id}`).toBe(false));
  });
});

describe('the drawer keeps the folders it only passes shut', () => {
  const sorted = (s: ReadonlySet<number>) => [...s].sort();
  it('on the way back into it, with the one it is going to shut until it has stayed', () => {
    expect(sorted(shutOnTheWay(new Set(), 0, 3))).toEqual([1, 2, 3]);
    expect(sorted(shutOnTheWay(new Set(), 2, 3))).toEqual([3]);
  });
  it('on the way to the front, with the one it is going to open', () => {
    expect(sorted(shutOnTheWay(new Set([1, 2]), 4, 1))).toEqual([2, 3]);
    expect(sorted(shutOnTheWay(new Set(), 1, 0))).toEqual([]);
  });
  it('leaves the folder in front as it is, and the ones out of the way', () => {
    expect(sorted(shutOnTheWay(new Set([0, 2]), 2, 4))).toEqual([0, 2, 3, 4]);
  });
});

describe('scene data is the brand facts', () => {
  it('draws the six campuses', () => {
    expect(Object.keys(CAMPUS_COORDS).map((code) => code.toLowerCase())).toEqual([...CAMPUS_IDS]);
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
  it('draws twelve real OpenAlex fields', () => {
    expect(FIELD_CODES).toHaveLength(12);
    const codes = new Set(FIELDS.map((f) => f.code));
    for (const code of FIELD_CODES) expect(codes.has(code), code).toBe(true);
  });
});

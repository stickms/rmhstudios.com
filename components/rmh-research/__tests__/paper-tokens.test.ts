// @vitest-environment node
/**
 * The paper's colours hold their stated ratios in both editions (paper/paper.css, TOKENS): text pairs at 4.5:1 or more
 * on the paper and on the shade, control boundaries (--pp-rule) at 3:1, and the stamp and mark as written there. The
 * comments in the sheet quote the ratios; this reads the hex values and counts them again.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const css = readFileSync(join(process.cwd(), 'components/rmh-research/paper/paper.css'), 'utf8');

function block(open: string): Record<string, string> {
  const at = css.indexOf(open);
  expect(at, open).toBeGreaterThanOrEqual(0);
  const body = css.slice(css.indexOf('{', at) + 1, css.indexOf('}', at));
  const out: Record<string, string> = {};
  for (const m of body.matchAll(/--pp-([a-z0-9-]+):\s*(#[0-9a-f]{6})/gi)) out[m[1]] = m[2];
  return out;
}

const lum = (hex: string) => {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
};
const ratio = (a: string, b: string) => {
  const [hi, lo] = [lum(a), lum(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};

const day = block('.rr {\n  /* Words in a book face');
const night = { ...day, ...block('html.style-graphite .rr {') };

describe.each([
  ['Day', day],
  ['Night', night],
])('the paper in %s', (_name, t) => {
  it('reads every text colour at 4.5:1 on the paper and on the shade', () => {
    for (const k of ['ink', 'ink2', 'ink3', 'stamp']) {
      expect(ratio(t[k], t.paper), `${k} on paper`).toBeGreaterThanOrEqual(4.5);
      expect(ratio(t[k], t.shade), `${k} on shade`).toBeGreaterThanOrEqual(4.5);
    }
  });

  it('draws control boundaries at 3:1 on the paper and on the shade', () => {
    expect(ratio(t.rule, t.paper)).toBeGreaterThanOrEqual(3);
    expect(ratio(t.rule, t.shade)).toBeGreaterThanOrEqual(3);
  });

  it('keeps ink readable on the reader highlighter', () => {
    expect(ratio(t.ink, t.mark)).toBeGreaterThanOrEqual(7);
  });
});

describe('the scale', () => {
  it('writes every size as a font shorthand with no size below 12px', () => {
    for (const m of css.matchAll(/--pp-t-(kind|data|small|body|read|h3|h2|figure):\s*\d+\s+(\d+)px\//g)) expect(Number(m[2])).toBeGreaterThanOrEqual(12);
  });
});

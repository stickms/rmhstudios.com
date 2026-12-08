import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

// The site scheme (docs/superpowers/specs/2026-12-07-datacenter-site-scheme.md): graphite on every page, one display
// face, one text face, one mono. These guard the parts a page sheet is most likely to drift from.
const DIR = join(process.cwd(), 'components/rmh-datacenter/pages');
const sheets = readdirSync(DIR).filter((f) => f.endsWith('.css'));

describe('RMH Datacenter site scheme', () => {
  it('has a sheet per page', () => {
    expect(sheets.length).toBe(11);
  });

  it.each(sheets)('%s takes the site tokens, not a palette of its own', (f) => {
    const css = readFileSync(join(DIR, f), 'utf8');
    expect(css).not.toMatch(/--dcp-(bg|surface|text|muted|accent|rule)\s*:/);
    expect(css).not.toMatch(/\.dcb-foot/);
  });

  it.each(sheets)('%s sets type only in the three site faces', (f) => {
    const css = readFileSync(join(DIR, f), 'utf8');
    for (const retired of ['Unbounded', 'Asap Condensed', 'Big Shoulders', 'Ibarra', 'Instrument Sans', 'Geologica', 'Young Serif', 'Martian Mono', 'Lexend', 'Recursive', 'DM Sans']) {
      expect(css).not.toContain(retired);
    }
  });

  it('keeps nothing sticky below 900px in the page sheets that pin', () => {
    const power = readFileSync(join(DIR, 'power.css'), 'utf8');
    const campus = readFileSync(join(DIR, 'campus.css'), 'utf8');
    // the phone rules of the campus model and the tour's plan are plain blocks
    expect(campus).toMatch(/\.cm-left \{\s*position: relative;/);
    expect(power).toContain('900px and wider only');
  });
});

describe('the shared utilities and the motion signature', () => {
  const theme = readFileSync(join(__dirname, '..', 'theme.css'), 'utf8');
  it('defines every utility its header names, and the type scale', () => {
    for (const name of ['.dc-panel', '.dc-label', '.dc-led', '.dc-stripe', '.dc-head']) expect(theme).toContain(`.rmhdc-root ${name}`);
    for (const step of ['display', 'h1', 'h2', 'h3', 'body', 'data', 'label']) expect(theme).toContain(`--dc-fs-${step}:`);
  });
  it('lights segments with steps(), once, at 30ms a segment', () => {
    expect(theme).toContain('steps(var(--n, 10), end)');
    expect(theme).toContain('--dc-step: 30ms');
  });
});

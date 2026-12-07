// @vitest-environment node
/**
 * The sidebar over the world (docs/world.md "Owner amendment, 2026-12-06: the sidebar hovers"): while the layer is
 * mounted the sidebar's cell is raised over it, and that cell runs from the frame's top, under the editions bar. The
 * cell must not take the pointer there, or the bar's start ("RMH Studios", "Explore") is dead on every armed page; only
 * the sidebar's words take it. The page behind the layer is capped in a context of its own, so its own fixed layers
 * never paint over the world.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const css = readFileSync(join(__dirname, '..', 'world.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');

/** The declarations of the one rule whose selector is exactly `selector`. */
function rule(selector: string): Record<string, string> {
  const at = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].filter((m) => m[1].trim() === selector);
  expect(at, selector).toHaveLength(1);
  return Object.fromEntries(
    at[0][2]
      .split(';')
      .map((d) => d.split(':'))
      .filter((d) => d.length > 1)
      .map(([k, ...v]) => [k.trim(), v.join(':').trim()]),
  );
}

describe('the sidebar raised over the world', () => {
  it('is out of hit testing, so the bar under its cell keeps its clicks', () => {
    const raised = rule('.site-shell:has(> .world) .site-sidebar');
    expect(raised['z-index']).toBe('var(--z-topbar)');
    expect(raised['pointer-events']).toBe('none');
  });
  it('gives the pointer back to its words', () => {
    expect(rule('.site-shell:has(> .world) .site-sidebar__inner')['pointer-events']).toBe('auto');
  });
  it('draws a slab that never takes the pointer', () => {
    expect(rule("html[data-world='open'] .site-sidebar::before")['pointer-events']).toBe('none');
  });
  it('caps the page behind the layer in its own stacking context', () => {
    expect(rule('.site-shell:has(> .world) :is(.site-main, .site-margin)').isolation).toBe('isolate');
  });
});

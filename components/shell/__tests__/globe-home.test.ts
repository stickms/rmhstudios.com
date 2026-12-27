/** The docked globe's move to the margin (`components/shell/globe-home.ts`): its path, and what the stylesheets give it. */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { crossing } from '../globe-home';

const css = (name: string) => readFileSync(join(__dirname, '..', name), 'utf8');

describe('the crossing', () => {
  const path = crossing(-950, 640, 96 / 124).map((frame) => String(frame.transform));

  it('starts exactly where the globe was, at its size there, and ends at rest in its new home', () => {
    expect(path[0]).toBe('translate(-950.0px, 640.0px) scale(0.774, 0.774)');
    expect(path.at(-1)).toMatch(/^translate\(-?0\.0px, -?0\.0px\) scale\(1\.000, 1\.000\)$/);
  });

  it('is transform only, so nothing lays out on the way', () => {
    for (const frame of crossing(900, 0, 1)) expect(Object.keys(frame)).toEqual(['transform']);
  });
});

describe('in the margin', () => {
  it('stands in the end track, under the search row, in the head that never leaves the window', () => {
    expect(css('globe-nav.css')).toMatch(/\[data-globe='margin'\] > \.globe-nav \{[^}]*grid-column: 3;/);
    expect(css('globe-nav.css')).toMatch(/\[data-globe='margin'\] \.globe-nav__dock \{\s*inset-block: 68px auto;/);
    const shell = css('site-shell.css');
    expect(shell).toMatch(/\.site-margin__pin \{[^}]*position: sticky;\s*inset-block-start: 16px;/);
    expect(shell).toMatch(/--margin-head: 64px;/);
    expect(shell).toMatch(/\[data-globe='margin'\][^{]*\{[^}]*--margin-head: 196px;/);
  });

  it('keeps the foot at the bottom of the window however short the sections are', () => {
    const shell = css('site-shell.css');
    expect(shell).toMatch(
      /\.site-margin__body \{[^}]*inset-block-end: 16px;[^}]*min-block-size: calc\(100dvh - var\(--margin-head\) - 16px\);/,
    );
    expect(shell).toMatch(/\.site-margin__dock \{[^}]*margin-block-start: auto;/);
  });
});

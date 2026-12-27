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
  it('has the margin\'s own track, sticky offset and height, so the two move as one', () => {
    expect(css('globe-nav.css')).toMatch(
      /\[data-globe='margin'\] > \.globe-nav \{[^}]*grid-column: 3;\s*inset-block-start: var\(--margin-stick, 16px\);\s*block-size: var\(--home-h\);/,
    );
    expect(css('site-shell.css')).toMatch(/\.site-margin \{[^}]*inset-block-start: var\(--margin-stick, 16px\);/);
  });

  it('takes the specimen\'s box, and the specimen is not displayed, so its engine rests', () => {
    expect(css('specimen.css')).toMatch(/\[data-globe='margin'\] \.site-margin__specimen > \* \{\s*display: none;/);
  });
});

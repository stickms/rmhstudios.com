/**
 * The flyover's canvases (docs/flyover.md "Canvas"). The stage draws decoration only, never text, and draws only on
 * the scroll (R5: nothing moves at rest). These hold the contract in the source, since a test runner has no
 * compositor to watch.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { flyCanvas } from '../canvas/ref';

const stage = readFileSync(join(__dirname, '..', 'canvas', 'stage.ts'), 'utf8').replace(
  /\/\*[\s\S]*?\*\/|\/\/.*$/gm,
  '',
);

describe('flyover canvas', () => {
  it('the ref ignores a detached ref and a canvas that names no known drawing', () => {
    expect(flyCanvas(null)).toBeUndefined();
    expect(flyCanvas({ dataset: {} } as HTMLCanvasElement)).toBeUndefined();
    expect(flyCanvas({ dataset: { flyCanvas: 'posts' } } as unknown as HTMLCanvasElement)).toBeUndefined();
  });

  it('draws no text', () => {
    expect(stage).not.toMatch(/fillText|strokeText|drawElementImage|texElement/);
  });

  it('runs only on the scroll: no timer, and the frame loop stops once scrolling stops', () => {
    expect(stage).not.toMatch(/setInterval|setTimeout/);
    expect(stage).toMatch(/addEventListener\('scroll', schedule, \{ passive: true \}\)/);
    expect(stage).toMatch(/if \(now < until && visible\.size > 0\) frame = requestAnimationFrame\(tick\);/);
  });

  it('clamps its resolution to a DPR of 2 and a floor of half a CSS pixel', () => {
    expect(stage).toMatch(/Math\.max\(Math\.min\(devicePixelRatio \|\| 1, 2\) \* quality, 0\.5\)/);
  });
});

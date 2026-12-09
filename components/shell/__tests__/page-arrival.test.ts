/**
 * Moving to another place fades the new page in (ShellEffects, `markRouteArrival('site')`); a change of path within a
 * place does not, and nothing runs under Still. The fade itself is the shared `arrive` rule on `#main-content`'s
 * children.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { placeOf } from '../ShellEffects';

const read = (p: string) => readFileSync(join(__dirname, '..', '..', '..', p), 'utf8');

describe('page arrival', () => {
  it('names a place by its first path segment', () => {
    expect(placeOf('/')).toBe('');
    expect(placeOf('/explore')).toBe('explore');
    expect(placeOf('/explore/games')).toBe('explore');
    expect(placeOf('/u/marta')).toBe(placeOf('/u/dele'));
    expect(placeOf('/store')).not.toBe(placeOf('/library'));
  });

  it('fades the content column only, opacity only, and never under Still', () => {
    const src = read('components/shell/ShellEffects.tsx');
    expect(src).toMatch(/if \(!motionStill\(\)\) markRouteArrival\('site'\);/);
    expect(src).toContain('useLayoutEffect');
    const css = read('app/globals/components-reveal.css');
    expect(css).toMatch(/html\[data-route-arrival='site'\] #main-content > \*/);
    expect(css).toMatch(/@keyframes arrive \{\s*from \{\s*opacity: 0;\s*\}\s*\}/);
  });
});

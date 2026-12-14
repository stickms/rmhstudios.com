/**
 * Moving to another place fades the new page in (ShellEffects, `markRouteArrival('site')`); a change of path within a
 * place does not, and nothing runs under Still. The fade itself is the shared `arrive` rule on `#main-content`'s
 * children.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { placeOf } from '@/lib/route-arrival';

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
    // Not under Still, nor when the reader is rushing (lib/tempo.ts) or the orbit transition just turned the page.
    expect(src).toMatch(/if \(!motionStill\(\) && !rushing\(\) && !orbitTransitionRecent\(\)\) markRouteArrival\('site'\);/);
    expect(src).toContain('useLayoutEffect');
    const css = read('app/globals/components-reveal.css');
    expect(css).toMatch(/html\[data-route-arrival='site'\] #main-content > \*/);
    expect(css).toMatch(/@keyframes arrive \{\s*from \{\s*opacity: 0;\s*\}\s*\}/);
  });

  it('is one fade: from 40% (no blank frame), with the inner fades and the swap reveal stood down', () => {
    const css = read('app/globals/components-reveal.css');
    expect(css).toMatch(/@keyframes route-arrive \{\s*from \{\s*opacity: 0\.4;\s*\}\s*\}/);
    // A 'held' arrival (a pending view that drew the page's title and strip) fades only the parts that replaced it.
    expect(css).toMatch(
      /#main-content > \*,\s*html\[data-route-arrival='app'\] body > \*,\s*html\[data-route-arrival='held'\] \.route-arrive-part \{\s*animation: route-arrive/,
    );
    const swap = read('lib/swap-reveal.ts');
    expect(swap).toMatch(/arrivingColumn\?\.contains\(added\)\) continue;/);
    // A column replacing its own placeholder is a page arriving too: the page's fade, not a second one from 0.
    expect(swap).toMatch(/added\.parentElement\?\.id === 'main-content'\) \{\s*markRouteArrival\('site'\);/);
  });
});

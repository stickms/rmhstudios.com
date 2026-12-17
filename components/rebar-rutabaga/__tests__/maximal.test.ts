/**
 * The maximalist redesign's shape and pattern rules (docs/superpowers/specs/2026-12-17-rebar-rutabaga-maximalist-design.md,
 * goals 4 and 5): nothing the reader sees is a straight line, a rectangle, an arc, a circle, an ellipse or a simple
 * bezier, and nothing is a tiled pattern. Organic outlines come from `lib/rebar-rutabaga/organic.ts` (straight steps
 * only, many of them) or from hand-written polygons with many points.
 *
 * Each surface joins when it is rebuilt by adding `__tests__/surfaces/<name>.ts`, which default-exports its `Surface`
 * (one file per surface, so pages rebuilt side by side never edit the same list). The focus ring is exempt (design.md
 * section 1 requires it).
 */
import { existsSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

export interface Surface {
  name: string;
  /** Component sources whose JSX and SVG must hold the shape rules. */
  tsx: string[];
  /** Stylesheets that must hold the shape and pattern rules. */
  css: string[];
  /** The route file that links this page's own font sheet, and the sheet. */
  fonts?: { route: string; sheet: string };
}

const REDESIGNED: Surface[] = Object.values(import.meta.glob<Surface>('./surfaces/*.ts', { eager: true, import: 'default' }));

const read = (f: string) => readFileSync(f, 'utf8');
/** CSS without comments. */
const cssBody = (f: string) => read(f).replace(/\/\*[\s\S]*?\*\//g, '');

describe('the maximalist shape rules', () => {
  it('lists only files that exist', () => {
    for (const s of REDESIGNED) for (const f of [...s.tsx, ...s.css]) expect(existsSync(f), `${s.name}: ${f}`).toBe(true);
  });

  for (const s of REDESIGNED) {
    describe(s.name, () => {
      it('draws no SVG circle, ellipse, rect or line', () => {
        for (const f of s.tsx) expect(read(f), f).not.toMatch(/<(circle|ellipse|rect|line)[\s/>]/);
      });

      it('writes no arc or curve command in a literal path', () => {
        for (const f of s.tsx) {
          for (const m of read(f).matchAll(/\bd=["'`]([^"'`]*)["'`]/g)) {
            expect(m[1], `${f}: d="${m[1]!.slice(0, 40)}…"`).not.toMatch(/[ACQSTacqst]/);
          }
        }
      });

      it('uses no tiled pattern, no rounded box and no straight rule', () => {
        for (const f of s.css) {
          const css = cssBody(f);
          expect(css, `${f}: a repeating gradient`).not.toMatch(/repeating-(linear|radial|conic)-gradient/);
          expect(css, `${f}: a tiled background`).not.toMatch(/background(-repeat)?\s*:[^;]*\b(?<!no-)repeat(-x|-y)?\b/);
          for (const m of css.matchAll(/border(-[a-z-]*)?-radius\s*:\s*([^;]+);/g)) {
            expect(m[2]!.trim(), `${f}: ${m[0]}`).toMatch(/^0(px)?$/);
          }
          for (const m of css.matchAll(/(?<![-\w])border(-(top|bottom|left|right|block|inline)(-(start|end))?)?\s*:\s*([^;]+);/g)) {
            expect(m[5]!.trim(), `${f}: ${m[0]} draws a straight rule`).toMatch(/^(0|none|0 none|unset|initial|inherit)$/);
          }
          expect(css, `${f}: a straight underline`).not.toMatch(/text-decoration(-line)?\s*:\s*[^;]*underline/);
        }
      });

      if (s.fonts) {
        it('links its own clashing faces', () => {
          expect(read(s.fonts!.route), s.fonts!.route).toContain(s.fonts!.sheet);
        });
      }
    });
  }
});

/**
 * A scroll-driven animation survives the production build.
 *
 * The build minifies CSS with Lightning CSS (Vite's default), which folds a rule's `animation` shorthand and a separate
 * `animation-timeline` into one shorthand: `animation: linear both x view()`. Browsers do not accept a timeline inside
 * the shorthand, so they drop the whole declaration and the element never animates. The source looks right and works
 * when it is loaded unminified, so only the built CSS shows it. That shipped once: the flyover's rows never moved
 * (2026-12-05). Write the longhands (`animation-name`, `animation-timing-function`, `animation-fill-mode`,
 * `animation-timeline`, ...) in any rule that sets a timeline.
 *
 * This runs every stylesheet that names a timeline through the same Lightning CSS Vite uses and fails on any
 * `animation` shorthand in the output that carries one.
 */
import { execSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const root = join(__dirname, '../..');
// Lightning CSS is Vite's dependency, not the repo's: resolve it from Vite, so the test runs the version the build does.
type Transform = (opts: { filename: string; code: Buffer; minify: boolean; errorRecovery?: boolean }) => {
  code: Buffer;
};
const { transform } = createRequire(createRequire(join(root, 'package.json')).resolve('vite/package.json'))(
  'lightningcss',
) as { transform: Transform };

const sheets = execSync("git ls-files '*.css'", { cwd: root })
  .toString()
  .split('\n')
  .filter((f) => f && !f.startsWith('public/'))
  .filter((f) => readFileSync(join(root, f), 'utf8').includes('animation-timeline'));

/** A shorthand whose value holds a timeline: `view(`, `scroll(` or a named `--timeline`. */
const MERGED = /animation:[^;}]*(?:view\(|scroll\(|[\s,]--[\w-]+)[^;}]*/g;

describe('scroll-driven animations after minifying', () => {
  it('finds the stylesheets that use them', () => {
    expect(sheets).toContain('components/flyover/flyover.css');
  });

  it.each(sheets)('%s keeps its timelines out of the animation shorthand', (file) => {
    const code = transform({
      filename: file,
      code: Buffer.from(readFileSync(join(root, file), 'utf8')),
      minify: true,
      errorRecovery: true,
    }).code.toString();
    expect(code.match(MERGED) ?? []).toEqual([]);
  });

  it("gives the flyover's view timelines an explicit inset", () => {
    // A bare `view()` takes the root's `scroll-padding` (114px at the top) as its inset, so a row near the top of a page
    // counted as already leaving and lay folded at rest (2026-12-05). Strip the comments, then look at the timelines.
    const css = readFileSync(join(root, 'components/flyover/flyover.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
    const timelines = [...css.matchAll(/animation-timeline:([^;{}]+);/g)].map((m) => m[1]!.trim());
    expect(timelines.length).toBeGreaterThan(0);
    expect(timelines.filter((t) => /view\(\s*\)/.test(t))).toEqual([]);
  });

  it('catches the shape that broke (the detector is not vacuous)', () => {
    const code = transform({
      filename: 'x.css',
      code: Buffer.from('.a{animation:x linear both;animation-timeline:view()}'),
      minify: true,
    }).code.toString();
    expect(code.match(MERGED)?.length).toBe(1);
  });
});

import { globSync, readFileSync } from 'node:fs';
import postcss from 'postcss';
import selectorParser from 'postcss-selector-parser';
import { expect, it } from 'vitest';

/**
 * `:is(*, *::before)` never matches the `::before`: a pseudo-element is not allowed inside `:is()`, `:where()`, `:not()`
 * or `:has()`, and the first two drop it without a word. Written that way, a page's still path left its drawn parts
 * moving (Home's rod ran under Still). Name each pseudo-element in a selector of its own.
 */
it('no pseudo-element stands inside :is(), :where(), :not() or :has()', () => {
  const lost: string[] = [];
  const parser = selectorParser((root) => {
    root.walkPseudos((pseudo) => {
      if (!['::', ':before', ':after'].some((start) => pseudo.value.startsWith(start))) return;
      for (let up = pseudo.parent; up; up = up.parent as typeof up)
        if (up.type === 'pseudo' && [':is', ':where', ':not', ':has'].includes(up.value)) {
          lost.push(root.toString().trim());
          return;
        }
    });
  });
  for (const file of globSync('{app,components,features,web-rs/crates}/**/*.css')) {
    const css = readFileSync(file, 'utf8');
    if (!/:(is|where|not|has)\([^{}]*:(before|after|:)/.test(css)) continue;
    postcss.parse(css, { from: file }).walkRules((rule) => {
      const before = lost.length;
      parser.processSync(rule.selector);
      if (lost.length > before)
        lost.splice(before, lost.length, `${file}:${rule.source?.start?.line} ${rule.selector}`);
    });
  }
  expect(lost).toEqual([]);
});

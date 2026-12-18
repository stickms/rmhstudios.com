import { describe, it, expect } from 'vitest';
import { execFileSync } from 'node:child_process';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { installAnimationIterationGuard } from '../animation-iteration-guard';

/**
 * `lib/animation-iteration-guard.ts` keeps React's root from listening for `animationiteration` on the document,
 * because a listener there makes every looping CSS animation wake the main thread once per loop. These tests check
 * that it drops only that registration, and that nothing on the site needs it.
 */

const REPO = resolve(dirname(fileURLToPath(import.meta.url)), '../..');

function fakeDocument() {
  const added: string[] = [];
  const doc = {
    addEventListener(type: string) {
      added.push(type);
    },
  } as unknown as Document;
  return { doc, added };
}

describe('animation iteration guard', () => {
  it('drops an animationiteration listener on the document and keeps every other one', () => {
    const { doc, added } = fakeDocument();
    installAnimationIterationGuard(doc);
    const noop = () => {};
    doc.addEventListener('animationiteration', noop);
    doc.addEventListener('animationiteration', noop, true);
    doc.addEventListener('animationstart', noop);
    doc.addEventListener('animationend', noop, { capture: true });
    doc.addEventListener('click', noop);
    expect(added).toEqual(['animationstart', 'animationend', 'click']);
  });

  it('installs once', () => {
    const { doc, added } = fakeDocument();
    installAnimationIterationGuard(doc);
    installAnimationIterationGuard(doc);
    doc.addEventListener('scroll', () => {});
    expect(added).toEqual(['scroll']);
  });

  it('no component relies on React delivering animationiteration', () => {
    // React's `onAnimationIteration` arrives through the document listener the guard drops, so it would never fire.
    // Listen on the animating element instead (`el.addEventListener('animationiteration', ...)`).
    let hits: string;
    try {
      hits = execFileSync('git', ['grep', '-n', 'onAnimationIteration', '--', 'app', 'components', 'features', 'hooks', 'lib'], {
        cwd: REPO,
        encoding: 'utf8',
      });
    } catch {
      hits = ''; // git grep exits 1 when nothing matches
    }
    expect(hits.split('\n').filter((l) => l && !l.includes('animation-iteration-guard'))).toEqual([]);
  });
});

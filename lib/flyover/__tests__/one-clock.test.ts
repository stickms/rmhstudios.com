/**
 * P-4, One clock: `lib/flyover/scheduler.ts` is the only flyover file that calls `requestAnimationFrame`. Every frame
 * the flyover draws comes from that scheduler, which runs only while something changes or ambient motion is permitted
 * (O-16-4) and otherwise has nothing pending. A family asks with `ctx.request(channel)`.
 *
 * This scans `lib/flyover/**` and `components/flyover/**` (tests excluded), with comments and strings stripped first so
 * an explanation does not count and a real call cannot hide in one.
 */
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { describe, expect, it } from 'vitest';

const ROOT = process.cwd();
const DIRS = ['lib/flyover', 'components/flyover'];
const ALLOWED = new Set(['lib/flyover/scheduler.ts']);
const SOURCE = /\.(ts|tsx|js|mjs)$/;

function walk(dir: string, out: string[] = []): string[] {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) {
      if (name === '__tests__' || name === 'node_modules') continue;
      walk(path, out);
    } else if (SOURCE.test(name) && !/\.test\.[tj]sx?$/.test(name)) out.push(path);
  }
  return out;
}

/** Drop block comments, line comments and string/template literals so only real code is left. */
export function stripNonCode(src: string): string {
  let out = '';
  let i = 0;
  while (i < src.length) {
    const c = src[i] as string;
    const n = src[i + 1];
    if (c === '/' && n === '*') {
      const end = src.indexOf('*/', i + 2);
      i = end < 0 ? src.length : end + 2;
    } else if (c === '/' && n === '/') {
      const end = src.indexOf('\n', i);
      i = end < 0 ? src.length : end;
    } else if (c === "'" || c === '"' || c === '`') {
      let j = i + 1;
      while (j < src.length && src[j] !== c) j += src[j] === '\\' ? 2 : 1;
      out += '""';
      i = j + 1;
    } else {
      out += c;
      i += 1;
    }
  }
  return out;
}

const callers = (): string[] => {
  const found: string[] = [];
  for (const dir of DIRS) {
    for (const file of walk(join(ROOT, dir))) {
      if (/\brequestAnimationFrame\b/.test(stripNonCode(readFileSync(file, 'utf8')))) {
        found.push(relative(ROOT, file).split(sep).join('/'));
      }
    }
  }
  return found.sort();
};

describe('one clock (P-4)', () => {
  it('only lib/flyover/scheduler.ts calls requestAnimationFrame', () => {
    expect(callers()).toEqual([...ALLOWED]);
  });

  it('the scan sees a real call and ignores a comment or a string', () => {
    expect(/\brequestAnimationFrame\b/.test(stripNonCode('win.requestAnimationFrame(run);'))).toBe(true);
    expect(
      /\brequestAnimationFrame\b/.test(
        stripNonCode('// requestAnimationFrame\n/* requestAnimationFrame */ const a = "requestAnimationFrame";'),
      ),
    ).toBe(false);
  });

  it('nothing else runs a timer loop: no setInterval under the flyover', () => {
    const loops: string[] = [];
    for (const dir of DIRS) {
      for (const file of walk(join(ROOT, dir))) {
        if (/\bsetInterval\b/.test(stripNonCode(readFileSync(file, 'utf8')))) loops.push(relative(ROOT, file));
      }
    }
    expect(loops).toEqual([]);
  });

  it('constructs no MutationObserver, Worker or GPU context (P-3)', () => {
    const bad: string[] = [];
    for (const dir of DIRS) {
      for (const file of walk(join(ROOT, dir))) {
        const code = stripNonCode(readFileSync(file, 'utf8'));
        const raw = readFileSync(file, 'utf8');
        if (
          /\bnew\s+(?:\w+\.)?(MutationObserver|Worker|SharedWorker)\b/.test(code) ||
          /getContext\(\s*['"`](webgl2?|webgpu|experimental-webgl)['"`]/.test(raw)
        ) {
          bad.push(relative(ROOT, file));
        }
      }
    }
    expect(bad).toEqual([]);
  });
});

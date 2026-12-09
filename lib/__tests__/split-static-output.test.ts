/**
 * scripts/docker/split-static-output.mjs decides which files of Nitro's `.output/public` ship in the image's stable
 * layer (verbatim copies of public/, which keep their digest from build to build) and which stay in the per-commit
 * `.output` layer. Both trees are copied into the same directory of the image, so the split can never lose a file;
 * what it can get wrong is putting a file the build CHANGED into the stable layer, where the layer's digest would
 * then move every commit (the cost this exists to remove), or one the build generated under a public/ path. The
 * rule is byte identity, so these cases pin it.
 */
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync, existsSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, relative } from 'node:path';
import { gzipSync } from 'node:zlib';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import { split } from '../../scripts/docker/split-static-output.mjs';

let root: string;
const pub = () => join(root, 'public');
const out = () => join(root, 'output');
const dest = () => join(root, 'static');

function put(base: string, rel: string, data: string | Buffer) {
  mkdirSync(dirname(join(base, rel)), { recursive: true });
  writeFileSync(join(base, rel), data);
}

function tree(base: string): string[] {
  if (!existsSync(base)) return [];
  const acc: string[] = [];
  const walk = (d: string) => {
    for (const e of readdirSync(d, { withFileTypes: true })) {
      if (e.isDirectory()) walk(join(d, e.name));
      else acc.push(relative(base, join(d, e.name)));
    }
  };
  walk(base);
  return acc.sort();
}

beforeEach(() => {
  root = mkdtempSync(join(tmpdir(), 'split-static-'));
});
afterEach(() => rmSync(root, { recursive: true, force: true }));

describe('split-static-output', () => {
  it('moves verbatim public/ copies and their precompressed siblings; keeps everything the build made or changed', () => {
    put(pub(), 'robots.txt', 'User-agent: *');
    put(out(), 'robots.txt', 'User-agent: *');
    put(pub(), 'images/games/a.webp', 'art');
    put(out(), 'images/games/a.webp', 'art');
    put(pub(), 'fonts/x.svg', '<svg/>');
    put(out(), 'fonts/x.svg', '<svg/>');
    put(out(), 'fonts/x.svg.gz', gzipSync('<svg/>'));
    // A public/ file the build rewrites (same path, other bytes) stays per-commit, and so does its .gz.
    put(pub(), 'sw.js', 'self.VERSION = "dev"');
    put(out(), 'sw.js', 'self.VERSION = "abc123"');
    put(out(), 'sw.js.gz', gzipSync('self.VERSION = "abc123"'));
    // Build output with no public/ twin.
    put(out(), 'assets/entry-Ab12.js', 'console.log(1)');
    put(out(), 'assets/entry-Ab12.js.gz', gzipSync('console.log(1)'));
    put(out(), 'islands/feed-Cd34.js', 'x');
    // A .gz that public/ itself ships is a verbatim copy on its own terms.
    put(pub(), 'data/big.json.gz', 'gz-bytes');
    put(out(), 'data/big.json.gz', 'gz-bytes');

    const r = split(pub(), out(), dest());

    expect(tree(dest())).toEqual(['data/big.json.gz', 'fonts/x.svg', 'fonts/x.svg.gz', 'images/games/a.webp', 'robots.txt']);
    expect(tree(out())).toEqual(['assets/entry-Ab12.js', 'assets/entry-Ab12.js.gz', 'islands/feed-Cd34.js', 'sw.js', 'sw.js.gz']);
    expect(r).toMatchObject({ moved: 5, kept: 5 });
    expect(readFileSync(join(dest(), 'images/games/a.webp'), 'utf8')).toBe('art');
  });

  it('removes the directories it empties, so the per-commit tree carries no hollow copy of public/', () => {
    put(pub(), 'images/deep/a.png', 'a');
    put(out(), 'images/deep/a.png', 'a');
    put(out(), 'assets/x.js', 'x');
    split(pub(), out(), dest());
    expect(readdirSync(out())).toEqual(['assets']);
  });

  it('together the two trees are exactly the input', () => {
    const files = { 'a.txt': 'a', 'b/c.txt': 'c', 'b/d.js': 'd', 'e.png': 'e' };
    for (const [rel, data] of Object.entries(files)) put(out(), rel, data);
    put(pub(), 'a.txt', 'a');
    put(pub(), 'b/c.txt', 'changed');
    put(pub(), 'e.png', 'e');
    split(pub(), out(), dest());
    expect([...tree(dest()), ...tree(out())].sort()).toEqual(Object.keys(files).sort());
    expect(tree(dest())).toEqual(['a.txt', 'e.png']);
  });
});

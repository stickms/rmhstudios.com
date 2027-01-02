/**
 * The file scan the source-reading tests share.
 *
 * A ratchet that walks syntax trees spends its time parsing, not reading: listing the 11,000 source files takes 0.1 s
 * and reading them another 0.1 s, while parsing them all takes over 10 s. So a test says what a file has to MENTION to
 * matter (`findMany`, `.catch`, a field's tag), and only the files that do are parsed.
 *
 * `mention` has to match every file the syntax walk could count something in. Keep it to the one word the walk tests
 * for, and let the walk decide: a comment or a string that mentions the word costs one parse and is not a hit.
 *
 * The file list is kept for the life of the module, which the `shared` project (vitest.config.ts) reuses between test
 * files in a worker. The text is not kept: it is 72 MB, once per worker, to save that 0.1 s.
 */
import { globSync, readFileSync } from 'node:fs';

/** Tests, dependencies and generated modules: never what a source rule is about. */
const NOT_SOURCE = /node_modules|__tests__|\.test\.|routeTree\.gen|\.gen\./;

const lists = new Map<string, readonly string[]>();

/** The `.ts` and `.tsx` files (or `extensions`) under `dirs`, by repository path, without tests and generated files. */
export function sourceFiles(dirs: readonly string[], extensions: readonly string[] = ['ts', 'tsx']): readonly string[] {
  const patterns = dirs.flatMap((dir) => extensions.map((ext) => `${dir}/**/*.${ext}`));
  const key = patterns.join(' ');
  let files = lists.get(key);
  if (!files) {
    files = globSync(patterns, { exclude: (f) => NOT_SOURCE.test(String(f)) })
      .map((f) => String(f).replaceAll('\\', '/'))
      .sort();
    lists.set(key, files);
  }
  return files;
}

/** Each of `files` whose text matches `mention`, with its text. */
export function* mentioning(files: readonly string[], mention: RegExp): Generator<[path: string, source: string]> {
  for (const path of files) {
    const source = readFileSync(path, 'utf8');
    if (mention.test(source)) yield [path, source];
  }
}

/** The ratchets' tally: `count` over every file that mentions `mention`, and the ten files with the most. */
export function tally(
  files: readonly string[],
  mention: RegExp,
  count: (source: string, path: string) => number,
): { total: number; top: [string, number][] } {
  const per: [string, number][] = [];
  for (const [path, source] of mentioning(files, mention)) {
    const n = count(source, path);
    if (n) per.push([path, n]);
  }
  per.sort((a, b) => b[1] - a[1]);
  return { total: per.reduce((sum, [, n]) => sum + n, 0), top: per.slice(0, 10) };
}

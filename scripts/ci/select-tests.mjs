#!/usr/bin/env node
/**
 * Which unit-test files a pull request has to run (ci-checks.yml `test` job, `test-scope: affected`).
 *
 *   BASE_SHA=<sha> node scripts/ci/select-tests.mjs [--out <file>]
 *   CHANGED_FILES=lib/a.ts,components/b.tsx node scripts/ci/select-tests.mjs   # try a diff locally
 *
 * Prints, and writes to GITHUB_OUTPUT when it is set, `mode`:
 *   all   run the whole suite: something global changed, or the diff could not be read
 *   some  run the files listed in --out (one path per line)
 *   none  nothing a unit test can observe changed
 *
 * The answer must never be smaller than the truth, so every doubt widens it:
 *
 * 1. A change to anything every test depends on (the install, the Vitest/Vite/TypeScript configuration, the
 *    workflow that runs the unit tests and the setup action it installs with, the global setup and everything it
 *    imports, the database schema whose client lives in node_modules) runs everything (`GLOBAL`). The rest of `.github/`
 *    is code or data like any other: a test that imports a `.github/scripts` module reaches it through the graph (2),
 *    and one that reads a workflow or an action as data is a reader (3), which runs whatever changed.
 * 2. Otherwise the selection is every test file that reaches a changed file through the import graph. The graph is
 *    read from the sources on disk (generated files included), not from git, with the suite's own resolution: the
 *    `@/` and `@features/` paths, the aliases in vitest.aliases.mjs, extensionless and `.js`-for-`.ts` specifiers,
 *    `index` files and `?raw`-style queries. Static and dynamic imports, re-exports, `require`, `vi.mock` targets,
 *    `new URL(…, import.meta.url)` and `import.meta.glob` (expanded over the files on disk) are edges. A template
 *    import (`import(\`../features/${id}/feature\`)`) is expanded the way Vite does, as a glob; a computed one that
 *    cannot be (`import(name)`) makes its module unknowable, which is treated like reading the repository (3), and
 *    so does a file whose text does not lex. References are read with the comments blanked by a lexer that knows
 *    strings, templates and regular expressions (`blankComments`), so a `/*` in a string cannot hide an import. In a
 *    .tsx or .jsx file the references inside comments are edges too, since JSX text (`image/*`) can look like a
 *    comment's start to the lexer. A specifier that resolves to no file (a deleted module) still matches the
 *    changed path it named, and a glob still matches a changed path that is no longer on disk. A generated module
 *    that is built from its inputs rather than importing them (`GENERATED_FROM`) is a node that imports them,
 *    whether or not it is on disk. A changed `__snapshots__/<name>.snap` selects the test `<name>` beside the
 *    directory. A changed data file (not code, not Markdown, not under public/) that nothing imports selects the
 *    modules that name it in a string, and, unless one of them is a reader that runs (3), the tests in its
 *    directory and its parent's.
 * 3. Plus every test that can reach a module which reads the repository as data, at any depth: the import graph
 *    cannot see a file opened with `readFileSync`, listed with `readdirSync`/`globSync`, or a command run with
 *    `execSync`/`spawnSync`, so those tests run whatever changed. The detection is a pattern, like
 *    vitest.config.ts's NEEDS_OWN_REGISTRY, so a new such test is caught by itself (`READS_REPOSITORY`).
 * 4. Plus every changed test file itself.
 *
 * What it does not see is a test whose outcome depends on a file neither imported nor read by any module it
 * reaches (an environment variable, the clock). main, the nightly run and the run after a promoted merge
 * (deploy.yml) still run the whole suite, so a miss here is caught there, after the merge, not never.
 */
import { execFileSync } from 'node:child_process';
import { appendFileSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

/** A change to any of these can change the outcome of any test: run everything. */
export const GLOBAL = [
  /(^|\/)package\.json$/,
  /^pnpm-lock\.yaml$/,
  /^pnpm-workspace\.yaml$/,
  /^\.npmrc$/,
  /^\.nvmrc$/,
  /^patches\//,
  /^vitest[^/]*\.(ts|mts|mjs|js|cjs|json)$/,
  /^vite[^/]*\.(ts|mts|mjs|js|cjs)$/,
  /^tsconfig[^/]*\.json$/,
  /^(i18n-runtime-aliases|framer-motion-internals)\.mjs$/,
  // How the unit tests run (ci-checks.yml's test job, which web-ci.yml calls) and what installs for them.
  /^\.github\/workflows\/(web-ci|ci-checks)\.yml$/,
  /^\.github\/actions\/setup-deps\//,
  /^scripts\/ci\/select-tests\.mjs$/,
  /^scripts\/vitest-global-gen\.ts$/,
  /^testing\/[^/]*\.(ts|tsx|mts|mjs|js)$/,
  /(^|\/)(setup|vitest\.setup|test-setup)\.(ts|tsx|mts|mjs|js)$/,
];
/** The main suite's global setup: a change to anything it imports changes every run. */
const GLOBAL_SETUP = ['scripts/vitest-global-gen.ts'];

/**
 * A module that reads the repository at run time, or runs a command over it. The import graph cannot follow what
 * these open, so every test that reaches one runs whatever changed.
 */
export const READS_REPOSITORY =
  /\b(readFileSync|readFile|readdirSync|readdir|opendirSync|globSync|existsSync|statSync|lstatSync|createReadStream|execSync|execFileSync|spawnSync)\s*\(|['"`]git\s|['"](node:)?fs\/promises['"]|['"](node:)?child_process['"]/;
/**
 * Outside the tests and their helpers, reading files is common (a server reads /proc, an upload store reads its
 * directory), and only a read anchored in the checkout makes a module depend on repository files the graph cannot
 * see. So a source module counts as a reader when it also names the checkout: the working directory, its own
 * location, or git.
 */
export const NAMES_THE_CHECKOUT =
  /process\.cwd\(\)|import\.meta\.(dirname|filename|url)|\b__dirname\b|\b__filename\b|['"`]git\s/;
const TEST_SIDE = /(^|\/)(__tests__|__mocks__|testing)\/|\.test\.(ts|tsx|mts|js|mjs)$/;

/** In code, where the lexer has to look: a comment or regex start, a string, a template. Braces too inside `${}`. */
const CODE_STOP = /[/'"`]/g;
const CODE_STOP_IN_TEMPLATE = /[/'"`{}]/g;
/** A `/` after one of these words starts a regular expression, not a division. */
const REGEX_AFTER_WORD = new Set([
  'return',
  'typeof',
  'instanceof',
  'in',
  'of',
  'new',
  'delete',
  'void',
  'throw',
  'case',
  'do',
  'else',
  'yield',
  'await',
]);
const isWordChar = (code) =>
  (code >= 48 && code <= 57) ||
  (code >= 65 && code <= 90) ||
  (code >= 97 && code <= 122) ||
  code === 36 ||
  code === 95 ||
  code > 127;
const isSpace = (code) =>
  code === 32 ||
  code === 9 ||
  code === 10 ||
  code === 13 ||
  code === 11 ||
  code === 12 ||
  code === 0xa0 ||
  code === 0xfeff;

/**
 * The text with every comment blanked, so prose that mentions `import (…)`, `git mv` or a `/*` glob is not read as
 * code, and a comment inside an import's braces does not hide the import. A small lexer: it skips strings, template
 * literals (with `${}` nesting) and regular expression literals, and replaces each comment's characters with spaces,
 * keeping its line breaks, so offsets and lines stay where they were.
 *
 * `ok` is false when the text does not lex (an unterminated comment or template): the caller then treats the file as
 * one the graph cannot see into, which widens the answer. A quote that does not close on its line ends at the line
 * break (JSX text such as `Don't` is not a string), so a misread can only reach the end of that line.
 *
 * `comments` is the original text of each blanked comment. JSX text is not code (`<p>Accepts image/* files</p>`), so
 * in a .tsx file a `/*` there, or a lone backtick that shifts which `/*` is read as code, blanks code up to the next
 * comment end; the caller reads references from these too (`selectTests`).
 * @param {string} source
 * @returns {{ text: string, ok: boolean, comments: string[] }}
 */
export function blankComments(source) {
  const n = source.length;
  const parts = [];
  const comments = [];
  let last = 0;
  let commentStart = -1;
  let commentEnd = -1;
  const blank = (start, end) => {
    const comment = source.slice(start, end);
    comments.push(comment);
    parts.push(
      source.slice(last, start),
      /[\r\n]/.test(comment) ? comment.replace(/[^\r\n]/g, ' ') : ' '.repeat(comment.length),
    );
    last = end;
    commentStart = start;
    commentEnd = end;
  };
  const lineEnd = (from) => {
    const at = source.indexOf('\n', from);
    return at < 0 ? n : at;
  };
  /** `${` depth stack: one entry per open substitution, counting the plain braces opened inside it. */
  const braces = [];
  /** From just inside a template's text: the index after its closing backtick or after a `${`, or -1. */
  const template = (from) => {
    for (let j = from; j < n; j++) {
      const c = source.charCodeAt(j);
      if (c === 92)
        j++; // backslash
      else if (c === 96)
        return j + 1; // backtick
      else if (c === 36 && source.charCodeAt(j + 1) === 123) {
        braces.push(0);
        return j + 2;
      }
    }
    return -1;
  };
  /** Whether a `/` at `at` can start a regular expression, from the code before it. */
  const regexAllowed = (at) => {
    let k = at - 1;
    for (;;) {
      while (k >= 0 && isSpace(source.charCodeAt(k))) k--;
      if (k >= commentStart && k < commentEnd) k = commentStart - 1;
      else break;
    }
    if (k < 0) return true;
    const code = source.charCodeAt(k);
    if (isWordChar(code)) {
      let start = k;
      while (start > 0 && isWordChar(source.charCodeAt(start - 1))) start--;
      return source.charCodeAt(start - 1) !== 46 && REGEX_AFTER_WORD.has(source.slice(start, k + 1));
    }
    // `)`/`]` end a value; a quote or backtick ends a string; `<` before `/` is a JSX closing tag. After `}` a
    // regular expression starts a statement, on its own line; on the same line it is JSX text (`{a} / {b}`).
    if (code === 125) return source.slice(k, at).includes('\n');
    return !')]\'"`</'.includes(source[k]);
  };
  /** The index after a regular expression literal starting at `at`, or -1 when none closes on this line. */
  const regex = (at) => {
    let inClass = false;
    for (let j = at + 1; j < n; j++) {
      const c = source.charCodeAt(j);
      if (c === 10 || c === 13) return -1;
      if (c === 92) j++;
      else if (c === 91) inClass = true;
      else if (c === 93) inClass = false;
      else if (c === 47 && !inClass) {
        j++;
        while (j < n && isWordChar(source.charCodeAt(j))) j++;
        return j;
      }
    }
    return -1;
  };

  let ok = true;
  let i = 0;
  if (source.startsWith('#!')) {
    blank(0, lineEnd(0));
    i = last;
  }
  while (i < n) {
    const stop = braces.length ? CODE_STOP_IN_TEMPLATE : CODE_STOP;
    stop.lastIndex = i;
    const match = stop.exec(source);
    if (!match) break;
    i = match.index;
    const c = source.charCodeAt(i);
    if (c === 47) {
      const next = source.charCodeAt(i + 1);
      if (next === 47) {
        blank(i, lineEnd(i));
        i = last;
      } else if (next === 42) {
        const end = source.indexOf('*/', i + 2);
        if (end < 0) {
          ok = false;
          break;
        }
        blank(i, end + 2);
        i = last;
      } else {
        const end = regexAllowed(i) ? regex(i) : -1;
        i = end > 0 ? end : i + 1;
      }
    } else if (c === 39 || c === 34) {
      let j = i + 1;
      for (; j < n; j++) {
        const d = source.charCodeAt(j);
        if (d === 92) j++;
        else if (d === c) {
          j++;
          break;
        } else if (d === 10) break;
      }
      i = j;
    } else if (c === 96) {
      i = template(i + 1);
      if (i < 0) {
        ok = false;
        break;
      }
    } else if (c === 123) {
      braces[braces.length - 1]++;
      i++;
    } else {
      // `}`: closes a plain brace, or the innermost `${`, which resumes its template.
      if (braces[braces.length - 1] > 0) {
        braces[braces.length - 1]--;
        i++;
      } else {
        braces.pop();
        i = template(i + 1);
        if (i < 0) {
          ok = false;
          break;
        }
      }
    }
  }
  if (braces.length) ok = false;
  parts.push(source.slice(last));
  return { text: parts.join(''), ok, comments };
}

/** Whether a module's own text makes it read the repository as data. */
export function readsRepository(file, source) {
  if (!READS_REPOSITORY.test(source)) return false;
  return TEST_SIDE.test(file) || NAMES_THE_CHECKOUT.test(source);
}

const CODE = /\.(ts|tsx|mts|cts|js|jsx|mjs|cjs)$/;
const TEST = /\.test\.(ts|tsx)$/;
const RESOLVE_EXTENSIONS = ['.ts', '.tsx', '.mts', '.cts', '.js', '.jsx', '.mjs', '.cjs', '.json'];
/** Never part of the graph: dependencies, build output, caches, agent worktrees. */
const SKIP_DIRS = new Set([
  'node_modules',
  '.git',
  '.output',
  '.cache',
  'dist',
  'dist-server',
  'coverage',
  '.tanstack',
  '.vinxi',
  '.next',
  'worktrees',
  'target',
]);

export function isGlobalChange(file) {
  return GLOBAL.some((pattern) => pattern.test(file));
}

/** A template literal's static parts joined by `*`, the way Vite's dynamic-import-vars reads it; null if it starts computed. */
function templateToGlob(body) {
  if (!body.includes('${')) return { literal: body };
  if (body.startsWith('${')) return null;
  return { glob: body.replace(/\$\{[^}]*\}/g, '*') };
}

/**
 * Every module reference in a source file, read from its text with the comments blanked (`blankComments`).
 * `globs` are `import.meta.glob` patterns, matched as written; `templates` are template imports read as globs, which
 * Vite also resolves without an extension or to an `index` file.
 * @param {string} source
 * @returns {{ specifiers: string[], globs: string[], templates: string[], computed: boolean }}
 */
export function extractReferences(source) {
  const specifiers = [];
  const globs = [];
  const templates = [];
  let computed = false;
  const add = (quote, body) => {
    if (quote !== '`') return void specifiers.push(body);
    const parsed = templateToGlob(body);
    if (!parsed) computed = true;
    else if (parsed.literal !== undefined) specifiers.push(parsed.literal);
    else templates.push(parsed.glob);
  };
  for (const m of source.matchAll(/(?:^|[^.\w$])(?:import|export)\s*(?:[\w*{}\s,$]+?\s*from\s*)?(['"])([^'"\n]+)\1/g))
    specifiers.push(m[2]);
  for (const m of source.matchAll(/(?:^|[^.\w$])(?:import|require)\s*\(\s*(['"`])((?:(?!\1)[^\\\n]|\\.)*)\1\s*[,)]/g))
    add(m[1], m[2]);
  // `import(name)` or `require(name)`: the target is computed at run time.
  if (/(?:^|[^.\w$])(?:import|require)\s*\(\s*(?![\s'"`)])/.test(source)) computed = true;
  for (const m of source.matchAll(
    /\bvi\.(?:mock|doMock|unmock|doUnmock|importActual|importMock)\s*(?:<[^>]*>)?\s*\(\s*(['"`])((?:(?!\1)[^\\\n]|\\.)*)\1/g,
  ))
    add(m[1], m[2]);
  for (const m of source.matchAll(/new\s+URL\(\s*(['"`])((?:(?!\1)[^\\\n]|\\.)*)\1\s*,\s*import\.meta\.url/g))
    add(m[1], m[2]);
  for (const m of source.matchAll(/import\.meta\.glob(?:<[^>]*>)?\s*\(\s*(\[[^\]]*\]|(['"`])[^'"`]*\2)/g)) {
    for (const lit of m[1].matchAll(/(['"`])([^'"`]*)\1/g)) if (!lit[2].startsWith('!')) globs.push(lit[2]);
  }
  return { specifiers, globs, templates, computed };
}

/**
 * Resolves specifiers the way the suite does. `files` is every file on disk (repository-relative, `/`-separated).
 * Returns the resolved file, or `{ missing: stem }` for a local specifier that names no file (a deleted module).
 */
export function createResolver(files, aliases = {}, root = process.cwd()) {
  const aliasEntries = Object.entries(aliases)
    .map(([key, target]) => [key, path.relative(root, target).split(path.sep).join('/')])
    .sort((a, b) => b[0].length - a[0].length);
  const tryFile = (candidate) => {
    const clean = path.posix.normalize(candidate);
    if (clean.startsWith('..')) return null;
    if (files.has(clean)) return clean;
    const stem = clean.replace(/\.(js|jsx|mjs|cjs)$/, '');
    for (const ext of RESOLVE_EXTENSIONS) {
      if (files.has(stem + ext)) return stem + ext;
      if (files.has(clean + ext)) return clean + ext;
    }
    for (const ext of RESOLVE_EXTENSIONS) if (files.has(`${clean}/index${ext}`)) return `${clean}/index${ext}`;
    return null;
  };
  /** Where a specifier points, repository-relative, before any file is looked for; null for a package. */
  const locate = (from, spec) => {
    if (spec.startsWith('./') || spec.startsWith('../') || spec === '.' || spec === '..')
      return path.posix.join(path.posix.dirname(from), spec);
    if (spec.startsWith('/')) return spec.slice(1);
    for (const [key, dest] of aliasEntries) {
      if (spec === key) return dest;
      if (spec.startsWith(`${key}/`)) return path.posix.join(dest, spec.slice(key.length + 1));
    }
    return null;
  };
  const resolve = (from, specifier) => {
    const spec = specifier.split('?')[0];
    if (!spec) return null;
    const target = locate(from, spec);
    if (target === null) return null; // a package: covered by the install inputs in GLOBAL
    if (target.startsWith('node_modules/') || target.includes('/node_modules/')) return null;
    return (
      tryFile(target) ?? {
        missing: path.posix.normalize(target).replace(/\.(ts|tsx|mts|cts|js|jsx|mjs|cjs|json)$/, ''),
      }
    );
  };
  /** A glob or template pattern made repository-relative, aliases included; a bare one reads as relative. */
  resolve.pattern = (from, pattern) =>
    path.posix.normalize(locate(from, pattern) ?? path.posix.join(path.posix.dirname(from), pattern));
  return resolve;
}

/**
 * Generated modules that no import links to what they are generated from: the generator reads its inputs from disk.
 * Each is a node of the graph that imports its inputs (paths or globs), whether or not it is on disk; it is not in git,
 * and on a node_modules cache hit no install has written it before the selection runs. A test that runs the generated
 * code then reaches the sources it was built from.
 *
 * These are the outputs of `pnpm gen:code` and the main suite's global setup (scripts/vitest-global-gen.ts); the test
 * checks the list against both. The other generated files are linked already: lib/api/route-table.server.ts, the
 * i18n catalogs and lib/images/variants.gen.ts are committed (a stale one is in the diff, or a check test that reads
 * the repository catches it), and docs/_generated/facts is only read with `readFileSync`, by modules that count as
 * readers.
 */
export const GENERATED_FROM = {
  // scripts/build-prepaint.ts bundles these two with esbuild; their imports carry the rest of lib/prepaint/.
  'lib/prepaint/generated.ts': ['lib/prepaint/entry.ts', 'lib/prepaint/body-entry.ts'],
  // scripts/gen-route-tree.ts: TanStack's generator over app/routes/ (it imports every route file when on disk).
  'app/routeTree.gen.ts': ['app/routes/**'],
};

const CODE_EXTENSION = /\.(ts|tsx|mts|cts|js|jsx|mjs|cjs|json)$/;
const JSX = /\.(tsx|jsx)$/;
/** A quoted string with no space in it: a candidate file name or path. */
const PATH_LITERAL = /(['"`])([^'"`\s\\]+)\1/g;
const SNAPSHOT = /^(.*\/)?__snapshots__\/([^/]+)\.snap$/;
/** The directory a path's tests sit in, or beside: `` for the repository root. */
const dirOf = (file) => {
  const dir = path.posix.dirname(file);
  return dir === '.' ? '' : dir;
};

/**
 * What a module's text says, whatever file changed: kept by its text, so a second selection in one process (the test
 * makes several over the whole checkout) does not lex every file again.
 * @type {Map<string, { source: string, ok: boolean, comments: string[], references: ReturnType<typeof extractReferences> }>}
 */
const parsedTexts = new Map();
function parseText(text) {
  let parsed = parsedTexts.get(text);
  if (!parsed) {
    const { text: source, ok, comments } = blankComments(text);
    parsedTexts.set(text, (parsed = { source, ok, comments, references: extractReferences(source) }));
  }
  return parsed;
}

/**
 * The decision, from the changed paths and the sources on disk.
 * `exclude` is the main suite's EXCLUDE (vitest.config.ts): a test another suite owns is never selected or counted.
 * @param {{ changed: string[], sources: Map<string, string>, files: Set<string>, aliases?: Record<string, string>, exclude?: string[], root?: string, maxShare?: number }} input
 * @returns {{ mode: 'all' | 'some' | 'none', reason: string, tests: string[] }}
 */
export function selectTests({
  changed,
  sources,
  files,
  aliases = {},
  exclude = [],
  root = process.cwd(),
  maxShare = 0.85,
}) {
  if (!changed.length) return { mode: 'all', reason: 'no changed files were read', tests: [] };
  const global = changed.find(isGlobalChange);
  if (global) return { mode: 'all', reason: `${global} changes every test`, tests: [] };

  const resolve = createResolver(files, aliases, root);
  /** reverse edges: file -> modules that reference it */
  const importers = new Map();
  const missingImporters = new Map();
  const forward = new Map();
  const edge = (to, from) => {
    if (!importers.has(to)) importers.set(to, new Set());
    importers.get(to).add(from);
    if (!forward.has(from)) forward.set(from, new Set());
    forward.get(from).add(to);
  };
  /**
   * Every glob with the module that holds it. A glob makes edges only to the files on disk, so a deleted file it
   * matched is found here instead. `stem`: a template import, which also matches a path without its extension.
   */
  const globRecords = [];
  const fileList = [...files];
  const addGlob = (glob, importer, stem) => {
    const prefix = globPrefix(glob);
    globRecords.push({ glob, importer, stem, prefix });
    for (const candidate of fileList)
      if (candidate.startsWith(prefix) && globMatches(candidate, glob, stem)) edge(candidate, importer);
  };
  const generatedByStem = new Map(Object.keys(GENERATED_FROM).map((out) => [out.replace(CODE_EXTENSION, ''), out]));
  for (const [out, inputs] of Object.entries(GENERATED_FROM)) for (const input of inputs) addGlob(input, out, false);

  const readers = new Set();
  for (const [file, text] of sources) {
    const { source, ok, comments, references } = parseText(text);
    // Text that does not lex cannot be read for references: count it as a reader, which runs its tests always.
    if (!ok) readers.add(file);
    if (readsRepository(file, source)) readers.add(file);
    const { computed } = references;
    const [specifiers, globs, templates] = [[...references.specifiers], [...references.globs], [...references.templates]];
    if (computed) readers.add(file);
    // In JSX the lexer can take text for a comment's start and blank real code (`blankComments`), so the references
    // written in a .tsx file's comments are edges too. Only edges: a comment's prose never makes the file a reader.
    // A commented-out import costs one extra edge.
    if (JSX.test(file)) {
      for (const comment of comments) {
        const more = extractReferences(comment);
        specifiers.push(...more.specifiers);
        globs.push(...more.globs);
        templates.push(...more.templates);
      }
    }
    for (const spec of specifiers) {
      const hit = resolve(file, spec);
      if (!hit) continue;
      if (typeof hit === 'string') edge(hit, file);
      else if (generatedByStem.has(hit.missing)) edge(generatedByStem.get(hit.missing), file);
      else {
        if (!missingImporters.has(hit.missing)) missingImporters.set(hit.missing, new Set());
        missingImporters.get(hit.missing).add(file);
      }
    }
    for (const pattern of globs) addGlob(resolve.pattern(file, pattern), file, false);
    for (const pattern of templates) addGlob(resolve.pattern(file, pattern), file, true);
  }

  // The global setup's own imports are global too.
  const setupClosure = new Set();
  const stack = [...GLOBAL_SETUP];
  while (stack.length) {
    const file = stack.pop();
    if (setupClosure.has(file)) continue;
    setupClosure.add(file);
    for (const next of forward.get(file) ?? []) stack.push(next);
  }
  const setupHit = changed.find((file) => setupClosure.has(file));
  if (setupHit) return { mode: 'all', reason: `${setupHit} is imported by the global setup`, tests: [] };

  const reach = (roots) => {
    const seen = new Set();
    const queue = [...roots];
    while (queue.length) {
      const file = queue.pop();
      if (seen.has(file)) continue;
      seen.add(file);
      for (const from of importers.get(file) ?? []) queue.push(from);
    }
    return seen;
  };
  const inSuite = (file) => TEST.test(file) && files.has(file) && !exclude.some((glob) => matchesGlob(file, glob));
  const allTests = fileList.filter(inSuite);
  /** The in-suite tests in a directory and its `__tests__`. */
  const testsIn = (dir) => {
    const own = dir ? `${dir}/__tests__` : '__tests__';
    return allTests.filter((test) => {
      const at = dirOf(test);
      return at === dir || at === own;
    });
  };

  /** Every module that reads the repository or reaches one that does: the tests among them run whatever changed. */
  const readerReach = reach(readers);
  /** Whether a module runs whatever changed: it reaches a reader, and an in-suite test reaches it. */
  const alwaysRuns = (file) => readerReach.has(file) && [...reach([file])].some(inSuite);
  /**
   * The modules that name a data file in a string: by its repository path, by a path that resolves to it from the
   * module's directory, or, from a module in the directories the widening below would run, by its base name. A
   * basename alone elsewhere in the repository may name another file of that name, so it does not count.
   */
  const namersOf = (file) => {
    const base = path.posix.basename(file);
    const dir = dirOf(file);
    const near = new Set([dir, dir ? `${dir}/__tests__` : '__tests__']);
    if (dir) for (const up of [dirOf(dir), dirOf(dir) ? `${dirOf(dir)}/__tests__` : '__tests__']) near.add(up);
    const out = [];
    for (const [module, text] of sources) {
      if (!text.includes(base)) continue;
      for (const m of parseText(text).source.matchAll(PATH_LITERAL)) {
        const literal = m[2];
        if (path.posix.basename(literal) !== base) continue;
        if (
          literal === file ||
          path.posix.join(dirOf(module), literal) === file ||
          (literal === base && near.has(dirOf(module)))
        ) {
          out.push(module);
          break;
        }
      }
    }
    return out;
  };

  const changedRoots = [];
  for (const file of changed) {
    changedRoots.push(file);
    let referenced = importers.has(file);
    const stem = file.replace(CODE_EXTENSION, '');
    for (const key of [stem, stem.replace(/\/index$/, '')]) {
      for (const from of missingImporters.get(key) ?? []) {
        changedRoots.push(from);
        referenced = true;
      }
    }
    // A glob that matched the path, whether the file is still on disk or was deleted.
    for (const { glob, importer, stem: byStem, prefix } of globRecords) {
      if (!file.startsWith(prefix) || !globMatches(file, glob, byStem)) continue;
      changedRoots.push(importer);
      referenced = true;
    }
    // A snapshot belongs to the test file beside its __snapshots__ directory.
    const snapshot = SNAPSHOT.exec(file);
    if (snapshot) changedRoots.push(`${snapshot[1] ?? ''}${snapshot[2]}`);
    // A data file nothing imports may still be read by a test near it without the test's own code reading it (a
    // file snapshot, a fixture a library loads by name): run the tests in its directory and its parent's, each with
    // its __tests__. Not Markdown: prose is observed only by a test that reads it (a reader, run always) or
    // imports it (`?raw`, an edge), and a guide's edit would otherwise run every test beside it. Not a snapshot,
    // whose owner is a root above. Not a file a reader that runs names (a ratchet's baseline JSON): that reader runs
    // whatever changed, and the modules that name it are roots.
    if (!referenced && !snapshot && !CODE.test(file) && !file.endsWith('.md') && !file.startsWith('public/')) {
      const namers = namersOf(file);
      changedRoots.push(...namers);
      if (!namers.some(alwaysRuns)) {
        const dir = dirOf(file);
        changedRoots.push(...testsIn(dir));
        if (dir) changedRoots.push(...testsIn(dirOf(dir)));
      }
    }
  }
  const selected = new Set();
  for (const file of reach(changedRoots)) if (inSuite(file)) selected.add(file);
  const fromChanges = selected.size;
  for (const file of readerReach) if (inSuite(file)) selected.add(file);
  if (!selected.size) return { mode: 'none', reason: 'no test reaches a changed file', tests: [] };
  if (selected.size >= allTests.length * maxShare)
    return { mode: 'all', reason: `${selected.size} of ${allTests.length} test files are affected`, tests: [] };
  return {
    mode: 'some',
    reason: `${selected.size} of ${allTests.length} test files (${fromChanges} reach a changed file, the rest read the repository)`,
    tests: [...selected].sort(),
  };
}

/** The directories a glob names before its first pattern character: every path it matches starts with them. */
function globPrefix(glob) {
  const special = glob.search(/[*?[\]{}()!+@]/);
  if (special < 0) return glob;
  return glob.slice(0, glob.lastIndexOf('/', special) + 1);
}

/**
 * `path.posix.matchesGlob`, which builds the glob's pattern again on every call: asked only for a path that starts with
 * the glob's literal directories, and each answer is kept (glob -> path -> answer).
 * @type {Map<string, { prefix: string, answers: Map<string, boolean> }>}
 */
const globAnswers = new Map();
function matchesGlob(file, glob) {
  let known = globAnswers.get(glob);
  if (!known) globAnswers.set(glob, (known = { prefix: globPrefix(glob), answers: new Map() }));
  if (!file.startsWith(known.prefix)) return false;
  let answer = known.answers.get(file);
  if (answer === undefined) known.answers.set(file, (answer = path.posix.matchesGlob(file, glob)));
  return answer;
}

/** Whether a path matches a glob; for a template import (`stem`), also the path without its extension or `/index`. */
function globMatches(file, glob, stem) {
  if (matchesGlob(file, glob)) return true;
  if (!stem || !CODE_EXTENSION.test(file)) return false;
  const bare = file.replace(CODE_EXTENSION, '');
  return (
    matchesGlob(bare, glob) || (bare.endsWith('/index') && matchesGlob(bare.slice(0, -6), glob))
  );
}

/** Every file on disk under `root`, repository-relative, minus dependencies and build output. */
export function listFiles(root) {
  const out = [];
  const walk = (dir) => {
    for (const entry of readdirSync(path.join(root, dir), { withFileTypes: true })) {
      if (entry.isDirectory()) {
        if (SKIP_DIRS.has(entry.name) || entry.name.startsWith('bazel-')) continue;
        walk(dir ? `${dir}/${entry.name}` : entry.name);
      } else if (entry.isFile() || entry.isSymbolicLink()) out.push(dir ? `${dir}/${entry.name}` : entry.name);
    }
  };
  walk('');
  return out;
}

function changedFiles(base) {
  if (!base || !/^[0-9a-f]{40}$/.test(base)) return null;
  try {
    return execFileSync('git', ['-c', 'diff.renames=false', 'diff', '--name-only', '-z', base, 'HEAD'], {
      encoding: 'utf8',
      maxBuffer: 64 * 1024 * 1024,
    })
      .split('\0')
      .filter(Boolean);
  } catch {
    return null;
  }
}

async function main() {
  const root = process.cwd();
  const outIndex = process.argv.indexOf('--out');
  const out = outIndex > 0 ? process.argv[outIndex + 1] : null;
  const started = Date.now();
  let result;
  // CHANGED_FILES (comma or newline separated) stands in for the diff, to try a selection locally.
  const changed = process.env.CHANGED_FILES
    ? process.env.CHANGED_FILES.split(/[,\n]/)
        .map((file) => file.trim())
        .filter(Boolean)
    : changedFiles(process.env.BASE_SHA);
  if (!changed) result = { mode: 'all', reason: 'the diff against the base could not be read', tests: [] };
  else if (changed.some(isGlobalChange)) result = selectTests({ changed, sources: new Map(), files: new Set() });
  else {
    const files = listFiles(root);
    const sources = new Map();
    for (const file of files) {
      if (!CODE.test(file) || file.startsWith('public/')) continue;
      try {
        if (statSync(path.join(root, file)).size > 4 * 1024 * 1024) continue;
        sources.set(file, readFileSync(path.join(root, file), 'utf8'));
      } catch {
        /* a broken link reads as no source */
      }
    }
    const { uiTestAliases } = await import(pathToFileURL(path.join(root, 'vitest.aliases.mjs')).href);
    // Node strips the config's types itself; EXCLUDE is the list the suite collects by.
    const { EXCLUDE } = await import(pathToFileURL(path.join(root, 'vitest.config.ts')).href);
    result = selectTests({ changed, sources, files: new Set(files), aliases: uiTestAliases, exclude: EXCLUDE, root });
  }
  if (out) writeFileSync(out, result.tests.map((file) => `${file}\n`).join(''));
  process.stdout.write(`select-tests: ${result.mode} (${result.reason}) in ${Date.now() - started} ms\n`);
  if (changed) process.stdout.write(`select-tests: ${changed.length} changed file(s)\n`);
  if (process.env.GITHUB_OUTPUT)
    appendFileSync(process.env.GITHUB_OUTPUT, `mode=${result.mode}\ncount=${result.tests.length}\n`);
}

if (process.argv[1] && pathToFileURL(path.resolve(process.argv[1])).href === import.meta.url) {
  main().catch((error) => {
    // A selector that fails must widen, never narrow: report `all` and let the job run everything.
    process.stdout.write(
      `::warning::select-tests failed (${error instanceof Error ? error.message : error}); running the whole suite.\n`,
    );
    if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, 'mode=all\ncount=0\n');
  });
}

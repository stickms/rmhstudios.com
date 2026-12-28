// Fails when a declaration file the TypeScript projects emitted imports a package that does not resolve from the root.
//
// Why: `pnpm typecheck` builds several projects (tsconfig.json), and each sees the ones below it through the declarations
// they emit into .cache/tsc. TypeScript writes an inferred type's name with whatever specifier reaches it, including a
// package that is only a dependency of a dependency (the route tree's types come from @tanstack/router-core, which
// @tanstack/react-router depends on). pnpm does not link such a package at the root, so from the project above, that
// import resolves to nothing, and with skipLibCheck the type is `any` with no error: every route in the tests was
// untyped until pnpm-workspace.yaml hoisted it. This check makes that a failure. The fix is to hoist the package in pnpm-workspace.yaml (the copy
// the dependency uses), or to add it to package.json if the code names it itself.
//
//   node .github/scripts/check-declaration-imports.mjs [.cache/tsc]
//
// Resolves: relative and `@/` paths (the projects' own output), Node's built-ins, any package linked in the root's
// node_modules, and the modules the repository's ambient declaration files declare (`declare module 'x'`).
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { builtinModules } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

/**
 * The module specifiers a declaration file imports: `import`/`export ... from`, bare `import 'x'`, and `import('x')`
 * type queries. Comments are removed first; their prose often reads "from 'somewhere'".
 * @param {string} text
 * @returns {string[]}
 */
export function declarationImports(text) {
  const code = text.replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '');
  const found = [];
  const patterns = [
    /^\s*(?:import|export)\s+(?:type\s+)?(?:\*(?:\s+as\s+[\w$]+)?|\{[^}]*\}|[\w$]+(?:\s*,\s*(?:\{[^}]*\}|\*\s+as\s+[\w$]+))?)\s+from\s+["']([^"']+)["']/gm,
    /^\s*import\s+["']([^"']+)["']/gm,
    /\bimport\(\s*["']([^"']+)["']\s*\)/g,
  ];
  for (const re of patterns) for (const m of code.matchAll(re)) found.push(m[1]);
  return found;
}

/**
 * The package a bare specifier names (`@scope/name/sub` → `@scope/name`, `name/sub` → `name`).
 * @param {string} spec
 */
export function packageOf(spec) {
  const parts = spec.split('/');
  return spec.startsWith('@') ? parts.slice(0, 2).join('/') : parts[0];
}

/**
 * Whether `spec` resolves from the repository root.
 * @param {string} spec
 * @param {{ root: string, ambient: Set<string> }} context
 */
export function resolves(spec, { root, ambient }) {
  if (spec.startsWith('.') || spec.startsWith('/') || spec.startsWith('@/') || spec.startsWith('@features/'))
    return true;
  if (spec.startsWith('node:') || builtinModules.includes(spec) || builtinModules.includes(packageOf(spec)))
    return true;
  if (ambient.has(spec)) return true;
  return existsSync(path.join(root, 'node_modules', packageOf(spec)));
}

/**
 * The module names the repository's own `.d.ts` files declare (`declare module 'qrcode-generator'`).
 * @param {string} root
 */
export function ambientModules(root) {
  const names = new Set();
  const walk = (dir) => {
    for (const entry of readdirSync(dir, { withFileTypes: true })) {
      if (entry.name.startsWith('.') || entry.name === 'node_modules' || entry.name.startsWith('bazel-')) continue;
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) walk(full);
      else if (entry.name.endsWith('.d.ts')) {
        for (const m of readFileSync(full, 'utf8').matchAll(/^\s*declare\s+module\s+["']([^"']+)["']/gm))
          names.add(m[1]);
      }
    }
  };
  walk(root);
  return names;
}

/** @param {string} dir */
function declarationFiles(dir, out = []) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) declarationFiles(full, out);
    else if (entry.name.endsWith('.d.ts')) out.push(full);
  }
  return out;
}

/**
 * Whether a declaration is left over from a source file that is gone: tsc deletes no output, and a kept or restored
 * `.cache/tsc` still has it.
 * @param {string} file
 * @param {string} outDir
 * @param {string} root
 */
function isStale(file, outDir, root) {
  const [, ...rest] = path.relative(outDir, file).split(path.sep);
  const source = path.join(root, ...rest).replace(/\.d\.ts$/, '');
  return !['.ts', '.tsx', '.js', '.jsx', '.d.ts'].some((ext) => existsSync(source + ext));
}

/**
 * Every unresolved specifier with the first declaration file that imports it.
 * @param {string} outDir
 * @param {string} root
 * @returns {Map<string, string>}
 */
export function unresolvedImports(outDir, root) {
  const context = { root, ambient: ambientModules(root) };
  const missing = new Map();
  for (const file of declarationFiles(outDir)) {
    if (isStale(file, outDir, root)) continue;
    for (const spec of declarationImports(readFileSync(file, 'utf8'))) {
      if (!missing.has(spec) && !resolves(spec, context)) missing.set(spec, path.relative(root, file));
    }
  }
  return missing;
}

function main() {
  const root = process.cwd();
  const outDir = path.resolve(root, process.argv[2] ?? '.cache/tsc');
  if (!existsSync(outDir) || !statSync(outDir).isDirectory()) {
    process.stderr.write(
      `check-declaration-imports: ${path.relative(root, outDir)} does not exist; run tsc -b first.\n`,
    );
    process.exit(2);
  }
  const missing = unresolvedImports(outDir, root);
  if (missing.size === 0) {
    process.stdout.write('check-declaration-imports: every package the declarations import resolves.\n');
    return;
  }
  for (const [spec, file] of missing) {
    process.stdout.write(
      `::error title=Declaration import does not resolve::${file} imports "${spec}", which is not linked at the root, so ` +
        `every project above sees its types as any. Hoist ${packageOf(spec)} in pnpm-workspace.yaml (publicHoistPattern).\n`,
    );
  }
  process.exit(1);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) main();

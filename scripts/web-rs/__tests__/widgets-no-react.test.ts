/**
 * The widgets Rust pages load stay free of React (docs/no-react.md, task 5): each is bundled as a browser would get
 * it, packages included, and no import on the way may be of React, TanStack or react-i18next. `framer-motion` is the one
 * named exception: it is not walked into, though it brings React with it.
 */
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { build } from "esbuild";
import { describe, expect, it } from "vitest";
import { widgetInputs } from "../../../vite.islands.config";

const ROOT = join(import.meta.dirname, "../../..");
const BANNED = /^(react|react-dom|react-i18next)($|\/)|^@tanstack\//;
const EXCEPTION = /^framer-motion($|\/)/;
/** The one widget that is React, which no Rust page loads. */
const REACT_WIDGETS = ["reading"];

const all = widgetInputs(ROOT);
const rust = Object.entries(all).filter(([id]) => !REACT_WIDGETS.includes(id));

/** Each banned import the entry reaches, as `<package> from <file>`. */
async function banned(entry: string): Promise<string[]> {
  const found = new Set<string>();
  // A worker is a script of its own, walked after the one that starts it.
  const workers = new Set<string>();
  await build({
    absWorkingDir: ROOT,
    entryPoints: [entry],
    bundle: true,
    write: false,
    outdir: "out",
    format: "esm",
    splitting: true,
    platform: "browser",
    jsx: "automatic",
    logLevel: "silent",
    plugins: [
      {
        name: "no-react",
        setup(b) {
          b.onResolve({ filter: BANNED }, ({ path, importer }) => {
            found.add(`${path} from ${importer.replace(`${ROOT}/`, "")}`);
            return { path, external: true };
          });
          b.onResolve({ filter: EXCEPTION }, ({ path }) => ({
            path,
            external: true,
          }));
          // The build empties server modules (vite.shared.ts).
          b.onResolve({ filter: /\.server(\.[jt]sx?)?$/ }, ({ path }) => ({
            path,
            namespace: "empty",
          }));
          b.onResolve(
            { filter: /\?.*worker/ },
            async ({ path, resolveDir, kind }) => {
              const worker = await b.resolve(path.split("?")[0]!, {
                resolveDir,
                kind,
              });
              if (worker.errors.length) return { errors: worker.errors };
              workers.add(worker.path);
              return { path, namespace: "empty" };
            },
          );
          // Styles, pictures, addresses and raw text bring no modules.
          b.onResolve(
            { filter: /\.(css|svg|png|jpe?g|webp|woff2?)$|\?(url|raw)$/ },
            ({ path }) => ({
              path,
              namespace: "empty",
            }),
          );
          b.onLoad({ filter: /.*/, namespace: "empty" }, () => ({
            // CommonJS, so that any name may be imported from it.
            contents: "module.exports = {};",
            loader: "js",
          }));
        },
      },
    ],
  });
  for (const worker of workers)
    for (const one of await banned(worker)) found.add(one);
  return [...found].sort();
}

describe("the widgets Rust loads", () => {
  it("are every widget the bridge names", () => {
    const bridge = readFileSync(join(ROOT, "scripts/web-rs/bridge.ts"), "utf8");
    const named = [...bridge.matchAll(/widget\('([^']+)'\)/g)].map(
      (match) => match[1],
    );
    expect(named.length).toBeGreaterThan(0);
    const walked = rust.map(([, entry]) => entry);
    expect(named.filter((entry) => !walked.includes(entry!))).toEqual([]);
  });

  it.each(rust)("%s imports no React", async (_, entry) => {
    expect(await banned(entry)).toEqual([]);
  });

  it("is a walk that sees React where it is", async () => {
    expect(await banned(all.reading!)).not.toEqual([]);
  });
});

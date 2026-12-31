/**
 * Would Tailwind over `.rs` alone lose a rule (docs/no-react.md, task 4)? Compiles `app/site-tier.css` as Vite does and
 * again with only web-rs's Rust as its source, then prints each rule the second lacks whose class the Rust can put
 * together: from a `format!` string (`"bg-{tone}"`) or a prefix that ends with a dash. Writes no CSS.
 *
 * A class a `.rs` file spells whole is scanned either way. Classes that only reach a page from TypeScript (widgets,
 * markup drawn by React into web-rs.json) are not what this asks about; they are counted, not listed.
 *
 * Usage: pnpm exec tsx scripts/web-rs/tailwind-rs.ts
 */
import { globSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const root = join(import.meta.dirname, "../..");
const sheet = join(root, "app/site-tier.css");

// Tailwind's own packages are those its Vite plugin uses.
const plugin = createRequire(
  createRequire(import.meta.url).resolve("@tailwindcss/vite"),
);
const load = async <T>(name: string) =>
  (await import(pathToFileURL(plugin.resolve(name)).href)) as T & {
    default?: T;
  };

type Source = { base: string; pattern: string; negated: boolean };
type Compiler = {
  root: null | "none" | { base: string; pattern: string };
  sources: Source[];
};
type Options = { base: string; onDependency: (path: string) => void };
const node = await load<{
  compile: (css: string, options: Options) => Promise<Compiler>;
  __unstable__loadDesignSystem: (
    css: string,
    options: { base: string },
  ) => Promise<{ candidatesToCss: (classes: string[]) => (string | null)[] }>;
}>("@tailwindcss/node");
const oxide = await load<{
  Scanner: new (options: { sources: Source[] }) => { scan: () => string[] };
}>("@tailwindcss/oxide");
const { compile, __unstable__loadDesignSystem: loadDesignSystem } =
  node.default ?? node;
const { Scanner } = oxide.default ?? oxide;

const css = readFileSync(sheet, "utf8");
const rustOnly = css.replace(
  "@import 'tailwindcss';",
  "@import 'tailwindcss' source(none);\n@source '../web-rs/**/*.rs';",
);
if (rustOnly === css)
  throw new Error(`${sheet} no longer imports tailwindcss as expected`);
const base = join(root, "app");

/** The class names Tailwind would read for this sheet, with the sources `@tailwindcss/vite` gives its scanner. */
async function scan(source: string): Promise<Set<string>> {
  const compiler = await compile(source, { base, onDependency: () => {} });
  const first: Source[] =
    compiler.root === "none"
      ? []
      : compiler.root === null
        ? [{ base: root, pattern: "**/*", negated: false }]
        : [{ ...compiler.root, negated: false }];
  return new Set(
    new Scanner({ sources: [...first, ...compiler.sources] }).scan(),
  );
}

const [whole, rust] = [await scan(css), await scan(rustOnly)];
const missing = [...whole].filter((name) => !rust.has(name)).sort();
const design = await loadDesignSystem(css, { base });
const rules = design.candidatesToCss(missing);
const lost = missing.filter((_, at) => rules[at]);

/** What a Rust string can spell: each word of it with a `{…}` in it, or that ends where more is added. */
const forms = new Map<string, { pattern: RegExp; file: string }>();
const escape = (text: string) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
for (const file of globSync("web-rs/crates/*/src/**/*.rs", { cwd: root })) {
  if (/(^|\/)tests?(\.rs$|\/)/.test(file)) continue;
  const text = readFileSync(join(root, file), "utf8").replace(
    /^\s*\/\/.*$/gm,
    "",
  );
  for (const [, literal] of text.matchAll(/"((?:[^"\\]|\\[\s\S])*)"/g)) {
    for (const word of literal!.split(/\s|\\n/)) {
      if (word.includes("{{") || word.includes("}}")) continue;
      const fixed = word.split(/\{[^{}]*\}/);
      const open = fixed.length === 1 && /^!?-?[a-z][\w:/[\]-]*-$/.test(word);
      // Without a word and a dash of its own, the name is all in the values, which are read where they are written.
      const own = fixed.join("");
      if (
        !open &&
        (fixed.length === 1 || !/[a-z]/.test(own) || !own.includes("-"))
      )
        continue;
      if (!/^[\w:/[\]().%!-]+$/.test(own)) continue;
      if (forms.has(word)) continue;
      const body = fixed.map(escape).join("[\\w./%()-]+");
      forms.set(word, {
        pattern: new RegExp(`^${body}${open ? "[\\w./%-]+" : ""}$`),
        file,
      });
    }
  }
}

const built = lost.flatMap((name) => {
  const by = [...forms].filter(([, form]) => form.pattern.test(name));
  return by.length
    ? [
        `${name}  <-  ${by.map(([word, form]) => `"${word}" (${form.file})`).join(", ")}`,
      ]
    : [];
});
console.log(built.join("\n"));
console.log(
  `[tailwind-rs] ${lost.length} rules are made only for other sources; ${built.length} of them have a class a .rs file can build`,
);

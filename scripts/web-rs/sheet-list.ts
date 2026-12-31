/**
 * Which stylesheets each Rust page's `route` takes (docs/no-react.md, task 3): `sheet-list.json`, route then sheet
 * names without hashes, read from the `.output` already on the machine. Nothing uses the list yet.
 *
 * Usage: pnpm exec tsx scripts/web-rs/sheet-list.ts [--check] [<.output dir>]
 */
import { globSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const root = join(import.meta.dirname, "../..");
const list = join(import.meta.dirname, "sheet-list.json");
const args = process.argv.slice(2);
const output = resolve(
  args.find((arg) => arg !== "--check") ?? join(root, ".output"),
);

const { css } = JSON.parse(
  readFileSync(join(output, "server/web-rs.json"), "utf8"),
) as {
  css: Record<string, string[]>;
};

/** Every `route` a page of web-rs names. */
const routes = [
  ...new Set(
    globSync("web-rs/crates/*/src/**/*.rs", { cwd: root }).flatMap((file) =>
      [
        ...readFileSync(join(root, file), "utf8").matchAll(
          /\broute:\s*"(\/[^"]*)"/g,
        ),
      ].map((match) => match[1]!),
    ),
  ),
].sort();

const unbuilt = routes.filter((route) => !css[route]);
if (unbuilt.length)
  throw new Error(`the build names no stylesheets for ${unbuilt.join(", ")}`);

const fresh = Object.fromEntries(
  routes.map((route) => [
    route,
    css[route]!.map((url) =>
      url.replace(/^\/assets\/(.+)-[\w-]{8}\.css$/, "$1"),
    ),
  ]),
);

if (args.includes("--check")) {
  const kept = JSON.parse(readFileSync(list, "utf8")) as Record<
    string,
    string[]
  >;
  const differ = [...new Set([...routes, ...Object.keys(kept)])].filter(
    (route) => JSON.stringify(kept[route]) !== JSON.stringify(fresh[route]),
  );
  for (const route of differ)
    console.error(
      `${route}: listed ${kept[route] ?? "nothing"}; built ${fresh[route] ?? "nothing"}`,
    );
  console.log(`[sheet-list] ${routes.length} routes, ${differ.length} differ`);
  process.exitCode = differ.length ? 1 : 0;
} else {
  writeFileSync(list, `${JSON.stringify(fresh, null, 2)}\n`);
  console.log(`[sheet-list] wrote ${list}: ${routes.length} routes`);
}

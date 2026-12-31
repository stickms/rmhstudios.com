/** Bundles a recorder. What a bot does to the world by a function of another module goes through `globalThis.botSpy`. */
import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "../../../..");
const { build } = createRequire(join(root, "package.json"))("esbuild");
await build({
  entryPoints: [process.argv[2]],
  outfile: process.argv[3],
  bundle: true,
  platform: "node",
  format: "esm",
  alias: { "@": root },
  logLevel: "warning",
  plugins: [
    {
      name: "spy",
      setup(b) {
        b.onLoad({ filter: /tf-bot-brain\.ts$/ }, ({ path }) => {
          const text = readFileSync(path, "utf8");
          const spied = text
            .replaceAll(/(?<![\w,] )\bhandleBuildCommand\(/g, "globalThis.botSpy.build(handleBuildCommand, ")
            .replaceAll(/(?<![\w,] )\brequestDisguise\(/g, "globalThis.botSpy.disguise(requestDisguise, ");
          return { contents: spied, loader: "ts" };
        });
      },
    },
  ],
});

import { defineFeature } from "@/lib/core/feature";

/**
 * VELUM 2099: courier runs and police chases in a 3D city. The page is drawn by `web-rs/games/velum2099/`; its React
 * version, under `lib/velum2099/` and `components/velum2099/`, answers where the Rust one was not built. A change to
 * the rules goes into both.
 */
export default defineFeature({
  id: "velum2099",
  kind: "game",
  basePath: "/velum2099",
  delivery: "shell",
  routes: [
    "lib/velum2099/api/velum2099.contracts.server.ts",
    "app/routes/velum2099.tsx",
  ],
  // `c-game` is what the page says when it cannot start; `f-async-games` the contract board.
  namespaces: ["c-game", "f-async-games"],
  catalog: "features/velum2099/catalog.ts",
  listed: true,
});

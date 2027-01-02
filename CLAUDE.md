# Working in rmhstudios.com

`AGENTS.md` links to this file. Use the Node version in `.nvmrc` and pnpm version in `package.json`. `pnpm dev` starts
TanStack Start on port 7005 and its Node hubs and workers. `pnpm build` builds the islands, Vite/Nitro SSR app and
server bundles. Production service wiring lives in `docker-compose.yml` and `deploy.sh`.
[Architecture](docs/architecture.md)

## Find the owner

| Change                                | Start here                                                                                                                                                                                                                                                                                                                                                            |
| ------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Page or UI behavior                   | First see whether Rust draws it: `PAGES` in `web-rs/crates/pages/registry/src/lib.rs` ([what React still draws](docs/web-rs.md#what-react-still-draws)). If not, follow the URL under `app/routes/` to its component. `_site` routes use `SiteShell` and `PageLayout`. Full-screen apps have their own shell. [Routing](app/CLAUDE.md) · [Components](components/CLAUDE.md) |
| Page drawn by Rust                    | `web-rs/crates/pages/<area>/src/` (Leptos), listed in `registry`, served by `web-rs/crates/server`. Its React version answers what the Rust page leaves to it, so change both (the sites in `lib/rust-only/roots.ts` have none). [Rust web server](docs/web-rs.md) · [Moving a page to Rust](docs/rust-port.md)                                                                                                                                   |
| Game drawn by Rust                    | `web-rs/games/<id>/` on `web-rs/games/kit`. `features/<id>/` has the React version, which has to say the same: change both, then `pnpm games:tables` and `pnpm games:traces <id>`. [Games in Rust](docs/rust-games.md)                                                                                                                                                |
| Globe, or the space behind a page     | `lib/planet/` (`globe/`, `space/`), one script for React and Rust pages. The still tree and the ground are drawn in Rust too: `web-rs/crates/ui/src/shell/tree.rs`, `still.rs` and `ground.rs`. [The globe](docs/design/navigation.md) · [The space](docs/design/epoch.md)                                                                                            |
| Game or app                           | Search the product ID under `features/<id>/`. The manifest names its routes, catalog entry and namespaces. Older features live under `lib/<id>` and `components/<id>`. [Feature guide](features/CLAUDE.md)                                                                                                                                                            |
| API field or validation               | Search the URL in `*.contract.ts` and the domain's `api/*.server.ts`. Follow the contract to its schema, handler and typed callers. Search all handlers through `lib/api/route-sources.ts`. [API routing](app/CLAUDE.md#adding-an-api-route). What `web-rs/crates/endpoints/` has, Rust answers: [change both](docs/rust-api.md)                                            |
| Stored data, sessions or shared logic | Start with the model in `lib/db/schema/` or its domain in `lib/`. Keep server-only value imports in server code. [Library guide](lib/CLAUDE.md)                                                                                                                                                                                                                       |
| Realtime or background job            | Search the event or queue name in `server/` and its feature. Go owns status and assets. [Node services](server/CLAUDE.md) · [Go services](go-services/CLAUDE.md)                                                                                                                                                                                                      |

For RMH Med Schools, start with the task links in its [feature guide](features/medschools/CLAUDE.md). For other large
guides, use `rg -n '^##' <guide>` to find the relevant section.

## Change the source, then regenerate

| Output                                                                              | Source and command                                                                                                                                                                                                                                        |
| ----------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `app/routeTree.gen.ts`, `lib/prepaint/generated.ts`, `docs/_generated/facts/*.json` | Routes under `app/routes/`, the two entries under `lib/prepaint/`, and `scripts/gen-repo-facts.ts`. `pnpm gen` writes all three locally. Keep them out of git.                                                                                            |
| `lib/api/route-table.server.ts`                                                     | Domain modules exporting `apiRoute(...)`. Run `pnpm api:routes` and commit the table and `web-rs/crates/api/src/paths.txt` with the handlers. For site-reference inventories run `pnpm docs:site`.                                                        |
| `.oxlintrc.json`, `.oxlintrc.boundaries.json`                                       | Edit `scripts/gen-oxlintrc.mjs` or `eslint-local-rules/design-scope.js`, then run `pnpm lint:config`.                                                                                                                                                     |
| Responsive image manifest `lib/images/variants.gen.ts`                              | Edit the image inputs or `scripts/gen-image-variants.ts`. Run `pnpm images:variants`, then `pnpm images:variants:check`.                                                                                                                                  |
| Developer SDK in `packages/sdk/src/index.ts`                                        | Edit the endpoint in `lib/api/registry/`.    `lib/api/openapi.ts` builds the spec for `pnpm sdk:generate`. Verify with `pnpm sdk:check`.                                                                                                                   |
| English catalogs                                                                    | Write literal `t("key", { defaultValue })` calls, then run `pnpm i18n:extract`. Changed shipped wording needs a new key. Register new namespaces in `lib/i18n/config.ts`. Other languages come from `i18n/catalogs`. [Translations](docs/translations.md) |
| Migrations, `uniques.ts`                                                            | Edit `lib/db/schema/`, then run `pnpm db:migration <name>` and read the SQL it writes to `drizzle/`. It also refreshes `lib/db/schema/uniques.ts`. `pnpm db:migrate` applies it, and `pnpm db:verify` checks that migrations and schema agree.            |
| `web-rs/crates/ui/src/icons.rs`                                                     | Use an icon as `Icon::Name` in a Rust page, then run `pnpm web-rs:icons`.                                                                                                                                                                                 |
| Go BUILD files                                                                      | Edit the Go sources, then run `make gazelle` and `make test`.                                                                                                                                                                                             |

## Contracts to check before editing

- New JSON endpoints use a client-safe typed contract, `implement()` on the server and `api(contract, input)` on the
  client. Existing untyped handlers use `defineHandler()`. The developer API uses `withDeveloperApi`. Keep auth, rate
  limits and Zod validation in the wrapper. Use `lib/ssrf-guard.server` for user-supplied URL fetches.
  [API guide](app/CLAUDE.md#adding-an-api-route)
- Before designing or briefing any UI work, read [design.md](design.md) (its checklist comes first),
  [the UI definition of done](docs/design-language.md#0-definition-of-done-for-a-ui-commit) and
  [page consistency](docs/page-consistency.md). The site has no house style (owner, 2026-12-06): Steel is retired and
  its [plan](docs/archive/2026/plans/2026-11-11-steel-design-implementation.md) is archived, so nothing in it is a rule.
  What every page still owes the reader is in design.md section 1: 4.5:1 text contrast, state never by colour alone, a
  visible focus ring, 44px touch targets, a still path under the Still motion setting, every theme, every language
  through `t()`, and a stated cost for anything that paints every frame. Colours and radii come from the `--site-*`
  tokens on the site tier and the app theme on full-screen routes; use the shared controls and page frame. A small edit
  follows the page it is on. Check Day and Night at 390px and 1280px, plus Arabic. For changes affecting Safari's bars
  use the [iOS screenshot workflow](docs/ios-safari-screenshots.md).
- A UI brief handed to a subagent names the design.md sections that apply (3 Type, 6 Words, 8 Sources, and 9 for a
  full-screen app) and links the file, so the builder reads design.md itself and not a summary of it.
- The site's main pages are being redrawn in Rust, each as bold as it can be with usability first (owner, 2026-12-29).
  Before one, read [sets](docs/design/sets.md): what bold means, what stays the same on every page, and which page is
  what. Headings stay in the site's heading face.
- A redesign, a new page recipe, a new visual treatment or a new full-screen screen starts from
  [design sources](docs/design-sources.md), which states rules SR1 to SR7: find at least three references with the
  Awwwards MCP or the galleries there, take ideas and measurements and never another site's code or assets, and pull
  assets from the shelf by licence, adding a new source to it first. Every new asset, the project's own and machine-made
  work included, gets a row in the record beside it (`CREDITS.md`, or the folder's existing record). A feature that goes
  past a design gate changes that gate, and the rule's text, in the same commit, with the reason in the commit message.
- Every page has a title, a description and a share picture that no other page has, private pages included. Use
  `buildMeta` (with no `image` the picture is drawn from the page), `buildCanonical` and the JSON-LD builders, and
  `noindexHead(title, description)` for a page kept out of the index. CI opens every page and checks.
  [Open Graph coverage](docs/open-graph.md#0-the-rule-every-page-has-its-own-title-description-and-picture)
- Keep the TypeScript projects layered: core, engine, lib, backend, site, tests, each importing only those before it. A
  new server file in an engine directory goes in `tsconfig.lib.json`'s `files`. Register a new top-level module in
  `tsconfig.strict.json`. [Project ownership tests](lib/__tests__/tsconfig-projects.test.ts)

## Verify the edit

- Run `pnpm test <path/to/file.test.ts>` or pass a feature directory. Add `-t 'test name'` to select a case.
  `*.product.test.*` uses `pnpm test:product <path>`. Engine gameplay, integration and epic tests also have dedicated
  commands. For CI-equivalent date fixtures, run Vitest in UTC. For integration, use UTC for the disposable database and
  SSR process too. [Suite selection and prerequisites](docs/testing.md)
- For an endpoint in Rust, `scripts/web-rs/machine.sh api <its name>` compares it with Node's
  ([its cases](docs/rust-api.md#its-cases)).
- For a change under `web-rs/`, run `cargo fmt`, `cargo clippy` and `cargo test` there, then open the pages in Chromium
  and Firefox with `testing/e2e/rust-pages.mjs`. For page moves run `testing/e2e/page-moves.mjs`, for the globe and the
  space `testing/e2e/liquid-frames.mjs`. `scripts/web-rs/machine.sh` makes a fresh machine ready and does all of this.
  [Rust web server](docs/web-rs.md#tests)
- Run `pnpm typecheck` for TypeScript contracts, including test fixtures. It builds the six projects with `tsc -b`, the
  site split at the router by `scripts/typecheck-projects.ts`. `pnpm lint` runs oxlint. Keep warnings and ratchets at or
  below the base branch.
- Stage the intended files and run `pnpm check:consistency` **before every commit**. Use
  `pnpm check:consistency --base main` for a branch and `pnpm check:consistency:full` for the full test gate. Hooks run
  the fast subset. Fix failures and report the step and signal if a check is killed. A genuinely incorrect rule changes
  in the same commit with its rationale. Emergency bypasses must be explained in the commit message.
  [Gate and resource budget](docs/testing.md#the-commit-gates-budget)

Code and deployment files take precedence over older documentation. [Documentation index](docs/README.md)

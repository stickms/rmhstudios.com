# Contributing to rmhstudios.com

Thanks for working on this project. This guide covers the essentials. [`CLAUDE.md`](CLAUDE.md) says where a change
belongs, [`docs/codebase-overview.md`](docs/codebase-overview.md) how the code is laid out and
[`docs/architecture.md`](docs/architecture.md) what runs in production.

## Prerequisites

- **Node.js** 26 (`.nvmrc`) and **pnpm** (the version in `package.json`; this is a pnpm workspace).
- A running **PostgreSQL** instance.
- Copy `.env.example` → `.env` and fill in at least the minimum from `.env.example.minimum`.
- For the pages in `web-rs/`: **Rust**, at the version `web-rs/rust-toolchain.toml` names. `pnpm dev` does not need it.

## Getting started

```bash
pnpm install
pnpm db:migrate       # create the tables in your local DB, and keep them current
pnpm hooks:install    # once per clone — wires the commit gate into git
pnpm dev              # Vite SSR app + WebSocket servers → http://localhost:7005
```

## Before every commit

```bash
pnpm check:consistency        # the commit gate
```

This is the one command that keeps the site looking and behaving like one product. It scans the added lines for the
rules CI fails on (raw palette colours, hardcoded radii, `transition-all`, dead `tailwindcss-animate` classes,
hand-rolled tab strips), runs the executable design/consistency gates in `lib/__tests__/`, lints the files you changed,
typechecks, verifies the generated docs are current, and then prints what no script can check.

`pnpm hooks:install` points git's `core.hooksPath` at `.githooks/`, so the gate runs on `git commit` without being
remembered. (Coding agents get the same gate through `.claude/settings.json` → `.claude/hooks/commit-gate.sh`.) A
failing gate is **fixed, not bypassed**; if a rule is genuinely wrong for your change, change the rule in the same
commit and say why in the message.

## Before you open a PR

```bash
pnpm check:consistency --base main   # gate the whole branch, not just the last commit
pnpm typecheck           # typecheck — don't add new errors vs. the base branch
pnpm lint                # oxlint (incl. the jsx-a11y rules)
pnpm format              # oxfmt (optional but appreciated for files you touch)
```

> The repo currently carries a baseline of pre-existing type/lint warnings. The bar for a PR is **don't add new ones**
> in the files you change — not to fix the whole backlog.

Run the relevant tests too (`pnpm test <path>`, or `make test` for Go). See [`docs/testing.md`](docs/testing.md) for the
suites and how CI gates them.

## Conventions

- **Design.** Start with [`design.md`](design.md): what every page owes the reader. Colours and radii come from the
  `--site-*` tokens (`--app-*` inside a full-screen app) and controls from `components/ui/`. The definition of done is
  [`docs/design-language.md`](docs/design-language.md) §0 and the per-page checklist is
  [`docs/page-consistency.md`](docs/page-consistency.md) §3.
- **Pages.** Add a page as a file under `app/routes/` and run `pnpm gen:routes`. Many pages are drawn by Rust in
  production and keep a React version: change both ([`docs/web-rs.md`](docs/web-rs.md#what-react-still-draws)).
- **API.** A new endpoint is a typed contract and a module in its domain's `api/` folder, then `pnpm api:routes`
  ([`app/CLAUDE.md`](app/CLAUDE.md#adding-an-api-route)).
- **Database.** Edit `lib/db/schema/`, then `pnpm db:migration <name>` ([`lib/CLAUDE.md`](lib/CLAUDE.md)).
- **Server-only code** goes in `*.server.ts(x)` so it's stubbed out of the client bundle.
- **SEO.** Every page has a title, a description and a share picture of its own (`buildMeta` in `lib/seo.ts`), a
  canonical, and JSON-LD if it is content (`lib/schema.ts`). Rule:
  [`docs/open-graph.md`](docs/open-graph.md#0-the-rule-every-page-has-its-own-title-description-and-picture).
- **Errors.** Handle user-facing failures — routes can set `errorComponent` / `notFoundComponent`
  (`components/errors/*`). Client errors auto-report to `/api/client-error`.
- **API input** is validated with zod and rate-limited (`lib/rate-limit.ts`) where it writes, uploads, or costs money
  (AI).
- **i18n.** User-facing strings use `t(...)`, never hardcoded English; then run `pnpm i18n:extract`. The other languages
  are translated by a workflow after the merge ([`docs/translations.md`](docs/translations.md)).
- **Accessibility.** Prefer native/Radix elements; interactive UI must be keyboard-operable and labeled; honor the
  Motion setting Still. `prefers-reduced-motion` is not required.
- **Security headers / CSP** live in the Apache vhost (`deploy/apache/rmhstudios.conf`, the production front door), with
  a Nitro `security-headers` startup plugin (`server/nitro/security-headers.ts`) adding defense-in-depth headers. (The
  old Helm/Traefik middleware was removed.)

## Commits & PRs

- Keep commits focused; write a clear message explaining _why_.
- Every commit passes `pnpm check:consistency` (see above).
- The PR template (`.github/pull_request_template.md`) has a checklist — fill it in.
- Don't commit secrets. `.env` is gitignored; keep it that way.
- Don't hand-edit generated files. [`CLAUDE.md`](CLAUDE.md#change-the-source-then-regenerate) lists them with the
  command that writes each.

## Rust pages

In `web-rs/`: `cargo fmt`, `cargo clippy --all-targets`, `cargo test`. Then open the pages in Chromium and Firefox with
`testing/e2e/rust-pages.mjs` ([`docs/web-rs.md`](docs/web-rs.md#tests)).

## Go services

The Go fleet in `go-services/` is built and tested with Bazel:

```bash
make gazelle    # regenerate BUILD files after adding Go files
make test       # the Go tests, then pnpm test
```

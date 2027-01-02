# syntax=docker/dockerfile:1.7-labs
# ─────────────────────────────────────────────────────────────────────────────
# rmhstudios.com — Multi-stage Docker build (cache-optimized)
#
# Produces TWO runner images from one shared build graph:
#   - runner       (slim): web, socket, rmhbox, rmhtube, Node workers — Node + Chromium (the jobs
#                           worker renders vibe thumbnails; D3)
#   - runner-full         : status, assets — Go bins, no app layers, no Chromium
# Each service overrides the CMD via docker-compose.yml. Splitting keeps the Go binaries off the user-facing services, and makes each
# image invariant to the other's inputs: a Go-only change leaves the slim image
# byte-identical (so the web hotswap is skipped), and a web-only change leaves the
# full image's layers untouched (so the VPS pulls nothing new for it).
#
# Architecture: ARM64 (aarch64)
#
# Build graph (BuildKit executes independent stages in PARALLEL):
#
#   media-deps ──→ image-variants (sharp, cached on public/images; seeded by variants-seed)
#   deps ──┬──→ prod-deps        (pnpm install --prod: lockfile only)
#          ├──→ public-static    (public/ + variants + Nitro's gzip: cached on public/)
#          ├──→ server-builder   (esbuild, env-agnostic)
#          └──→ vite-builder     (vite build, env-specific)
#                 └──→ build-gates (bundle budget, entry composition,
#                                   static layer == build's static set)
#
#   rust-chef ──→ rust-planner ──→ rust-deps ──→ rust-builder  (web-rs/: the Rust web server)
#                             └──→ rust-client-deps ──→ rust-client  (its pages' browser code)
#
#   runtime-chromium(runtime-base + apk chromium) + prod-deps, public-static,
#     server/vite, rust-builder, rust-client, runner-context, build-gates (an edge only) → runner (slim)
#   runtime-base + go-builder                                  → runner-full
#
# Cache strategy:
#   - pnpm store mount  → avoids re-downloading packages between builds
#   - deps only rebuilds on lockfile changes
#   - server-builder is decoupled from app source → only rebuilds when
#     server/ or lib/ change, NOT on app/component/public changes (and it runs
#     in parallel with vite-builder, so even a rebuild costs no wall-clock)
#   - server-builder is env-agnostic → 100% cache hit between builds
#   - node_modules come from prod-deps (lockfile only); the database schema is source
#     (lib/db/schema), so a schema change re-ships the bundles and nothing more
#   - every runner layer whose bytes did not change has the same digest as last
#     build (fixed mtimes and owner, see "Stable layers" above the runner), so a
#     deploy pushes and the VPS pulls only what the commit changed
#   - Optional shared/remote layer cache: set DEPLOY_BUILDKIT_CACHE so a fresh or
#     cache-wiped host repopulates deps/vite from a registry instead of a
#     cold rebuild (needs a buildx container builder — deploy/setup-buildx-cache.sh)
# ─────────────────────────────────────────────────────────────────────────────

# ── Stage 1: Install dependencies ──────────────────────────────────────────
# Cached as long as package.json / lockfile don't change.
# Every external base image is pinned by tag AND digest (the multi-arch index): an official tag is re-pushed in place,
# so a tag alone could change what ships without a commit. Dependabot's docker entry proposes new digests as reviewed
# pull requests; the four node stages carry one digest (lib/__tests__/dockerfile-base-pins.test.ts).
FROM node:26.15.1-alpine@sha256:5f34ae846dc28d3666d2929d94301a3cf79ca946c36f467525ee869dfb171e33 AS deps

# Node 25+ no longer ships corepack, so pnpm comes from npm (pinned, as before).
RUN npm install -g pnpm@12.30.1

WORKDIR /app

COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
COPY patches ./patches/

RUN --mount=type=cache,id=pnpm-store,target=/root/.local/share/pnpm/store,sharing=locked \
    pnpm install --frozen-lockfile --ignore-scripts --prefer-offline

# ── Stage 1b: Production-only node_modules ────────────────────────────────
# This layer is ~359 MB compressed and depends on the lockfile alone. pnpm install --prod prunes
# devDependencies (vite, typescript, drizzle-kit, etc.; esbuild is a prod dependency: the jobs worker
# bundles vibes at runtime for /vibe).
#
# The trailing `find`/`touch` leave /app holding ONLY node_modules, with a fixed
# mtime. The runner copies the /app DIRECTORY (not node_modules into a /app it
# creates), so the layer's `app/` entry is this one rather than a directory made at
# copy time, whose mtime would differ on every build and give the unchanged 359 MB
# a new digest (see "Stable layers" above the runner).
FROM deps AS prod-deps

RUN --mount=type=cache,id=pnpm-store,target=/root/.local/share/pnpm/store,sharing=locked \
    pnpm install --frozen-lockfile --prod --ignore-scripts --prefer-offline \
    && find /app -mindepth 1 -maxdepth 1 ! -name node_modules -exec rm -rf {} + \
    && touch -d @0 /app

# ── Stage 2: Server bundles (env-agnostic, decoupled from app source) ─────
# esbuild takes ~2s and produces CJS bundles for the six Node services.
# Copies server/ + lib/ and nothing else — app/, components/ and public/ stay
# out, so a page or component change does NOT invalidate this stage.
# Because this stage has NO build args, it caches perfectly across builds of
# the same source code.
#
# WHY `COPY lib` AND NOT A FILE-BY-FILE LIST: this block used to be 83 separate
# `COPY lib/<one thing>` lines, each with a comment explaining which handler
# imported it, so that a change to an uninvolved lib/ subtree left the stage
# cached. That traded badly on both sides of the ledger:
#
#   - It bought nothing on the clock. The stage it protects is a ~3s esbuild,
#     and BuildKit runs it CONCURRENTLY with vite-builder (~90s+). Rebuilding it
#     costs zero wall-clock — it finishes deep inside another stage's critical
#     path either way. Meanwhile the 85 layers it added were real: every one is
#     a record to checksum each build and an entry in the mode=max cache
#     manifest, which is exactly the "preparing build cache for export" phase
#     that ran 43.4s on the last measured deploy.
#   - It was a standing footgun. The list had to be a superset of the bundles'
#     transitive imports, so adding one `import` to a socket handler broke the
#     production image build with a module-not-found — at deploy time, not in
#     local dev or CI, because only this stage has the truncated tree.
#
# `lib/` is 15 MB and esbuild is import-driven + tree-shaking with
# `--packages=external`, so copying all of it is a strict superset that produces
# byte-identical bundles. Tests/mocks are already stripped by .dockerignore.
FROM deps AS server-builder

COPY tsconfig.json tsconfig.server.json ./
COPY server ./server/
COPY lib ./lib/
# Feature-sliced code (redesign A1): socket handlers and engines live in features/<id>/.
COPY features ./features/
# medschools-worker imports its seed JSON statically; esbuild inlines it, so only these files
# are needed here (the runtime image carries no data lookup for it).
COPY data/medschools/schools.json data/medschools/cycles.json data/medschools/admit-aliases.json ./data/medschools/
COPY data/medschools/sdn-aliases.json data/medschools/sdn-forums.json data/medschools/school-pages.json data/medschools/msar-reports.json data/medschools/mdphd-programs.json data/medschools/mstp-t32.json data/medschools/class-profiles.json ./data/medschools/

# The seven Node services still served by compose and the audio worker `jobs` spawns; the list is in the script, which
# `pnpm build` runs too.
# status is the Go status binary (built in the go-builder stage); recap, doctrine, the
# streak-saver, the bot-worker, the vibe thumbnail worker and the Discord bot live in the jobs
# bundle (D3).
COPY scripts/build-servers.mjs ./scripts/build-servers.mjs
RUN node scripts/build-servers.mjs

RUN test -f dist-server/server/socket-server/index.cjs && \
    test -f dist-server/server/rmhbox/index.cjs && \
    test -f dist-server/server/rmhtube/index.cjs && \
    test -f dist-server/server/ladder-worker/index.cjs && \
    test -f dist-server/server/medschools-worker/index.cjs && \
    test -f dist-server/server/jobs/index.cjs && \
    test -f dist-server/features/slice-it/engine/beatmap/stft.worker.cjs

# The runner's copy, staged with a fixed owner and mtime (see "Stable layers" above
# the runner). esbuild's output is deterministic, so a commit that leaves the bundles'
# inputs alone leaves this layer's digest alone too.
RUN mkdir -p /layers/dist/app \
    && cp -a dist-server /layers/dist/app/ \
    && chown -R 1001:1001 /layers/dist/app \
    && find /layers/dist -exec touch -h -d @0 {} +

# ── Stage 2b: Pre-build the hosted vibe packages (cached as a layer) ──────────
# scripts/build-vibe-packages.ts bundles the ~14 "hosted" vibe libs (three, pixi,
# p5, framer-motion, …) into public/vibe-packages/*.js — a ~35s esbuild pass
# (measured). It depends ONLY on that script, the self-contained hosted-package
# registry (lib/rmhvibe/vibe-packages.ts), and the installed versions of those libs
# (already baked into the `deps` layer this builds on) — NOT on any app/component
# source. Isolating it here means BuildKit's registry LAYER cache skips the whole
# pass on every deploy that didn't touch those inputs (the overwhelming common
# case), instead of re-bundling it inside the always-re-run vite-builder stage
# below where a one-line app change forced a full re-bundle. A registry/lib bump
# invalidates this layer and it rebuilds correctly. Output is COPYd into vite-builder.
#
# Runs FROM deps (full node_modules incl. the devDep bundlers three/
# framer-motion; pixi/p5 and the other sandbox-only libs are vendored bundles), not prod-deps (which prunes them; esbuild is kept there). node_modules + package.json
# are already present from that base; we add only the three inputs the bundler reads.
FROM deps AS vibe-builder

COPY tsconfig.json ./
COPY scripts/build-vibe-packages.ts ./scripts/build-vibe-packages.ts
COPY lib/rmhvibe/vibe-packages.ts ./lib/rmhvibe/vibe-packages.ts
# The sandbox-only libraries (pixi, p5, d3, …) are committed as built bundles, not installed: copied in as-is.
COPY vendor/vibe-packages ./vendor/vibe-packages

# The assertion that the runner used to make with a RUN of its own, next to the
# COPY that places these files. It lives here now because the runner's COPYs are
# `--link` and must not be followed by a RUN (see Stage 4); the guarantee is the
# same, since the runner copies this exact directory.
# It also stages the runner's copy at its final path with a fixed owner and mtime
# (see "Stable layers" above the runner).
RUN pnpm run build-vibe-packages \
    && test -f public/vibe-packages/react.js \
    && mkdir -p /layers/vibe/app/.output/public \
    && cp -a public/vibe-packages /layers/vibe/app/.output/public/ \
    && chown -R 1001:1001 /layers/vibe/app \
    && find /layers/vibe -exec touch -h -d @0 {} +

# ── Stage 2c: Responsive image variants (cached on public/images) ─────────────
# scripts/gen-image-variants.ts encodes an AVIF + WebP at up to four widths for
# every master under public/images/** (~290 files). The variants are gitignored
# AND dockerignored, so the encode always starts cold here — and it used to run
# inside vite-builder's RUN, whose cache key is the whole source tree. Every
# deploy therefore re-encoded every image from scratch on the critical path, for
# output that depends on nothing but the masters (measured cold on 4 cores: 220s
# serial; 57s since the script runs a parallel pool — still far too much to pay
# per commit for unchanged art).
#
# As its own stage it depends only on the encoder's inputs: the installed sharp
# (`deps`), the
# script, and public/images. BuildKit's registry layer cache then skips it on
# every deploy that didn't touch art, and when art does change it runs in
# PARALLEL with the vite RUN rather than inside it.
#
# It also emits lib/images/variants.gen.ts. vite-builder takes that regenerated
# manifest along with the files, exactly as the in-RUN step used to overwrite the
# committed one, so the manifest and the files can never disagree in the image.
#
# SEEDED, so a change to one image re-encodes one image. The registry layer cache
# only helps when NO file under public/images changed; any change missed it and the
# stage started from an empty _variants/ (it is dockerignored) and re-encoded all
# ~290 masters: 388 s cold in the image build, and again (443 s) in build-cache.yml.
# `variants-seed` is an empty stage that a named build context replaces
# (docker-bake.hcl: VARIANTS_SEED, fed from the previous build's `variants-export`).
# Its files are copied into _variants/ before the generator runs, and the generator
# skips every variant that already exists: the filename carries the content hash of
# its master, so an existing file is the encode of exactly those bytes. CI keys the
# seed on the hash of scripts/gen-image-variants.ts and scripts/media/pnpm-lock.yaml
# (widths, encoder settings, sharp), so a seed never crosses encoder versions.
# `--prune` then deletes every seeded file the fresh manifest does not name (an
# edited, renamed or deleted master's variants), so the output is the same set of
# files a cold run writes and nothing stale ships or accumulates in the seed.
FROM scratch AS variants-seed

FROM node:26.15.1-alpine@sha256:5f34ae846dc28d3666d2929d94301a3cf79ca946c36f467525ee869dfb171e33 AS media-deps
WORKDIR /app
# Node 25+ no longer ships corepack, so pnpm comes from npm (pinned, as before).
RUN npm install -g pnpm@12.30.1
COPY scripts/media/package.json scripts/media/pnpm-lock.yaml scripts/media/pnpm-workspace.yaml ./
RUN --mount=type=cache,id=media-pnpm-store,target=/root/.local/share/pnpm/store,sharing=locked \
    pnpm install --frozen-lockfile --ignore-scripts --prefer-offline

FROM media-deps AS image-variants

COPY scripts/gen-image-variants.ts ./scripts/gen-image-variants.ts
COPY public/images ./public/images/
COPY --from=variants-seed / ./public/images/_variants/

RUN pnpm exec tsx scripts/gen-image-variants.ts --prune

# The `variants-export` bake target: just the variant files, at the root, written to
# a local directory that CI caches and hands back as the next build's VARIANTS_SEED.
# It builds the same image-variants stage as `web` (same platform, no args), so after
# the image build it is a cache hit, not a second encode.
FROM scratch AS variants-export
COPY --from=image-variants /app/public/images/_variants/ /

# ── Stage 3a: The static layer, from public/ alone (cached) ──────────────────
# The verbatim public/ files the image serves, plus Nitro's .gz of each: ~310 MB of art,
# fonts and media that change only when public/ (or an image variant) does. They used
# to be split out of `.output` after every Vite build, so BuildKit tarred and compressed
# the same bytes on every build just to find the digest unchanged. Built here from
# public/ and the variants only, the stage is a registry cache hit (docker-bake.hcl
# `cache-static`, published by build-cache.yml) whenever neither changed, and the
# runner's copy of it is cached in the image itself (the web target's inline cache).
#
# scripts/docker/static-layer.mjs `stage` drops the directories the image prunes and
# compresses with Nitro's OWN compressPublicAssets, from the node_modules `deps`
# installed (the same Node and zlib as vite-builder, so the same bytes). The
# `build-gates` stage below then checks that this layer equals the static set split
# out of the real build, byte for byte, and fails the image if not: a Nitro upgrade
# that compresses differently, or a build step that rewrites a public/ file, cannot
# ship a stale layer. The sums file rides in its own tiny stage, so that check does not
# have to pull this one.
#
# ONE RUN, with public/, the variants and the script bind-mounted rather than COPYd. A
# COPY layer followed by a RUN that chowns and touches every file would store each file
# twice: an image layer cannot record a metadata-only change, so the RUN's layer carries
# every file it touched in full. That doubled what cache-static (mode=max) stores and what
# a build that misses the runner's cached copy pulls to rebuild this stage (~620 MB, not
# ~310). The bind mounts are read-only and keyed on their content like a COPY, and the
# copy, the compression, the owner and the mtimes land in a single layer.
FROM deps AS public-static
RUN --mount=type=bind,source=public,target=/src/public \
    --mount=type=bind,from=image-variants,source=/app/public/images/_variants,target=/src/variants \
    --mount=type=bind,source=scripts/docker/static-layer.mjs,target=/opt/static-layer.mjs \
    mkdir -p /layers/static/app/.output/public/images/_variants \
    && cp -a /src/public/. /layers/static/app/.output/public/ \
    && cp -a /src/variants/. /layers/static/app/.output/public/images/_variants/ \
    && node /opt/static-layer.mjs stage /layers/static/app/.output/public /static.sha256 \
    && chown -R 1001:1001 /layers/static/app \
    && find /layers/static -exec touch -h -d @0 {} +

FROM scratch AS public-static-sums
COPY --from=public-static /static.sha256 /static.sha256

# ── Stage 3: Vite/Nitro build (env-specific) ─────────────────────────────
# BuildKit executes this IN PARALLEL with server-builder (stage 2).
# Build args are needed because Nitro/TanStack static generation may
# evaluate server-side code. The actual runtime values come from .env files.
#
# Two COPY layers: large, rarely-changing public/ first, then everything
# else. Source-only changes don't recreate the ~350 MB public/ layer.
#
# Every COPY here is `--link`, like the runner's. A plain COPY is applied on top of its
# parent, so BuildKit first had to finish materialising deps' ~1 GB of
# node_modules, and only then copied public/ (13.8 s in CI run 48209012919) and the
# context (2.9 s). A `--link` layer is built on its own, so these copies run while
# node_modules is still downloading and extracting, and the build RUN starts as soon as
# both are there. The context COPY excludes public/ (the first COPY has it): a linked
# layer is not diffed against the one below, so it would carry all of public/ again.
# The variant copies stay AFTER the context copy, so the regenerated manifest wins over
# the committed lib/images/variants.gen.ts.
FROM deps AS vite-builder

COPY --link public ./public/
# Exclude go-services from this stage's context copy. .dockerignore no longer
# excludes it globally (the go-builder stage needs it), but the Vite build does
# NOT use it — pulling it in here would bust the expensive vite/public layer
# cache on every Go-only change. Requires the dockerfile:1.7-labs syntax.
#
# Same reasoning for the standalone realtime-service subtrees under server/:
# they are esbuild-bundled by the separate server-builder stage and are NOT in
# the Vite/Nitro module graph (nothing under app/components/lib imports them;
# vite.config.ts references only server/nitro). Excluding them here keeps a
# server-service-only change from busting this stage's ~40s vite build.
# server/nitro (referenced by vite.config.ts) and server/rmhbox (reachable via
# lib/rmhbox) are intentionally kept. The Rust sources are rust-builder's; what stays
# of web-rs/ is crates/ui/namespaces.json and games/ (each game's page.json, sheet and cover, and
# the sources a sheet with Tailwind is made from), which web-rs:bridge reads. Keep source-shell too.
# Four game sheets import its shell.css, which scans its own src/ for Tailwind classes.
COPY --link --exclude=public --exclude=go-services \
     --exclude=server/socket-server --exclude=server/rmhtube \
     --exclude=server/recap \
     --exclude=server/bot-worker --exclude=server/doctrine-worker \
     --exclude=server/status --exclude=server/vibe-worker \
     --exclude=server/shared \
     --exclude=web-rs/crates/server --exclude=web-rs/crates/client --exclude=web-rs/crates/live --exclude=web-rs/crates/tf2-hud --exclude=web-rs/crates/tf2-loadout --exclude=web-rs/crates/tf2-stage \
     --exclude=web-rs/crates/source-bots --exclude=web-rs/crates/source-client --exclude=web-rs/crates/source-cs --exclude=web-rs/crates/source-formats \
     --exclude=web-rs/crates/source-play --exclude=web-rs/crates/source-render --exclude=web-rs/crates/source-server --exclude=web-rs/crates/source-sim --exclude=web-rs/crates/source-sp \
     --exclude=web-rs/crates/api --exclude=web-rs/crates/endpoints --exclude=web-rs/crates/pages --exclude=web-rs/crates/live-hub --exclude=web-rs/crates/cards --exclude=web-rs/crates/jobs --exclude=web-rs/crates/ui/src --exclude=web-rs/crates/ui/build.rs \
     --exclude=web-rs/games/*/data --exclude=web-rs/games/*/tests . .

# Responsive image variants + their regenerated manifest, from the cached stage
# above. Unlike the vibe packages (next note), these DO have to land before
# `vite build`: Nitro bakes every public file into its build-time asset manifest
# (.output/server/worker.mjs lists each /images/_variants/* URL), and a file the
# manifest doesn't know is never served — so they cannot be dropped in later.
# After the context COPY so the regenerated manifest wins over the committed one.
COPY --link --from=image-variants /app/public/images/_variants ./public/images/_variants
COPY --link --from=image-variants /app/lib/images/variants.gen.ts ./lib/images/variants.gen.ts

# NOTE: the hosted vibe-package bundles are deliberately NOT copied in here.
#
# They used to be, with the reasoning "it must exist before `vite build` so Nitro
# folds it into .output/public". That was true but expensive: a `COPY --from` is a
# build-graph EDGE, so it made BuildKit hold this stage — the build's long pole,
# ~66 s of Vite/Nitro — until vibe-builder had finished its own bundling, for a
# payload the Vite build never reads.
#
# It never reads it because `public/vibe-packages/*.js` are standalone browser
# bundles addressed by STRING PATH at runtime by generated vibe pages
# (lib/rmhvibe/vibe-packages.ts, served through app/routes/api/vibe/pkg/$file.ts).
# Nothing under app/ components/ lib/ imports them, so they are not in the module
# graph — Vite's entire involvement was copying the directory verbatim into
# .output/public/.
#
# So the runner stage copies them to that same destination directly, and
# vibe-builder now runs fully parallel with this stage instead of gating it. The
# `react.js` assertion is made in vibe-builder itself, on the exact directory the
# runner copies, so the guarantee is unchanged.
# See docs/archive/2026/performance-audit-2026-08-12.md §3.2.

ARG COMPOSE_PROJECT_NAME=rmhstudios
ARG DATABASE_URL
ARG BETTER_AUTH_SECRET
ARG BETTER_AUTH_URL
ARG VITE_BETTER_AUTH_URL
ARG VITE_SOCKET_URL
ARG VITE_RMHBOX_SOCKET_URL
ARG VITE_RMHTUBE_SOCKET_URL
ARG VITE_DISCORD_ACTIVITY_CLIENT_ID
ARG VITE_CDN_BASE_URL
ARG STATIC_ASSET_VERSIONS={}
# Google AdSense (optional). Empty = ads fully off; see docs/adsense.md.
ARG VITE_ADSENSE_CLIENT_ID
ARG VITE_ADSENSE_SLOTS
# Optional: only used to title/describe NEW library PDFs. Cover rendering itself
# needs no key — titles fall back to the humanized filename when it's absent.
# Nitro server preset (perf audit §1.1). Defaults to `node-server` (single
# process — current behavior). Build with `--build-arg NITRO_PRESET=node-cluster`
# to emit a multi-worker cluster entry that uses more than one core; workers are
# then capped at runtime by NITRO_CLUSTER_WORKERS (set on the web service, and
# raise the container's cpus/mem to match). Nitro's Vite plugin reads this env.
ARG NITRO_PRESET=node-server

ENV DATABASE_URL=${DATABASE_URL} \
    BETTER_AUTH_SECRET=${BETTER_AUTH_SECRET} \
    BETTER_AUTH_URL=${BETTER_AUTH_URL} \
    VITE_BETTER_AUTH_URL=${VITE_BETTER_AUTH_URL} \
    VITE_SOCKET_URL=${VITE_SOCKET_URL} \
    VITE_RMHBOX_SOCKET_URL=${VITE_RMHBOX_SOCKET_URL} \
    VITE_RMHTUBE_SOCKET_URL=${VITE_RMHTUBE_SOCKET_URL} \
    VITE_DISCORD_ACTIVITY_CLIENT_ID=${VITE_DISCORD_ACTIVITY_CLIENT_ID} \
    VITE_CDN_BASE_URL=${VITE_CDN_BASE_URL} \
    STATIC_ASSET_VERSIONS=${STATIC_ASSET_VERSIONS} \
    VITE_ADSENSE_CLIENT_ID=${VITE_ADSENSE_CLIENT_ID} \
    VITE_ADSENSE_SLOTS=${VITE_ADSENSE_SLOTS} \
    NITRO_PRESET=${NITRO_PRESET}

# NOTE: library cover/metadata generation is NOT run here. The library PDFs are
# excluded from the build context (.dockerignore), so this stage can't render new
# covers anyway — it would only ever be a no-op. The deploy generates them on the
# host before the build (deploy.sh Step 1e), bind-mounting public/ + data/ and
# committing the fresh data/library-metadata.json into the context that this stage
# copies. Dropping the duplicate in-image run saves a Node + pdfjs/canvas startup
# every build.

# NO CACHE MOUNT HERE — and this note is why, so it isn't "restored" as an
# obvious oversight. This RUN used to carry
# `--mount=type=cache,id=vinxi-cache-${COMPOSE_PROJECT_NAME},target=/app/.vinxi`
# described as "Vite's module graph cache", plus a buildkit-cache-dance pair in
# deploy.yml to carry that mount between CI runs. It cached NOTHING: `.vinxi` is
# a **Vinxi** artifact, and TanStack Start 1.168 does not use Vinxi — it builds
# through Vite/Nitro directly. Nothing in this repo or in the build writes
# `/app/.vinxi` (the only remaining mentions are ignore-list entries), so the
# mount was an empty directory, and the CI dance that carried it was moving
# ~2.7 MB of nothing (measured, deploy run 31265996205) while adding a restore,
# an inject, and a post-build extract to the deploy path.
#
# There is also no "incremental Vite build" to preserve. A rolldown production
# build keeps no persistent on-disk module graph between runs — `node_modules/
# .vite` is the DEV dep-optimizer cache — and this RUN opens with `rm -rf .output`
# anyway. If a future Vite/Nitro version does gain a persistent build cache, add
# a mount for ITS real path and measure it; do not reinstate `.vinxi`.
#
# NODE_OPTIONS prevents OOM on large bundles (three.js, codemirror, r3f, etc.)
# (build-vibe-packages is in the cached vibe-builder stage above and the runner
# copies its output directly, so it is not bundled on the vite critical path.)
# `--max-semi-space-size=64` gives V8's young generation room: the build is main-thread
# bound and spent ~15% of its samples in the garbage collector (CPU profile, 2026-12-09).
# Measured on 4 cores, one run each: 132.5 -> 121.5 s before Tailwind left the server
# builds, 113.2 -> 112.6 s after (that change removed much of the garbage), so the gain
# is between noise and ~8%. It costs a few hundred MB of peak RSS. Drop it if CI's build
# times show nothing.
#
# ONE RUN from the build to the staged layers, on purpose. Every later RUN that moved,
# chowned or touched the ~850 MB `.output` made overlayfs copy each file up out of the
# layer below first (a `mv` of a directory from a lower layer is a full copy; `chown -R`
# copies every file); in the same RUN they are metadata-only. The CI log showed the
# separate split RUN alone at 8.7 s.
#
# What it does, in order:
#   1. The pre-paint bundle (lib/prepaint/generated.ts, whose sha256 the CSP carries):
#      not in git and not made by `pnpm install --ignore-scripts`. The route tree is NOT
#      generated here: TanStack Start's plugin writes app/routeTree.gen.ts itself at the
#      start of `vite build` (scripts/gen-route-tree.ts adds only type names, for tsc),
#      and the island build never imports the router (vite.islands.config.ts aliases it
#      to a shim; it would fail loudly, the file being absent, if one ever did).
#   2. The islands (redesign audit B1, vite.islands.config.ts): the site build inlines
#      their manifest into the server bundle and Nitro copies their output into
#      .output/public/islands, so it must exist before `vite build` starts.
#      1 and 2 run SIDE BY SIDE (scripts/docker/parallel.mjs, which fails the RUN if
#      either fails): the island build never reads generated.ts (only
#      lib/csp/policy.server.ts imports it, and that is server code), and `vite build`
#      starts only once both are done.
#   3. `vite build`, with CLIENT_SOURCEMAP=hidden: maps for the client only
#      (vite.config.ts), which is all the entry-composition gate reads. `hidden`: the
#      files are written but no `//# sourceMappingURL` comment is, so a browser never
#      asks for one.
#   4. check-ssr-css-hash: every stylesheet the server render links is a file the
#      client build wrote, the entry sheets by their exact name (Tailwind runs in the
#      client build only; vite.config.ts).
#      Then web-rs:bridge writes .output/server/web-rs.json, what the Rust web server
#      (rust-builder below) takes from this build: the stylesheets' names, the pre-paint
#      script, the security headers and its translations (docs/web-rs.md).
#   5. The bundle gates' input, set aside as HARD LINKS (no bytes copied) in /gates: the
#      raw .output with its maps, and dist-islands. The gates themselves run in the
#      `build-gates` stage below, beside the runner's copies instead of before them.
#   6. Every map is deleted, with Nitro's precompressed copies of them, and the `find`
#      after it fails the build if one is left: none ships in the image. (Nitro's
#      public-asset manifest still lists them; its readAsset answers a listed file that
#      is not on disk with a 404, the same as for the pruned music/sprites below.)
#   7. Validate, prune, split (the notes below).
#
# Slim runtime image: drop assets that Apache serves off the host disk. In production,
# Apache serves /music, /models and /sprites directly from the host's public/ checkout
# (see deploy/apache/rmhstudios.com.conf), so these requests never reach the Node app —
# the container's own copy is dead weight. Pruned AFTER the validation (which needs
# robots.txt). Everything still served by Node — public/images (default avatar, read
# server-side), favicon, brand, etc. — is intentionally kept. (`public/vibe-packages` is
# not in this stage's .output at all: the runner copies it straight from vibe-builder.)
# (music/ and sprites/ are already excluded from the build context via .dockerignore;
# the rm is a harmless no-op for them.) The public-static stage prunes the same list
# (scripts/docker/static-layer.mjs PRUNED).
#
# Split .output into layers by how often their bytes change. .output used to be ONE
# ~700 MB layer (uncompressed), new on every build, so every deploy re-pushed and
# re-pulled all of it. Most of it does not change from commit to commit (measured: two
# builds around a comment-only change in a component, with every checkout mtime moved,
# gave byte-identical .output trees except two files: nitro.json and server/worker.mjs),
# so it is staged as trees at their final paths, each with a fixed owner and mtime (see
# "Stable layers" above the runner):
#   static  — every .output/public file byte-identical to its public/ twin, plus Nitro's
#             .gz of it (scripts/docker/split-static-output.mjs). Moved to /static-built,
#             which does NOT ship: the runner takes the same files from the cached
#             public-static stage, and build-gates checks the two are equal.
#   traced  — .output/server/node_modules, the packages Nitro traced (vite.config.ts
#             traceDeps: sharp, esbuild, takumi, ...; ~40 MB): change with the
#             lockfile.
#   output  — the rest: the server bundle, the hashed client assets, the islands.
#             Changes when the build's output does, which is most commits, but not a
#             commit that leaves the frontend's output alone.
#   nitro   — the two files that differ on every build: nitro.json (it records the
#             build date) and server/worker.mjs (~4 MB), the bundle that inlines
#             Nitro's public-asset manifest, which records each public file's mtime
#             at build time, and a fresh checkout or a new build gives every file a
#             new one. Left in `output`, they made that ~300 MB layer new every time.
#             worker.mjs exists only for the node-cluster preset (bake's default and
#             production). For node-cluster a missing worker.mjs fails the build, so a
#             Nitro upgrade that renames it is noticed. A node-server build (plain
#             `docker build`, docker compose) keeps index.mjs in `output`, which then
#             changes on every build. If an upgrade moves the manifest to another file,
#             `output` silently goes back to changing on every build (find the file by
#             diffing two builds' trees).
# The trees never overlap, so together they are exactly the .output that was built.
# Nitro serves public files from its build-time asset manifest (path, size, etag,
# mtime) and reads each by path, so which layer a file came from does not matter.
RUN rm -rf .output /gates /static-built \
    # i18n: nothing is translated or generated here. The non-English catalogs
    # live on the i18n/catalogs branch (.github/workflows/i18n-translate.yml
    # commits there) and the workflow that builds this image copies them into
    # locales/ first (scripts/i18n-pull.sh, strict in CI). lib/i18n/resources.*
    # glob whatever is there, so a missing catalog falls back to English.
    && echo "[i18n] catalogs: $(cat locales/.catalogs-commit 2>/dev/null || echo 'none: English only')" \
    # Responsive image variants (OPT-24) are NOT generated here — they come from
    # the cached image-variants stage, COPYd in above. They are still NOT optional
    # decoration: the files under public/images/_variants/ are gitignored, and
    # every consumer emits a `srcSet` for the paths the manifest lists. A `srcset`
    # carrying `w` descriptors REPLACES `src` in the candidate set, so if the files
    # were absent the art would not fall back to the master, it would fail
    # outright. That is why `pnpm build` chains images:variants before `vite
    # build`, and why the COPY above is not removable.
    && node scripts/docker/parallel.mjs \
         'pnpm exec tsx scripts/build-prepaint.ts' \
         'pnpm exec vite build -c vite.islands.config.ts' \
    && CLIENT_SOURCEMAP=hidden NODE_OPTIONS='--max-old-space-size=8192 --max-semi-space-size=64' pnpm exec vite build \
    && node scripts/check-ssr-css-hash.mjs \
    && pnpm run web-rs:bridge \
    && test -f /app/.output/server/index.mjs \
    && test -f /app/.output/public/robots.txt \
    && mkdir -p /gates/app \
    && cp -al /app/.output /app/dist-islands /gates/app/ \
    && find .output -type f \( -name '*.map' -o -name '*.map.gz' -o -name '*.map.br' -o -name '*.map.zst' \) -delete \
    && left=$(find .output -name '*.map' -o -name '*.map.gz' -o -name '*.map.br' -o -name '*.map.zst') \
    && { [ -z "$left" ] || { echo "sourcemaps left in .output: $left" >&2; exit 1; }; } \
    && rm -rf /app/.output/public/models /app/.output/public/music /app/.output/public/sprites \
    && node scripts/docker/split-static-output.mjs /app/public /app/.output/public /static-built \
    && mkdir -p /layers/traced/app/.output/server /layers/output/app /layers/nitro/app/.output/server \
    && mv /app/.output/server/node_modules /layers/traced/app/.output/server/node_modules \
    && mv /app/.output/nitro.json /layers/nitro/app/.output/nitro.json \
    && if [ -f /app/.output/server/worker.mjs ]; then mv /app/.output/server/worker.mjs /layers/nitro/app/.output/server/worker.mjs; \
       elif [ "$NITRO_PRESET" = node-cluster ]; then echo 'worker.mjs missing from a node-cluster build (renamed by a Nitro upgrade?)' >&2; exit 1; fi \
    && mv /app/.output /layers/output/app/.output \
    && chown -R 1001:1001 /layers/traced/app /layers/output/app /layers/nitro/app \
    && find /layers/traced /layers/output /layers/nitro -exec touch -h -d @0 {} +

# ── Stage 3c: The checks that read the build but do not shape the image ──────
# The two bundle gates run against this exact candidate output, so no CI job has to
# build the frontend a second time (on x64) to check it:
#   - check:bundle-budget: bytes on the critical path; over budget fails the image.
#   - check-entry-composition --strict: which packages sit in the entry chunk's
#     static closure (scripts/check-entry-composition.ts). It attributes bytes through
#     `<chunk>.js.map`, which is why vite-builder keeps the raw output, maps included,
#     in /gates.
# And the static layer's equality check (public-static above): the files the build
# split out as verbatim public/ copies must be exactly the layer the runner ships.
#
# The image cannot be produced without them: the runner's last COPY takes this stage's
# empty /layers/gates/, a build-graph edge, so a failure here fails the `web` target and
# nothing is pushed, exactly as when they ran inline.
#
# What the separate stage does and does not save. That edge keeps this stage on the
# image's critical path: the exporter starts only once the whole runner graph is solved.
# After vite-builder's RUN the image waits for the LONGER of this RUN and the runner's
# three copies from vite-builder (traced, output, nitro); the runner's other copies do not
# depend on vite-builder and are done by then. So the stage saves the overlap with those
# copies, not the gates' whole time. Most of the drop from the ~13 s the gates took inline
# is the budget script compressing each file once, in parallel (11.5 s to ~4 s), not
# this stage. The three checks run side by side (scripts/docker/parallel.mjs), so the
# RUN takes about as long as the slowest one, the budget script, and not their sum; that
# keeps the static-layer check (a sha256 of ~310 MB, which the inline layout did not
# have) off the path. Moving that check into vite-builder's RUN instead would put it in
# series with everything after the build. Measured locally (4 cores): see docs/testing.md
# "Image build gates". On CI, compare `[web build-gates` with the runner's
# `--from=vite-builder` copies in the bake log.
FROM vite-builder AS build-gates
RUN --mount=type=bind,from=public-static-sums,source=/static.sha256,target=/tmp/static.sha256 \
    node scripts/docker/parallel.mjs \
         'BUNDLE_BUDGET_ROOT=/gates/app pnpm run check:bundle-budget' \
         'BUNDLE_BUDGET_ROOT=/gates/app pnpm exec tsx scripts/check-entry-composition.ts --strict' \
         'node scripts/docker/static-layer.mjs verify /tmp/static.sha256 /static-built' \
    && mkdir -p /layers/gates \
    && chown -R 1001:1001 /layers/gates \
    && find /layers/gates -exec touch -h -d @0 {} +

# ── Stage 3d: The Rust web server ────────────────────────────────────────
# web-rs/ is its own Cargo workspace (docs/web-rs.md). `rmh-web` listens on the web container's port, draws the pages
# that have moved to Rust and hands the rest to the Node workers; server/web-cluster.mjs starts it. It takes nothing
# from vite-builder at build time (it reads .output/server/web-rs.json when it starts), so the two build side by side.
#
# Its dependencies build in their own stage (cargo-chef), keyed on the manifests and Cargo.lock only, so a change to a
# page compiles the workspace's crates and nothing else. build-cache.yml keeps that stage in the registry cache
# `cache-rust` (docker-bake.hcl). The Alpine image builds against musl and links it in, so the binary needs nothing
# from the runner.
FROM rust:1.101.0-alpine@sha256:8d4d01b8a90fa378730b35ca7a07c6dae02c95a3b4ca5e4905807206f26ae997 AS rust-chef
RUN apk add --no-cache build-base \
    && cargo install cargo-chef --locked --version =0.1.79
# The repository's own layout: a page's stylesheet may be one of the site's (`include_str!` out of web-rs/).
WORKDIR /src/web-rs

# Native musl builds use lld; wasm32 builds do not need it.
FROM rust-chef AS rust-native-tools
RUN apk add --no-cache lld

FROM rust-chef AS rust-planner
COPY web-rs/Cargo.toml web-rs/Cargo.lock ./
COPY web-rs/.cargo ./.cargo
COPY web-rs/crates ./crates
COPY web-rs/games ./games
RUN cargo chef prepare --recipe-path recipe.json
# The site's stylesheets the pages compile in and the views of the space, for both builds below. ci-checks.yml's `web-rs` job checks out the same
# (scripts/web-rs/__tests__/web-rs.test.ts).
COPY components/explore/explore-index.css components/explore/explore-modal.css /src/components/explore/
COPY components/shell/orbit-stand.css /src/components/shell/
COPY components/explore/nebula/nebula.css /src/components/explore/nebula/
COPY components/reading/reading.css /src/components/reading/
COPY app/palettes/pdf.css /src/app/palettes/
COPY components/library/library/reader.css /src/components/library/library/
COPY components/rmh-research/pages/fields.css components/rmh-research/pages/leak.css components/rmh-research/pages/library.css components/rmh-research/pages/optimization.css components/rmh-research/pages/psychology.css components/rmh-research/pages/r-index.css components/rmh-research/pages/reader.css components/rmh-research/pages/register.css components/rmh-research/pages/researcher.css components/rmh-research/pages/search.css components/rmh-research/pages/sources.css components/rmh-research/pages/topics.css components/rmh-research/pages/work.css /src/components/rmh-research/pages/
COPY lib/planet/space/views.json /src/lib/planet/space/
# The pages of /rmh-internal-affairs, sent as they are (crates/server/src/affairs.rs).
COPY lib/internal-affairs/landing.html lib/internal-affairs/department.html lib/internal-affairs/success.html lib/internal-affairs/appeal.html /src/lib/internal-affairs/
COPY data/medschools/crests.json data/medschools/schools.json /src/data/medschools/
# What two games read as they are built: RMHbox's emoji words and Balatro's pack.
COPY lib/emoji/shortcodes.json /src/lib/emoji/
COPY features/balatro/engine/game-pack.json features/balatro/engine/engine.json /src/features/balatro/engine/

FROM rust-native-tools AS rust-deps
# One type for every element of every page, in place of a new one each (Leptos's own switch): the pages compile in a tenth of
# the time, which was 39 minutes for two hundred of them and grew with each (web-rs/Cargo.toml, `profile.release`).
ENV RUSTFLAGS="--cfg erase_components -Clink-arg=-fuse-ld=lld"
COPY --from=rust-planner /src/web-rs/recipe.json recipe.json
# Match the exact package selection of `rust-builder` so cargo-chef feature unification matches the real build.
RUN cargo chef cook --release --locked --recipe-path recipe.json -p site-server

FROM rust-native-tools AS rust-services-deps
ENV RUSTFLAGS="--cfg erase_components -Clink-arg=-fuse-ld=lld"
COPY --from=rust-planner /src/web-rs/recipe.json recipe.json
# Match the exact package selection of `rust-services` so cargo-chef feature unification matches the real build.
RUN cargo chef cook --release --locked --recipe-path recipe.json -p site-crossing -p site-jobs -p rmhbox-server -p site-tube -p live-hub

# What the browser runs (web-rs/crates/client and web-rs/games/*), built for WebAssembly by scripts/web-rs/client.mjs
# and games.mjs. The version of wasm-bindgen-cli is the crate's in web-rs/Cargo.lock (scripts/web-rs/__tests__/web-rs.test.ts),
# and wasm_split_cli_support cuts out what is fetched later (web-rs/crates/ui/src/browser/lazy.rs).
FROM rust-chef AS rust-client-tools
RUN apk add --no-cache binaryen nodejs \
    && rustup target add wasm32-unknown-unknown \
    && cargo install wasm-bindgen-cli --locked --version =0.2.131

# Only site-client uses wasm-split-cli; keeping it out of rust-client-tools avoids delaying rust-games-deps.
FROM rust-client-tools AS rust-client-split-tools
RUN cargo install wasm_split_cli_support --locked --version =0.2.5 --features build-binary

FROM rust-client-split-tools AS rust-client-deps
COPY --from=rust-planner /src/web-rs/recipe.json recipe.json
# The flags are client.mjs's, so that what is cooked here is used there.
RUN RUSTFLAGS="--cfg erase_components -Clink-args=--emit-relocs" cargo chef cook --profile browser --target wasm32-unknown-unknown -p site-client --locked --recipe-path recipe.json

FROM rust-client-tools AS rust-games-deps
COPY --from=rust-planner /src/web-rs/recipe.json recipe.json
# The games' dependencies, cooked in parallel with site-client in the folder and with the flags of games.mjs.
RUN CARGO_TARGET_DIR=target/games cargo chef cook --profile browser-games --target wasm32-unknown-unknown -p kit --locked --recipe-path recipe.json

FROM rust-client-deps AS rust-client
WORKDIR /src
COPY web-rs/Cargo.toml web-rs/Cargo.lock ./web-rs/
COPY web-rs/.cargo ./web-rs/.cargo
# Only the crates site-client builds; the other workspace members keep their cargo-chef stubs so edits to API/server/games never invalidate this stage.
COPY web-rs/crates/client ./web-rs/crates/client
COPY web-rs/crates/ui ./web-rs/crates/ui
COPY web-rs/crates/med ./web-rs/crates/med
COPY web-rs/crates/live ./web-rs/crates/live
COPY --from=rust-planner /src/components ./components
COPY --from=rust-planner /src/lib ./lib
COPY --from=rust-planner /src/data ./data
COPY --from=rust-planner /src/app ./app
COPY --from=rust-planner /src/features ./features
COPY scripts/web-rs/client.mjs ./scripts/web-rs/
RUN WEB_RS_STRICT=1 node scripts/web-rs/client.mjs /layers/web-rs-client/app/web-rs/client \
    && chown -R 1001:1001 /layers/web-rs-client/app \
    && find /layers/web-rs-client -exec touch -h -d @0 {} +

FROM rust-games-deps AS rust-games-src
WORKDIR /src
COPY web-rs/Cargo.toml web-rs/Cargo.lock ./web-rs/
COPY web-rs/.cargo ./web-rs/.cargo
# Exclude server/UI/API crates that no game depends on (they keep their cargo-chef stubs) so edits to them never invalidate game builds.
COPY --exclude=api --exclude=endpoints --exclude=pages --exclude=ui --exclude=server --exclude=med --exclude=jobs \
    --exclude=crossing --exclude=tube --exclude=client --exclude=live-hub \
     --exclude=rmhbox-server --exclude=svc --exclude=cards \
    --exclude=status --exclude=assets web-rs/crates ./web-rs/crates
COPY web-rs/games ./web-rs/games
COPY --from=rust-planner /src/lib ./lib
COPY --from=rust-planner /src/features ./features
COPY scripts/web-rs/games.mjs ./scripts/web-rs/

FROM rust-games-src AS rust-games-1
RUN WEB_RS_STRICT=1 node scripts/web-rs/games.mjs --shard 1/4 --out /out

FROM rust-games-src AS rust-games-2
RUN WEB_RS_STRICT=1 node scripts/web-rs/games.mjs --shard 2/4 --out /out

FROM rust-games-src AS rust-games-3
RUN WEB_RS_STRICT=1 node scripts/web-rs/games.mjs --shard 3/4 --out /out

FROM rust-games-src AS rust-games-4
RUN WEB_RS_STRICT=1 node scripts/web-rs/games.mjs --shard 4/4 --out /out

FROM node:26.15.1-alpine@sha256:5f34ae846dc28d3666d2929d94301a3cf79ca946c36f467525ee869dfb171e33 AS rust-games
COPY --from=rust-games-1 /out /tmp/games-1
COPY --from=rust-games-2 /out /tmp/games-2
COPY --from=rust-games-3 /out /tmp/games-3
COPY --from=rust-games-4 /out /tmp/games-4
RUN mkdir -p /layers/web-rs-games/app/web-rs/client/games \
    && cp -a /tmp/games-1/. /layers/web-rs-games/app/web-rs/client/games/ \
    && cp -a /tmp/games-2/. /layers/web-rs-games/app/web-rs/client/games/ \
    && cp -a /tmp/games-3/. /layers/web-rs-games/app/web-rs/client/games/ \
    && cp -a /tmp/games-4/. /layers/web-rs-games/app/web-rs/client/games/ \
    && node -e 'const fs = require("node:fs"); const all = [1,2,3,4].map((n) => JSON.parse(fs.readFileSync(`/tmp/games-${n}/games.json`, "utf8"))); const merged = Object.fromEntries(Object.entries(Object.assign({}, ...all)).sort(([x], [y]) => x.localeCompare(y))); fs.writeFileSync("/layers/web-rs-games/app/web-rs/client/games/games.json", JSON.stringify(merged));' \
    && rm -rf /tmp/games-1 /tmp/games-2 /tmp/games-3 /tmp/games-4 \
    && chown -R 1001:1001 /layers/web-rs-games/app \
    && find /layers/web-rs-games -exec touch -h -d @0 {} +

# Only the crates site-server builds, as in rust-client: the others keep their stubs, so an edit to a game, a service or
# their tooling never compiles the server again (scripts/web-rs/__tests__/image-crates.test.ts).
FROM rust-deps AS rust-builder
COPY web-rs/Cargo.toml web-rs/Cargo.lock ./
COPY web-rs/.cargo ./.cargo
COPY web-rs/crates/api ./crates/api
COPY web-rs/crates/cards ./crates/cards
COPY web-rs/crates/endpoints ./crates/endpoints
COPY web-rs/crates/live ./crates/live
COPY web-rs/crates/med ./crates/med
COPY web-rs/crates/pages ./crates/pages
COPY web-rs/crates/server ./crates/server
COPY web-rs/crates/ui ./crates/ui
COPY --from=rust-planner /src/components /src/components
COPY --from=rust-planner /src/lib /src/lib
COPY --from=rust-planner /src/app /src/app
COPY --from=rust-planner /src/data /src/data
RUN cargo build --release --locked -p site-server \
    && mkdir -p /layers/web-rs/app/web-rs \
    && cp target/release/rmh-web /layers/web-rs/app/web-rs/ \
    && chown -R 1001:1001 /layers/web-rs/app \
    && find /layers/web-rs -exec touch -h -d @0 {} +

FROM rust-services-deps AS rust-services
COPY web-rs/Cargo.toml web-rs/Cargo.lock ./
COPY web-rs/.cargo ./.cargo
# Only the crates the five services build (scripts/web-rs/__tests__/image-crates.test.ts).
COPY web-rs/crates/api ./crates/api
COPY web-rs/crates/crossing ./crates/crossing
COPY web-rs/crates/jobs ./crates/jobs
COPY web-rs/crates/live-hub ./crates/live-hub
COPY web-rs/crates/rmhbox-rules ./crates/rmhbox-rules
COPY web-rs/crates/rmhbox-server ./crates/rmhbox-server
COPY web-rs/crates/tube ./crates/tube
COPY --from=rust-planner /src/lib /src/lib
COPY --from=rust-planner /src/features /src/features
RUN cargo build --release --locked -p site-crossing -p site-jobs -p rmhbox-server -p site-tube -p live-hub \
    && mkdir -p /layers/web-rs-services/app/web-rs \
    && cp target/release/rmh-crossing target/release/rmh-jobs target/release/rmh-box target/release/rmh-tube target/release/rmh-live /layers/web-rs-services/app/web-rs/ \
    && chown -R 1001:1001 /layers/web-rs-services/app \
    && find /layers/web-rs-services -exec touch -h -d @0 {} +

# Tiny single-layer output stages for distributed PR prebuilds (docker-bake.hcl `prebuild-*` -> `build` named contexts).
FROM scratch AS rust-builder-out
COPY --from=rust-builder /layers/web-rs/ /layers/web-rs/

FROM scratch AS rust-services-out
COPY --from=rust-services /layers/web-rs-services/ /layers/web-rs-services/

FROM scratch AS rust-client-out
COPY --from=rust-client /layers/web-rs-client/ /layers/web-rs-client/

FROM scratch AS rust-games-1-out
COPY --from=rust-games-1 /out/ /out/

FROM scratch AS rust-games-2-out
COPY --from=rust-games-2 /out/ /out/

FROM scratch AS rust-games-3-out
COPY --from=rust-games-3 /out/ /out/

FROM scratch AS rust-games-4-out
COPY --from=rust-games-4 /out/ /out/

# ── Stage 3b: Go binaries ────────────────────────────────────────────────
# Builds status and assets (every cmd/ package; there are no others)
# from the go-services module using the official Go toolchain. The binaries
# are statically linked (CGO_ENABLED=0) so they drop cleanly into the musl
# Alpine runner without libc ceremony.
FROM golang:1.27.5-alpine@sha256:8a75a689dd0c842764e6df05ff6d8a06fd2c2824f3668352f747bef28e6b39fa AS go-builder

WORKDIR /build

# TARGETARCH is set automatically by BuildKit from --platform (defaults to the
# build host's arch). Threading it into GOARCH guarantees the binaries match the
# image's target architecture — critical when building on x86 CI for the ARM64
# host, where a host-arch build would exec-format-fail silently at runtime.
ARG TARGETARCH

# Copy only the module files first so the module download layer is cached
# independently of source changes.
COPY go-services/go.mod go-services/go.sum ./

RUN go mod download

# Copy the full source tree and compile every cmd/ package.
# CGO_ENABLED=0 → fully static binaries (no glibc / musl mismatch in runner).
# GOOS/GOARCH → cross-arch-correct binaries for the image's target platform.
COPY go-services/ ./

RUN CGO_ENABLED=0 GOOS=linux GOARCH=${TARGETARCH} \
    go build -trimpath -ldflags="-s -w" -o /app/bin/ ./cmd/...

# ── Stage 4: Slim production runner (web, socket, rmhbox, rmhtube) ────────────
# EXCEPT Chromium (D3): the Node `jobs` worker renders vibe gallery thumbnails with Playwright
# against the OS Chromium (it replaced the Go vibe-worker). The one image is shared by every Node
# service, so Chromium rides in it, in its own cached `runtime-chromium` layer below; only the jobs
# service ever launches it, and the web /api/vibe/thumb route stays Playwright-free.
# The four user-facing Node services need only the Node runtime, node_modules,
# the Nitro/.output bundle, and the esbuild server bundles. They do NOT need:
#   - git — nothing in production shells out to it any more.
#   - the Go binaries — status/assets run them, the Node services don't.
# Keeping those OUT of this image:
#   - less disk, smaller SHA-tagged rollback images;
#   - makes this image INVARIANT to go-services changes, so a Go-only or
#     status/assets-only deploy leaves it byte-for-byte identical — which lets
#     deploy/hotswap-web.sh skip the web hotswap entirely (no second container,
#     no health wait, no Apache reload) when nothing web-facing changed.
# The Go binaries live in the runner-full stage below (status + assets).
#
# ── Shared runtime base (both images start here) ─────────────────────────────
# Everything below this line in either image is a layer on top of these, so the
# two images share them on the VPS. Nothing here depends on app source.
FROM node:26.15.1-alpine@sha256:5f34ae846dc28d3666d2929d94301a3cf79ca946c36f467525ee869dfb171e33 AS runtime-base

# curl: container healthchecks (compose) + the deploy's port probes.
# ca-certificates: outbound TLS (R2 sync, DeepSeek, Discord, etc.).
# ffmpeg: slice-it transcodes uploaded audio to compressed AAC/.m4a
# (features/slice-it/api/slice-it.songs.upload.server.ts → lib/audio/transcode.server.ts).
RUN apk add --no-cache curl ca-certificates ffmpeg

WORKDIR /app

ENV NODE_ENV=production
ENV HOSTNAME=0.0.0.0

RUN addgroup --system --gid 1001 nodejs && \
    adduser --system --uid 1001 app

# ── Stage 4: Slim runner (continued) ──────────────────────────────────────────
# Every COPY here is `--link`, and there is deliberately no RUN after the first
# one. That is a build-time optimisation, not style:
#
# A plain COPY is applied ON TOP of its parent's filesystem, so BuildKit has to
# materialise the parent first. With the layer cache imported from GHCR, the
# cached node_modules layer is only a REMOTE reference — so the first non-cached
# COPY after it (the per-commit .output) forced BuildKit to download that layer
# from the registry just to stack on it: 18.7s of the deploy's critical path
# (deploy run 37999110833, `COPY --from=prod-deps` "DONE 18.7s" right after vite
# finished), for a layer whose bytes then went straight back to GHCR unchanged.
# A `--link` layer is built independently of what is below it, so a cached layer
# stays a remote reference end to end — it is cross-repo mounted on push, never
# pulled. A RUN would need the merged filesystem and undo that, hence the
# vibe-packages assertion living in vibe-builder's RUN rather than here.
#
# `--chown` is numeric because a `--link` copy cannot read this image's
# /etc/passwd: 1001:1001 is app:nodejs from runtime-base above. The staged trees
# (next note) are chowned to the same numeric 1001:1001 in their own stage.
#
# ── Stable layers: unchanged bytes, unchanged digest ─────────────────────────
# The runner's layers are rebuilt on every CI build (no cache holds them), and a
# layer's digest covers every file's mtime and owner, not just its bytes. Two things
# gave unchanged content a new digest on every build:
#   - a context COPY carries the checkout's mtimes, which are new on every CI checkout
#     (and esbuild/vibe outputs carry the time they were built);
#   - `COPY --link src ./dest` creates the destination's missing parent directories
#     (/app, /app/.output, ...) with the CURRENT time, inside the layer.
# So every deploy re-pushed, and the VPS re-pulled, layers whose bytes were the same.
# Measured locally: `COPY --link --from=x /out/app/x ./x` of a fixed-mtime tree gave a
# different digest on each of two builds; `COPY --link --from=x /out/ /` of the same
# tree gave the same one.
#
# The fix is one pattern, used for every layer below that can be stable: a stage
# stages the tree at its FINAL path under its own root (`/layers/<name>/app/...`),
# chowns it to 1001:1001 and sets every mtime, directories included, to the epoch;
# the runner copies that root with `COPY --link --from=<stage> /layers/<name>/ /`,
# which creates no directory of its own. The layer then depends on the bytes alone.
# Every staged `app/` is the same entry (1001:1001, 0755, epoch), so /app keeps the
# owner it always had in this image. node_modules uses a variant (prod-deps copies its
# /app directory, see there), and the per-commit .output remainder keeps a plain COPY.
#
# NOT BuildKit's rewrite-timestamp / SOURCE_DATE_EPOCH: that would also pin the image's
# `created` time, and deploy.sh's prune_rollback_images orders images by CreatedAt.
# ── Chromium layer (slim image, for the jobs worker's vibe thumbnails) ────────
# Sits on runtime-base, below every per-commit layer, so it is cached and only re-pulled when
# CHROMIUM_REFRESH rolls (docker-bake.hcl passes the year-month: Alpine security updates, ~monthly).
# musl Alpine cannot run Playwright's own browser download: point it at the OS Chromium.
FROM runtime-base AS runtime-chromium
ARG CHROMIUM_REFRESH=
RUN echo "chromium refresh: ${CHROMIUM_REFRESH:-unset}" \
    && apk add --no-cache \
    chromium nss freetype harfbuzz ttf-freefont font-noto-emoji
ENV PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH=/usr/bin/chromium-browser
ENV PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1

# ── Supporting files from the build context, staged for stable layers ─────────
# One stage for the runner's context files (scripts, data, the migrations, and two single
# files), each tree under its own root so the runner copies them as separate layers:
# a data/ change does not re-ship scripts/, and none of them changes digest just
# because the checkout is new (see "Stable layers" above).
FROM node:26.15.1-alpine@sha256:5f34ae846dc28d3666d2929d94301a3cf79ca946c36f467525ee869dfb171e33 AS runner-context
COPY scripts /layers/scripts/app/scripts
COPY data /layers/data/app/data
# deploy.sh runs `node scripts/db/migrate.mjs` from this image, which reads them.
COPY drizzle /layers/drizzle/app/drizzle
COPY package.json /layers/files/app/
COPY server/web-cluster.mjs /layers/files/app/server/web-cluster.mjs
RUN chown -R 1001:1001 /layers \
    && find /layers -exec touch -h -d @0 {} +

FROM runtime-chromium AS runner
ARG STATIC_ASSET_VERSIONS={}
ARG PUBLIC_BUILD_CONFIG_HASH
LABEL io.rmh.static-asset-versions=${STATIC_ASSET_VERSIONS}
LABEL io.rmh.public-config-hash=${PUBLIC_BUILD_CONFIG_HASH}

# ─── Production-only node_modules ───────────────────────────────────────
# Sourced from prod-deps — excludes devDependencies (vite, typescript, eslint, etc.;
# esbuild stays, the jobs worker bundles vibes at runtime) for a significantly
# smaller image. Rebuilds only when the lockfile changes. Copies prod-deps' /app
# DIRECTORY, which holds only node_modules and has a fixed mtime, so the layer has no
# copy-time directory in it (see prod-deps and "Stable layers" above).
COPY --link --from=prod-deps --chown=1001:1001 /app /app

# ─── Nitro output, as four layers ───────────────────────────────────────────
# Split by how often the bytes change (see the note in vite-builder): the verbatim
# public/ files (built from public/ alone in public-static, which build-gates proves
# equal to what this build split out), the traced server packages, the build's own
# output, and the two files stamped with build-time dates. Every deploy re-ships the
# last (~4 MB); `output` only when the frontend's output changed.
COPY --link --from=public-static /layers/static/ /
COPY --link --from=vite-builder /layers/traced/ /
COPY --link --from=vite-builder /layers/output/ /
COPY --link --from=vite-builder /layers/nitro/ /

# ─── Hosted vibe-package bundles ────────────────────────────────────────
# Standalone browser bundles (three, pixi, p5, framer-motion, …) that generated
# vibe pages load by URL. They are NOT part of the Vite module graph, so they are
# copied to their final destination here rather than routed through vite-builder
# — which is what lets vibe-builder run in parallel with the Vite build instead of
# gating it. Placed AFTER the .output COPY so it cannot clobber them. (The
# `react.js` assertion lives in vibe-builder: see the note above this stage.) Staged
# there at its final path (see "Stable layers" above).
# See docs/archive/2026/performance-audit-2026-08-12.md §3.2.
COPY --link --from=vibe-builder /layers/vibe/ /

# ─── Custom server bundles (from env-agnostic stage) ────────────────────
COPY --link --from=server-builder /layers/dist/ /

# ─── The Rust web server, rmh-crossing, rmh-box, rmh-tube and rmh-live (the `crossing`, `rmhbox`, `rmhtube` and `socket` services in docker-compose.yml) ───
COPY --link --from=rust-builder /layers/web-rs/ /
COPY --link --from=rust-services /layers/web-rs-services/ /
COPY --link --from=rust-client /layers/web-rs-client/ /
COPY --link --from=rust-games /layers/web-rs-games/ /

# ─── Supporting files (from build context, not a builder stage) ─────────
# NOTE: content/ is intentionally NOT copied. It's untracked, host-only seed
# material (content/blog/*.mdx, content/news/*.mdx) that fed one-off seed/migrate
# scripts (scripts/seed-news.ts, and the since-removed scripts/migrate-blogs.ts). Blog + news are served
# from the database at runtime (the blog and news tables), so nothing in the
# image reads content/. Since the build moved to CI (where content/ isn't in the
# checkout), baking it would fail; to run a seed script against it, bind-mount the
# host content/ into a one-shot container (like deploy.sh does for public/).
# Staged in runner-context (scripts, data, drizzle; then package.json and
# server/web-cluster.mjs as one small layer).
#
# server/web-cluster.mjs is the web container's PID 1: a cluster primary that
# REPLACES a worker that dies and forwards SIGTERM to the workers. Nitro's own
# node-cluster primary (.output/server/index.mjs) forks once and never replaces
# one, so two worker deaths left nothing listening and the container restarted
# under live traffic (Apache AH00957 + 503s, 2026-10-21). It runs the same
# .output/server/worker.mjs, and falls back to index.mjs for a single-process build.
COPY --link --from=runner-context /layers/scripts/ /
COPY --link --from=runner-context /layers/data/ /
COPY --link --from=runner-context /layers/drizzle/ /
COPY --link --from=runner-context /layers/files/ /

# ─── The build's checks (an edge, not content) ──────────────────────────
# build-gates stages nothing here: /layers/gates/ is empty. The COPY makes the image
# depend on that stage, so a failed bundle gate or static-layer check fails the image
# build, while the checks run beside the copies above instead of before them.
COPY --link --from=build-gates /layers/gates/ /

USER app

EXPOSE 7005 7001 7676 7003

CMD ["node", "server/web-cluster.mjs"]

# ── Stage 4b: Full runtime (Go status + assets) ─────────────────────────────
# Everything ONLY the background fleet needs:
#   - Go binaries: status is the Go status page server; assets serves the
#     R2-backed static paths. (The supervisor and its Discord bot worker were
#     deleted: the bot runs in the Node jobs worker, slim image, D3.)
#   No Chromium any more: the vibe-worker's thumbnails render in the Node jobs
#   worker (slim image, `runtime-chromium`).
# Used ONLY by the `status` and `assets` compose services.
#
# FROM runtime-base, NOT FROM runner. Those two services are Go binaries: they
# never read node_modules, .output, dist-server or scripts/ (the only path any of them
# touches is the /app/db volume). Keeping the Node app layers out means a web-only commit
# gives this image no new layers at all.
#
# It shares runtime-base with the slim image on the VPS, so splitting costs no disk.
FROM runtime-base AS runner-full

# ─── Go binaries (status, assets) ───────────────────────────────────────
# Compiled in the go-builder stage (CGO_ENABLED=0, fully static). `--link` so the
# base layers stay a remote reference (see Stage 4).
COPY --link --from=go-builder --chown=1001:1001 /app/bin/ /app/bin/

USER app

CMD ["/app/bin/status"]

# Candidate publication and reusable-stage cache export have separate job boundaries.

variable "IMAGE_WEB" {
  default = "ghcr.io/stickms/rmhstudios-app"
}
variable "IMAGE_FULL" {
  default = "ghcr.io/stickms/rmhstudios-app-full"
}
variable "IMAGE_EXCHANGE" {
  default = "ghcr.io/stickms/rmhstudios-exchange"
}

variable "GIT_SHA" {
  default = "dev"
}

# A PR candidate build tags web, full and exchange ONLY "<image>:<CANDIDATE_TAG>": no SHA tag and no `latest`, so a
# candidate can never be mistaken for, or overwrite, a release. Empty (the default) keeps the release tags.
variable "CANDIDATE_TAG" {
  default = ""
}

# Optional per-PR cache tag prefix (e.g. "cache-pr-2371") exported by candidate-image's parallel prebuild runners
# and imported by `build` so all four Rust stages run on separate ARM64 runners while `build` warms Vite.
# deploy.yml's own `prebuild` runners (an unpromoted push) use "cache-main".
variable "PR_CACHE_PREFIX" {
  default = ""
}

# A second prefix the prebuild targets import and never write: deploy.yml names the merged pull request's caches, whose
# stages have the same inputs, so a push that could not be promoted still need not compile them again.
variable "PREBUILD_CACHE_FROM" {
  default = ""
}

# Optional id of one set of prebuilt Rust outputs: the HEAD^{tree} SHA in candidate-image's `prebuild` and `build` jobs
# on a same-repo PR, `main-<commit>` in deploy.yml's (a name no pull request writes):
# each `prebuild-*` pushes a tiny single-layer FROM scratch image (`prebuild-<tree>-<part>`) that `build` binds via
# `--set web.contexts.<part>=docker-image://...`, so `build` pulls ~50 MB of outputs instead of GBs of mode=max caches.
variable "PR_PREBUILT_TREE" {
  default = ""
}

# The previous build's responsive image variants (the `variants-export` target's output), handed back as the
# `variants-seed` named context so the image-variants stage encodes only new or changed masters (Dockerfile, above
# `variants-seed`). Any build-context value: a local directory (CI restores its cache to one), `docker-image://...`.
# Empty (the default) keeps the empty seed stage: a cold encode. CI keys the directory on the hash of
# scripts/gen-image-variants.ts and scripts/media/pnpm-lock.yaml (widths, encoder settings, sharp version), so a seed
# never crosses encoder versions. The generator prunes whatever in the seed its manifest does not name.
variable "VARIANTS_SEED" {
  default = ""
}
# Where `variants-export` writes the variant files (a local directory; relative paths are from this file).
variable "VARIANTS_EXPORT_DIR" {
  default = ".cache/variants-export"
}

variable "COMPOSE_PROJECT_NAME" {
  default = "rmhstudios"
}
variable "DATABASE_URL" {
  default = "postgresql://ci-build:ci-build@localhost:5432/ci-build"
}
variable "BETTER_AUTH_SECRET" {
  default = "ci-build-not-a-runtime-secret-000000000000"
}
variable "BETTER_AUTH_URL" {
  default = "http://localhost:3000/"
}
variable "VITE_BETTER_AUTH_URL" {
  default = "http://localhost:3000/"
}
variable "VITE_SOCKET_URL" {
  default = "http://localhost:7001/"
}
variable "VITE_RMHBOX_SOCKET_URL" {
  default = "http://localhost:7676/"
}
variable "VITE_RMHTUBE_SOCKET_URL" {
  default = "http://localhost:7003/"
}
variable "VITE_DISCORD_ACTIVITY_CLIENT_ID" {
  default = "ci"
}
variable "VITE_CDN_BASE_URL" {
  default = ""
}
variable "STATIC_ASSET_VERSIONS" {
  default = "{}"
}

variable "VITE_ADSENSE_CLIENT_ID" {
  default = ""
}
variable "VITE_ADSENSE_SLOTS" {
  default = ""
}
variable "NITRO_PRESET" {
  default = "node-cluster"
}

# Layer compression for the published images AND the reusable stage caches. zstd needs a pulling daemon that
# understands application/vnd.oci.image.layer.v1.tar+zstd (Docker Engine >= 23.0), which the VPS has. To go back, set the repo variable DEPLOY_IMAGE_COMPRESSION=gzip; nothing else changes.
variable "IMAGE_COMPRESSION" {
  default = "zstd"
}

variable "CHROMIUM_REFRESH" {
  default = formatdate("YYYY-MM", timestamp())
}

function "frontend_args" {
  params = []
  result = {
    COMPOSE_PROJECT_NAME            = COMPOSE_PROJECT_NAME
    DATABASE_URL                    = DATABASE_URL
    BETTER_AUTH_SECRET              = BETTER_AUTH_SECRET
    BETTER_AUTH_URL                 = BETTER_AUTH_URL
    VITE_BETTER_AUTH_URL            = VITE_BETTER_AUTH_URL
    VITE_SOCKET_URL                 = VITE_SOCKET_URL
    VITE_RMHBOX_SOCKET_URL          = VITE_RMHBOX_SOCKET_URL
    VITE_RMHTUBE_SOCKET_URL         = VITE_RMHTUBE_SOCKET_URL
    VITE_DISCORD_ACTIVITY_CLIENT_ID = VITE_DISCORD_ACTIVITY_CLIENT_ID
    VITE_CDN_BASE_URL               = VITE_CDN_BASE_URL
    STATIC_ASSET_VERSIONS           = STATIC_ASSET_VERSIONS
    VITE_ADSENSE_CLIENT_ID          = VITE_ADSENSE_CLIENT_ID
    VITE_ADSENSE_SLOTS              = VITE_ADSENSE_SLOTS
    NITRO_PRESET                    = NITRO_PRESET
    PUBLIC_BUILD_CONFIG_HASH = sha256(jsonencode({
      auth = BETTER_AUTH_URL,
      vite_auth = VITE_BETTER_AUTH_URL,
      socket = VITE_SOCKET_URL,
      box = VITE_RMHBOX_SOCKET_URL,
      tube = VITE_RMHTUBE_SOCKET_URL,
      discord = VITE_DISCORD_ACTIVITY_CLIENT_ID,
      cdn = VITE_CDN_BASE_URL,
      ads_client = VITE_ADSENSE_CLIENT_ID,
      ads_slots = VITE_ADSENSE_SLOTS,
      assets = STATIC_ASSET_VERSIONS,
      nitro = NITRO_PRESET
    }))
  }
}

function "image_tags" {
  params = [image]
  result = CANDIDATE_TAG != "" ? ["${image}:${CANDIDATE_TAG}"] : ["${image}:${GIT_SHA}", "${image}:latest"]
}

# { variants-seed = VARIANTS_SEED } when a seed is given, {} otherwise (an HCL conditional cannot return two object
# types, a filtered `for` can).
function "variants_seed_context" {
  params = []
  result = { for name, value in { "variants-seed" = VARIANTS_SEED } : name => value if value != "" }
}

group "default" {
  targets = ["web", "full"]
}

target "web" {
  context    = "."
  dockerfile = "Dockerfile"
  target     = "runner"
  platforms  = ["linux/arm64"]
  provenance = false
  tags       = image_tags(IMAGE_WEB)
  contexts   = variants_seed_context()
  # CHROMIUM_REFRESH: the slim image carries Chromium for the jobs worker (runtime-chromium stage).
  args = merge(frontend_args(), { CHROMIUM_REFRESH = CHROMIUM_REFRESH })
  output = [
    "type=image,compression=${IMAGE_COMPRESSION},force-compression=true,oci-mediatypes=true",
  ]
  # The runner's own layers are cached in the image itself (inline, like `full` and `exchange`), and the next build
  # reads them back from the last release (`latest`, which promotion moves to a tested candidate built this way).
  # Without it the runner's COPY steps were never cached: each build copied node_modules (pulling the cache-prod
  # blob to do it) and the context files again, and then tarred and compressed every one of
  # them only to find the digest it already had (`[web runner 1/13] COPY --link --from=prod-deps` 7.1 s and most
  # of 'exporting layers 11.4s', CI run 48209012919). A hit keeps the layer a registry reference end to end. It can
  # only ever reuse identical bytes: a hit means the same instruction over the same inputs, and the stable-layer
  # pattern (Dockerfile, "Stable layers") gives those the same digest anyway. force-compression does not undo it:
  # it converts only a blob whose compression differs, and these were written with this same IMAGE_COMPRESSION.
  # A candidate image carries the metadata too (it is in the image config, not a tag), so a promoted candidate is
  # as good a cache source as a main build.
  cache-from = concat(reusable_caches(), ["type=registry,ref=${IMAGE_WEB}:latest"])
  cache-to = ["type=inline"]
}

target "full" {
  context    = "."
  dockerfile = "Dockerfile"
  target     = "runner-full"
  platforms  = ["linux/arm64"]
  provenance = false
  tags       = image_tags(IMAGE_FULL)
  output = [
    "type=image,compression=${IMAGE_COMPRESSION},force-compression=true,oci-mediatypes=true",
  ]
  cache-from = ["type=registry,ref=${IMAGE_FULL}:latest", "type=registry,ref=${IMAGE_FULL}:cache-go"]
  cache-to   = ["type=inline"]
}

# RMexcHange's rmx-server (exchange/): its own Rust workspace and Dockerfile, so it shares no stage with web/full.
# Not in the default group: deploy.yml and candidate-image.yml name it. Cached like `full`: the previous image
# carries its layers inline (the cargo build is one layer, keyed on Cargo.lock + crates/).
target "exchange" {
  context    = "./exchange"
  dockerfile = "Dockerfile"
  platforms  = ["linux/arm64"]
  provenance = false
  tags       = image_tags(IMAGE_EXCHANGE)
  output = [
    "type=image,compression=${IMAGE_COMPRESSION},force-compression=true,oci-mediatypes=true",
  ]
  cache-from = ["type=registry,ref=${IMAGE_EXCHANGE}:cache-deps", "type=registry,ref=${IMAGE_EXCHANGE}:latest"]
  cache-to   = ["type=inline"]
}

# The stage caches build-cache.yml exports after every main deploy. `:buildcache`, the mode=max export deploy.yml's
# build used to write (docs/archive/2026/build-deploy-audit-2026-08-08.md), is not read any more: nothing writes it,
# so its records are for inputs long gone, and every build still fetched its manifest and merged it into the graph.
function "reusable_caches" {
  params = []
  result = concat(
    [
      "type=registry,ref=${IMAGE_WEB}:cache-deps",
      "type=registry,ref=${IMAGE_WEB}:cache-prod",
      "type=registry,ref=${IMAGE_WEB}:cache-media",
      "type=registry,ref=${IMAGE_WEB}:cache-vibe",
      "type=registry,ref=${IMAGE_WEB}:cache-static",
    ],
    PR_PREBUILT_TREE == "" ? [
      "type=registry,ref=${IMAGE_WEB}:cache-rust",
      "type=registry,ref=${IMAGE_WEB}:cache-rust-services",
      "type=registry,ref=${IMAGE_WEB}:cache-rust-client",
      "type=registry,ref=${IMAGE_WEB}:cache-rust-games",
    ] : [],
  )
}
target "_cache" {
  context = "."
  dockerfile = "Dockerfile"
  platforms = ["linux/arm64"]
  cache-from = reusable_caches()
  output = ["type=cacheonly"]
}
target "cache-deps" {
  inherits = ["_cache"]
  target = "deps"
  cache-to = ["type=registry,ref=${IMAGE_WEB}:cache-deps,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"]
}
target "cache-prod" {
  inherits = ["_cache"]
  target = "prod-deps"
  cache-to = ["type=registry,ref=${IMAGE_WEB}:cache-prod,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"]
}
# The same seed as `web`: the stage's cache key includes the seed's files, so a cache exported without it would not
# match a seeded image build.
target "cache-media" {
  inherits = ["_cache"]
  target = "image-variants"
  contexts = variants_seed_context()
  cache-to = ["type=registry,ref=${IMAGE_WEB}:cache-media,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"]
}
# The variant files alone, written to VARIANTS_EXPORT_DIR for CI to cache and pass back as the next VARIANTS_SEED.
# Same stage, platform and seed as `web`, so run after `web` or alongside it, it is a cache hit, not a second encode.
# The local exporter writes into the directory without emptying it first: point it at a fresh directory, or orphans
# from an older export ride along in the next seed (the generator's --prune keeps them out of the image either way).
target "variants-export" {
  inherits = ["_cache"]
  target = "variants-export"
  contexts = variants_seed_context()
  output = ["type=local,dest=${VARIANTS_EXPORT_DIR}"]
}
# The static layer (Dockerfile public-static: public/, the variants and Nitro's gzip of them) and its sums file. Seeded
# like cache-media, because public-static copies the image-variants output and its key includes the seed's files.
# Target public-static-sums so mode=max carries both stages: the image build's check then pulls only the sums file.
target "cache-static" {
  inherits = ["_cache"]
  target = "public-static-sums"
  contexts = variants_seed_context()
  cache-to = ["type=registry,ref=${IMAGE_WEB}:cache-static,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"]
}
target "cache-vibe" {
  inherits = ["_cache"]
  target = "vibe-builder"
  cache-to = ["type=registry,ref=${IMAGE_WEB}:cache-vibe,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"]
}
# The Rust web server's cargo dependencies (Dockerfile stage `rust-deps`), so an image build after a change to a page
# compiles the workspace crates and nothing else.
target "cache-rust" {
  inherits = ["_cache"]
  target = "rust-deps"
  cache-to = ["type=registry,ref=${IMAGE_WEB}:cache-rust,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"]
}
# The five standalone Rust services' cargo dependencies (Dockerfile stage `rust-services-deps`).
target "cache-rust-services" {
  inherits = ["_cache"]
  target = "rust-services-deps"
  cache-to = ["type=registry,ref=${IMAGE_WEB}:cache-rust-services,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"]
}
# The same for the pages' browser code, with wasm-bindgen-cli, which takes minutes to compile.
target "cache-rust-client" {
  inherits = ["_cache"]
  target = "rust-client-deps"
  cache-to = ["type=registry,ref=${IMAGE_WEB}:cache-rust-client,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"]
}
# The games' wasm dependencies (Dockerfile stage `rust-games-deps`).
target "cache-rust-games" {
  inherits = ["_cache"]
  target = "rust-games-deps"
  cache-to = ["type=registry,ref=${IMAGE_WEB}:cache-rust-games,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"]
}
# One prebuilt part's own stage caches. A tag that does not exist is only a warning to BuildKit.
function "prebuild_caches" {
  params = [part]
  result = [
    for prefix in [PR_CACHE_PREFIX, PREBUILD_CACHE_FROM] :
    "type=registry,ref=${IMAGE_WEB}:${prefix}-${part}" if prefix != ""
  ]
}
# Distributed PR prebuild targets (candidate-image.yml `prebuild` matrix): each compiles one Rust stage on its own
# ARM64 runner, exports its layer cache under `cache-pr-<num>-<part>` for future pushes, and pushes a tiny single-layer
# FROM scratch output image under `prebuild-<tree>-<part>` that `build` binds via named context.
target "prebuild-rust-builder" {
  context    = "."
  dockerfile = "Dockerfile"
  platforms  = ["linux/arm64"]
  target     = "rust-builder-out"
  provenance = false
  tags       = PR_PREBUILT_TREE != "" ? ["${IMAGE_WEB}:prebuild-${PR_PREBUILT_TREE}-rust-builder"] : []
  output     = PR_PREBUILT_TREE != "" ? ["type=image,compression=${IMAGE_COMPRESSION},force-compression=true,oci-mediatypes=true,push=true"] : ["type=cacheonly"]
  cache-from = concat(["type=registry,ref=${IMAGE_WEB}:cache-rust"], prebuild_caches("rust-builder"))
  cache-to = PR_CACHE_PREFIX != "" ? ["type=registry,ref=${IMAGE_WEB}:${PR_CACHE_PREFIX}-rust-builder,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"] : []
}
target "prebuild-rust-services" {
  context    = "."
  dockerfile = "Dockerfile"
  platforms  = ["linux/arm64"]
  target     = "rust-services-out"
  provenance = false
  tags       = PR_PREBUILT_TREE != "" ? ["${IMAGE_WEB}:prebuild-${PR_PREBUILT_TREE}-rust-services"] : []
  output     = PR_PREBUILT_TREE != "" ? ["type=image,compression=${IMAGE_COMPRESSION},force-compression=true,oci-mediatypes=true,push=true"] : ["type=cacheonly"]
  cache-from = concat(["type=registry,ref=${IMAGE_WEB}:cache-rust-services"], prebuild_caches("rust-services"))
  cache-to = PR_CACHE_PREFIX != "" ? ["type=registry,ref=${IMAGE_WEB}:${PR_CACHE_PREFIX}-rust-services,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"] : []
}
target "prebuild-rust-client" {
  context    = "."
  dockerfile = "Dockerfile"
  platforms  = ["linux/arm64"]
  target     = "rust-client-out"
  provenance = false
  tags       = PR_PREBUILT_TREE != "" ? ["${IMAGE_WEB}:prebuild-${PR_PREBUILT_TREE}-rust-client"] : []
  output     = PR_PREBUILT_TREE != "" ? ["type=image,compression=${IMAGE_COMPRESSION},force-compression=true,oci-mediatypes=true,push=true"] : ["type=cacheonly"]
  cache-from = concat(["type=registry,ref=${IMAGE_WEB}:cache-rust-client"], prebuild_caches("rust-client"))
  cache-to = PR_CACHE_PREFIX != "" ? ["type=registry,ref=${IMAGE_WEB}:${PR_CACHE_PREFIX}-rust-client,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"] : []
}
target "prebuild-rust-games-1" {
  context    = "."
  dockerfile = "Dockerfile"
  platforms  = ["linux/arm64"]
  target     = "rust-games-1-out"
  provenance = false
  tags       = PR_PREBUILT_TREE != "" ? ["${IMAGE_WEB}:prebuild-${PR_PREBUILT_TREE}-rust-games-1"] : []
  output     = PR_PREBUILT_TREE != "" ? ["type=image,compression=${IMAGE_COMPRESSION},force-compression=true,oci-mediatypes=true,push=true"] : ["type=cacheonly"]
  cache-from = concat(["type=registry,ref=${IMAGE_WEB}:cache-rust-games", "type=registry,ref=${IMAGE_WEB}:cache-rust-client"], prebuild_caches("rust-games-1"))
  cache-to = PR_CACHE_PREFIX != "" ? ["type=registry,ref=${IMAGE_WEB}:${PR_CACHE_PREFIX}-rust-games-1,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"] : []
}
target "prebuild-rust-games-2" {
  context    = "."
  dockerfile = "Dockerfile"
  platforms  = ["linux/arm64"]
  target     = "rust-games-2-out"
  provenance = false
  tags       = PR_PREBUILT_TREE != "" ? ["${IMAGE_WEB}:prebuild-${PR_PREBUILT_TREE}-rust-games-2"] : []
  output     = PR_PREBUILT_TREE != "" ? ["type=image,compression=${IMAGE_COMPRESSION},force-compression=true,oci-mediatypes=true,push=true"] : ["type=cacheonly"]
  cache-from = concat(["type=registry,ref=${IMAGE_WEB}:cache-rust-games", "type=registry,ref=${IMAGE_WEB}:cache-rust-client"], prebuild_caches("rust-games-2"))
  cache-to = PR_CACHE_PREFIX != "" ? ["type=registry,ref=${IMAGE_WEB}:${PR_CACHE_PREFIX}-rust-games-2,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"] : []
}
target "prebuild-rust-games-3" {
  context    = "."
  dockerfile = "Dockerfile"
  platforms  = ["linux/arm64"]
  target     = "rust-games-3-out"
  provenance = false
  tags       = PR_PREBUILT_TREE != "" ? ["${IMAGE_WEB}:prebuild-${PR_PREBUILT_TREE}-rust-games-3"] : []
  output     = PR_PREBUILT_TREE != "" ? ["type=image,compression=${IMAGE_COMPRESSION},force-compression=true,oci-mediatypes=true,push=true"] : ["type=cacheonly"]
  cache-from = concat(["type=registry,ref=${IMAGE_WEB}:cache-rust-games", "type=registry,ref=${IMAGE_WEB}:cache-rust-client"], prebuild_caches("rust-games-3"))
  cache-to = PR_CACHE_PREFIX != "" ? ["type=registry,ref=${IMAGE_WEB}:${PR_CACHE_PREFIX}-rust-games-3,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"] : []
}
target "prebuild-rust-games-4" {
  context    = "."
  dockerfile = "Dockerfile"
  platforms  = ["linux/arm64"]
  target     = "rust-games-4-out"
  provenance = false
  tags       = PR_PREBUILT_TREE != "" ? ["${IMAGE_WEB}:prebuild-${PR_PREBUILT_TREE}-rust-games-4"] : []
  output     = PR_PREBUILT_TREE != "" ? ["type=image,compression=${IMAGE_COMPRESSION},force-compression=true,oci-mediatypes=true,push=true"] : ["type=cacheonly"]
  cache-from = concat(["type=registry,ref=${IMAGE_WEB}:cache-rust-games", "type=registry,ref=${IMAGE_WEB}:cache-rust-client"], prebuild_caches("rust-games-4"))
  cache-to = PR_CACHE_PREFIX != "" ? ["type=registry,ref=${IMAGE_WEB}:${PR_CACHE_PREFIX}-rust-games-4,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"] : []
}
# Warms vite-builder + build-gates in the local BuildKit cache while the Rust prebuild runners run in parallel.
target "vite-warm" {
  context    = "."
  dockerfile = "Dockerfile"
  platforms  = ["linux/arm64"]
  target     = "build-gates"
  contexts   = variants_seed_context()
  args       = frontend_args()
  output     = ["type=cacheonly"]
  cache-from = [
    "type=registry,ref=${IMAGE_WEB}:cache-deps",
    "type=registry,ref=${IMAGE_WEB}:cache-media",
    "type=registry,ref=${IMAGE_WEB}:cache-static",
  ]
}
# rmx-server's cargo dependencies (exchange/Dockerfile stage `deps`), so an image build after a source-only change
# compiles the workspace crates and nothing else.
target "cache-exchange" {
  context    = "./exchange"
  dockerfile = "Dockerfile"
  platforms  = ["linux/arm64"]
  target     = "deps"
  cache-from = ["type=registry,ref=${IMAGE_EXCHANGE}:cache-deps"]
  output     = ["type=cacheonly"]
  cache-to   = ["type=registry,ref=${IMAGE_EXCHANGE}:cache-deps,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"]
}
target "cache-go" {
  inherits = ["_cache"]
  target = "go-builder"
  cache-from = ["type=registry,ref=${IMAGE_FULL}:cache-go", "type=registry,ref=${IMAGE_FULL}:latest"]
  cache-to = ["type=registry,ref=${IMAGE_FULL}:cache-go,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"]
}

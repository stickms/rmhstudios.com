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

group "default" {
  targets = ["web", "full"]
}

target "web" {
  context    = "."
  dockerfile = "Dockerfile"
  target     = "runner"
  platforms  = ["linux/arm64"]
  provenance = false
  tags = [
    "${IMAGE_WEB}:${GIT_SHA}",
    "${IMAGE_WEB}:latest",
  ]
  # CHROMIUM_REFRESH: the slim image carries Chromium for the jobs worker (runtime-chromium stage).
  args = merge(frontend_args(), { CHROMIUM_REFRESH = CHROMIUM_REFRESH })
  output = [
    "type=image,compression=${IMAGE_COMPRESSION},force-compression=true,oci-mediatypes=true",
  ]
  cache-from = reusable_caches()
  cache-to = []
}

target "full" {
  context    = "."
  dockerfile = "Dockerfile"
  target     = "runner-full"
  platforms  = ["linux/arm64"]
  provenance = false
  tags = [
    "${IMAGE_FULL}:${GIT_SHA}",
    "${IMAGE_FULL}:latest",
  ]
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
  tags = [
    "${IMAGE_EXCHANGE}:${GIT_SHA}",
    "${IMAGE_EXCHANGE}:latest",
  ]
  output = [
    "type=image,compression=${IMAGE_COMPRESSION},force-compression=true,oci-mediatypes=true",
  ]
  cache-from = ["type=registry,ref=${IMAGE_EXCHANGE}:cache-deps", "type=registry,ref=${IMAGE_EXCHANGE}:latest"]
  cache-to   = ["type=inline"]
}

function "reusable_caches" {
  params = []
  result = [
    "type=registry,ref=${IMAGE_WEB}:buildcache",
    "type=registry,ref=${IMAGE_WEB}:cache-deps",
    "type=registry,ref=${IMAGE_WEB}:cache-prisma",
    "type=registry,ref=${IMAGE_WEB}:cache-prod",
    "type=registry,ref=${IMAGE_WEB}:cache-media",
    "type=registry,ref=${IMAGE_WEB}:cache-vibe",
  ]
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
target "cache-prisma" {
  inherits = ["_cache"]
  target = "prisma-generate"
  cache-to = ["type=registry,ref=${IMAGE_WEB}:cache-prisma,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"]
}
target "cache-prod" {
  inherits = ["_cache"]
  target = "prod-deps"
  cache-to = ["type=registry,ref=${IMAGE_WEB}:cache-prod,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"]
}
target "cache-media" {
  inherits = ["_cache"]
  target = "image-variants"
  cache-to = ["type=registry,ref=${IMAGE_WEB}:cache-media,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"]
}
target "cache-vibe" {
  inherits = ["_cache"]
  target = "vibe-builder"
  cache-to = ["type=registry,ref=${IMAGE_WEB}:cache-vibe,mode=max,compression=${IMAGE_COMPRESSION},force-compression=true,image-manifest=true,oci-mediatypes=true"]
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

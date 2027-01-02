#!/bin/bash
# ─────────────────────────────────────────────────────────────────────────────
# rmhstudios.com: the deploy script
#
#   ./deploy.sh production [SHA]
#
# SHA is the commit whose images GitHub Actions built and pushed to GHCR (the webhook listener passes it). Without it, a
# manual run, the branch tip is deployed. Nothing is built on this host.
#
# This file holds the settings and the order of the stages. Each stage is a function in deploy/stages/<name>.sh, and
# deploy/stages/README.md says why each works the way it does.
# ─────────────────────────────────────────────────────────────────────────────

set -euo pipefail

# The release journal (deploy/release-state.mjs) runs on node, and every release
# writes to it before it does anything else. Fail here, loudly, rather than part-way
# through with a bare "node: command not found" and nothing recorded. The webhook
# listener puts its own node first on PATH; a manual run needs node on PATH too.
command -v node >/dev/null 2>&1 || {
    echo "FATAL: node is not on PATH ($PATH). deploy.sh needs it for the release journal." >&2
    exit 1
}

# ── Determine environment ────────────────────────────────────────────────────
ENVIRONMENT="${1:-production}"
# Optional: the exact commit CI built + pushed to GHCR. Passed by the webhook
# listener as $2; empty on a manual run (falls back to the branch tip).
DEPLOY_TARGET_SHA="${2:-}"
if [ -n "$DEPLOY_TARGET_SHA" ] && ! [[ "$DEPLOY_TARGET_SHA" =~ ^[0-9a-f]{7,40}$ ]]; then
    echo 'FATAL: the deployment target must be a commit SHA' >&2
    exit 1
fi
export DEPLOY_RELEASE_ID="${DEPLOY_RELEASE_ID:-release-$(date +%s)-$$}"
export DEPLOY_REQUESTED_AT="${DEPLOY_REQUESTED_AT:-$(date +%s)}"

case "$ENVIRONMENT" in
    production)
        BRANCH="main"
        ENV_FILE=".env.production"
        PROJECT_NAME="rmhstudios-prod"
        PORT_WEB=7005
        # Blue/green spare port for zero-downtime web hotswaps (deploy/hotswap-web.sh).
        PORT_WEB_GREEN=7015
        PORT_SOCKET=7001
        PORT_RMHBOX=7676
        PORT_RMHTUBE=7003
        PORT_STATUS=7008
        COMPOSE_PROFILES=""
        ;;
    *)
        echo "FATAL: Unknown environment '$ENVIRONMENT'. Use 'production'."
        exit 1
        ;;
esac

REMOTE_REPO="origin"
REPO_DIR="${REPO_DIR:-/home/rmhstudios/rmhstudios.com}"
export DEPLOY_STATE_DIR="${DEPLOY_STATE_DIR:-${REPO_DIR}/.deploy/releases}"
release_event() {
    local sha="${GIT_SHA_FULL:-$DEPLOY_TARGET_SHA}"
    [[ "$sha" =~ ^[0-9a-f]{40}$ ]] || return 0
    node "$REPO_DIR/deploy/release-state.mjs" record "$DEPLOY_STATE_DIR" "$DEPLOY_RELEASE_ID" "$sha" "$1"
}

LOCKFILE="${DEPLOY_LOCKFILE:-/tmp/autodeploy-${ENVIRONMENT}.lock}"
QUEUE_FILE="${DEPLOY_QUEUE_FILE:-/tmp/autodeploy-${ENVIRONMENT}.queue}"
LOCK_WAIT_SECONDS="${DEPLOY_LOCK_WAIT_SECONDS:-2700}"
DEPLOY_LOG="/tmp/autodeploy-${ENVIRONMENT}-$$.log"
DISCORD_WEBHOOK="${DISCORD_WEBHOOK_URL:-}"

# ── GHCR pull config ─────────────────────────────────────────────────────────
# The web (slim) + full (status/assets) images built by GitHub Actions.
# GHCR_TOKEN (a token with `read:packages`) is only needed if the packages are private; the packages are public, so the
# pull works unauthenticated and nothing needs to be set. (There is no GITHUB_TOKEN on the host any more: the release-completion
# job in deploy.yml sets the `deploy/production` commit status from Actions.)
GHCR_REGISTRY="${GHCR_REGISTRY:-ghcr.io}"
GHCR_IMAGE="${GHCR_IMAGE:-ghcr.io/stickms/rmhstudios-app}"
GHCR_IMAGE_FULL="${GHCR_IMAGE_FULL:-ghcr.io/stickms/rmhstudios-app-full}"
# RMexcHange's rmx-server, built by the same bake (exchange/Dockerfile). Its compose service sits behind the
# `exchange` profile, so pulling it changes nothing until that service is started.
GHCR_IMAGE_EXCHANGE="${GHCR_IMAGE_EXCHANGE:-ghcr.io/stickms/rmhstudios-exchange}"
GHCR_USER="${GHCR_USER:-stickms}"
GHCR_TOKEN="${GHCR_TOKEN:-}"

DOCKER_BIN=$(which docker 2>/dev/null || echo "/usr/bin/docker")
GIT_BIN=$(which git 2>/dev/null || echo "/usr/bin/git")

log() {
    echo "[$(date '+%Y-%m-%d %H:%M:%S')] [$ENVIRONMENT] $1"
}

# ── Load the stages ──────────────────────────────────────────────────────────
# All of them, now: the checkout moves to another commit in the middle of a deploy, and a stage read after that could come
# from a different version than this file, or be missing from an older one. fetch_release compares DEPLOY_CODE_HASH with
# the code it checked out, and starts again with that when they differ.
deploy_code_hash() {
    { cat "$REPO_DIR/deploy.sh" "$REPO_DIR"/deploy/stages/*.sh 2>/dev/null || true; } | sha256sum | awk '{print $1}'
}
DEPLOY_CODE_HASH=$(deploy_code_hash)
DEPLOY_STAGES_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/deploy/stages"
for _stage_file in notify progress compose disk host-memory pool-plan exit lock fetch pull migrate web-swap services \
    health best-effort apache-vhost finish after-validated; do
    # shellcheck source=/dev/null
    . "$DEPLOY_STAGES_DIR/$_stage_file.sh"
done
trap cleanup EXIT

# ── The deploy ───────────────────────────────────────────────────────────────
# Call these plainly, never in an `if`, `&&` or `||` list: that would turn `set -e` off inside them.
cd "$REPO_DIR" || { echo "FATAL: Cannot cd to $REPO_DIR"; exit 1; }

acquire_deploy_lock
capture_deploy_log

fetch_release               # restarts this script when the commit brings other deploy code
name_release

check_disk_before_pull
pull_release_images

migrate_database
size_db_pools
start_web_prepare           # in the background; swap_web waits for it

start_services
start_exchange
start_crossing
start_health_wave           # in the background; join_health_checks waits for it

swap_web                    # returns at the smoke gate; the bake goes on
join_health_checks
sync_apache_vhost

record_success
start_post_deploy_guard
send_success_notifications
finish_bake                 # a bake that fails now still rolls back, and is reported
post_validated_work || log "WARNING: the work after validation stopped early; the release stands."

log "=== Deployment complete ($ENVIRONMENT: web=$PORT_WEB, socket=$PORT_SOCKET, rmhbox=$PORT_RMHBOX, rmhtube=$PORT_RMHTUBE, status=$PORT_STATUS) ==="

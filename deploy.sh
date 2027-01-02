#!/bin/bash
# ─────────────────────────────────────────────────────────────────────────────
# rmhstudios.com — Docker-based deploy script
#
# Usage:
#   ./deploy.sh production [SHA]  — deploy main branch to production containers
#
# The optional SHA is the exact commit whose images GitHub Actions built and
# pushed to GHCR (the webhook listener passes it through). When omitted (a manual
# run), the branch tip is used.
#
# Image strategy (build now runs in CI):
#   - The heavy build (vibe-packages → vite build → esbuild server bundles → Go
#     binaries → Chromium) happens in GitHub Actions on native ARM64 runners and
#     is pushed to GHCR as two images (slim web + full status/assets), each
#     tagged with the full commit SHA. See .github/workflows/deploy.yml.
#   - This script PULLS those images and retags them to the local names
#     docker-compose.yml expects, so the compose file + blue/green hotswap are
#     unchanged. No BuildKit, no on-host cache mounts, no build-disk gymnastics.
#   - Pulled images are also tagged with the git SHA for instant rollback.
#   - Dangling + stale rollback images are pruned to bound disk usage.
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

# Discord message id for the single push → build → deploy embed. When GitHub
# Actions posted the build-phase message, its id arrives via DEPLOY_DISCORD_MSG_ID
# (set by the webhook listener) and we EDIT that message instead of posting a new
# one. Empty on manual runs / when Actions didn't post — then we post our own.
DEPLOY_MSG_ID="${DEPLOY_DISCORD_MSG_ID:-}"

# ── Discord/GitHub curl with retries ─────────────────────────────────────────
# Wraps curl with retry logic + exponential backoff. Handles Discord 429
# rate-limit responses by respecting the Retry-After header.
# Usage: curl_retry [curl args...]   (four attempts)
# stdout is the response body and nothing else; its own log lines go to stderr, so a caller that captures the body with
# $(...) does not parse them, and one that discards the body with > /dev/null still shows them in webhook.log. (They used
# to share stdout, which hid every retry and every HTTP status a call got.)
curl_retry() {
    local max_retries=4 attempt=0 delay=2 response http_code body retry_after
    while [ $attempt -lt $max_retries ]; do
        # -w outputs HTTP status code after body, separated by newline
        response=$(curl -s -w '\n%{http_code}' "$@" 2>/dev/null) || {
            attempt=$((attempt + 1))
            [ $attempt -lt $max_retries ] && { log "  Curl failed, retrying in ${delay}s... ($attempt/$max_retries)" >&2; sleep "$delay"; delay=$((delay * 2)); continue; }
            return 1
        }
        http_code=$(printf '%s' "$response" | tail -1)
        body=$(printf '%s' "$response" | sed '$d')

        case "$http_code" in
            2*) printf '%s' "$body"; return 0 ;;
            429)
                # Discord rate limit — respect Retry-After if present
                retry_after=$(printf '%s' "$body" | grep -o '"retry_after" *: *[0-9.]*' | grep -o '[0-9.]*' | head -1)
                retry_after=${retry_after:-$delay}
                # ceil the float to int seconds + 1 for safety
                retry_after=$(printf '%.0f' "$retry_after" 2>/dev/null || echo "$delay")
                retry_after=$((retry_after + 1))
                if [ $((attempt + 1)) -lt "$max_retries" ]; then
                    log "  Discord rate limited (429), waiting ${retry_after}s... ($((attempt+1))/$max_retries)" >&2
                    sleep "$retry_after"
                fi
                ;;
            # A client error says the request itself is wrong (an expired or unauthorised token, a wrong repository, an
            # invalid embed), so retrying cannot change the answer. It used to back off 2+4+8 s regardless: with a dead
            # GitHub token every deploy lost 31 s before the build and another 31 s at the end (webhook.log 2026-11-29).
            # 408 (timeout), 429 (handled above) and every 5xx are still transient and still retried.
            400|401|402|403|404|405|409|410|422)
                log "  HTTP $http_code from webhook; a client error, not retrying." >&2
                return 1
                ;;
            *)
                # Nothing to wait for after the last attempt (it used to sleep 16 s before giving up).
                if [ $((attempt + 1)) -lt "$max_retries" ]; then
                    log "  HTTP $http_code from webhook, retrying in ${delay}s... ($((attempt+1))/$max_retries)" >&2
                    sleep "$delay"
                    delay=$((delay * 2))
                else
                    log "  HTTP $http_code from webhook, giving up after $max_retries attempts." >&2
                fi
                ;;
        esac
        attempt=$((attempt + 1))
    done
    return 1
}

# Usage: get_commit_info [rev]   (default HEAD)
get_commit_info() {
    local rev="${1:-HEAD}"
    DEPLOY_SHORT_HASH=$("$GIT_BIN" rev-parse --short "$rev" 2>/dev/null || echo "unknown")
    # The subject line only, like the CI card (deploy.yml `--pretty=%s`). The whole body is a squash merge's list of
    # every commit in the PR — 7-11 KB on 2026-10-29 — and Discord rejects an embed description over 4096 characters,
    # so the card for any such deploy never updated. Clipped as well, for a subject that is itself too long.
    # commit-summary.sh turns a PR merge into "[#N](…/pull/N) — PR title", the number linked to GitHub, matching the
    # card Actions posted. The plain subject is the fallback while a checkout predates the helper.
    local summary="$REPO_DIR/.github/scripts/commit-summary.sh"
    DEPLOY_COMMIT_MSG=""
    [ -f "$summary" ] && DEPLOY_COMMIT_MSG=$(bash "$summary" "$rev" 2>/dev/null || true)
    [ -n "$DEPLOY_COMMIT_MSG" ] || \
        DEPLOY_COMMIT_MSG=$("$GIT_BIN" log -1 --pretty=%s "$rev" 2>/dev/null | cut -c1-300 || echo "(no commit message)")
    DEPLOY_AUTHOR=$("$GIT_BIN" log -1 --pretty='%an' "$rev" 2>/dev/null || echo "unknown")
    # Escape special JSON characters and control characters
    DEPLOY_COMMIT_MSG=$(printf '%s' "$DEPLOY_COMMIT_MSG" | \
        sed 's/\\/\\\\/g; s/"/\\"/g; s/\t/\\t/g; s/\r/\\r/g' | \
        tr '\n' ' ' | \
        tr -d '\000-\011\013-\014\016-\037')
    DEPLOY_AUTHOR=$(printf '%s' "$DEPLOY_AUTHOR" | \
        sed 's/\\/\\\\/g; s/"/\\"/g; s/\t/\\t/g; s/\r/\\r/g' | \
        tr -d '\000-\011\013-\014\016-\037')
}

# The CI checklist Actions left on the embed, folded to one line (deploy/ci-summary.mjs), as a JSON field object.
# Read once, before this script's first edit replaces the embed's fields; empty when there is none to keep.
DEPLOY_CI_FIELD=""
read_ci_field() {
    [ -n "$DEPLOY_MSG_ID" ] && [ -f "$REPO_DIR/deploy/ci-summary.mjs" ] || return 0
    # One short best-effort GET: a slow Discord only costs the CI line, never deploy time.
    DEPLOY_CI_FIELD=$(curl -s --max-time 5 "${DISCORD_WEBHOOK}/messages/${DEPLOY_MSG_ID}" 2>/dev/null |
        node "$REPO_DIR/deploy/ci-summary.mjs" 2>/dev/null || true)
}

send_deploy_started() {
    [ -z "$DISCORD_WEBHOOK" ] && return 0
    get_commit_info
    read_ci_field
    local env_label
    env_label=$(echo "$ENVIRONMENT" | tr '[:lower:]' '[:upper:]')
    # Purple "picked up on the VPS" state (color 0x9B59B6).
    local payload
    payload=$(printf '{"embeds":[{"title":"%s","description":"%s","color":%d,"fields":[%s],"footer":{"text":"%s"}}]}' \
        "[$env_label] Commit $DEPLOY_SHORT_HASH - deploying on VPS (pulling images)…" "$DEPLOY_COMMIT_MSG" 10181046 \
        "$DEPLOY_CI_FIELD" "$DEPLOY_AUTHOR")

    if [ -n "$DEPLOY_MSG_ID" ]; then
        # GitHub Actions already posted the build-phase message and handed us its
        # id — EDIT it so push → build → deploy stays a single evolving embed.
        curl_retry -X PATCH -H "Content-Type: application/json" \
            -d "$payload" "${DISCORD_WEBHOOK}/messages/${DEPLOY_MSG_ID}" > /dev/null || \
            log "WARNING: Failed to edit Discord deploy-started message after retries."
    else
        # No upstream message (manual run, or Actions' post failed) — post fresh.
        local response
        response=$(curl_retry -H "Content-Type: application/json" -d "$payload" "${DISCORD_WEBHOOK}?wait=true")
        DEPLOY_MSG_ID=$(printf '%s' "$response" | grep -o '"id": *"[^"]*"' | head -1 | cut -d'"' -f4)
        [ -z "$DEPLOY_MSG_ID" ] && log "WARNING: Failed to send or parse Discord webhook notification after retries."
    fi

    DEPLOY_ANNOUNCED=1
}

# Final-state an embed for a request that ends WITHOUT update_deploy_status —
# superseded in the queue, skipped as older than live, or deploy.sh dying — so it
# doesn't sit at "handing off to the VPS…" / "deploying" forever. Describes
# DEPLOY_TARGET_SHA, not HEAD: until this request's reset, HEAD is whatever the
# previous deploy left live. Edit-only (no message id = nothing left hanging).
# Usage: discord_close <color> <title-suffix>
discord_close() {
    [ -n "$DISCORD_WEBHOOK" ] && [ -n "$DEPLOY_MSG_ID" ] || return 0
    local rev="${DEPLOY_TARGET_SHA:-HEAD}" env_label payload
    if "$GIT_BIN" cat-file -e "${rev}^{commit}" 2>/dev/null; then
        get_commit_info "$rev"
    else
        # A queued request's commit may not be fetched on the VPS yet.
        DEPLOY_SHORT_HASH="${rev:0:7}"; DEPLOY_COMMIT_MSG="$rev"; DEPLOY_AUTHOR="unknown"
    fi
    env_label=$(echo "$ENVIRONMENT" | tr '[:lower:]' '[:upper:]')
    payload=$(printf '{"embeds":[{"title":"%s","description":"%s","color":%d,"footer":{"text":"%s"}}]}' \
        "[$env_label] Commit $DEPLOY_SHORT_HASH - $2" "$DEPLOY_COMMIT_MSG" "$1" "$DEPLOY_AUTHOR")
    curl_retry -X PATCH -H "Content-Type: application/json" \
        -d "$payload" "${DISCORD_WEBHOOK}/messages/${DEPLOY_MSG_ID}" > /dev/null || \
        log "WARNING: Failed to edit Discord message ($2) after retries."
}

# ── On-call (deploy/oncall-send.sh → the off-box watchdog) ──────────────────
# The deploy channel is for everyone; every failed deploy also pages @oncall
# (Sev2): even one that left production on the old release blocks shipping.
# Best effort: oncall-send.sh always exits 0 and skips quietly when
# ONCALL_URL / ONCALL_SIGNING_SECRET are unset.
#   D01 Sev2  web rollback FAILED      — prod may be serving nothing good
#   D02 Sev2  web auto-rolled back     — prod is fine (old release), the commit isn't
#   D03 Sev2  deploy failed            — prod unchanged or partly updated
#   D04 Sev2  deploy died unreported   — see cleanup()
# A later successful deploy clears all of them.
DEPLOY_REPORTED=0
DEPLOY_IN_PROGRESS=0
oncall_deploy() {
    local status="$1" reason="$2" send="${REPO_DIR}/deploy/oncall-send.sh"
    [ -f "$send" ] || return 0
    local what="Commit ${DEPLOY_SHORT_HASH:-unknown} on ${ENVIRONMENT}"
    case "$status" in
        success)
            local id
            for id in D01 D02 D03 D04; do
                bash "$send" alert resolved "$id" 3 "deploy recovered" "$what deployed successfully" || true
            done ;;
        rolledback)
            bash "$send" alert firing D02 2 "Deploy auto-rolled back" "$what: $reason" || true ;;
        fail)
            case "$reason" in
                *"ROLLBACK FAILED"*)
                    bash "$send" alert firing D01 2 "Deploy rollback FAILED — production needs a human" "$what: $reason" || true ;;
                *)
                    bash "$send" alert firing D03 2 "Deploy failed" "$what: $reason" || true ;;
            esac ;;
    esac
}

# ── Deploy markers for the /admin/alarms graphs ──────────────────────────────
# Records each deploy result through the web tier's internal API (shared
# INTERNAL_API_SECRET from $ENV_FILE). Best effort: a few seconds at most, and
# a failure only means no marker on the graphs.
record_deploy_event() {
    local status="$1" reason="$2" secret
    secret="${INTERNAL_API_SECRET:-}"
    [ -n "$secret" ] || secret=$(grep -E '^INTERNAL_API_SECRET=' "$ENV_FILE" 2>/dev/null | tail -n1 | cut -d= -f2- | sed -e 's/^"//' -e 's/"$//' || true)
    [ -n "$secret" ] || return 0
    local body
    body=$(printf '{"sha":"%s","status":"%s","detail":"%s"}' "${DEPLOY_SHORT_HASH:-unknown}" "$status" \
        "$(printf '%s' "$reason" | tr -d '"\\' | tr '\n\t' '  ' | cut -c1-280)")
    # Over loopback through Apache by default (Host picks the vhost; Apache proxies to the live web colour), so
    # INTERNAL_API_SECRET never crosses Cloudflare or the Cloudflare-to-origin hop. Only a 200 counts: an Apache
    # redirect or error page falls back to the public URL. DEPLOY_EVENT_URL, when set, is the only URL used.
    post_event() { # <url> [Host header value]
        local code
        code=$(curl -sS --max-time 8 --max-redirs 0 -o /dev/null -w '%{http_code}' -X POST "$1" \
            ${2:+-H "Host: $2"} -H 'content-type: application/json' \
            -H @<(printf 'x-internal-secret: %s\n' "$secret") --data-binary "$body" 2>/dev/null) || code=000
        [ "$code" = 200 ]
    }
    if [ -n "${DEPLOY_EVENT_URL:-}" ]; then
        post_event "$DEPLOY_EVENT_URL"
    else
        post_event "http://127.0.0.1/api/internal/ops/deploy-event" "${DEPLOY_EVENT_HOST:-rmhstudios.com}" \
            || post_event "https://rmhstudios.com/api/internal/ops/deploy-event"
    fi || log "WARNING: could not record the deploy event (no marker on the graphs)."
}

update_deploy_status() {
    flush_deferred_steps
    release_event "$1"
    DEPLOY_REPORTED=1
    notify_deploy_status "$@"
}

# The people-facing half of a result: on-call, the graph marker, the Discord card with the deploy log attached.
notify_deploy_status() {
    oncall_deploy "$1" "${2:-}"
    notify_deploy_card "$@"
}

# The graph marker and the Discord card. A success sends them from a background job started the moment the release
# is recorded as a success (the end of this script), with a copy of the log up to that moment, so neither the lock
# nor the work after `validated` waits on Discord; that job sets STAGE_NOW to the moment of success, so the card's
# times stop there. The success's on-call resolves are sent inline, under the lock (see the end of this script).
notify_deploy_card() {
    local status="$1"  # "success", "fail", or "rolledback" (web auto-rolled back)
    local reason="${2:-}"  # optional failure reason

    record_deploy_event "$status" "$reason"

    [ -z "$DISCORD_WEBHOOK" ] && return 0

    local color title env_label

    get_commit_info
    env_label=$(echo "$ENVIRONMENT" | tr '[:lower:]' '[:upper:]')

    if [ "$status" = "success" ]; then
        local elapsed mins secs
        elapsed=$(( ${STAGE_NOW:-$(date +%s)} - DEPLOY_START_TIME ))
        mins=$(( elapsed / 60 ))
        secs=$(( elapsed % 60 ))
        color=65280    # green
        title=$(printf '[%s] Commit %s - deploy succeeded in %02d:%02d' "$env_label" "$DEPLOY_SHORT_HASH" "$mins" "$secs")
    elif [ "$status" = "rolledback" ]; then
        color=15105570 # orange — shipped, failed the bake, previous release restored
        title="[$env_label] Commit $DEPLOY_SHORT_HASH - ↩️ auto-rolled back to previous release"
    else
        color=16711680 # red
        title="[$env_label] Commit $DEPLOY_SHORT_HASH - deploy failed: $reason"
    fi

    local payload
    payload=$(printf '{"embeds":[{"title":"%s","description":"%s","color":%d,"fields":%s,"footer":{"text":"%s"}}]}' \
        "$title" "$DEPLOY_COMMIT_MSG" "$color" "$(stage_fields_json "$status")" "$DEPLOY_AUTHOR")

    if [ -n "$DEPLOY_MSG_ID" ]; then
        local edited=false
        if [ -f "$DEPLOY_LOG" ]; then
            # Try multipart PATCH with log file attached.
            # Use --form-string for payload_json to avoid curl interpreting
            # special characters (;, @) in the JSON as form-field directives.
            curl_retry -X PATCH \
                --form-string "payload_json=$payload" \
                -F "file=@${DEPLOY_LOG};filename=deploy-${ENVIRONMENT}-${DEPLOY_SHORT_HASH}.txt" \
                "${DISCORD_WEBHOOK}/messages/${DEPLOY_MSG_ID}" > /dev/null && edited=true
        fi
        # Fallback: JSON-only PATCH (no log attachment) so embed color always updates.
        if [ "$edited" = false ]; then
            curl_retry -X PATCH -H "Content-Type: application/json" \
                -d "$payload" "${DISCORD_WEBHOOK}/messages/${DEPLOY_MSG_ID}" > /dev/null || \
                log "WARNING: Failed to edit Discord webhook message after retries."
        fi
    else
        if [ -f "$DEPLOY_LOG" ]; then
            curl_retry \
                --form-string "payload_json=$payload" \
                -F "file=@${DEPLOY_LOG};filename=deploy-${ENVIRONMENT}-${DEPLOY_SHORT_HASH}.txt" \
                "$DISCORD_WEBHOOK" > /dev/null || \
                log "WARNING: Failed to send Discord webhook notification after retries."
        else
            curl_retry -H "Content-Type: application/json" \
                -d "$payload" "$DISCORD_WEBHOOK" > /dev/null || \
                log "WARNING: Failed to send Discord webhook notification after retries."
        fi
    fi
}

# ── Helper: docker compose with project config ──────────────────────────────
dc() {
    "$DOCKER_BIN" compose -p "$PROJECT_NAME" --env-file "$ENV_FILE" "$@"
}

# The value of KEY in the env file (the last assignment wins, quotes stripped); empty when unset.
env_file_value() {
    grep -E "^$1=" "$ENV_FILE" 2>/dev/null | tail -n1 | cut -d= -f2- | sed -e 's/^"//' -e 's/"$//' -e "s/^'//" -e "s/'$//" || true
}

# RMexcHange runs when the env file carries its secret: web uses it to reach rmx-server, and rmx-server refuses to
# start without it. One switch for the pull, the start and the roll below.
exchange_enabled() {
    [ -n "$(env_file_value RMX_INTERNAL_SECRET)" ]
}

# HMAC-SHA256 of the label $2 under the secret $1, hex: a key for one service that says nothing about the secret.
# openssl takes the key on its argv for the instant it runs, as in deploy/oncall-send.sh.
derive_key() {
    printf '%s' "$2" | openssl dgst -sha256 -hmac "$1" -r 2>/dev/null | cut -d' ' -f1
}

# The crossing (hosted worlds, docs/hosted-worlds.md) runs when the env file names the host that players reach it under.
crossing_enabled() {
    [ -n "$(env_file_value CROSSING_HOST)" ]
}

# Its key is derived from BETTER_AUTH_SECRET as lib/worlds/tickets.server.ts derives it for web, unless the env file has
# one. The crossing gets the key alone: that secret signs every site session, and this service faces the internet.
crossing_export_key() {
    local key secret
    key=$(env_file_value CROSSING_SECRET)
    if [ -z "$key" ]; then
        secret=$(env_file_value BETTER_AUTH_SECRET)
        [ -n "$secret" ] && command -v openssl > /dev/null 2>&1 || return 1
        key=$(derive_key "$secret" 'rmhstudios crossing v1')
        [[ "$key" =~ ^[0-9a-f]{64}$ ]] || return 1
    fi
    export CROSSING_SECRET="$key"
}

# Whether the running crossing is the one this release would start: the same binary under the same settings.
crossing_is_current() {
    local container="${PROJECT_NAME}-crossing" binary=/app/web-rs/rmh-crossing want have
    [ "$("$DOCKER_BIN" inspect -f '{{.State.Running}}' "$container" 2>/dev/null)" = true ] || return 1
    want=$(dc --profile crossing config --hash crossing 2>/dev/null | awk '{print $2}')
    have=$("$DOCKER_BIN" inspect -f '{{index .Config.Labels "com.docker.compose.config-hash"}}' "$container" 2>/dev/null)
    [ -n "$want" ] && [ "$want" = "$have" ] || return 1
    want=$("$DOCKER_BIN" run --rm --network none --entrypoint sha256sum "${IMAGE_NAME}:latest" "$binary" 2>/dev/null)
    have=$("$DOCKER_BIN" exec "$container" sha256sum "$binary" 2>/dev/null)
    [ -n "$want" ] && [ "$want" = "$have" ]
}

# ── Helper: size the DB pools in the live web container ─────────────────────
# Step 3b runs scripts/db-connection-budget.mjs, which reads the server's max_connections. It used to start a throwaway
# container from the new web image for it: 2-4 s on an idle host, 33-36 s during a deploy while dockerd extracts the
# pull, which was most of the migrate stage. The answer depends only on that server setting, the database settings
# the web service is created with (env file, docker-compose.yml) and the script, so while those are the same this
# asks the web container that is already serving instead (`docker exec`, about 1-2 s), in the
# background from the start of the pull stage, and step 3b joins it. The script is this release's copy from the
# checkout, piped in on stdin (the container's own is the previous release's); `pg` resolves from /app/node_modules.
# The pool variables are passed as compose would set them for a NEW web container (shell environment, then the env
# file, then the script's defaults, which are compose's): the live one may run with pools an earlier plan shrank.
# Every doubt falls back to the throwaway container, as before: no running live container, an env file,
# docker-compose.yml or hotswap-web.sh changed since that container was created, database settings in it that differ
# from the env file (live_web_pool_refusal), an exec that fails or times out, or an answer
# without a `db-budget:` line or with "could not read max_connections". DEPLOY_POOL_PLAN_LIVE=0 turns it off.
ACTIVE_CONF="${ACTIVE_CONF:-/home/rmhstudios/rmhstudios-web-active.conf}"
POOL_PLAN_PID=""
POOL_PLAN_FILE=""
POOL_PLAN_LIVE=""
POOL_PLAN_FALLBACK_REASON="the live web container was not asked"
# The web container Apache routes to, by deploy/hotswap-web.sh's rule: the port in ACTIVE_CONF, blue when there is none.
live_web_container_name() {
    local port="$PORT_WEB" p
    if [ -f "$ACTIVE_CONF" ]; then
        p=$(grep -oE 'WEB_UPSTREAM_PORT[[:space:]]+[0-9]+' "$ACTIVE_CONF" 2>/dev/null | grep -oE '[0-9]+' | head -n1 || true)
        [ -z "$p" ] || port="$p"
    fi
    if [ "$port" = "$PORT_WEB" ]; then echo "${PROJECT_NAME}-web-blue"; else echo "${PROJECT_NAME}-web-green"; fi
}
# Why the live container cannot answer for a new one; nothing when it can. A container's environment, networks and
# extra hosts are fixed when it is CREATED (by hotswap-web.sh's `compose run` of docker-compose.yml's web service,
# with the env file); a restart (a reboot, dockerd, the hotswap's `docker start` of the old container on a rollback)
# keeps them, so the times are compared with `.Created`, never `.State.StartedAt`. The live answer is refused when
# the env file, docker-compose.yml or deploy/hotswap-web.sh changed after the container was created (git rewrites a
# checked-out file only when its content changes, so this release changing either file, or any release since that
# container, refuses it), and when the container's own DATABASE_URL / DATABASE_DIRECT_URL, the two values
# db-connection-budget.mjs reads, differ from the env file's. Those values are compared here and never printed.
live_web_pool_refusal() {
    local name="$1" running="" created="" created_s file file_m line live_url="" live_direct=""
    read -r running created < <("$DOCKER_BIN" inspect -f '{{.State.Running}} {{.Created}}' "$name" 2>/dev/null || true) || true
    [ "$running" = true ] || { echo "no running live web container (${name})"; return 0; }
    created_s=$(date -d "$created" +%s 2>/dev/null) || { echo "cannot read when ${name} was created (${created:-?})"; return 0; }
    for file in "$ENV_FILE" "$REPO_DIR/docker-compose.yml" "$REPO_DIR/deploy/hotswap-web.sh"; do
        file_m=$(stat -c %Y "$file" 2>/dev/null) || { echo "cannot read the time of ${file#"$REPO_DIR"/}"; return 0; }
        [ "$file_m" -lt "$created_s" ] || { echo "${file#"$REPO_DIR"/} changed after ${name} was created"; return 0; }
    done
    while IFS= read -r line; do
        case "$line" in
            DATABASE_URL=*) live_url="${line#DATABASE_URL=}" ;;
            DATABASE_DIRECT_URL=*) live_direct="${line#DATABASE_DIRECT_URL=}" ;;
        esac
    done < <("$DOCKER_BIN" inspect -f '{{range .Config.Env}}{{println .}}{{end}}' "$name" 2>/dev/null || true)
    if [ "$live_url" != "$(env_file_value DATABASE_URL)" ] || [ "$live_direct" != "$(env_file_value DATABASE_DIRECT_URL)" ]; then
        echo "${name} holds database settings that differ from ${ENV_FILE}"
    fi
    return 0
}
start_pool_plan_in_live_web() {
    local script="$REPO_DIR/scripts/db-connection-budget.mjs" name why
    [ "${DEPLOY_POOL_PLAN_LIVE:-1}" = 1 ] || { POOL_PLAN_FALLBACK_REASON="DEPLOY_POOL_PLAN_LIVE=0"; return 0; }
    [ -f "$script" ] || return 0
    name=$(live_web_container_name)
    why=$(live_web_pool_refusal "$name")
    if [ -n "$why" ]; then POOL_PLAN_FALLBACK_REASON="$why"; return 0; fi
    POOL_PLAN_FILE=$(mktemp /tmp/deploy-pool-plan.XXXXXX) || return 0
    local -a env_args=(
        -e "DATABASE_POOL_SIZE=${DATABASE_POOL_SIZE:-$(env_file_value DATABASE_POOL_SIZE)}"
        -e "NITRO_CLUSTER_WORKERS=${WEB_WORKERS:-$(env_file_value WEB_WORKERS)}"
        -e "SERVER_DB_POOL_SIZE=$(env_file_value SERVER_DB_POOL_SIZE)"
        -e "AUTH_DB_POOL_SIZE=$(env_file_value AUTH_DB_POOL_SIZE)"
        -e "JOBS_DB_POOL_SIZE=$(env_file_value JOBS_DB_POOL_SIZE)"
    )
    POOL_PLAN_LIVE="$name"
    log "Asking the live web container ${name} for the DB pool plan while the images pull..."
    (
        exec 200>&-
        t0=$(date +%s); rc=0
        timeout "${DEPLOY_POOL_PLAN_TIMEOUT_SECONDS:-60}" "$DOCKER_BIN" exec -i -w /app "${env_args[@]}" "$name" \
            node --input-type=module - < "$script" > "$POOL_PLAN_FILE" 2>&1 || rc=$?
        echo "$rc $(( $(date +%s) - t0 ))" > "${POOL_PLAN_FILE}.rc"
    ) &
    POOL_PLAN_PID=$!
}
# Waits for the live container's answer. Returns 0 with POOL_PLAN / POOL_PLAN_EXIT set when it is usable; 1 (with
# POOL_PLAN_FALLBACK_REASON) when step 3b must ask a throwaway container instead.
join_pool_plan_in_live_web() {
    local rc=1 secs='?' out=""
    [ -n "$POOL_PLAN_PID" ] || return 1
    wait "$POOL_PLAN_PID" 2>/dev/null || true
    POOL_PLAN_PID=""
    [ ! -s "${POOL_PLAN_FILE}.rc" ] || read -r rc secs < "${POOL_PLAN_FILE}.rc" || true
    out=$(cat "$POOL_PLAN_FILE" 2>/dev/null || true)
    rm -f "$POOL_PLAN_FILE" "${POOL_PLAN_FILE}.rc"
    if [ "$rc" = 0 ] && [[ "$out" == *"db-budget:"* ]] && [[ "$out" != *"could not read max_connections"* ]]; then
        log "  The live web container ${POOL_PLAN_LIVE} answered in ${secs}s."
        POOL_PLAN="$out"
        POOL_PLAN_EXIT=0
        return 0
    fi
    POOL_PLAN_FALLBACK_REASON="the live web container ${POOL_PLAN_LIVE} did not answer usably (exit ${rc}, ${secs}s)"
    [ -z "$out" ] || printf '%s\n' "$out" | tail -n 5 | sed 's/^/    live: /'
    return 1
}

# ── Helper: prune stale SHA-tagged rollback images ──────────────────────────
# Each deploy tags ${IMAGE_NAME}:${GIT_SHA} for instant rollback. These images
# are large (full node_modules + .output + Chromium on the slim image, multiple GB each) and
# `docker image prune` never touches them because they're tagged. Keep the 2
# newest (current + one rollback target), remove the rest — the older SHAs are
# almost never used and are the single biggest avoidable disk cost.
# Optional arg: how many newest SHA tags to keep (default 2). Under disk
# pressure we call it with 1 to reclaim a rollback image's GBs BEFORE resorting
# to a full build-cache wipe that would evict the warm pnpm-store/.vinxi mounts.
prune_rollback_images() {
    # Default keep=1 (one rollback target per image). These images are LARGE
    # (this monorepo's node_modules + ~1.5GB .output + Chromium on the slim image),
    # and on the small root disk each retained SHA is several GB of unique layers.
    # Keeping 1 instead of 2 frees a full image set and is the cheapest way to stop
    # the disk-pressure cache wipes. Callers pass an explicit count to override.
    local keep="${1:-1}"
    # Both the slim (${IMAGE_NAME}) and full (${FULL_IMAGE_NAME}) images are
    # SHA-tagged each deploy; trim each repo to its N newest tags. They share
    # most layers on disk, so this is mostly about untagging — but untagged old
    # SHAs are what let `image prune` reclaim the unique layers underneath.
    # Prefetch tags (deploy/prefetch-images.sh) are on the GHCR repositories, not these, so they never count as rollback
    # images; the `prefetch-` filter keeps it so if one is ever put here. prune_prefetch_tags owns them.
    local img
    for img in "${IMAGE_NAME}" "${FULL_IMAGE_NAME:-${IMAGE_NAME}-full}" "${EXCHANGE_IMAGE_NAME:-${PROJECT_NAME}-exchange}"; do
        "$DOCKER_BIN" images "${img}" --format '{{.Tag}} {{.CreatedAt}}' 2>/dev/null | \
            grep -v 'latest' | grep -v '^prefetch-' | sort -k2 -r | tail -n +$((keep + 1)) | awk -v img="$img" '{print img ":" $1}' | \
            xargs -r "$DOCKER_BIN" rmi 2>/dev/null || true
    done
}

# ── Helper: drop the tags deploy/prefetch-images.sh left ────────────────────
# A prefetch tags each image it pulls <GHCR repository>:prefetch-<CI run id>-<epoch>-<digest 12 hex>: pulled by digest
# alone, the image would be dangling on the classic image store, and the `image prune -f` in reclaim_disk would delete
# it before its release used it. A prefetch tag is dropped here (`rmi` on a tag: an untag while the image has other
# tags, the image itself when it was the last one) when
#   - `consumed` is passed and the tag is on one of this release's images (its digest, or the image :latest now
#     names): call it so only once the release's own tags point at them;
#   - it was prefetched for an OLDER CI run than this release: that run's release is superseded, since deploy.sh never
#     deploys an ancestor of the live release (run 0, a prefetch with no run id, is left to the age rule);
#   - it is older than PREFETCH_TAG_TTL_SECONDS (default 7200), a prefetch whose release never came.
# A pull request's prefetch tag (<repository>:prefetch-pr<n>-<epoch>-<digest 12 hex>, sent before its merge) carries no
# run id, so only `consumed` and the age rule drop it here: other open pull requests' prefetches stay for their own
# releases. deploy/prefetch-images.sh keeps at most a few of them and drops a closed pull request's.
# A tag on this release's digests is never dropped before `consumed`, and one from a NEWER run (CI pushed the next
# release while this one deployed) is kept for that release.
prune_prefetch_tags() {
    local consumed="${1:-}" now mine=0 own=" " ids=" " d img repo tag id run epoch hex why
    now=$(date +%s)
    if [[ "${DEPLOY_RELEASE_ID:-}" =~ ^release-([0-9]{1,18})-[0-9]+$ ]]; then mine="${BASH_REMATCH[1]}"; fi
    for d in "${RELEASE_EXPECT_WEB_DIGEST:-}" "${RELEASE_EXPECT_FULL_DIGEST:-}" "${RELEASE_EXPECT_EXCHANGE_DIGEST:-}"; do
        if [[ "$d" =~ ^sha256:([0-9a-f]{12}) ]]; then own="${own}${BASH_REMATCH[1]} "; fi
    done
    if [ "$consumed" = consumed ]; then
        for img in "${IMAGE_NAME}:latest" "${FULL_IMAGE_NAME}:latest" "${EXCHANGE_IMAGE_NAME}:latest"; do
            ids="${ids}$("$DOCKER_BIN" image inspect -f '{{.Id}}' "$img" 2>/dev/null || true) "
        done
    fi
    for repo in "$GHCR_IMAGE" "$GHCR_IMAGE_FULL" "$GHCR_IMAGE_EXCHANGE"; do
        while read -r tag id; do
            if [[ "$tag" =~ ^prefetch-pr[0-9]{1,10}-([0-9]{1,12})-([0-9a-f]{12})$ ]]; then
                # A pull request's prefetch (candidate-image.yml): no run id, so only `consumed` and the age rule apply.
                run=0; epoch="${BASH_REMATCH[1]}"; hex="${BASH_REMATCH[2]}"
            elif [[ "$tag" =~ ^prefetch-([0-9]{1,18})-([0-9]{1,12})-([0-9a-f]{12})$ ]]; then
                run="${BASH_REMATCH[1]}"; epoch="${BASH_REMATCH[2]}"; hex="${BASH_REMATCH[3]}"
            else
                continue
            fi
            why=""
            if [ "$consumed" = consumed ] && { [[ "$own" == *" $hex "* ]] || [[ -n "$id" && "$ids" == *" $id "* ]]; }; then
                why="consumed by this release"
            elif [[ "$own" == *" $hex "* ]]; then
                continue
            elif [ "$run" -gt 0 ] && [ "$mine" -gt 0 ] && [ "$run" -lt "$mine" ]; then
                why="superseded: CI run ${run} is older than this release's ${mine}"
            elif [ $((now - epoch)) -gt "${PREFETCH_TAG_TTL_SECONDS:-7200}" ]; then
                why="expired: prefetched $(( (now - epoch) / 60 )) min ago"
            fi
            [ -n "$why" ] || continue
            log "  dropping prefetch tag ${repo}:${tag} (${why})"
            "$DOCKER_BIN" rmi "${repo}:${tag}" > /dev/null 2>&1 || true
        done < <("$DOCKER_BIN" images "$repo" --no-trunc --format '{{.Tag}} {{.ID}}' 2>/dev/null || true)
    done
    return 0
}

# Whether this release's images, by their approved digests, are already on disk (a prefetch pulled them). Then the
# pull needs no transient room for layers, only the headroom. A release without digests (a manual run) says no.
release_images_on_disk() {
    local ref
    [[ "${RELEASE_EXPECT_WEB_DIGEST:-}" =~ ^sha256:[0-9a-f]{64}$ && "${RELEASE_EXPECT_FULL_DIGEST:-}" =~ ^sha256:[0-9a-f]{64}$ ]] || return 1
    for ref in "${GHCR_IMAGE}@${RELEASE_EXPECT_WEB_DIGEST}" "${GHCR_IMAGE_FULL}@${RELEASE_EXPECT_FULL_DIGEST}" \
        ${RELEASE_EXPECT_EXCHANGE_DIGEST:+"${GHCR_IMAGE_EXCHANGE}@${RELEASE_EXPECT_EXCHANGE_DIGEST}"}; do
        "$DOCKER_BIN" image inspect "$ref" > /dev/null 2>&1 || return 1
    done
}

# ── Helper: reclaim disk in tiers ───────────────────────────────────────────
# The host no longer builds (images are pulled from GHCR), so nothing here is
# needed for the next deploy except the running containers and one rollback image.
#   gentle — stopped containers, dangling images, BuildKit cache older than
#            DEPLOY_BUILD_CACHE_KEEP_HOURS (default 72). Always safe, runs every deploy.
#   hard [target_gb] — escalates one step at a time and STOPS as soon as free space
#            reaches target_gb, logging the free space after each tier:
#              1. all BuildKit cache;
#              2. host cleanup as root (core dumps, journald, apt cache, stale deploy temp
#                 files, then old SHA release images) — see below;
#              3. rollback images trimmed to 1;
#              4. every unused image, which also removes the :rollback image the
#                 post-deploy rollback depends on, so it is the last resort. It takes
#                 prefetched images too (deploy/prefetch-images.sh); their release then
#                 pulls them itself.
# Tier 2 exists because this script runs in the webhook's sandbox (ProtectSystem=strict)
# and cannot touch host files. It writes a request into REPO_DIR/.deploy-run, which
# rmh-disk-cleanup-urgent.path turns into a root run of deploy/disk-cleanup.sh in target
# mode (deploy/host-cleanup-request.sh holds the request/wait helper). Without that unit
# installed one line says how, and the Docker-only tiers run exactly as before. The
# pull-retry on "no space left" comes through here too. Sets HOST_CLEANUP_OUTCOME.
# The BuildKit cache is the one thing no deploy step ever cleaned: it was left by
# the old build-on-host era and sat at 11.6 GB on a 45 GB disk.
HOST_CLEANUP_OUTCOME="host cleanup not needed"
reclaim_disk() {
    local tier="${1:-gentle}" target="${2:-0}" rc
    # Superseded and expired prefetches first: never this release's own, nor a newer one's (see prune_prefetch_tags).
    prune_prefetch_tags
    "$DOCKER_BIN" container prune -f > /dev/null 2>&1 || true
    "$DOCKER_BIN" image prune -f > /dev/null 2>&1 || true
    if [ "$tier" = hard ]; then
        "$DOCKER_BIN" builder prune -af > /dev/null 2>&1 || true
        log "Reclaim tier 1 (all BuildKit cache): $(free_disk_gb)G free."
        [ "$target" -gt 0 ] && [ "$(free_disk_gb)" -ge "$target" ] && return 0
        if [ "$target" -gt 0 ]; then
            [ -f "$REPO_DIR/deploy/host-cleanup-request.sh" ] && . "$REPO_DIR/deploy/host-cleanup-request.sh"
            if declare -F request_host_cleanup > /dev/null; then
                log "Reclaim tier 2: asking root for host cleanup (up to ${DEPLOY_HOST_CLEANUP_WAIT_SECONDS:-300}s)..."
                request_host_cleanup "$target" && rc=0 || rc=$?
                log "Reclaim tier 2 (${HOST_CLEANUP_OUTCOME}): $(free_disk_gb)G free."
                if [ "$rc" -eq 2 ]; then
                    log "  To let deploys clean host files too: sudo cp deploy/systemd/rmh-disk-cleanup-urgent.{path,service} /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now rmh-disk-cleanup-urgent.path"
                fi
            else
                HOST_CLEANUP_OUTCOME="host cleanup unavailable (deploy/host-cleanup-request.sh missing)"
            fi
            [ "$(free_disk_gb)" -ge "$target" ] && return 0
        fi
        prune_rollback_images 1
        log "Reclaim tier 3 (rollback images trimmed to 1): $(free_disk_gb)G free."
        [ "$target" -gt 0 ] && [ "$(free_disk_gb)" -ge "$target" ] && return 0
        "$DOCKER_BIN" image prune -af > /dev/null 2>&1 || true
        log "Reclaim tier 4 (all unused images): $(free_disk_gb)G free."
    else
        "$DOCKER_BIN" builder prune -f --filter "until=${DEPLOY_BUILD_CACHE_KEEP_HOURS:-72}h" > /dev/null 2>&1 || true
        prune_rollback_images
    fi
    return 0
}

# ── Helper: free space (whole GB) on the filesystem backing Docker's data dir ─
# Falls back to / if the Docker root can't be determined.
free_disk_gb() {
    local root
    root=$("$DOCKER_BIN" info --format '{{.DockerRootDir}}' 2>/dev/null)
    [ -d "$root" ] || root="/"
    df -BG --output=avail "$root" 2>/dev/null | tail -1 | tr -dc '0-9' || echo 0
}

# ── Helper: total size (whole GB) of the filesystem backing Docker's data dir ─
# Used to self-calibrate the build-cache caps to the actual disk so they never
# exceed available space (the headroom guarantee). Falls back to / .
total_disk_gb() {
    local root
    root=$("$DOCKER_BIN" info --format '{{.DockerRootDir}}' 2>/dev/null)
    [ -d "$root" ] || root="/"
    df -BG --output=size "$root" 2>/dev/null | tail -1 | tr -dc '0-9' || echo 0
}

cleanup() {
    local rc=$?
    # A web hotswap still running (its bake, under DEPLOY_ASYNC_BAKE, or a stop in the middle of the swap) ends before
    # this script, and so before the deploy lock is released: a newer deploy would otherwise take the spare colour,
    # which holds the bake's stopped rollback target. Its events are still journaled, and a bake that ends after the
    # release's success is reported below.
    if [ -n "${HOTSWAP_FD:-}" ] && [ "${HOTSWAP_DONE:-1}" = 0 ] && declare -F pump_hotswap > /dev/null; then
        log "Waiting for the web hotswap to end before exiting (exit ${rc})..."
        pump_hotswap || true
    fi
    # A prepared web container that was never flipped to is removed (the live one is never touched).
    if [ "${WEB_FLIP_STARTED:-1}" = 0 ] && declare -F discard_web_prepare > /dev/null; then
        discard_web_prepare "the deploy is exiting (exit ${rc}) before its flip" || true
    fi
    if [ "$rc" -ne 0 ] && [ "$DEPLOY_REPORTED" = 0 ]; then flush_deferred_steps || true; release_event fail || true; fi
    if [ -n "${BG_HEALTH_PID:-}" ]; then kill "$BG_HEALTH_PID" 2>/dev/null || true; wait "$BG_HEALTH_PID" 2>/dev/null || true; fi
    if [ -n "${POOL_PLAN_PID:-}" ]; then kill "$POOL_PLAN_PID" 2>/dev/null || true; wait "$POOL_PLAN_PID" 2>/dev/null || true; fi
    [ -z "${POOL_PLAN_FILE:-}" ] || rm -f "$POOL_PLAN_FILE" "${POOL_PLAN_FILE}.rc"
    # A deploy that announced itself but exits without a final status (an
    # unexpected `set -e` failure, a kill) would otherwise sit at "deploying"
    # forever with nobody told. Sent before the tail is joined, which can wait for a
    # `compose up` already under way.
    if [ "$DEPLOY_IN_PROGRESS" = 1 ] && [ "$DEPLOY_REPORTED" = 0 ] && [ -f "${REPO_DIR}/deploy/oncall-send.sh" ]; then
        bash "${REPO_DIR}/deploy/oncall-send.sh" alert firing D04 2 "Deploy died without reporting a result" \
            "Commit ${DEPLOY_SHORT_HASH:-unknown} on ${ENVIRONMENT}: deploy.sh exited $rc before a final status. Check webhook.log." || true
    fi
    if [ "$DEPLOY_IN_PROGRESS" = 1 ] && [ "$DEPLOY_REPORTED" = 0 ]; then
        discord_close 16711680 "deploy died (exit $rc) without a result — check webhook.log" || true
    fi
    # A deploy that ends early (a failed or rolled-back hotswap, any error) asks the best-effort tail to stop rather
    # than waiting out a model download or a health wait while it holds the lock: the tail finishes only a
    # `compose up` already under way (its own timeout bounds it) and skips the rest (join_best_effort_tail).
    if [ -n "${TAIL_PID:-}" ] && declare -F join_best_effort_tail > /dev/null; then
        join_best_effort_tail "the deploy is exiting (exit ${rc})" || true
    fi
    [ -z "${TAIL_LOG:-}" ] || rm -f "$TAIL_LOG" "${TAIL_LOG}.wiki-rebuild" "${TAIL_LOG}.stop"
    # Stopped between the success and the success notifications (a TERM in those few lines): send what is missing.
    if [ -n "${SUCCESS_AT:-}" ]; then
        [ "${SUCCESS_ONCALL_SENT:-0}" = 1 ] || oncall_deploy success "" || true
        [ "${SUCCESS_CARD_SENT:-0}" = 1 ] || STAGE_NOW="$SUCCESS_AT" notify_deploy_card success "" || true
        # Stopped while the bake that outlived the success still ran (a TERM, an error after `success`): the bake has
        # ended above, and how it ended is reported now, after the success notifications, as at the end of the
        # script: its end journaled, or a rollback as the post-validated phase with its D02/D01 page and card.
        if [ "${BAKE_PENDING_AT_SUCCESS:-0}" = 1 ] && [ "${HOTSWAP_DONE:-0}" = 1 ] && declare -F finish_late_bake > /dev/null; then
            finish_late_bake || true
        fi
    fi
    [ -z "${HEALTH_RESULT_FILE:-}" ] || rm -f "$HEALTH_RESULT_FILE" "${HEALTH_RESULT_FILE}.workers" "${HEALTH_RESULT_FILE}.second" "${HEALTH_RESULT_FILE}.second.tmp"
    [ -z "$STEP_DEFER_FILE" ] || rm -f "$STEP_DEFER_FILE"
    [ -z "${HOTSWAP_SPOOL:-}" ] || rm -f "$HOTSWAP_SPOOL"
    rm -f "$DEPLOY_LOG"
}
trap cleanup EXIT

# ── Helper: time a step, log its duration and journal it ─────────────────────
# step_start <label> [key]: the key names the step in the release journal (deploy/release-state.mjs `steps`, the
# release's `steps` list), so a slow stage can be attributed from the journal alone: the migrate stage is the
# migration check plus the pool sizing, the health stage the join, the second look and the tail. Without a key the
# label is slugged. Every step, timed in this shell or in a background job, is appended to STEP_DEFER_FILE as
# `<name> <seconds> <at ms>`, and flush_deferred_steps journals the file with ONE node start (one read-modify-write)
# just before the result is recorded: before `validated`, or before the failure update_deploy_status or cleanup
# records. A node start with two fsyncs per step used to sit on the path to `validated`, 12-15 times per deploy.
# Without the file (mktemp failed) this shell journals each step at once, as before, and background jobs' are lost.
# Nothing is journaled once the release has reported its result (the journal refuses writes after `success`).
STEP_KEY=""
STEP_DEFER_FILE=""
step_start() {
    STEP_START_TIME=$(date +%s)
    STEP_KEY="${2:-$(printf '%s' "$1" | tr '[:upper:]' '[:lower:]' | sed -E 's/[^a-z0-9]+/-/g; s/^-+//' | cut -c1-48 | sed -E 's/-+$//')}"
    log "$1"
}

step_done() {
    local elapsed=$(( $(date +%s) - STEP_START_TIME ))
    log "  └─ done in ${elapsed}s"
    journal_step "$STEP_KEY" "$elapsed"
}

journal_step() {
    local name="$1" seconds="$2" sha="${GIT_SHA_FULL:-$DEPLOY_TARGET_SHA}"
    [[ "$name" =~ ^[a-z][a-z0-9-]{0,47}$ && "$seconds" =~ ^[0-9]+$ ]] || return 0
    if [ -n "$STEP_DEFER_FILE" ]; then
        printf '%s %s %s\n' "$name" "$seconds" "$(date +%s%3N)" >> "$STEP_DEFER_FILE" 2>/dev/null || true
        return 0
    fi
    [ "${BASHPID:-$$}" = "$$" ] && [ "$DEPLOY_REPORTED" = 0 ] && [[ "$sha" =~ ^[0-9a-f]{40}$ ]] || return 0
    node "$REPO_DIR/deploy/release-state.mjs" step "$DEPLOY_STATE_DIR" "$DEPLOY_RELEASE_ID" "$sha" "$name" "$seconds" 2>/dev/null || true
}

# Journals every step timed so far (see journal_step) in one write. The file is renamed away first, so a background
# job that times a step meanwhile starts a new file instead of losing its line to the truncation.
flush_deferred_steps() {
    local sha="${GIT_SHA_FULL:-$DEPLOY_TARGET_SHA}" batch
    [ -n "$STEP_DEFER_FILE" ] && [ -s "$STEP_DEFER_FILE" ] || return 0
    [ "${BASHPID:-$$}" = "$$" ] && [ "$DEPLOY_REPORTED" = 0 ] && [[ "$sha" =~ ^[0-9a-f]{40}$ ]] || return 0
    batch="${STEP_DEFER_FILE}.flush"
    mv -f "$STEP_DEFER_FILE" "$batch" 2>/dev/null || return 0
    node "$REPO_DIR/deploy/release-state.mjs" steps "$DEPLOY_STATE_DIR" "$DEPLOY_RELEASE_ID" "$sha" "$batch" 2>/dev/null || true
    rm -f "$batch"
}

# One line of host pressure for the log: load, free memory, swap in use, and the kernel's I/O stall share when
# it exposes one (/proc/pressure/io). Diagnostic only: the migration check takes 2-4 s on an idle host and 33-36 s
# inside a deploy (webhook.log), and this shows what the host was doing while it ran.
host_load_summary() {
    local load avail swap_used io
    load=$(cut -d' ' -f1-3 /proc/loadavg 2>/dev/null || echo '?')
    avail=$(awk '/^MemAvailable:/ {printf "%d", $2/1024}' /proc/meminfo 2>/dev/null)
    swap_used=$(awk '/^SwapTotal:/ {t=$2} /^SwapFree:/ {f=$2} END {printf "%d", (t-f)/1024}' /proc/meminfo 2>/dev/null)
    io=$(awk '/^some/ {print $2}' /proc/pressure/io 2>/dev/null)
    echo "load ${load}, ${avail:-?} MB available, ${swap_used:-?} MB swap used${io:+, io stall ${io}}"
}

# ── Discord pipeline checklist ──────────────────────────────────────────────
# The deploy's Discord embed carries a live checklist of these stages, edited in
# place as each one starts (`stage <key>`), so the channel shows WHERE a deploy
# is — not just "deploying…" for six minutes. Coarser than step_start on
# purpose: these are the phases a human cares about. `stage_note` adds detail to
# the current line (the bake countdown, a rollback reason). Progress edits are
# ONE short best-effort request each — never curl_retry — so a slow or down
# Discord can't stretch a deploy; the final update_deploy_status keeps retries.
STAGE_KEYS=(fetch pull migrate services swap bake health)
STAGE_LABELS=("Fetch code" "Pull images" "Migrate database" "Start services" "Swap web (blue/green)" "Smoke test + bake" "Health checks")
STAGE_CUR=-1
STAGE_T0=0
STAGE_DUR=()
STAGE_NOTE=""
# Progress edits wait until send_deploy_started has announced THIS commit — the
# fetch stage runs before the reset, when HEAD is still the previous release.
DEPLOY_ANNOUNCED=0

fmt_dur() {
    if [ "$1" -ge 60 ]; then printf '%dm %02ds' $(($1 / 60)) $(($1 % 60)); else printf '%ds' "$1"; fi
}

# stage_fields_json <running|success|fail|rolledback> — the embed's fields: the kept CI line, then the Pipeline.
stage_fields_json() {
    local state="$1" i icon line lines="" now
    now="${STAGE_NOW:-$(date +%s)}"
    for i in "${!STAGE_KEYS[@]}"; do
        if [ "$STAGE_CUR" -lt 0 ] || [ "$i" -gt "$STAGE_CUR" ]; then
            line="⬜ ${STAGE_LABELS[$i]}"
        elif [ "$i" -lt "$STAGE_CUR" ]; then
            line="✅ ${STAGE_LABELS[$i]} · $(fmt_dur "${STAGE_DUR[$i]:-0}")"
        else
            case "$state" in
                success) icon="✅" ;; fail) icon="❌" ;; rolledback) icon="↩️" ;; *) icon="🔄" ;;
            esac
            line="${icon} ${STAGE_LABELS[$i]}"
            [ "$state" != "running" ] && line="${line} · $(fmt_dur $((now - STAGE_T0)))"
            [ -n "$STAGE_NOTE" ] && line="${line} · ${STAGE_NOTE}"
        fi
        lines="${lines}${lines:+\\n}${line}"
    done
    printf '[%s{"name":"Pipeline","value":"%s"}]' "${DEPLOY_CI_FIELD:+$DEPLOY_CI_FIELD,}" "$lines"
}

discord_progress() {
    [ -n "$DISCORD_WEBHOOK" ] && [ -n "$DEPLOY_MSG_ID" ] && [ "$DEPLOY_ANNOUNCED" = 1 ] || return 0
    [ "$STAGE_CUR" -ge 0 ] || return 0
    # Once the result is reported (the bake goes on after `validated`), a progress edit would turn the final card back
    # into a running checklist.
    [ "$DEPLOY_REPORTED" = 0 ] || return 0
    local env_label payload
    env_label=$(echo "$ENVIRONMENT" | tr '[:lower:]' '[:upper:]')
    payload=$(printf '{"embeds":[{"title":"%s","description":"%s","color":%d,"fields":%s,"footer":{"text":"%s · elapsed %s"}}]}' \
        "[$env_label] Commit $DEPLOY_SHORT_HASH - deploying · $((STAGE_CUR + 1))/${#STAGE_KEYS[@]} ${STAGE_LABELS[$STAGE_CUR]}" \
        "$DEPLOY_COMMIT_MSG" 10181046 "$(stage_fields_json running)" "$DEPLOY_AUTHOR" \
        "$(fmt_dur $(( $(date +%s) - DEPLOY_START_TIME )))")
    curl -s -o /dev/null --max-time 5 -X PATCH -H "Content-Type: application/json" \
        -d "$payload" "${DISCORD_WEBHOOK}/messages/${DEPLOY_MSG_ID}" 2>/dev/null || true
}

stage() {
    release_event "$1"
    local i now
    now=$(date +%s)
    for i in "${!STAGE_KEYS[@]}"; do
        [ "${STAGE_KEYS[$i]}" = "$1" ] || continue
        [ "$STAGE_CUR" -ge 0 ] && STAGE_DUR[STAGE_CUR]=$((now - STAGE_T0))
        STAGE_CUR=$i
        STAGE_T0=$now
        STAGE_NOTE=""
        discord_progress
        # The best-effort tail runs beside the bake (start_best_effort_tail, defined before step 4b).
        if [ "$1" = bake ] && declare -F start_best_effort_tail > /dev/null; then start_best_effort_tail; fi
        return 0
    done
}

# Stripped of JSON metacharacters: the note is spliced into the payload raw.
stage_note() {
    STAGE_NOTE=$(printf '%s' "$1" | tr -d '"\\')
    discord_progress
}

# ── Helper: wait for a service port to be published on the host ──────────────
# All four probed services publish on 127.0.0.1 (docker-compose.yml), so a
# listening socket is the signal. Two things this has to get right:
#
#  1. `count=$((count + 1))`, NEVER `(( count++ ))`. This script runs under
#     `set -e`, and an arithmetic COMMAND whose expression evaluates to 0
#     returns exit status 1 — which is exactly what a post-increment returns on
#     the FIRST pass, since count starts at 0. That killed the backgrounded
#     subshell about one second in, so the nominal 30s budget was really a
#     single probe and the diagnostic below was unreachable. Any service that
#     took a moment to (re)publish its port after `compose up` — or that blipped
#     while restarting — then failed the deploy here at Step 5, i.e. AFTER Step
#     4b had already hotswapped Apache onto the new web container: the release
#     had visibly shipped and the deploy still reported "port health check
#     failed" (and skipped the prune/cache-rule steps below). An assignment
#     always returns 0, so the loop now spends its full budget.
#  2. `ss` (iproute2) is not guaranteed to be on PATH. Without a fallback its
#     absence makes every probe silently never match — the same false failure,
#     with the retries doing nothing to help. bash's /dev/tcp connect is a
#     builtin and needs no package.
#
# The budget only costs wall-clock on a genuine failure (a healthy port returns
# on the first probe) and runs inside the parallel health wave's 120s, so it
# is free to be generous here. Override with PORT_HEALTH_TIMEOUT if needed.
check_port() {
    local port=$1 count=0 max_retries="${PORT_HEALTH_TIMEOUT:-60}" probe=ss
    command -v ss >/dev/null 2>&1 || probe=connect
    while [ "$count" -lt "$max_retries" ]; do
        if [ "$probe" = ss ]; then
            if ss -tuln 2>/dev/null | grep -qE "[:.]${port}\b"; then
                return 0
            fi
        elif (exec 3<>"/dev/tcp/127.0.0.1/${port}") 2>/dev/null; then
            return 0
        fi
        sleep 1
        count=$((count + 1))
    done
    log "ERROR: Port $port did not come up after ${max_retries}s (probe: ${probe})."
    return 1
}

# ── Main deploy ─────────────────────────────────────────────────────────────

cd "$REPO_DIR" || { echo "FATAL: Cannot cd to $REPO_DIR"; exit 1; }

# While this release waits for the lock, pull its images by their approved digests through
# deploy/prefetch-images.sh, so its pull stage finds them on disk. A running release holds the
# lock through its 120 s bake, and the waiting one used to sleep through it. Only the pull runs
# early: this release's tags, every prune and every container change still wait for the lock.
# PREFETCH_LOCK_WAIT_SECONDS=0: when another merge prefetch is running it is most likely CI's for
# this same release (sent when the images were pushed), so this one just skips; a pull request's
# speculative prefetch steps aside for it instead (the script waits for that). Fd 200 is closed in
# the child, or it would hold the deploy lock once this shell takes it (see the log tee below).
# DEPLOY_PREFETCH_WHILE_QUEUED=0 turns it off; a release without digests (a manual run) skips it.
QUEUED_PREFETCH_PID=""
start_queued_prefetch() {
    local script="$REPO_DIR/deploy/prefetch-images.sh" run=0
    local -a refs
    [ "${DEPLOY_PREFETCH_WHILE_QUEUED:-1}" = 1 ] && [ -f "$script" ] || return 0
    [[ "${RELEASE_EXPECT_WEB_DIGEST:-}" =~ ^sha256:[0-9a-f]{64}$ && "${RELEASE_EXPECT_FULL_DIGEST:-}" =~ ^sha256:[0-9a-f]{64}$ ]] || return 0
    refs=("${GHCR_IMAGE}@${RELEASE_EXPECT_WEB_DIGEST}" "${GHCR_IMAGE_FULL}@${RELEASE_EXPECT_FULL_DIGEST}")
    if [[ "${RELEASE_EXPECT_EXCHANGE_DIGEST:-}" =~ ^sha256:[0-9a-f]{64}$ ]]; then
        refs+=("${GHCR_IMAGE_EXCHANGE}@${RELEASE_EXPECT_EXCHANGE_DIGEST}")
    fi
    if [[ "$DEPLOY_RELEASE_ID" =~ ^release-([0-9]{1,18})-[0-9]+$ ]]; then run="${BASH_REMATCH[1]}"; fi
    log "Pulling this release's images by digest while it waits for the lock (deploy/prefetch-images.sh)."
    PREFETCH_RUN_ID="$run" PREFETCH_LOCK_WAIT_SECONDS=0 nice -n 10 bash "$script" "${refs[@]}" 200>&- &
    QUEUED_PREFETCH_PID=$!
}
# A release that will not deploy (superseded, or it gave up on the lock) stops its prefetch. Only while
# the prefetch is still a running job of this shell: bash reaps it once it finishes, during the long
# lock wait, and its PID may by now belong to some other process, which must not be signalled.
stop_queued_prefetch() {
    local pid="$QUEUED_PREFETCH_PID" cmd=""
    QUEUED_PREFETCH_PID=""
    [ -n "$pid" ] || return 0
    jobs -pr | grep -x "$pid" >/dev/null || return 0  # no -q: an early exit would SIGPIPE `jobs` under pipefail
    if [ -r "/proc/$pid/cmdline" ]; then
        cmd=$(tr '\0' ' ' < "/proc/$pid/cmdline" 2>/dev/null) || return 0
        [[ "$cmd" == *prefetch-images.sh* ]] || return 0
    fi
    pkill -TERM -P "$pid" 2>/dev/null || true
    kill "$pid" 2>/dev/null || true
}

# The two checks that end a request without deploying. Both run once it holds the lock, and only
# then: they compare with the live release, which the deploy holding the lock can still change (it
# promotes minutes after it takes the lock, and a failed bake restores the release before it).
# A stale rollback: the post-deploy guard's (or an alarm's) rollback names the release it means to
# replace in DEPLOY_EXPECT_LIVE_ID, and a newer release is serving by now.
refuse_stale_rollback() {
    [ -n "${DEPLOY_EXPECT_LIVE_ID:-}" ] || return 0
    local current_live
    current_live=$(node "$REPO_DIR/deploy/release-state.mjs" read "$DEPLOY_STATE_DIR" live id)
    [ "$current_live" = "$DEPLOY_EXPECT_LIVE_ID" ] && return 0
    release_event superseded
    log "A newer release is serving; refusing stale rollback."
    exit 0
}
# A late push: GitHub does not deliver push events in order, and the flock only serialises deploys,
# so a webhook for an older commit can arrive after a newer one has deployed (#914 after #915 on
# 2026-10-21, which silently reverted #915). A requested SHA that is a strict ancestor of the live
# release is already contained in it: skip. An intentional rollback sets ALLOW_OLDER_DEPLOY=1.
skip_if_older_than_live() {
    [ -n "$DEPLOY_TARGET_SHA" ] && [ "${ALLOW_OLDER_DEPLOY:-0}" != "1" ] || return 0
    local live_sha target_sha
    live_sha=$(node "$REPO_DIR/deploy/release-state.mjs" read "$DEPLOY_STATE_DIR" live sha)
    target_sha=$("$GIT_BIN" rev-parse --verify --quiet "${DEPLOY_TARGET_SHA}^{commit}" 2>/dev/null || true)
    if [ -n "$live_sha" ] && [ -n "$target_sha" ] && [ "$target_sha" != "$live_sha" ] \
        && "$GIT_BIN" merge-base --is-ancestor "$target_sha" "$live_sha" 2>/dev/null; then
        log "Requested ${target_sha:0:12} is OLDER than the live ${live_sha:0:12} (an ancestor of it) — skipping so a late webhook cannot roll production back."
        log "  For an intentional rollback re-run with ALLOW_OLDER_DEPLOY=1."
        # Without an end phase CI waits for this release until it gives up, and calls the deploy incomplete.
        release_event superseded || log "WARNING: release journal could not record superseded"
        discord_close 9807270 "⏭️ skipped — already contained in the live release"
        exit 0
    fi
    return 0
}

# The queue file names the request that runs next: the newest one to find the lock held. Every such
# request writes it on arrival, replacing the one before, and once a request holds the lock it
# deploys only if the queue file still names it (below). Nothing removes it: a request that runs
# leaves its own entry, so one still waiting behind it reads that PID and is superseded, and a
# newer request that wrote it meanwhile keeps its place (removing it after the read used to drop
# such an entry, and that newer request then exited as superseded, with nothing newer to run).
# Four lines, so the running deploy's bake can tell what is waiting (bake_newer_release_waiting in
# deploy/bake-policy.sh, which cuts the bake short only for a push of a commit that descends from
# the one this deploy shipped, with enough lock wait left to deploy after it):
#   1. the waiting deploy.sh's PID (the only line older readers look at);
#   2. its DEPLOY_TARGET_SHA, empty for a branch-tip run;
#   3. its kind: `rollback` when DEPLOY_EXPECT_LIVE_ID or ALLOW_OLDER_DEPLOY=1 is set (the webhook's rollback
#      action and the post-deploy guard set them), else `push`;
#   4. the epoch second its lock wait runs out (arrival + DEPLOY_LOCK_WAIT_SECONDS; it starts waiting a
#      moment later, so the real deadline is no earlier).
# Written to a temp file in the same directory and renamed over it, so a reader never sees half of it.
write_queue_entry() {
    local kind=push tmp="${QUEUE_FILE}.$$" deadline
    if [ -n "${DEPLOY_EXPECT_LIVE_ID:-}" ] || [ "${ALLOW_OLDER_DEPLOY:-0}" = 1 ]; then kind=rollback; fi
    deadline=$(( $(date +%s) + LOCK_WAIT_SECONDS ))
    { printf '%s\n%s\n%s\n%s\n' "$$" "$DEPLOY_TARGET_SHA" "$kind" "$deadline" > "$tmp" && mv -f "$tmp" "$QUEUE_FILE"; } || {
        rm -f "$tmp"
        log "FATAL: cannot write the deploy queue file $QUEUE_FILE."
        exit 1
    }
}

# Acquire deploy lock via flock (fd 200) — per-environment lock
if ! touch "$LOCKFILE" 2>/dev/null; then
    log "FATAL: Cannot create lockfile $LOCKFILE"
    exit 1
fi
# A self-restart (below, after the fetch) execs the new deploy.sh with fd 200 still open. The flock
# belongs to that open file description, which survives exec (bash does not mark fd 200 close-on-exec),
# so this process still holds the lock: reopening fd 200 would drop it, and a request blocked on the
# lock could take it in between. Keep it; `flock -n` below then succeeds at once and this process never
# enters the wait path or the queue file. The guard's redeploy inherits DEPLOY_SELF_RESTARTED too, but
# not fd 200 (it is started with 200>&-), so it opens the lock as usual.
lock_fd_inherited() {
    [ -n "${DEPLOY_SELF_RESTARTED:-}" ] || return 1
    if [ -d "/proc/$$/fd" ]; then
        [ "/proc/$$/fd/200" -ef "$LOCKFILE" ]
    else
        { : >&200; } 2>/dev/null
    fi
}
if lock_fd_inherited; then
    log "Restarted with the new deploy.sh; keeping the deploy lock this process already holds."
else
    exec 200>>"$LOCKFILE"
fi

release_event queued
if ! flock -n 200; then
    # Another deploy is running — signal for redeploy with our PID
    log "Deploy already in progress. Queuing for redeploy after current deploy finishes."
    discord_close 16776960 "⏳ queued behind the deploy in progress…"
    write_queue_entry
    start_queued_prefetch

    # Block until the running deploy releases the lock. A healthy deploy holds it
    # for ~10-15 min; bound the wait so a wedged holder fails this release loudly
    # (the exit trap reports it) instead of leaving it "queued" forever. A request that
    # gives up removes only its own temp file: the queue file may name a newer request by now.
    # (The running deploy's bake may end early for this request: bake_newer_release_waiting.)
    if ! flock -w "$LOCK_WAIT_SECONDS" 200; then
        log "FATAL: Failed to acquire deploy lock within ${LOCK_WAIT_SECONDS}s — another deploy is wedged (see 'fuser $LOCKFILE')."
        rm -f "${QUEUE_FILE}.$$"
        stop_queued_prefetch
        exit 1
    fi

    # Check if we're still the most recent queued instance. A newer request replaced this one in the
    # queue file, whether it is still waiting or has run since (it leaves its entry): either way this
    # one is superseded.
    queued_pid=""
    if [ ! -e "$QUEUE_FILE" ]; then
        # Nothing in this version removes it, so something else did (a hand clean-up of /tmp, or a holder
        # still running an older deploy.sh that removed it after its read). Whether a newer request
        # wrote it is unknown: deploying could run an older commit after a newer one, so stop, and say so.
        stop_queued_prefetch
        log "FATAL: the deploy queue file $QUEUE_FILE vanished while this request waited; not deploying. If it is the newest commit, deploy it again."
        discord_close 16711680 "⚠️ queue file vanished while queued; not deployed — re-run if this is the newest commit"
        exit 1
    fi
    read -r queued_pid 2>/dev/null < "$QUEUE_FILE" || true
    if [ "$queued_pid" != "$$" ]; then
        stop_queued_prefetch
        release_event superseded
        log "Superseded by a newer deploy request. Exiting."
        discord_close 9807270 "⏹️ superseded by a newer commit while queued; not deployed"
        exit 0
    fi

    # We're the latest: proceed, leaving the entry in place (see write_queue_entry). A prefetch still running
    # is left to finish: the pull stage's `docker pull` of the same digest waits on the layer downloads already
    # in flight in the daemon instead of starting them over.
    log "=== Queued deploy now executing ==="
fi

release_event lock-acquired
refuse_stale_rollback
log "=== Deploy triggered ($ENVIRONMENT, branch=$BRANCH, release=$DEPLOY_RELEASE_ID) ==="
DEPLOY_START_TIME=$(date +%s)

# Capture all deploy output to log file.
# IMPORTANT: close fd 200 (flock) inside the process substitution so the tee
# subprocess does not inherit the deploy lock. Without this, the tee (which
# outlives a self-restart and the deploy itself) would hold the flock after
# the deploy exits, and the next request would wait for it.
# Guard: only set up tee once — skip on self-restart to avoid doubled output.
if [ -z "${DEPLOY_SELF_RESTARTED:-}" ]; then
    exec > >(exec 200>&-; tee -a "$DEPLOY_LOG") 2>&1
fi

# ── Step 1: Pull latest code ────────────────────────────────────────────────
# Every step's timing collects here until the result is recorded (journal_step, flush_deferred_steps).
STEP_DEFER_FILE=$(mktemp /tmp/deploy-steps.XXXXXX 2>/dev/null) || STEP_DEFER_FILE=""
stage fetch
step_start "Fetching latest code..." fetch-code

# The release live before this deploy — the post-deploy guard's rollback
# target. Exported so the self-restart below (HEAD already moved) keeps it.
export PREV_DEPLOYED_SHA="${PREV_DEPLOYED_SHA:-$(node "$REPO_DIR/deploy/release-state.mjs" read "$DEPLOY_STATE_DIR" last-successful sha)}"
export PREV_RELEASE_ID="${PREV_RELEASE_ID:-$(node "$REPO_DIR/deploy/release-state.mjs" read "$DEPLOY_STATE_DIR" live id)}"
export PREV_WEB_REF="${PREV_WEB_REF:-$(node "$REPO_DIR/deploy/release-state.mjs" read "$DEPLOY_STATE_DIR" last-successful webDigest)}"
export PREV_FULL_REF="${PREV_FULL_REF:-$(node "$REPO_DIR/deploy/release-state.mjs" read "$DEPLOY_STATE_DIR" last-successful fullDigest)}"

# Snapshot deploy.sh hash before pulling so we can detect self-updates.
DEPLOY_SCRIPT_PATH="${REPO_DIR}/deploy.sh"
PRE_PULL_HASH=$(sha256sum "$DEPLOY_SCRIPT_PATH" | awk '{print $1}')

"$GIT_BIN" fetch "$REMOTE_REPO" "$BRANCH" || {
    log "ERROR: git fetch failed."
    update_deploy_status fail "git fetch failed"
    exit 1
}

"$GIT_BIN" checkout "$BRANCH" 2>/dev/null || "$GIT_BIN" checkout -b "$BRANCH" "$REMOTE_REPO/$BRANCH"

# Never roll production back because a webhook arrived late (skip_if_older_than_live): after the
# fetch, so the requested commit is in the clone if it is on the branch.
skip_if_older_than_live

# Deploy target: the exact commit CI built + pushed to GHCR (passed as $2), so
# the checked-out code and the pulled image are the same SHA even if
# origin/$BRANCH has already advanced past it. Falls back to the branch tip for
# manual runs (`./deploy.sh production`) that pass no SHA, or if the requested
# SHA somehow isn't reachable after the fetch.
RESET_TARGET="$REMOTE_REPO/$BRANCH"
if [ -n "$DEPLOY_TARGET_SHA" ]; then
    if "$GIT_BIN" cat-file -e "${DEPLOY_TARGET_SHA}^{commit}" 2>/dev/null; then
        RESET_TARGET="$DEPLOY_TARGET_SHA"
    else
        "$GIT_BIN" fetch "$REMOTE_REPO" "$DEPLOY_TARGET_SHA" || { release_event fail; log "Cannot fetch the approved SHA; refusing branch-tip fallback."; exit 1; }
        "$GIT_BIN" cat-file -e "${DEPLOY_TARGET_SHA}^{commit}" || exit 1
        RESET_TARGET="$DEPLOY_TARGET_SHA"
    fi
fi
"$GIT_BIN" reset --hard "$RESET_TARGET" || {
    log "ERROR: git reset failed."
    update_deploy_status fail "git reset failed"
    exit 1
}
step_done

# ── Self-restart if deploy.sh was updated ────────────────────────────────────
# Compare the hash of deploy.sh after the pull. If it changed, exec the new
# version so the rest of the deploy runs with the updated logic. The env var
# DEPLOY_SELF_RESTARTED prevents infinite re-exec loops.
POST_PULL_HASH=$(sha256sum "$DEPLOY_SCRIPT_PATH" | awk '{print $1}')
if [ "$PRE_PULL_HASH" != "$POST_PULL_HASH" ] && [ -z "${DEPLOY_SELF_RESTARTED:-}" ]; then
    log "deploy.sh was updated during pull — restarting with the new version."
    # Keep the deploy lock across the exec: fd 200 stays open (it is not close-on-exec), the flock
    # belongs to its open file description, and the new process keeps using it (lock_fd_inherited
    # above) instead of reopening the file. Closing it here, as this used to, freed the lock for a
    # moment, and a request blocked on it could deploy ahead of this one, or this one had to queue
    # behind the request it should have run before.
    export DEPLOY_SELF_RESTARTED=1
    # The new process times the fetch again from the top, into its own file.
    [ -z "$STEP_DEFER_FILE" ] || rm -f "$STEP_DEFER_FILE"
    exec bash "$DEPLOY_SCRIPT_PATH" "$ENVIRONMENT" "$DEPLOY_TARGET_SHA"
fi

# ── Step 1c: (removed) Apache CDN asset permissions ──────────────────────────
# Heavy static assets (/library, /music, /models, /sprites) used to be served
# off disk by Apache, which needed world-read perms re-asserted every deploy.
# They now live in Cloudflare R2 and are published by CI (the `assets` job in
# deploy.yml), so Apache no longer touches them and no chmod dance is needed.

IMAGE_NAME="${PROJECT_NAME}-app"
# Full image (Go status/assets: + Go bins). Built from the
# same Dockerfile as the slim web image, target runner-full. Must match the
# `image:` for the status/assets services in docker-compose.yml.
FULL_IMAGE_NAME="${IMAGE_NAME}-full"
# Must match the `image:` of the exchange service in docker-compose.yml.
EXCHANGE_IMAGE_NAME="${PROJECT_NAME}-exchange"
GIT_SHA=$("$GIT_BIN" rev-parse --short HEAD 2>/dev/null || echo "unknown")
# Full (untruncated) commit SHA — the immutable tag CI pushes to GHCR. After the
# reset above, HEAD is exactly the deploy target, so this is the tag to pull.
GIT_SHA_FULL=$("$GIT_BIN" rev-parse HEAD 2>/dev/null || echo "")

release_event fetched
send_deploy_started
DEPLOY_IN_PROGRESS=1  # from here on, exiting without update_deploy_status is a D04 (cleanup)

# ── Step 1b: Disk check before the pull ─────────────────────────────────────
# The heavy build now runs in GitHub Actions, so the old BuildKit-cache headroom
# math is gone. We just need room for the incoming image layers: confirm there's
# enough free space to pull, and reclaim only when there is not. Thresholds are
# env-overridable.
#   DEPLOY_HEADROOM_GB     — free space the deploy must always leave (default 2)
#   DEPLOY_PULL_RESERVE_GB — transient space the incoming image layers need (default 6)
# The routine cleanup (`reclaim_disk gentle`: stopped containers, dangling images, old BuildKit cache, rollback images
# beyond one) used to run here on every release. Its `rmi` of the older rollback image deleted overlay2 trees on the
# disk the pull was extracting onto, at the moment the pull needed it most, while the same work runs again after the
# release (step 6, which keeps two). Now it runs here only when free space is below what the pull needs, before the
# hard ladder, which is unchanged. Between releases the disk holds the two SHA image sets step 6 keeps, so one more set
# during the pull is what the free-space check above accounts for.
stage pull
step_start "Checking disk before the pull..." disk-check
# The pool sizing (step 3b) asks the live web container while the pull runs; see start_pool_plan_in_live_web.
start_pool_plan_in_live_web

DEPLOY_HEADROOM_GB="${DEPLOY_HEADROOM_GB:-2}"
DEPLOY_PULL_RESERVE_GB="${DEPLOY_PULL_RESERVE_GB:-6}"
DISK_TOTAL_GB=$(total_disk_gb)
# A prefetch (deploy/prefetch-images.sh) may already have pulled this release's images. Their layers then take space
# that the reserve was meant for, and asking for the reserve on top would send a healthy host into the hard reclaim
# below, whose last tier deletes those very images; so with them on disk the pull only needs the headroom.
pull_need_gb() {
    if release_images_on_disk; then echo "$DEPLOY_HEADROOM_GB"; else echo $(( DEPLOY_HEADROOM_GB + DEPLOY_PULL_RESERVE_GB )); fi
}
NEED_FREE_GB=$(pull_need_gb)
DISK_FREE_GB=$(free_disk_gb)
if [ "${DISK_FREE_GB:-0}" -lt "$NEED_FREE_GB" ]; then
    log "Disk: ${DISK_FREE_GB}G free, under the ${NEED_FREE_GB}G the pull needs — running the routine cleanup first."
    reclaim_disk gentle
fi
NEED_FREE_GB=$(pull_need_gb)
DISK_FREE_GB=$(free_disk_gb)
if [ "$NEED_FREE_GB" = "$DEPLOY_HEADROOM_GB" ] && [ "$DEPLOY_PULL_RESERVE_GB" != 0 ]; then
    log "This release's images are already on disk (prefetched by digest); the pull needs no ${DEPLOY_PULL_RESERVE_GB}G reserve."
fi
log "Disk: ${DISK_FREE_GB}G free of ${DISK_TOTAL_GB}G (need ≥ ${NEED_FREE_GB}G to pull and keep ${DEPLOY_HEADROOM_GB}G headroom)."
if [ "${DISK_FREE_GB:-0}" -lt "$NEED_FREE_GB" ]; then
    log "Low disk — reclaiming BuildKit cache, then host files (as root), then rollback images, then unused images, until ${NEED_FREE_GB}G is free."
    reclaim_disk hard "$NEED_FREE_GB"
    # The last tier removes unused images, prefetched ones included: then the pull needs its reserve again.
    NEED_FREE_GB=$(pull_need_gb)
    DISK_FREE_GB=$(free_disk_gb)
    # Fail closed on the full requirement, not just the headroom: pulling into less
    # than the incoming layers need fills the disk MID-pull, which takes down
    # Postgres and every container's writable layer with it (2026-10-25).
    if [ "${DISK_FREE_GB:-0}" -lt "$NEED_FREE_GB" ]; then
        log "ERROR: only ${DISK_FREE_GB}G free after reclaiming — need ≥ ${NEED_FREE_GB}G to pull safely (${HOST_CLEANUP_OUTCOME}). Refusing; nothing was changed."
        log "  Find the space: bash deploy/disk-report.sh; sudo du -xh / --max-depth=2 | sort -h | tail -25"
        update_deploy_status fail "insufficient disk to pull safely"
        exit 1
    fi
    log "After reclaim: ${DISK_FREE_GB}G free."
else
    log "Disk healthy (the routine cleanup runs after the release, step 6)."
fi
step_done

# NOTE: the old "Step 1e: generate library covers" ran here. The static library
# (bundled public/library/*.pdf → data/library-metadata.json) has been fully
# retired — the catalogue JSON is empty, the bundled PDFs were removed from the
# repo, and lib/library.server.ts now reads LibraryDocument rows (DB) with covers
# in R2 (coverKey → asset()). So there is nothing to render on the host and the
# step was a no-op; it's removed.

# (The R2 static asset publish runs in CI, before this script is triggered; see
#  the Step 2a note below.)

# ── Step 2: Pull pre-built images from GHCR ──────────────────────────────────
# The two images (slim web → runner, full status/assets → runner-full) are
# built + pushed by .github/workflows/deploy.yml on GitHub's native ARM64
# runners, each tagged with the full commit SHA. We pull THIS deploy's SHA and
# retag it to the local names docker-compose.yml expects (${IMAGE_NAME}:latest /
# ${FULL_IMAGE_NAME}:latest), so the compose file and the blue/green hotswap need
# no changes. This replaces the old on-host `vite build` entirely — no BuildKit,
# no cache mounts, no build-disk gymnastics.
step_start "Pulling images from GHCR (${GHCR_IMAGE}:${GIT_SHA_FULL})..." pull-images

if [ -z "$GIT_SHA_FULL" ]; then
    log "ERROR: could not determine the commit SHA to pull."
    update_deploy_status fail "no image tag to pull"
    exit 1
fi

# Authenticate to GHCR when a token is available. If the packages are public the
# pull succeeds without a login, so a missing/failed login is only a warning — we
# still attempt the (possibly anonymous) pull and let it be the hard gate.
if [ -n "$GHCR_TOKEN" ]; then
    if ! printf '%s' "$GHCR_TOKEN" | "$DOCKER_BIN" login "$GHCR_REGISTRY" -u "$GHCR_USER" --password-stdin > /dev/null 2>&1; then
        log "WARNING: docker login to ${GHCR_REGISTRY} failed — attempting an unauthenticated pull (works only if the package is public)."
    fi
else
    log "No GHCR_TOKEN set — attempting an unauthenticated pull (works only if the package is public)."
fi

# Pull both images CONCURRENTLY. They are separate repos but share most base
# layers; the full image's unique layers (Go bins) can transfer
# while the web image's layers extract, instead of strictly after. Docker's
# per-layer locking makes shared-layer pulls safe to overlap. Each pull's log is
# captured to its own file so a failure still reports WHICH image and why, exactly
# as the old serial version did.
WEB_PULL_REF="${GHCR_IMAGE}:${GIT_SHA_FULL}"
FULL_PULL_REF="${GHCR_IMAGE_FULL}:${GIT_SHA_FULL}"
if [ -n "${RELEASE_EXPECT_WEB_DIGEST:-}" ] || [ -n "${RELEASE_EXPECT_FULL_DIGEST:-}" ]; then
    [[ "$RELEASE_EXPECT_WEB_DIGEST" =~ ^sha256:[0-9a-f]{64}$ ]] || exit 1
    [[ "$RELEASE_EXPECT_FULL_DIGEST" =~ ^sha256:[0-9a-f]{64}$ ]] || exit 1
    WEB_PULL_REF="${GHCR_IMAGE}@${RELEASE_EXPECT_WEB_DIGEST}"
    FULL_PULL_REF="${GHCR_IMAGE_FULL}@${RELEASE_EXPECT_FULL_DIGEST}"
fi
# The exchange image is pulled by its approved digest when the release carries one. A release without one (a manual
# deploy, a rollback to a release built before rmx-server joined the bake, or a host whose webhook listener predates
# RELEASE_EXPECT_EXCHANGE_DIGEST) pulls the per-commit tag the bake pushed instead (immutable per release, like
# web/full's default ref) whenever the exchange is on (RMX_INTERNAL_SECRET set). It used to pull only when the host
# had no exchange image at all, so after the first image every digest-less deploy kept the stale engine forever
# (2026-12-04: #2007's web asked for 1s candles the old rmx-server rejected). That fallback is best-effort:
# EXCHANGE_PULL_OPTIONAL=1 makes a failed pull (a commit built before the exchange joined the bake) a warning, and
# the host keeps the exchange image it has.
EXCHANGE_PULL_REF=""
EXCHANGE_PULL_OPTIONAL=0
if [ -n "${RELEASE_EXPECT_EXCHANGE_DIGEST:-}" ]; then
    [[ "$RELEASE_EXPECT_EXCHANGE_DIGEST" =~ ^sha256:[0-9a-f]{64}$ ]] || exit 1
    EXCHANGE_PULL_REF="${GHCR_IMAGE_EXCHANGE}@${RELEASE_EXPECT_EXCHANGE_DIGEST}"
elif exchange_enabled; then
    EXCHANGE_PULL_REF="${GHCR_IMAGE_EXCHANGE}:${GIT_SHA_FULL}"
    EXCHANGE_PULL_OPTIONAL=1
    log "WARNING: this release carries no approved exchange digest (RELEASE_EXPECT_EXCHANGE_DIGEST is empty). CI sends one with every build, so the host's webhook listener (webhook-server.cjs) is probably stale: restart it from this checkout. Pulling ${EXCHANGE_PULL_REF} instead (best-effort)."
fi
# An image this release names by its approved digest that is already on disk (a prefetch pulled it, by that digest:
# release_images_on_disk's test, per image) is not pulled again. `docker pull <repo>@<digest>` would only re-read the
# manifest from GHCR, and Docker verified the content against that digest when it stored it. A tag (a manual run, the
# exchange's best-effort fallback) is always pulled: what it names can move.
pull_unless_on_disk() {
    if [[ "$1" == *@sha256:* ]] && "$DOCKER_BIN" image inspect "$1" > /dev/null 2>&1; then
        echo "$1 is already on disk (pulled by its digest before this release); not pulling it again."
        return 0
    fi
    "$DOCKER_BIN" pull "$1"
}
# Sets web_pull_ok / full_pull_ok (0 = pulled) and PULL_NO_SPACE (1 = a pull died
# because the disk filled, which reclaiming space can fix; anything else cannot).
pull_images() {
    local web_log full_log exchange_log
    web_log=$(mktemp /tmp/pull-web.XXXXXX)
    full_log=$(mktemp /tmp/pull-full.XXXXXX)
    exchange_log=$(mktemp /tmp/pull-exchange.XXXXXX)
    pull_unless_on_disk "$WEB_PULL_REF"  > "$web_log" 2>&1 & local pull_web=$!
    pull_unless_on_disk "$FULL_PULL_REF" > "$full_log" 2>&1 & local pull_full=$!
    local pull_exchange=""
    if [ -n "$EXCHANGE_PULL_REF" ]; then
        pull_unless_on_disk "$EXCHANGE_PULL_REF" > "$exchange_log" 2>&1 & pull_exchange=$!
    fi
    web_pull_ok=0; full_pull_ok=0; exchange_pull_ok=0; PULL_NO_SPACE=0
    wait "$pull_web"  || web_pull_ok=1
    wait "$pull_full" || full_pull_ok=1
    if [ -n "$pull_exchange" ]; then wait "$pull_exchange" || exchange_pull_ok=1; fi
    cat "$web_log" "$full_log" "$exchange_log"
    if [ "$web_pull_ok" -ne 0 ] || [ "$full_pull_ok" -ne 0 ] || [ "$exchange_pull_ok" -ne 0 ]; then
        if grep -qi 'no space left' "$web_log" "$full_log" "$exchange_log" 2>/dev/null; then PULL_NO_SPACE=1; fi
        if grep -qiE 'zstd|unsupported media type|unknown media type' "$web_log" "$full_log" "$exchange_log" 2>/dev/null; then
            log "HINT: this Docker engine cannot pull zstd image layers. Nothing was changed on this host. Fix: set the repo variable DEPLOY_IMAGE_COMPRESSION=gzip and re-run the deploy (or upgrade Docker Engine to >= 23.0)."
        fi
    fi
    rm -f "$web_log" "$full_log" "$exchange_log"
}
pull_images
# The up-front check estimates what a pull needs; layers can still outgrow it. A pull
# that dies on "no space left" is retried ONCE after reclaiming everything not needed
# (layers already downloaded are kept, so the retry is cheap). Other failures are not.
if [ "$PULL_NO_SPACE" = 1 ]; then
    log "Pull ran out of disk (${DISK_FREE_GB:-?}G free beforehand) — reclaiming and retrying once..."
    reclaim_disk hard "${NEED_FREE_GB:-0}"
    log "$(free_disk_gb)G free after reclaim."
    pull_images
fi

if [ "$web_pull_ok" -ne 0 ]; then
    log "ERROR: failed to pull ${GHCR_IMAGE}:${GIT_SHA_FULL}."
    update_deploy_status fail "image pull failed (web)"
    exit 1
fi
if [ "$full_pull_ok" -ne 0 ]; then
    log "ERROR: failed to pull ${GHCR_IMAGE_FULL}:${GIT_SHA_FULL}."
    update_deploy_status fail "image pull failed (full)"
    exit 1
fi
if [ "$exchange_pull_ok" -ne 0 ]; then
    # Once the exchange is on (RMX_INTERNAL_SECRET set), its image is part of the release like web and full. Until
    # then a failed pull must not hold up the site: warn and leave the host's exchange image as it is.
    if exchange_enabled && [ "$EXCHANGE_PULL_OPTIONAL" != 1 ]; then
        log "ERROR: failed to pull ${EXCHANGE_PULL_REF}."
        update_deploy_status fail "image pull failed (exchange)"
        exit 1
    fi
    if [ "$EXCHANGE_PULL_OPTIONAL" = 1 ]; then
        log "WARNING: failed to pull ${EXCHANGE_PULL_REF} (best-effort fallback: no approved digest); the deploy goes on with the exchange image this host already has, if any."
    else
        log "WARNING: failed to pull ${EXCHANGE_PULL_REF}; the exchange is off (no RMX_INTERNAL_SECRET), so the deploy goes on without it."
    fi
    EXCHANGE_PULL_REF=""
fi

"$DOCKER_BIN" tag "$WEB_PULL_REF" "${GHCR_IMAGE}:${GIT_SHA_FULL}"
"$DOCKER_BIN" tag "$FULL_PULL_REF" "${GHCR_IMAGE_FULL}:${GIT_SHA_FULL}"
export RELEASE_WEB_DIGEST=$("$DOCKER_BIN" image inspect -f '{{index .RepoDigests 0}}' "$WEB_PULL_REF")
export RELEASE_FULL_DIGEST=$("$DOCKER_BIN" image inspect -f '{{index .RepoDigests 0}}' "$FULL_PULL_REF")
export RELEASE_CONFIG_HASH=$("$DOCKER_BIN" image inspect -f '{{index .Config.Labels "io.rmh.public-config-hash"}}' "$WEB_PULL_REF")
release_event pulled

# Before :latest moves, keep what it pointed at as :rollback — the release the
# non-web services are restored to if they fail their health checks after
# `compose up` (rollback_non_web below). Absent on a first deploy: no rollback.
for img in "$IMAGE_NAME" "$FULL_IMAGE_NAME"; do
    if "$DOCKER_BIN" image inspect "${img}:latest" >/dev/null 2>&1; then
        "$DOCKER_BIN" tag "${img}:latest" "${img}:rollback" || true
    fi
done

# Retag the pulled images to the local names docker-compose.yml references — both
# :latest (the compose `image:`) and :${GIT_SHA} (instant rollback target).
# Layers are shared, so the extra tags cost almost no disk.
"$DOCKER_BIN" tag "${GHCR_IMAGE}:${GIT_SHA_FULL}"      "${IMAGE_NAME}:latest"
"$DOCKER_BIN" tag "${GHCR_IMAGE}:${GIT_SHA_FULL}"      "${IMAGE_NAME}:${GIT_SHA}"
"$DOCKER_BIN" tag "${GHCR_IMAGE_FULL}:${GIT_SHA_FULL}" "${FULL_IMAGE_NAME}:latest"
"$DOCKER_BIN" tag "${GHCR_IMAGE_FULL}:${GIT_SHA_FULL}" "${FULL_IMAGE_NAME}:${GIT_SHA}"
if [ -n "$EXCHANGE_PULL_REF" ]; then
    "$DOCKER_BIN" tag "$EXCHANGE_PULL_REF" "${GHCR_IMAGE_EXCHANGE}:${GIT_SHA_FULL}"
    "$DOCKER_BIN" tag "$EXCHANGE_PULL_REF" "${EXCHANGE_IMAGE_NAME}:latest"
    "$DOCKER_BIN" tag "$EXCHANGE_PULL_REF" "${EXCHANGE_IMAGE_NAME}:${GIT_SHA}"
fi
step_done

# ── Step 2a: (moved to CI) Publish immutable candidate assets ───────────────
# public/{music,models,sprites} are published to R2 under static/<content-hash>/ by the `assets` job in
# .github/workflows/deploy.yml, and the deploy gate waits for it, so they are in R2 before this script is even asked to
# run. The host used to do it here: it read ~650 local files to compare checksums while the disk was still busy
# extracting the pull (webhook.log: I/O stall 35-48% and a 43 s migration check, with the sync ending in the same second).
# Older namespaces stay in R2 for existing tabs and rollback images.

# ── Step 3: Run database migrations ───────────────────────────────────────────
stage migrate
step_start "Running database migrations..." migration-check

# Extract DB host and port from DATABASE_URL for diagnostics
DB_HOST=$(grep -oP '(?<=@)[^:/@]+(?=[:\/])' "$ENV_FILE" | head -1)
DB_PORT=$(grep -oP '(?<=@)[^/]+' "$ENV_FILE" | head -1 | grep -oP ':\K[0-9]+')
DB_PORT="${DB_PORT:-5432}"

# The full check: one `scripts/db/migrate.mjs` container, which applies whatever is pending and
# is a no-op ("Nothing to apply.") when the database is up to date. A function because a skipped
# check (below) can still need it after the pool-sizing step.
#
# Its exit code is non-zero when the container did not start, when the database cannot be reached,
# and when a migration failed, now or on record. They are told apart by the output
# (migrate_failure_kind in deploy/migrate-policy.sh). The first two are retried, MIGRATION_RETRIES
# times, and then fail the release as "migration container did not start" or "database not
# reachable". Any sign that a migration started fails it at once as "database migration failed",
# never retried, because a failed migration can be partially applied.
#
# Migration lock safety (audit §1.7). Without a lock_timeout, a migration's ALTER/CREATE INDEX takes
# an ACCESS EXCLUSIVE lock and — if the table is busy — can queue behind (and then block) ALL
# reads/writes on that table for the migration's whole duration: an outage, not a blip, on a large
# table. lock_timeout=5s makes a DDL that can't get its lock FAIL FAST (the deploy then reports
# "database migration failed" and stops) instead of freezing the table indefinitely;
# statement_timeout=0 leaves long-but-unblocked work (a legit big backfill) alone. PGOPTIONS passes
# these as session GUCs to the migrate connection; scoped to THIS container via `-e` so it never
# affects the running app. (Should the runner stop honouring PGOPTIONS, the equivalent is
# `?options=-c%20lock_timeout%3D5s` on the migrate DATABASE_URL.)
run_migration_check() {
    local i t0 output rc migrate_err kind
    local retries="${MIGRATION_RETRIES:-10}" delay="${MIGRATION_RETRY_DELAY_SECONDS:-5}"
    log "  host before the migration check: $(host_load_summary)"
    for i in $(seq 1 "$retries"); do
        t0=$(date +%s)
        set +e
        output=$(dc run --rm --no-deps \
            -e PGOPTIONS='-c lock_timeout=5s -c statement_timeout=0' \
            web node scripts/db/migrate.mjs 2>&1)
        rc=$?
        set -e
        log "  migration attempt ${i} took $(( $(date +%s) - t0 ))s ($(host_load_summary))"
        if [ "$rc" -eq 0 ]; then
            # Preserve the complete output for the release log.
            printf '%s\n' "$output"
            log "Database is reachable; migrations are up to date."
            return 0
        fi
        kind=failed
        if declare -F migrate_failure_kind > /dev/null; then kind=$(migrate_failure_kind "$output"); fi
        if [ "$kind" != unreachable ] && [ "$kind" != no-start ]; then
            # A failed migration can be partially applied. Never automatically mark it
            # rolled back or replay DDL based on error-message matching. Inspect its
            # state and reconcile it through the migration recovery runbook.
            printf '%s\n' "$output"
            log "ERROR: Database migration failed."
            update_deploy_status fail "database migration failed"
            exit 1
        fi
        if [ "$i" -eq "$retries" ]; then
            # sed, not grep -v: a container killed before it printed anything leaves no line to select, and a
            # failing grep would end the script here under pipefail before the report.
            migrate_err=$(printf '%s\n' "$output" | sed -e '/^npm notice/d' -e '/^$/d' | tail -5)
            if [ "$kind" = no-start ]; then
                log "ERROR: The migration container did not start after ${retries} attempts (no output from the migration script)."
                log "  Its output:"
            else
                log "ERROR: Database not reachable after ${retries} attempts."
                log "  Its output:"
            fi
            printf '%s\n' "$migrate_err" | while IFS= read -r line; do log "    $line"; done
            if [ "$kind" = no-start ]; then
                update_deploy_status fail "migration container did not start"
            else
                log "  DB target: ${DB_HOST}:${DB_PORT}"
                update_deploy_status fail "database not reachable"
            fi
            exit 1
        fi
        if [ "$kind" = no-start ]; then
            log "The migration container did not start (no output from the migration script), retrying in ${delay}s... ($i/$retries)"
            printf '%s\n' "$output" | sed -e '/^$/d' -e 's/^/    /' | tail -3
        else
            log "Database not reachable yet, retrying in ${delay}s... ($i/$retries)"
        fi
        sleep "$delay"
    done
}

# Skip the check when no migration changed since the last successful release
# (deploy/migrate-policy.sh says exactly when, and every doubt runs it). It costs a container
# start from the 1.2 GB web image: 2-4 s on an idle host, 33-36 s here while the pull is still
# extracting (webhook.log). DEPLOY_FORCE_MIGRATE_CHECK=1 always runs it.
# The check doubled as the proof that the database is reachable before any service restarts.
# When it is skipped, the pool-sizing step just below connects to the same DATABASE_URL and
# prints `db-budget: max_connections=` only when it got through; without that line the full
# check runs after all (with its retries, failing the release as before if the database stays
# unreachable). After that, the hotswap's health gate needs the new web's /api/ready, which
# answers 503 when its database checks fail, and the smoke test and bake read the DB-backed
# /blog/rss.xml and /sitemap.xml on every round.
MIGRATE_CHECK_SKIPPED=0
MIGRATE_POLICY_REASON="deploy/migrate-policy.sh is not in this checkout"
if [ -f "$REPO_DIR/deploy/migrate-policy.sh" ]; then
    . "$REPO_DIR/deploy/migrate-policy.sh"
fi
if declare -F migrate_check_skippable > /dev/null \
    && migrate_check_skippable "${DEPLOY_FORCE_MIGRATE_CHECK:-0}" "${PREV_DEPLOYED_SHA:-}" \
        "$(node "$REPO_DIR/deploy/release-state.mjs" read "$DEPLOY_STATE_DIR" last-successful id 2>/dev/null || true)" \
        "$(migrate_last_migrating_release "$DEPLOY_STATE_DIR" "$DEPLOY_RELEASE_ID" 2>/dev/null || true)" \
        "$GIT_SHA_FULL"; then
    MIGRATE_CHECK_SKIPPED=1
    log "Skipping the migration check: ${MIGRATE_POLICY_REASON}."
    log "  (The pool-sizing step below must still reach the database, or the full check runs after all.)"
    stage_note "no migration changed: check skipped"
else
    log "  Running the migration check: ${MIGRATE_POLICY_REASON}."
    run_migration_check
fi
step_done

# ── Helper: the web hotswap, in two halves ──────────────────────────────────
# deploy/hotswap-web.sh `prepare` starts the new web container on the spare port and warms it (the boot, the worker
# check, the cold /sitemap.xml and /blog/rss.xml) without touching Apache or the live container; `flip` moves traffic,
# then runs the smoke gate and the bake. The prepare used to start only after the services stage. It needs a migrated
# schema and the fitted DB pools (a container booted with the configured pools, beside the live web, is the peak the
# pool sizing exists to keep under max_connections), so it starts once the pool-sizing step is done (and with it any
# late migration check), and runs beside the other services' `compose up`; step 4b waits for it and flips. The
# prepared container carries a hash of the pool settings, and `flip` prepares again when they differ, as it does for
# a container that is missing, stopped, from another image or another release. A prepare that FAILS fails the release at step 4b exactly as a failed hotswap did (exit 1, old
# web live, no traffic moved). A deploy that ends before its flip stops the prepare and removes its container
# (discard_web_prepare, from cleanup). DEPLOY_WEB_PREPARE_EARLY=0 turns it off: step 4b then prepares and flips in one go.
# run_hotswap [--exec] <mode>: --exec replaces the calling (sub)shell with hotswap-web.sh, so a background job's PID is
# the script itself (start_web_prepare, for discard_web_prepare's TERM).
run_hotswap() {
    local launch=()
    if [ "${1:-}" = --exec ]; then launch=(exec); shift; fi
    PROJECT_NAME="$PROJECT_NAME" \
     ENV_FILE="$ENV_FILE" \
     IMAGE_NAME="$IMAGE_NAME" \
     IMAGE_TAG="latest" \
     BLUE_PORT="$PORT_WEB" \
     GREEN_PORT="${PORT_WEB_GREEN:-$((PORT_WEB + 10))}" \
     NETWORK="${PROJECT_NAME}_default" \
     DOCKER_BIN="$DOCKER_BIN" \
     DEPLOY_QUEUE_FILE="$QUEUE_FILE" \
     DEPLOY_PID="$$" \
     DEPLOY_HOLDER_SHA="$GIT_SHA_FULL" \
     GIT_BIN="$GIT_BIN" \
     "${launch[@]}" bash "${REPO_DIR}/deploy/hotswap-web.sh" "$@"
}
WEB_PREP_PID=""
WEB_PREP_LOG=""
WEB_FLIP_STARTED=0
start_web_prepare() {
    [ "${DEPLOY_WEB_PREPARE_EARLY:-1}" != 0 ] || return 0
    WEB_PREP_LOG=$(mktemp /tmp/deploy-web-prepare.XXXXXX) || { WEB_PREP_LOG=""; return 0; }
    # fd 200 closed for the flock (see the log tee). Its output is printed where step 4b joins it. The job is
    # hotswap-web.sh itself (--exec), so WEB_PREP_PID is the process discard_web_prepare stops.
    ( exec 200>&-; run_hotswap --exec prepare ) < /dev/null > "$WEB_PREP_LOG" 2>&1 &
    WEB_PREP_PID=$!
    log "Preparing the new web container in the background (hotswap-web.sh prepare), beside the services stage."
}
# Waits for the prepare and prints its log; returns its exit code.
join_web_prepare() {
    local rc=0
    [ -n "$WEB_PREP_PID" ] || return 0
    wait "$WEB_PREP_PID" || rc=$?
    WEB_PREP_PID=""
    if [ -n "$WEB_PREP_LOG" ]; then
        cat "$WEB_PREP_LOG" 2>/dev/null || true
        rm -f "$WEB_PREP_LOG"
        WEB_PREP_LOG=""
    fi
    return "$rc"
}
# discard_web_prepare <reason>: stops a prepare still running and removes the container it started for this release
# (hotswap-web.sh discard: never the live colour). TERM goes to hotswap-web.sh alone, never to its children: a
# `compose run` already under way would otherwise go on to create and start the container after the discard found
# nothing to remove. The script lets that command return, removes the container itself (its TERM trap) and exits; this
# waits for that, up to DISCARD_PREPARE_WAIT_SECONDS (the longest command in a prepare is a 20 s warm-up request),
# and only then discards. A prepare still running after that is killed with its children, and the discard removes
# what it had created; one the daemon finishes creating even later is removed by the next deploy's prepare, which
# starts by removing the spare colour.
discard_web_prepare() {
    local _i
    [ -n "$WEB_PREP_PID" ] || [ -n "$WEB_PREP_LOG" ] || return 0
    log "Discarding the prepared web container: $1."
    if [ -n "$WEB_PREP_PID" ] && kill -0 "$WEB_PREP_PID" 2>/dev/null; then
        kill -TERM "$WEB_PREP_PID" 2>/dev/null || true
        for _i in $(seq 1 $(( ${DISCARD_PREPARE_WAIT_SECONDS:-60} * 5 ))); do
            kill -0 "$WEB_PREP_PID" 2>/dev/null || break
            sleep 0.2
        done
        if kill -0 "$WEB_PREP_PID" 2>/dev/null; then
            log "WARNING: the web prepare did not stop within ${DISCARD_PREPARE_WAIT_SECONDS:-60}s of TERM; killing it."
            pkill -KILL -P "$WEB_PREP_PID" 2>/dev/null || true
            kill -KILL "$WEB_PREP_PID" 2>/dev/null || true
        fi
    fi
    join_web_prepare > /dev/null 2>&1 || true
    run_hotswap discard 2>&1 || true
}

# ── Step 3b: Fit the DB pools to the live max_connections ────────────────────
# The fleet's pool sizes assume the tuned host (max_connections = 200), but that
# tuning is a root action this sandboxed deploy cannot apply (see the host
# tuning preflight at the end). On a stock host (100) the fleet's peak — two web
# containers during the hotswap — exceeds the limit, and Postgres then refuses
# connections to EVERY service at once. scripts/db-connection-budget.mjs reads
# the real limit and, only when the configured pools do not fit, prints smaller
# sizes; they are exported here so `dc up` and hotswap-web.sh interpolate them
# (docker-compose.yml `${…_POOL_SIZE:-default}`). Non-fatal by design: if the
# server cannot be read, nothing is exported and pools stay as configured.
# The plan normally came from the live web container during the pull (start_pool_plan_in_live_web); a throwaway
# container from the new image asks only when that could not answer.
step_start "Fitting DB pools to the live max_connections..." pool-sizing
if ! join_pool_plan_in_live_web; then
    log "  Asking a throwaway container from the new image: ${POOL_PLAN_FALLBACK_REASON}."
    set +e
    POOL_PLAN=$(dc run --rm --no-deps -T web node scripts/db-connection-budget.mjs 2>&1)
    POOL_PLAN_EXIT=$?
    set -e
fi
while IFS= read -r line; do
    case "$line" in
        POOL:*)
            # Only the four known variables, only integers — never eval output.
            kv="${line#POOL:}"
            if [[ "$kv" =~ ^(DATABASE_POOL_SIZE|SERVER_DB_POOL_SIZE|AUTH_DB_POOL_SIZE|JOBS_DB_POOL_SIZE)=[0-9]+$ ]]; then
                export "$kv"
            fi
            ;;
        db-budget:*) log "  ${line}" ;;
    esac
done <<< "$POOL_PLAN"
if [ "$POOL_PLAN_EXIT" -ne 0 ]; then
    log "  WARNING: pool sizing check failed (exit ${POOL_PLAN_EXIT}) — pools left as configured."
fi
# The migration check was skipped above, and this step was to prove the database reachable
# instead. It did not (unreachable, a PgBouncer URL it does not read, or no DATABASE_URL), so
# run the full check now, still before any service restarts.
if [ "$MIGRATE_CHECK_SKIPPED" = 1 ] && [[ "$POOL_PLAN" != *"db-budget: max_connections="* ]]; then
    log "  The pool-sizing step did not reach the database; running the full migration check after all."
    MIGRATE_CHECK_SKIPPED=0
    run_migration_check
fi
step_done
start_web_prepare

# ── Step 4: Bring up containers (everything EXCEPT web) ─────────────────────
# --no-build: image is already built in step 2, skip the build check.
# --scale web=0: the web service is NOT managed by compose anymore — compose
#   recreates containers IN PLACE (stop-old-then-start-new), which is exactly
#   the multi-second gap that produced the Cloudflare 520. The web container is
#   instead deployed blue/green by deploy/hotswap-web.sh below, which keeps the
#   old container serving until the new one is healthy and Apache has flipped.
#   All the OTHER services (socket, rmhbox, rmhtube, workers, minio, bot) start
#   here in parallel as before — a brief blip on a websocket/worker reconnect is
#   invisible, the user-facing 520 only ever came from the web port.
stage services
# The candidate assets were published by CI before this release was requested; the journal keeps the phase.
release_event assets-published
# Retire the Go supervisor BEFORE `up` (D3). It ran the Discord bot, and the bot now runs in the
# `jobs` worker whenever a token is set, so a supervisor container left running from an earlier
# release would hold a second gateway session on the same token: two bots answering every /chat.
# Deleting the service from docker-compose.yml does not stop its container. `--remove-orphans`
# below would remove it too, but that is compose's ordering to keep, not ours; this makes the
# order explicit and fails the deploy if the old container cannot be removed. Found by the compose
# labels (and by its container_name, for one started by hand), so it is a no-op once it is gone.
# `docker stop -t 90` gives the Go bot the stop_grace_period it had to drain in-flight replies.
retire_supervisor() {
    local ids
    ids=$( { "$DOCKER_BIN" ps -aq \
                 --filter "label=com.docker.compose.project=${PROJECT_NAME}" \
                 --filter "label=com.docker.compose.service=supervisor"
             "$DOCKER_BIN" ps -aq --filter "name=^/${PROJECT_NAME}-supervisor\$"
           } 2>/dev/null | sort -u | xargs) || true
    [ -n "$ids" ] || return 0
    log "Retiring the Go supervisor container(s) ${ids} (the Discord bot runs in jobs now)..."
    # shellcheck disable=SC2086
    "$DOCKER_BIN" stop -t 90 $ids >/dev/null 2>&1 || true
    # shellcheck disable=SC2086
    "$DOCKER_BIN" rm -f $ids >/dev/null 2>&1 || true
    # Still there (rm refused, or a restart policy raced it back): refuse to start a second bot.
    if [ -n "$("$DOCKER_BIN" ps -aq --filter "name=^/${PROJECT_NAME}-supervisor\$" 2>/dev/null)" ] \
        || [ -n "$("$DOCKER_BIN" ps -aq --filter "label=com.docker.compose.project=${PROJECT_NAME}" --filter "label=com.docker.compose.service=supervisor" 2>/dev/null)" ]; then
        return 1
    fi
}
# The status page probes the exchange whenever the exchange is on: compose DNS from the status container (both sit
# on the project's default network). An explicit STATUS_EXCHANGE_URL in the env file or the environment wins.
if exchange_enabled && [ -z "${STATUS_EXCHANGE_URL:-}" ] && [ -z "$(env_file_value STATUS_EXCHANGE_URL)" ]; then
    export STATUS_EXCHANGE_URL="http://exchange:$(env_file_value PORT_EXCHANGE | grep . || echo 7020)/health"
fi
step_start "Starting containers (all services except web)..." services-up
if ! retire_supervisor; then
    log "ERROR: could not remove the old supervisor container; starting jobs now would run two Discord bots."
    update_deploy_status fail "old supervisor container could not be removed"
    exit 1
fi
if ! dc up -d --no-build --remove-orphans --scale web=0; then
    log "ERROR: docker compose up failed."
    update_deploy_status fail "docker compose up failed"
    exit 1
fi
step_done

# RMexcHange starts here with the rest of the fleet, not only after the bake: on 2026-12-04 the deploy of 6fba84308
# died during "Smoke test + bake", and the exchange, then started only at the tail, was never created. `up -d` creates
# the container when it is missing and recreates it only when its image moved. BEST-EFFORT: a failure is logged, the
# best-effort tail (beside the bake) tries again and waits for health, and nothing here fails the web release.
if exchange_enabled; then
    step_start "Starting the exchange engine (best-effort)..." exchange-start
    _ex_log=$(mktemp /tmp/deploy-exchange.XXXXXX)
    if ! timeout 300 "$DOCKER_BIN" compose -p "$PROJECT_NAME" --env-file "$ENV_FILE" \
        --profile exchange up -d --no-build exchange > "$_ex_log" 2>&1; then
        log "WARNING: the exchange did not start in the services stage; the deploy tries again after the swap. Last lines:"
        tail -n 30 "$_ex_log" | sed 's/^/    /' || true
    fi
    rm -f "$_ex_log"
    step_done
fi

# The crossing is in the web image, which every release moves, and a new container cuts off everybody who plays through
# it for half a minute. So it is started anew only when it changed. BEST-EFFORT, like the exchange: the site does not
# need it, only joining somebody's world does. Without CROSSING_HOST in the env file one that still runs is removed.
if ! crossing_enabled; then
    if [ -n "$("$DOCKER_BIN" ps -aq --filter "name=^/${PROJECT_NAME}-crossing\$" 2>/dev/null)" ]; then
        log "The crossing is off (no CROSSING_HOST in ${ENV_FILE}); removing its container."
        "$DOCKER_BIN" rm -f "${PROJECT_NAME}-crossing" > /dev/null 2>&1 || true
    fi
elif ! crossing_export_key; then
    log "WARNING: the crossing's key could not be derived (no BETTER_AUTH_SECRET in ${ENV_FILE}, or no openssl); it is left as it was."
else
    step_start "Starting the crossing (best-effort)..." crossing-start
    if crossing_is_current; then
        log "The crossing has not changed and keeps running."
    else
        _cr_log=$(mktemp /tmp/deploy-crossing.XXXXXX)
        if timeout 120 "$DOCKER_BIN" compose -p "$PROJECT_NAME" --env-file "$ENV_FILE" \
            --profile crossing up -d --no-build --force-recreate crossing > "$_cr_log" 2>&1; then
            _cr_health=1
            for _ in $(seq 1 10); do
                "$DOCKER_BIN" exec "${PROJECT_NAME}-crossing" /app/web-rs/rmh-crossing health > /dev/null 2>&1 && { _cr_health=0; break; }
                sleep 1
            done
            if [ "$_cr_health" = 0 ]; then
                log "The crossing is up."
            else
                log "WARNING: the crossing does not answer; the site deploy is unaffected. Its log:"
                "$DOCKER_BIN" logs --tail=30 "${PROJECT_NAME}-crossing" 2>&1 | sed 's/^/    /' || true
            fi
        else
            log "WARNING: the crossing did not start; the site deploy is unaffected. Last lines:"
            tail -n 30 "$_cr_log" | sed 's/^/    /' || true
        fi
        rm -f "$_cr_log"
    fi
    # What no deploy can do for it, said each time until it is done.
    if ! getent ahostsv4 "$(env_file_value CROSSING_HOST)" > /dev/null 2>&1; then
        log "WARNING: $(env_file_value CROSSING_HOST) has no address yet, so no player finds the crossing (deploy/README.md)."
    fi
    step_done
fi

# HTTP /health on each hub + status (a listening port alone said nothing about a
# hub that accepted connections but could not serve them).
# HTTP_HEALTH_TRIES x 5 s is the budget a freshly started hub gets to answer: 60 tries = 5 minutes, because the
# whole non-web fleet starts at once on a host that is also pulling and extracting images, and a Node hub needs
# its DB pool up before /health answers. A healthy hub answers on the first probe, so the budget costs
# wall-clock only when something is genuinely down.
check_http() {
    local port=$1
    for _ in $(seq 1 "${HTTP_HEALTH_TRIES:-60}"); do
        curl -fsS --max-time 4 "http://127.0.0.1:${port}/health" >/dev/null 2>&1 && return 0
        sleep 5
    done
    return 1
}

# The cron/queue workers have no port. Healthy = running, and the same container on the same start (no restart) across
# looks spanning WORKER_SETTLE_SECONDS (30), reached within WORKER_HEALTH_DEADLINE_SECONDS (300: the hubs' 5-minute
# budget). How many times a worker restarted on the way there does not count: only whether it settles.
# Why: this used to take a baseline about a second after `compose up` and fail a worker that restarted more than once in
# the 30 s that followed. The fleet, the new web container and the migrations all open their pools in that minute, so
# a worker restarting while it boots is ordinary: the first wave failed in 6 of the 14 releases of 2026-12-09..13, and
# twice (2026-12-10, 2026-12-13) the second look caught one still settling and rolled back a good release whose
# workers were steady minutes later. A worker that never stays up for the settle window inside the deadline is a crash
# loop, and still fails. The deadline costs wall-clock only when a worker is genuinely down.
# WORKER_RESTARTS_TOLERATED applies to the 0 s re-probe after the bake: a worker proven steady that restarted at most
# that many times since, and is running again, is logged and passes there (a transient kill, 2026-11-09 `jobs`).
WORKER_RESTARTS_TOLERATED="${WORKER_RESTARTS_TOLERATED:-1}"
WORKER_SERVICES="jobs ladder-worker medschools-worker"
worker_state() { # → "<container> <running> <restartCount>" or "missing"
    local id st
    id=$(dc ps -q "$1" 2>/dev/null | head -n1) || true
    [ -n "$id" ] || { echo missing; return; }
    st=$("$DOCKER_BIN" inspect -f '{{.State.Running}} {{.RestartCount}}' "$id" 2>/dev/null) || { echo missing; return; }
    echo "${id:0:12} ${st}"
}
health_note() { echo "[$(date '+%Y-%m-%d %H:%M:%S')] [$ENVIRONMENT] $*" >&2; } # stderr: stdout is the failed list
# Names each failing service in the release journal (`<prefix>-<service>`), which CI can read (release-status) while the
# deploy log, with the reasons above, stays on the host.
journal_failed() { local svc; for svc in $2; do journal_step "$1-$svc" 0; done; }
# check_workers <settle seconds> <deadline seconds>. Prints the failing workers. Records the state each worker was proven
# steady in (HEALTH_RESULT_FILE.workers), which a deadline of 0 (the re-probe: one look, no wait) compares against.
check_workers() {
    local settle="${1:-${WORKER_SETTLE_SECONDS:-30}}" deadline="${2:-${WORKER_HEALTH_DEADLINE_SECONDS:-300}}"
    local rec="${HEALTH_RESULT_FILE}.workers" svc st want failed="" left t0=$SECONDS next look a b
    if [ "$deadline" = 0 ]; then
        for svc in $WORKER_SERVICES; do
            st=$(worker_state "$svc"); want=$(grep -s "^${svc}|" "$rec" | cut -d'|' -f2-) || true
            if [[ "$st" != *" true "* ]]; then
                failed="$failed $svc"; health_note "health: ${svc} failed: steady as '${want:-unrecorded}', now '${st}'"
            elif [ -n "$want" ] && [ "$st" != "$want" ]; then
                a="${st##* }"; b="${want##* }"
                if [ "${st%% *}" = "${want%% *}" ] && [[ "$a" =~ ^[0-9]+$ && "$b" =~ ^[0-9]+$ ]] && [ $((a - b)) -le "$WORKER_RESTARTS_TOLERATED" ]; then
                    health_note "WARNING: ${svc} restarted $((a - b))x during the deploy window but is running; not treated as a failed release (WORKER_RESTARTS_TOLERATED=${WORKER_RESTARTS_TOLERATED})"
                else
                    failed="$failed $svc"; health_note "health: ${svc} failed: steady as '${want}', now '${st}' (WORKER_RESTARTS_TOLERATED=${WORKER_RESTARTS_TOLERATED})"
                fi
            fi
        done
        [ -z "$failed" ] || { echo "$failed"; return 1; }
        return 0
    fi
    [ "$deadline" -ge "$settle" ] || deadline=$settle
    local -A last=() since=() looks=() first=() changes=()
    : > "${rec}.tmp"
    left="$WORKER_SERVICES"
    while :; do
        next="" look=$SECONDS
        for svc in $left; do
            st=$(worker_state "$svc")
            [ -n "${first[$svc]+x}" ] || first[$svc]=$st
            if [ "$st" != "${last[$svc]-}" ]; then
                [ -z "${last[$svc]+x}" ] || changes[$svc]=$(( ${changes[$svc]:-0} + 1 ))
                last[$svc]=$st; since[$svc]=$SECONDS; looks[$svc]=0
            fi
            looks[$svc]=$(( looks[$svc] + 1 ))
            # Two looks at least, so a settle of 0 still compares the worker with itself a moment later.
            if [[ "$st" == *" true "* ]] && [ "${looks[$svc]}" -ge 2 ] && [ $(( SECONDS - since[$svc] )) -ge "$settle" ]; then
                printf '%s|%s\n' "$svc" "$st" >> "${rec}.tmp"
                [ -z "${changes[$svc]:-}" ] || health_note "health: ${svc} settled after ${changes[$svc]} change(s) (first '${first[$svc]}', now '${st}')"
            else
                next="$next $svc"
            fi
        done
        left="${next# }"
        # By when the look began: the last one sees every worker after the deadline, also when it began just before it.
        [ -n "$left" ] && [ $(( look - t0 )) -lt "$deadline" ] || break
        sleep "${WORKER_POLL_SECONDS:-5}"
    done
    mv -f "${rec}.tmp" "$rec"
    for svc in $left; do
        health_note "health: ${svc} failed: not running steadily for ${settle}s within ${deadline}s (first '${first[$svc]}', now '${last[$svc]}', ${changes[$svc]:-0} change(s))"
    done
    [ -z "$left" ] || { echo "$left"; return 1; }
}

# Runs every check in one parallel wave; prints the failing service names.
# run_health_checks [worker settle seconds] [worker deadline seconds; 0 = one look against the last steady state]
run_health_checks() {
    local failed="" job wf
    check_http "$PORT_SOCKET"  & local p_socket=$!
    check_http "$PORT_RMHBOX"  & local p_rmhbox=$!
    check_http "$PORT_RMHTUBE" & local p_rmhtube=$!
    check_http "$PORT_STATUS"  & local p_status=$!
    wf=$(mktemp); check_workers "${1:-${WORKER_SETTLE_SECONDS:-30}}" "${2:-${WORKER_HEALTH_DEADLINE_SECONDS:-300}}" > "$wf" & local p_workers=$!
    for job in "socket:$p_socket" "rmhbox:$p_rmhbox" "rmhtube:$p_rmhtube" "status:$p_status"; do
        wait "${job#*:}" || failed="$failed ${job%%:*}"
    done
    wait "$p_workers" || failed="$failed $(cat "$wf")"
    rm -f "$wf"
    echo "$failed" | xargs
}

# Restore the non-web services to the release they ran before this deploy (the
# :rollback images), then re-check them. Web is left alone: it already passed
# its own smoke test + bake in the hotswap, and rolls back on its own.
rollback_non_web() {
    local img
    for img in "$IMAGE_NAME" "$FULL_IMAGE_NAME"; do
        "$DOCKER_BIN" image inspect "${img}:rollback" >/dev/null 2>&1 || return 1
    done
    log "Rolling back non-web services to the previous release..."
    for img in "$IMAGE_NAME" "$FULL_IMAGE_NAME"; do
        "$DOCKER_BIN" tag "${img}:rollback" "${img}:latest" || return 1
    done
    dc up -d --no-build --remove-orphans --scale web=0 || return 1
    local still
    rm -f "${HEALTH_RESULT_FILE}.workers"
    still=$(run_health_checks)
    [ -z "$still" ] || { log "Still unhealthy after rollback: $still"; return 1; }
}

# The health wave runs in the background while the web container swaps and bakes, and so does its second look.
# Do not roll back on the first failed wave: the release has shipped and is passing its smoke gate and bake, and a
# hub that was slow to answer, or a worker that restarted once under load, is far more often a busy host than a bad
# release, while rolling the whole non-web fleet back is itself an outage-shaped event. So when the first wave fails,
# this job looks again at once: each worker must run steadily for HEALTH_RECHECK_SECONDS (90) within twice that, so a
# worker that flapped and then settled passes while one still restarting (a crash loop) or a hub still not answering
# does not.
# That second look used to start only after the bake, and added its 90 s to every release whose first wave failed;
# started here it ends inside the bake, and step 5 then only re-probes. Results: the first wave in HEALTH_RESULT_FILE,
# the second look in HEALTH_RESULT_FILE.second (only when it ran). HEALTH_RECHECK_SECONDS=0 skips the second look.
background_health_wave() {
    local first second t0
    t0=$(date +%s)
    first=$(run_health_checks)
    printf '%s\n' "$first" > "$HEALTH_RESULT_FILE"
    journal_step health-first-wave $(( $(date +%s) - t0 ))
    journal_failed first-wave-failed "$first"
    [ -n "$first" ] && [ "${HEALTH_RECHECK_SECONDS:-90}" -gt 0 ] || return 0
    log "WARNING: health checks failed for: ${first}; watching ${HEALTH_RECHECK_SECONDS:-90}s more, during the web bake, before deciding on a rollback..."
    rm -f "${HEALTH_RESULT_FILE}.workers"
    t0=$(date +%s)
    second=$(run_health_checks "${HEALTH_RECHECK_SECONDS:-90}" $(( ${HEALTH_RECHECK_SECONDS:-90} * 2 )))
    printf '%s\n' "$second" > "${HEALTH_RESULT_FILE}.second.tmp" && mv -f "${HEALTH_RESULT_FILE}.second.tmp" "${HEALTH_RESULT_FILE}.second"
    journal_step health-second-look $(( $(date +%s) - t0 ))
    journal_failed second-look-failed "$second"
    if [ -n "$second" ]; then log "Second look (during the bake): still failing: ${second}"; else log "Second look (during the bake): ${first} recovered."; fi
}
export HEALTH_RESULT_FILE=$(mktemp)
(exec 200>&-; background_health_wave) < /dev/null & BG_HEALTH_PID=$!

# ── The best-effort tail: wiki, Demucs model, exchange health (production) ──
# None of these can fail or roll back the release, so none of them stands between the bake and `validated` either.
# They used to run one after another after the health checks, and every release waited for them: the exchange's
# health, a wiki `build --pull`, a model download. They now run in one background job, niced, from the moment the
# bake starts (stage bake), beside the bake and the health wave. Step 5 joins the job early when it has finished;
# otherwise the end of the deploy joins it after `validated`. Its log is printed where it is joined.
# The tail never holds up a rollback, a deploy that ends early or one waiting for the lock: before step 5 rolls
# the non-web fleet back, when a deploy ends early (a failed or rolled-back hotswap, any error), and after `validated` once a
# rollback or a newer deploy waits for the lock, the join asks it to stop (join_best_effort_tail <reason>: a reason
# in TAIL_STOP_FILE). It then finishes only a `compose up` already under way, bounded by that step's own timeout (no
# two `compose up`s at once), and skips everything else: the health waits end, the Demucs download is killed (its
# partial file is discarded; the next deploy downloads again), the steps not yet started are skipped. After
# DEPLOY_TAIL_STOP_WAIT_SECONDS (330) it is killed. The Apache vhost sync stays inline after the bake.
#
# The wiki image (docs/wiki.md) is built on the host from deploy/mediawiki/, not pulled from GHCR, and its service
# sits behind the `wiki` compose profile so the pulls and the fleet `dc up` skip it. It is rebuilt (`build --pull`,
# after `validated`) only when wiki_rebuild_reason says so: deploy/mediawiki changed since the last healthy build
# (the tree recorded in .deploy/wiki-built-tree), that build is DEPLOY_WIKI_REBUILD_DAYS (7) days old, so the pinned
# base tag is still re-checked weekly, DEPLOY_WIKI_REBUILD=1, or the tree cannot be read. Otherwise the tail only runs
# `up -d --no-build` on the image already built (a no-op for a running wiki), and a start that fails is followed by
# the rebuild after `validated`. The first deploy installs it into the `mediawiki` schema of the site's database.
WIKI_TREE_MARKER="${DEPLOY_WIKI_MARKER:-$(dirname "$DEPLOY_STATE_DIR")/wiki-built-tree}"
wiki_rebuild_reason() {
    local tree built="" age
    [ "${DEPLOY_WIKI_REBUILD:-0}" != 1 ] || { echo "DEPLOY_WIKI_REBUILD=1"; return 0; }
    tree=$("$GIT_BIN" rev-parse HEAD:deploy/mediawiki 2>/dev/null || true)
    [ -n "$tree" ] || { echo "the deploy/mediawiki tree could not be read"; return 0; }
    [ -f "$WIKI_TREE_MARKER" ] || { echo "no healthy wiki build is recorded"; return 0; }
    read -r built < "$WIKI_TREE_MARKER" || true
    [ "$built" = "$tree" ] || { echo "deploy/mediawiki changed since the last healthy build"; return 0; }
    age=$(( ( $(date +%s) - $(stat -c %Y "$WIKI_TREE_MARKER" 2>/dev/null || echo 0) ) / 86400 ))
    [ "$age" -lt "${DEPLOY_WIKI_REBUILD_DAYS:-7}" ] || echo "the last build is ${age} days old; re-checking the pinned base image"
}

# The wiki container gets the two keys derived from BETTER_AUTH_SECRET (WIKI_SECRET_KEY, WIKI_LOGIN_KEY;
# docker-compose.yml), never the secret itself: it signs every site session, and a MediaWiki bug that reads the
# environment must not hand it over. Each key (derive_key) is the same bytes as deploy/mediawiki/env.php's hash_hmac()
# and lib/wiki/sso.server.ts, so nobody is signed out. Returns 1, exporting nothing, when there is no secret or no
# openssl, so deploy_wiki leaves the running wiki alone instead of starting one with no keys.
wiki_export_keys() {
    local secret secret_key login_key
    secret_key=${WIKI_SECRET_KEY:-$(env_file_value WIKI_SECRET_KEY)}
    login_key=${WIKI_LOGIN_KEY:-$(env_file_value WIKI_LOGIN_KEY)}
    if [ -z "$secret_key" ] || [ -z "$login_key" ]; then
        # The env file's value first: it is the one the site's containers read (env_file), so the keys match theirs.
        secret=$(env_file_value BETTER_AUTH_SECRET)
        [ -n "$secret" ] || secret=${BETTER_AUTH_SECRET:-}
        [ -n "$secret" ] && command -v openssl > /dev/null 2>&1 || return 1
        secret_key=$(derive_key "$secret" 'rmhstudios wiki secret key v1')
        login_key=$(derive_key "$secret" 'rmhstudios wiki sign-in v1')
        [[ "$secret_key" =~ ^[0-9a-f]{64}$ && "$login_key" =~ ^[0-9a-f]{64}$ ]] || return 1
    fi
    export WIKI_SECRET_KEY="$secret_key" WIKI_LOGIN_KEY="$login_key"
}

# deploy_wiki <build|start>: `build` runs `build --pull` then `up -d` and records the tree once the wiki is healthy;
# `start` runs `up -d --no-build` on the image already built. Returns 1 only when the wiki could not build or start
# (a failed build leaves the running wiki as it was); a wiki that starts but is not healthy is a warning.
# DEPLOY_WIKI_WAIT_SECONDS bounds the wait for health (default 3 minutes).
deploy_wiki() {
    local mode="$1" _wiki_log _wiki_rc=0 _wiki_id _wiki_health _wiki_waited _wiki_restarts0 _wiki_state _wiki_restarts _wiki_tree
    local _wiki_build _wiki_stop=""
    if ! wiki_export_keys; then
        log "The wiki keys could not be derived (no BETTER_AUTH_SECRET in ${ENV_FILE}, or no openssl); the wiki is left as it was."
        return 1
    fi
    _wiki_log=$(mktemp /tmp/deploy-wiki.XXXXXX)
    if [ "$mode" = build ]; then
        # --pull re-checks the pinned base tag (deploy/mediawiki/Dockerfile pins one point release, since the
        # floating 1.43 tag once moved to an image whose update.php refuses to run); moving the pin is a deliberate
        # edit there, which changes the tree and so rebuilds.
        # The build (up to 15 minutes) runs after `validated` with the deploy lock held, so it gives way the moment
        # the deploy needs the host back (best_effort_stop_reason: a rollback from the post-deploy guard or a newer
        # deploy waiting for the lock). A stopped build starts nothing: the running wiki stays as it was, no tree is
        # recorded, and the next deploy builds again.
        timeout 900 "$DOCKER_BIN" compose -p "$PROJECT_NAME" --env-file "$ENV_FILE" \
            --profile wiki build --pull mediawiki > "$_wiki_log" 2>&1 &
        _wiki_build=$!
        while kill -0 "$_wiki_build" 2>/dev/null; do
            if _wiki_stop=$(best_effort_stop_reason); then kill -TERM "$_wiki_build" 2>/dev/null || true; break; fi
            sleep 0.2
        done
        wait "$_wiki_build" 2>/dev/null || _wiki_rc=1
        if [ -n "$_wiki_stop" ]; then
            log "The wiki build was stopped (${_wiki_stop}); the running wiki is unchanged, and the next deploy builds it."
            rm -f "$_wiki_log"
            return 1
        fi
        [ "$_wiki_rc" != 0 ] || timeout 300 "$DOCKER_BIN" compose -p "$PROJECT_NAME" --env-file "$ENV_FILE" \
            --profile wiki up -d mediawiki >> "$_wiki_log" 2>&1 || _wiki_rc=1
    else
        timeout 300 "$DOCKER_BIN" compose -p "$PROJECT_NAME" --env-file "$ENV_FILE" \
            --profile wiki up -d --no-build mediawiki > "$_wiki_log" 2>&1 || _wiki_rc=1
    fi
    if [ "$_wiki_rc" = 0 ]; then
        # A first start installs the wiki before Apache serves (compose
        # start_period 120s); an unchanged container is already healthy.
        # DEPLOY_WIKI_WAIT_SECONDS bounds the wait (default 3 minutes).
        _wiki_id=$("$DOCKER_BIN" compose -p "$PROJECT_NAME" --env-file "$ENV_FILE" \
            --profile wiki ps -q mediawiki 2>/dev/null | head -n1)
        _wiki_health=missing
        _wiki_waited=0
        _wiki_restarts0=$("$DOCKER_BIN" inspect -f '{{.RestartCount}}' "$_wiki_id" 2>/dev/null || echo 0)
        for _ in $(seq 1 $(( ${DEPLOY_WIKI_WAIT_SECONDS:-180} / 5 ))); do
            [ -n "$_wiki_id" ] || break
            _wiki_health=$("$DOCKER_BIN" inspect -f '{{.State.Health.Status}}' "$_wiki_id" 2>/dev/null || echo missing)
            [ "$_wiki_health" = "healthy" ] && break
            # The deploy needs the host back (a rollback, a deploy ending early, one waiting for the lock): stop waiting.
            if _wiki_stop=$(best_effort_stop_reason); then _wiki_health="${_wiki_health}, not waited for: ${_wiki_stop}"; break; fi
            # Waiting cannot fix a container that keeps dying: bootstrap.sh exits non-zero when update.php
            # fails and `restart: unless-stopped` brings it straight back, so it never turns healthy. That
            # used to cost the full wait on every deploy (webhook.log 2026-11-29: 182 s, three deploys running)
            # and held back the "deployed" status behind it. A first install is `starting` with no restarts,
            # so it still gets the whole wait.
            read -r _wiki_state _wiki_restarts < <("$DOCKER_BIN" inspect -f '{{.State.Status}} {{.RestartCount}}' "$_wiki_id" 2>/dev/null || echo 'missing 0')
            if [ "$_wiki_state" != "running" ] || [ $(( ${_wiki_restarts:-0} - ${_wiki_restarts0:-0} )) -ge 2 ]; then
                _wiki_health="crash-looping (${_wiki_state}, $(( ${_wiki_restarts:-0} - ${_wiki_restarts0:-0} )) restarts)"
                break
            fi
            sleep 5
            _wiki_waited=$(( _wiki_waited + 5 ))
        done
        if [ "$_wiki_health" = "healthy" ]; then
            log "Wiki is up (mediawiki, loopback port ${PORT_WIKI:-7010})."
            if [ "$mode" = build ]; then
                _wiki_tree=$("$GIT_BIN" rev-parse HEAD:deploy/mediawiki 2>/dev/null || true)
                if [ -n "$_wiki_tree" ] && mkdir -p "$(dirname "$WIKI_TREE_MARKER")"; then
                    printf '%s\n' "$_wiki_tree" > "${WIKI_TREE_MARKER}.tmp" && mv -f "${WIKI_TREE_MARKER}.tmp" "$WIKI_TREE_MARKER"
                fi
            fi
        else
            log "WARNING: the wiki container is '${_wiki_health}' after ${_wiki_waited}s (waits at most ${DEPLOY_WIKI_WAIT_SECONDS:-180}s); the site deploy is unaffected. Its log:"
            "$DOCKER_BIN" logs --tail=30 "$_wiki_id" 2>&1 | sed 's/^/    /' || true
        fi
    elif [ "$mode" = build ]; then
        log "WARNING: the wiki did not build or start; the site deploy is unaffected. Last lines:"
        tail -n 30 "$_wiki_log" | sed 's/^/    /' || true
    else
        log "The wiki did not start from the image on disk; it is rebuilt after the release is validated. Last lines:"
        tail -n 30 "$_wiki_log" | sed 's/^/    /' || true
    fi
    rm -f "$_wiki_log"
    # The vhost is the one host step this sandboxed deploy cannot take.
    if command -v apache2ctl >/dev/null 2>&1 || command -v apachectl >/dev/null 2>&1; then
        if [ ! -e /etc/apache2/sites-enabled/wiki.rmhstudios.com.conf ]; then
            log "  ┌── wiki.rmhstudios.com is not served yet ─────────────────────────"
            log "  │ The wiki runs, but Apache has no vhost for it. Once, as root:"
            log "  │   sudo cp deploy/apache/wiki.rmhstudios.com.conf /etc/apache2/sites-available/"
            log "  │   sudo a2ensite wiki.rmhstudios.com && sudo apachectl configtest && sudo systemctl reload apache2"
            log "  └───────────────────────────────────────────────────────────────────"
        fi
    fi
    return "$_wiki_rc"
}

TAIL_PID=""
TAIL_LOG=""
TAIL_STOP_FILE=""
TAIL_STARTED=0
WIKI_REBUILD_REASON=""
# Set after `validated` (post_validated_work): from then on a rollback or deploy waiting for the lock stops the
# best-effort work too.
BEST_EFFORT_WATCH_QUEUE=0

# deploy_waiting: 0 when another deploy.sh (a newer push, or the post-deploy guard's or the webhook's rollback) is
# waiting for the lock. The queue file names the newest waiter's PID on its first line (write_queue_entry); this
# deploy leaves its own entry there when it was queued, and a finished request's PID is no longer running.
deploy_waiting() {
    local pid=""
    [ -n "${QUEUE_FILE:-}" ] && [ -r "$QUEUE_FILE" ] || return 1
    read -r pid < "$QUEUE_FILE" 2>/dev/null || true
    [[ "$pid" =~ ^[0-9]+$ ]] && [ "$pid" != "$$" ] && kill -0 "$pid" 2>/dev/null
}

# best_effort_stop_reason: prints why the best-effort work must stop now, and returns 0; returns 1 to go on.
best_effort_stop_reason() {
    if [ -n "$TAIL_STOP_FILE" ] && [ -s "$TAIL_STOP_FILE" ]; then
        head -n1 "$TAIL_STOP_FILE" 2>/dev/null || echo "asked to stop"
        return 0
    fi
    if [ "$BEST_EFFORT_WATCH_QUEUE" = 1 ] && deploy_waiting; then
        echo "a rollback or a newer deploy is waiting for the deploy lock"
        return 0
    fi
    return 1
}

# Skips a tail step, with a log line, when the tail has been asked to stop.
tail_skip() {
    local why
    why=$(best_effort_stop_reason) || return 1
    log "Skipped $1: ${why}."
    return 0
}

best_effort_tail() {
    if [ -z "$WIKI_REBUILD_REASON" ] && ! tail_skip "the wiki start"; then
        {
            step_start "Starting the wiki from its image (best-effort; deploy/mediawiki unchanged)..." wiki
            deploy_wiki start || touch "${TAIL_LOG}.wiki-rebuild"
            step_done
        } 2>/dev/null || log "WARNING: the wiki step failed; the site deploy is unaffected."
    fi
    # RMH Music's in-browser stem separation fetches a 180 MB ONNX model from /vendor/demucs/ on our own origin.
    # It lives on the VPS (not in git, the image or R2): deploy/ensure-demucs-model.sh downloads the pinned file
    # when it is missing, verifies its sha256 and size, and installs it atomically. A failed download only turns
    # the feature off in the browser and is retried by the next deploy; it never fails or rolls back the site.
    # Apache must serve the directory (an Alias in deploy/apache/rmhstudios.conf), and the sandboxed deploy cannot
    # edit the vhost, so this also says so once when the live origin does not serve the file yet.
    # The download (up to 4 x 900 s on a stalled link) runs in its own subshell, watched every 0.2 s: when the tail is
    # asked to stop, its curl is killed, so ensure_demucs_model takes its "download failed" path (the partial file is
    # removed, the next deploy downloads again).
    tail_skip "the Demucs model check" || {
        step_start "Checking the Demucs model (best-effort)..." demucs
        if [ -f "$REPO_DIR/deploy/ensure-demucs-model.sh" ]; then
            . "$REPO_DIR/deploy/ensure-demucs-model.sh"
            ensure_demucs_model &
            _demucs_pid=$!
            _demucs_stop=""
            while kill -0 "$_demucs_pid" 2>/dev/null; do
                if [ -z "$_demucs_stop" ] && _demucs_stop=$(best_effort_stop_reason); then
                    log "Stopping the Demucs model check: ${_demucs_stop}."
                    _demucs_stop_at=$(( $(date +%s) + 10 ))
                fi
                if [ -n "$_demucs_stop" ]; then
                    # Its children (curl, a checksum), then the subshell itself if it lingers.
                    pkill -TERM -P "$_demucs_pid" 2>/dev/null || true
                    [ "$(date +%s)" -lt "$_demucs_stop_at" ] || kill -TERM "$_demucs_pid" 2>/dev/null || true
                fi
                sleep 0.2
            done
            wait "$_demucs_pid" 2>/dev/null || true
            _demucs_file=$(demucs_model_file)
            if [ -e "${DEMUCS_MODEL_DIR:-/home/rmhstudios/models/demucs}/$_demucs_file" ]; then
                _demucs_code=$(curl -s -o /dev/null -w '%{http_code}' -I --max-time 8 -H 'Host: rmhstudios.com' \
                    "http://127.0.0.1/vendor/demucs/$_demucs_file" 2>/dev/null || echo 000)
                if [ "$_demucs_code" != "200" ]; then
                    log "WARNING: the Demucs model is on disk but the live Apache answers $_demucs_code for /vendor/demucs/$_demucs_file."
                    log "Sync deploy/apache/rmhstudios.conf to the host vhost (the /vendor/demucs/ Alias), make sure the model"
                    log "directory and its parents are world-readable, then validate and reload Apache (deploy/apache/README.md)."
                fi
            fi
        fi
        step_done
    } 2>/dev/null || log "WARNING: the Demucs model step failed; the site deploy is unaffected."
    # rmx-server sits behind the `exchange` compose profile, so the fleet `dc up` never touches it; the services stage
    # starts it right after (step 4). Here, beside the bake, `up -d` runs again: a no-op when the services stage got
    # it up, and it creates the container if that start failed. Then the job waits for its health. It recovers from
    # its latest snapshot and the journal. BEST-EFFORT: an exchange that does not come up healthy is logged and never fails or rolls back the site;
    # the site answers "Exchange offline" until it does. DEPLOY_EXCHANGE_WAIT_SECONDS bounds the wait (default 120).
    if exchange_enabled && ! tail_skip "the exchange check"; then
        {
            step_start "Checking the exchange engine (best-effort)..." exchange-health
            _ex_log=$(mktemp /tmp/deploy-exchange.XXXXXX)
            if timeout 300 "$DOCKER_BIN" compose -p "$PROJECT_NAME" --env-file "$ENV_FILE" \
                --profile exchange up -d --no-build exchange > "$_ex_log" 2>&1; then
                _ex_id=$("$DOCKER_BIN" compose -p "$PROJECT_NAME" --env-file "$ENV_FILE" \
                    --profile exchange ps -q exchange 2>/dev/null | head -n1)
                _ex_health=missing
                _ex_waited=0
                _ex_restarts0=$("$DOCKER_BIN" inspect -f '{{.RestartCount}}' "$_ex_id" 2>/dev/null || echo 0)
                for _ in $(seq 1 $(( ${DEPLOY_EXCHANGE_WAIT_SECONDS:-120} / 5 ))); do
                    [ -n "$_ex_id" ] || break
                    _ex_health=$("$DOCKER_BIN" inspect -f '{{.State.Health.Status}}' "$_ex_id" 2>/dev/null || echo missing)
                    [ "$_ex_health" = "healthy" ] && break
                    if _ex_stop=$(best_effort_stop_reason); then _ex_health="${_ex_health}, not waited for: ${_ex_stop}"; break; fi
                    # A server that cannot start (no database, a journal it cannot replay) exits and is restarted:
                    # waiting longer cannot fix that.
                    read -r _ex_state _ex_restarts < <("$DOCKER_BIN" inspect -f '{{.State.Status}} {{.RestartCount}}' "$_ex_id" 2>/dev/null || echo 'missing 0')
                    if [ "$_ex_state" != "running" ] || [ $(( ${_ex_restarts:-0} - ${_ex_restarts0:-0} )) -ge 2 ]; then
                        _ex_health="crash-looping (${_ex_state}, $(( ${_ex_restarts:-0} - ${_ex_restarts0:-0} )) restarts)"
                        break
                    fi
                    sleep 5
                    _ex_waited=$(( _ex_waited + 5 ))
                done
                if [ "$_ex_health" = "healthy" ]; then
                    log "Exchange engine is up (rmx-server, loopback port ${PORT_EXCHANGE:-7020})."
                else
                    log "WARNING: the exchange container is '${_ex_health}' after ${_ex_waited}s (waits at most ${DEPLOY_EXCHANGE_WAIT_SECONDS:-120}s); the site deploy is unaffected. Its log:"
                    "$DOCKER_BIN" logs --tail=30 "$_ex_id" 2>&1 | sed 's/^/    /' || true
                fi
            else
                log "WARNING: the exchange did not start; the site deploy is unaffected. Last lines:"
                tail -n 30 "$_ex_log" | sed 's/^/    /' || true
            fi
            rm -f "$_ex_log"
            step_done
        } 2>/dev/null || log "WARNING: the exchange step failed; the site deploy is unaffected."
    fi
}

# Once per deploy, production only: from `stage bake`, or from step 5 when no bake stage came.
start_best_effort_tail() {
    [ "$TAIL_STARTED" = 0 ] && [ "$ENVIRONMENT" = production ] || return 0
    TAIL_STARTED=1
    WIKI_REBUILD_REASON=$(wiki_rebuild_reason)
    TAIL_LOG=$(mktemp /tmp/deploy-tail.XXXXXX) || return 0
    TAIL_STOP_FILE="${TAIL_LOG}.stop"
    # fd 200 closed for the flock (see the log tee); stdin from /dev/null, since `stage bake` runs inside the hotswap's
    # read loop. Niced: the bake's smoke probes and the health wave come first. dockerd's own work is not niced.
    (
        exec 200>&-
        renice -n 10 -p "$BASHPID" > /dev/null 2>&1 || true
        ionice -c 2 -n 7 -p "$BASHPID" > /dev/null 2>&1 || true
        best_effort_tail
    ) < /dev/null > "$TAIL_LOG" 2>&1 &
    TAIL_PID=$!
    log "Best-effort steps (wiki start, Demucs model, exchange health) running in the background, niced, beside the bake."
}

# join_best_effort_tail [reason]: waits for the tail and prints its log. With a reason (a rollback, a deploy ending early),
# or once best_effort_stop_reason has one (after `validated`, a deploy waiting for the lock), it first asks the tail
# to stop (TAIL_STOP_FILE), so the wait is at most a `compose up` already under way; after
# DEPLOY_TAIL_STOP_WAIT_SECONDS (330: that step's 300 s timeout and a margin) the tail is killed.
join_best_effort_tail() {
    local reason="${1:-}" stop_at=""
    [ -n "$TAIL_PID" ] || return 0
    while kill -0 "$TAIL_PID" 2>/dev/null; do
        if [ -z "$stop_at" ]; then
            [ -n "$reason" ] || reason=$(best_effort_stop_reason) || reason=""
            if [ -n "$reason" ]; then
                log "Stopping the best-effort steps (${reason}): they finish a compose up already under way and skip the rest."
                printf '%s\n' "$reason" > "$TAIL_STOP_FILE" 2>/dev/null || true
                stop_at=$(( $(date +%s) + ${DEPLOY_TAIL_STOP_WAIT_SECONDS:-330} ))
            fi
        elif [ "$(date +%s)" -ge "$stop_at" ]; then
            log "WARNING: the best-effort steps did not stop within ${DEPLOY_TAIL_STOP_WAIT_SECONDS:-330}s; killing them."
            pkill -TERM -P "$TAIL_PID" 2>/dev/null || true
            kill -TERM "$TAIL_PID" 2>/dev/null || true
            break
        fi
        sleep 0.2
    done
    wait "$TAIL_PID" 2>/dev/null || true
    TAIL_PID=""
    log "Best-effort steps that ran beside the bake:"
    sed 's/^/  /' "$TAIL_LOG" 2>/dev/null || true
    if [ -e "${TAIL_LOG}.wiki-rebuild" ] && [ -z "$WIKI_REBUILD_REASON" ]; then
        WIKI_REBUILD_REASON="the wiki did not start from the image on disk"
    fi
    rm -f "$TAIL_LOG" "${TAIL_LOG}.wiki-rebuild" "$TAIL_STOP_FILE"
    TAIL_STOP_FILE=""
}

# ── Step 4b: Zero-downtime hotswap of the web container ─────────────────────
# Runs the freshly built image as a second web container on the spare port,
# waits until it actually serves traffic, then flips Apache to it with a
# graceful reload and retires the old one. If the new container never becomes
# healthy, traffic is never moved and the old container keeps serving — so a
# bad build degrades to "old version stays up", never to an outage. The new
# container was started and warmed in the background since the pool-sizing step
# (start_web_prepare); this stage waits for that and flips.
#
# After the flip it smoke-tests the real user path and BAKES (default 2 min,
# BAKE_SECONDS, longer once the container restarts) with the old container stopped as a rollback target; sustained
# failure flips traffic back automatically. Its exit code says which way it went
# (see EXIT_* in hotswap-web.sh), so the report below names a rollback as one.
# The deploy flock is held through the bake, so a newer push queues behind it; it
# is given the queue file, this deploy's PID and the commit it shipped
# (DEPLOY_HOLDER_SHA), and once a push of a commit that descends from that one
# waits there, with at least BAKE_PREEMPT_WAITER_MIN_LOCK_SECONDS of its lock
# wait left (line 4 of the queue file), and the bake has had BAKE_PREEMPT_MIN_SECONDS of clean rounds (70 s
# by default) it ends the bake early as a pass (bake_newer_release_waiting and
# bake_policy_preempt in deploy/bake-policy.sh, BAKE_PREEMPT=0 to turn off). The
# checklist line and the journal (phase bake-cut-short) say so.
#
# The bake no longer stands between the smoke gate and `validated` (DEPLOY_ASYNC_BAKE, on by default): once the
# hotswap reports `smoke-gate-passed`, this script goes on to the health checks and records the release validated and
# successful while the bake runs on. It still holds the deploy lock until the bake ends (the work after `validated`
# waits for it, and the prunes never touch the stopped old container while it is the rollback target), and a bake
# rollback after `validated` is still reported: the journal records the post-validated phase `bake-rolledback` (or
# `bake-rollback-failed`) and the release is reported rolled back, paging D02 (or D01). A health failure before
# `validated` waits for the bake to end first, so the web and non-web outcomes are decided in the order they were
# before; and on the passing path a bake that has already rolled back, or is rolling back, by the time the release
# would be validated is reported as a rollback before validation (the poll before `validated`), never as a success.
# DEPLOY_ASYNC_BAKE=0 restores the bake before `validated`.
stage swap
step_start "Hotswapping web container (blue/green, smoke gate)..." swap
# hotswap-web.sh reports progress as `::deploy-stage::<key>` / `::deploy-note::<text>`
# lines on its stdout; pump_hotswap turns them into checklist edits and passes every
# other line through to the deploy log. The script runs as a background job that writes
# everything to a spool file (HOTSWAP_SPOOL), which this shell reads on its own fd
# (HOTSWAP_FD), so the reading loop runs in THIS shell (its stage state survives) and can
# stop at the smoke gate and resume later. A file, not a pipe: nothing reads the hotswap's
# output for the whole health stage, and a full pipe (64 KiB) would block hotswap-web.sh in
# the middle of a rollback, leaving the broken release serving until this script read again.
# fd 200 is closed inside for the same flock reason as the log tee above. The exit code
# rides out on the last line, `::deploy-rc::<rc>`.
hotswap_rc=1
HOTSWAP_FD=""
HOTSWAP_PID=""
HOTSWAP_SPOOL=""
# 1 when no spool file could be made: the job writes to a process substitution, read without a stop at the gate.
HOTSWAP_PIPE=0
# A line the hotswap is still writing when the reader reaches the end of the spool.
HOTSWAP_PARTIAL=""
HOTSWAP_DONE=0
HOTSWAP_BAKING=0
# hotswap-web.sh said `rollback-started`: its outcome is a rollback (or a failed one) once it ends.
HOTSWAP_ROLLING_BACK=0
# hotswap-web.sh said `flip-revert-unproven`: its exit 4 is a flip that did not land, not a failed bake rollback.
HOTSWAP_REVERT_UNPROVEN=0
# The post-validated phase is recorded once, from the rolledback event or the exit code, whichever comes first.
LATE_BAKE_PHASE_RECORDED=0
# finish_late_bake runs once: at the end of this script, or from cleanup when the script stopped during the bake.
LATE_BAKE_DONE=0
BAKE_PENDING_AT_SUCCESS=0
# A bake cut short by a waiting release after `validated` (journaled as the bake's end, `cut-short`).
LATE_BAKE_CUT_SHORT=0
# pump_hotswap [gate|poll]: reads the hotswap's lines. With `gate`, returns 0 at its smoke-gate-passed event. With
# `poll`, reads what has been written so far and returns 2 while the hotswap is still running and has not started a
# rollback (a rollback under way is waited for). Otherwise, and whenever the hotswap ends first, reads to the end,
# closes the fd and returns 1.
pump_hotswap() {
    local mode="${1:-}" line ended=0
    [ "$HOTSWAP_DONE" = 0 ] && [ -n "$HOTSWAP_FD" ] || return 1
    while :; do
        if IFS= read -r -u "$HOTSWAP_FD" line; then
            line="${HOTSWAP_PARTIAL}${line}"
            HOTSWAP_PARTIAL=""
        else
            # The end of what the hotswap has written so far; a half-written line waits for the rest of it.
            HOTSWAP_PARTIAL+="$line"
            # A pipe (the fallback below) is at its end only when the job has closed it.
            [ "$HOTSWAP_PIPE" = 0 ] || break
            # The job ended without its rc line (killed): one more pass took whatever it wrote before it ended.
            [ "$ended" = 0 ] || break
            if ! kill -0 "$HOTSWAP_PID" 2>/dev/null; then ended=1; continue; fi
            if [ "$mode" = poll ] && [ "$HOTSWAP_ROLLING_BACK" = 0 ]; then return 2; fi
            sleep 0.2
            continue
        fi
        case "$line" in
            # stage() writes the journal too (release_event), and must not abort the
            # loop either (see below). In a `||` list errexit is off inside stage, so
            # a refused or failed write is reported by release-state.mjs on stderr
            # and the loop keeps reading.
            ::deploy-stage::*) stage "${line#::deploy-stage::}" || log "WARNING: release journal could not record stage ${line#::deploy-stage::}" ;;
            ::deploy-note::*)  stage_note "${line#::deploy-note::}" ;;
            # Journal writes here must never abort the loop: traffic has already
            # moved (or moved back) when these arrive, and under `set -e` a failing
            # node call used to kill deploy.sh mid-swap — orphaning hotswap-web.sh's
            # bake and leaving `live` stale. Log loudly and keep reading instead.
            ::deploy-event::traffic-moved)
                node "$REPO_DIR/deploy/release-state.mjs" promote "$DEPLOY_STATE_DIR" "$DEPLOY_RELEASE_ID" "$PREV_RELEASE_ID" \
                    || log "WARNING: release journal promote failed for $DEPLOY_RELEASE_ID (traffic already moved; live record is stale)"
                release_event traffic-moved || log "WARNING: release journal could not record traffic-moved" ;;
            ::deploy-event::smoke-gate-passed)
                [ "$mode" != gate ] || return 0 ;;
            ::deploy-event::rollback-started)
                HOTSWAP_ROLLING_BACK=1 ;;
            # A flip that did not land, whose revert Apache did not confirm either: both web containers are left
            # running (hotswap-web.sh exits 4), and report_hotswap_outcome says so.
            ::deploy-event::flip-revert-unproven)
                HOTSWAP_REVERT_UNPROVEN=1 ;;
            ::deploy-event::bake-cut-short)
                if [ "$DEPLOY_REPORTED" = 1 ]; then
                    # The journal takes no phase after `success`: the bake's end (record_bake_end) says it.
                    LATE_BAKE_CUT_SHORT=1
                    log "The bake was cut short after the release was validated (${STAGE_NOTE:-a newer release is waiting})."
                else
                    # Keep the note on the checklist line once the stage moves on (stage() clears STAGE_NOTE).
                    if [ "$STAGE_CUR" -ge 0 ] && [ -n "$STAGE_NOTE" ]; then
                        STAGE_LABELS[STAGE_CUR]="${STAGE_LABELS[$STAGE_CUR]} (${STAGE_NOTE})"
                    fi
                    release_event bake-cut-short || log "WARNING: release journal could not record bake-cut-short"
                fi ;;
            ::deploy-event::rolledback)
                node "$REPO_DIR/deploy/release-state.mjs" restore "$DEPLOY_STATE_DIR" "$DEPLOY_RELEASE_ID" \
                    || log "WARNING: release journal restore failed for $DEPLOY_RELEASE_ID (traffic already rolled back)"
                if [ "$DEPLOY_REPORTED" = 1 ]; then
                    record_late_bake_phase bake-rolledback
                else
                    release_event rolledback || log "WARNING: release journal could not record rolledback"
                fi ;;
            # The last line the job writes.
            ::deploy-rc::*)    hotswap_rc="${line#::deploy-rc::}"; break ;;
            *)                 printf '%s\n' "$line" ;;
        esac
    done
    [ -z "$HOTSWAP_PARTIAL" ] || printf '%s\n' "$HOTSWAP_PARTIAL"
    HOTSWAP_PARTIAL=""
    exec {HOTSWAP_FD}<&-
    [ -z "$HOTSWAP_PID" ] || wait "$HOTSWAP_PID" 2>/dev/null || true
    [ -z "$HOTSWAP_SPOOL" ] || rm -f "$HOTSWAP_SPOOL"
    HOTSWAP_DONE=1
    HOTSWAP_BAKING=0
    HOTSWAP_ROLLING_BACK=0
    return 1
}
# record_late_bake_phase <bake-rolledback|bake-rollback-failed>: the bake's outcome for a release already recorded as
# a success (release-state.mjs POST_VALIDATED_PHASES).
record_late_bake_phase() {
    [ "$LATE_BAKE_PHASE_RECORDED" = 0 ] || return 0
    LATE_BAKE_PHASE_RECORDED=1
    release_event "$1" || log "WARNING: release journal could not record $1"
}
# The hotswap's outcome while the release is not yet validated: as before the bake ran beside validation.
report_hotswap_outcome() {
    case "$hotswap_rc" in
        0) ;;
        3)
            log "ERROR: new web failed its smoke test / bake — AUTO-ROLLED BACK to the previous container."
            update_deploy_status rolledback "web failed smoke/bake — previous release restored"
            exit 1
            ;;
        4)
            if [ "$HOTSWAP_REVERT_UNPROVEN" = 1 ]; then
                log "ERROR: the web flip did not land, and Apache did not confirm the revert to the previous container — both web containers left running. Investigate now."
                update_deploy_status fail "web flip did not land and Apache did not confirm the revert (ROLLBACK FAILED) — both web containers left running; needs a human"
                exit 1
            fi
            log "ERROR: new web failed its smoke test / bake and the rollback could not complete — NEW release still live. Investigate now."
            update_deploy_status fail "web failed smoke/bake and ROLLBACK FAILED — needs a human"
            exit 1
            ;;
        *)
            log "ERROR: web hotswap failed."
            update_deploy_status fail "web hotswap failed"
            exit 1
            ;;
    esac
}
# record_bake_end: the bake that went on after `success` passed, in full or cut short by a waiting release. The
# journal's `bake` field says so (release-state.mjs recordBakeEnd); CI waits for it before it leaves
# `deploy/production` at Deployed.
record_bake_end() {
    local sha="${GIT_SHA_FULL:-$DEPLOY_TARGET_SHA}" outcome=passed
    [ "$LATE_BAKE_CUT_SHORT" = 0 ] || outcome=cut-short
    [[ "$sha" =~ ^[0-9a-f]{40}$ ]] || return 0
    node "$REPO_DIR/deploy/release-state.mjs" bake-end "$DEPLOY_STATE_DIR" "$DEPLOY_RELEASE_ID" "$sha" "$outcome" \
        || log "WARNING: release journal could not record the end of the bake"
}
# report_late_bake: a bake rollback after `success`. The journal gets the post-validated phase (`bake-rolledback`, or
# `bake-rollback-failed` when the old container could not take traffic back), and the release is reported rolled back
# like a bake rollback before validation (D02, or D01, and the Discord card), once the success card has gone out.
report_late_bake() {
    local status reason
    case "$hotswap_rc" in
        3)
            record_late_bake_phase bake-rolledback
            status=rolledback
            reason="web failed its bake after the release was validated — previous release restored"
            log "ERROR: new web failed its bake after the release was validated — AUTO-ROLLED BACK to the previous container." ;;
        4)
            record_late_bake_phase bake-rollback-failed
            status=fail
            reason="web failed its bake after the release was validated and ROLLBACK FAILED — needs a human"
            log "ERROR: new web failed its bake after the release was validated and the rollback could not complete — NEW release still live. Investigate now." ;;
        *)
            record_late_bake_phase bake-rollback-failed
            status=fail
            reason="web bake ended abnormally (exit ${hotswap_rc}) after the release was validated — ROLLBACK FAILED or not attempted; needs a human"
            log "ERROR: the web bake ended abnormally (exit ${hotswap_rc}) after the release was validated. Investigate now." ;;
    esac
    join_best_effort_tail "the web bake did not pass" || true
    STAGE_NOTE="after validation: ${reason}"
    # The success card first, so the rolled-back card is the one left standing.
    [ -z "${SUCCESS_CARD_PID:-}" ] || wait "$SUCCESS_CARD_PID" 2>/dev/null || true
    notify_deploy_status "$status" "$reason"
}
# finish_late_bake: waits for the bake still running after `success` and reports how it ended, once (the end of this
# script, or cleanup when the script is stopping). Returns 1 after a rollback or a failed one, which it has reported.
finish_late_bake() {
    [ "$LATE_BAKE_DONE" = 0 ] || return 0
    pump_hotswap || true
    LATE_BAKE_DONE=1
    if [ "$hotswap_rc" = 0 ]; then
        log "Bake passed after validation."
        record_bake_end
        return 0
    fi
    report_late_bake
    return 1
}
# Waits for a bake still running, before anything is reported, and reports a web rollback in it as before.
finish_hotswap_unvalidated() {
    [ "$HOTSWAP_BAKING" = 1 ] || return 0
    log "Waiting for the web bake to end before deciding..."
    pump_hotswap || true
    report_hotswap_outcome
}

hotswap_args=()
if [ -n "$WEB_PREP_PID" ] || [ -n "$WEB_PREP_LOG" ]; then
    log "Waiting for the web container prepared in the background..."
    prep_rc=0
    join_web_prepare || prep_rc=$?
    if [ "$prep_rc" -ne 0 ]; then
        # As a failed hotswap before its flip: the old container never stopped serving.
        log "ERROR: web hotswap failed: the new web container did not get ready (hotswap-web.sh prepare exited ${prep_rc}); no traffic moved."
        update_deploy_status fail "web hotswap failed"
        exit 1
    fi
    hotswap_args=(flip)
fi
WEB_FLIP_STARTED=1
if HOTSWAP_SPOOL=$(mktemp /tmp/deploy-hotswap.XXXXXX 2>/dev/null) && exec {HOTSWAP_FD}< "$HOTSWAP_SPOOL"; then
    (
        exec 200>&-
        rc=0  # `|| rc=$?` keeps errexit (inherited here) from eating the exit code
        run_hotswap "${hotswap_args[@]}" >> "$HOTSWAP_SPOOL" 2>&1 || rc=$?
        echo "::deploy-rc::$rc" >> "$HOTSWAP_SPOOL"
    ) < /dev/null &
    HOTSWAP_PID=$!
else
    # No spool file: read the hotswap through a pipe, to its end, before the health checks (the bake before
    # `validated`, as with DEPLOY_ASYNC_BAKE=0), so the pipe is never left unread.
    log "WARNING: could not make the hotswap's spool file; the bake ends before the release is validated."
    [ -z "$HOTSWAP_SPOOL" ] || rm -f "$HOTSWAP_SPOOL"
    HOTSWAP_SPOOL=""
    HOTSWAP_PIPE=1
    exec {HOTSWAP_FD}< <(
        exec 200>&-
        rc=0
        run_hotswap "${hotswap_args[@]}" 2>&1 || rc=$?
        echo "::deploy-rc::$rc"
    )
fi
if [ "${DEPLOY_ASYNC_BAKE:-1}" != 0 ] && [ "$HOTSWAP_PIPE" = 0 ] && pump_hotswap gate; then
    HOTSWAP_BAKING=1
    log "Smoke gate passed; the bake goes on while the health checks finish (the deploy lock is held until it ends)."
else
    pump_hotswap || true
    report_hotswap_outcome
fi
step_done

# ── Step 5: Health checks (parallel) ────────────────────────────────────────
# NOTE: web is intentionally NOT checked here — the hotswap in Step 4b already
# proved the new web container serves traffic before flipping Apache to it, and
# web now listens on the blue/green port, not the fixed $PORT_WEB.
# The cron/queue workers (jobs — which also holds the Discord bot — ladder-worker,
# medschools-worker) have no port: check_workers watches them for a crash-loop over the
# same window. (The Go supervisor's in-container /health + /metrics gate went
# with the supervisor, D3.)
start_best_effort_tail
stage health
step_start "Joining service health checks (observed while web bakes)..." health-join
wait "$BG_HEALTH_PID" || true
BG_HEALTH_PID=''
# A tail that has already finished is joined now, so its log sits with the health stage.
if [ -n "$TAIL_PID" ] && ! kill -0 "$TAIL_PID" 2>/dev/null; then join_best_effort_tail; fi
first_wave=$(xargs < "$HEALTH_RESULT_FILE")
# Re-probe readiness, and compare the workers against the newest baseline (the first wave's, or the second look's when
# it ran): this catches a failure anywhere in the rest of the window without another sleep.
late_failures=$(run_health_checks 0 0)
failed_services=""
# Failures no second look has watched yet.
pending=""
if [ -f "${HEALTH_RESULT_FILE}.second" ]; then
    still_failed=$(xargs < "${HEALTH_RESULT_FILE}.second")
    if [ -n "$still_failed" ]; then
        log "Still failing after the second look: ${still_failed}"
        failed_services=$(printf '%s %s' "$still_failed" "$late_failures" | xargs -n1 | sort -u | xargs)
    else
        log "Recovered: ${first_wave} answered the second look (workers stable for ${HEALTH_RECHECK_SECONDS:-90}s, during the bake). Not rolling back."
        pending="$late_failures"
    fi
else
    pending=$(printf '%s %s' "$first_wave" "$late_failures" | xargs -n1 | sort -u | xargs)
fi
# A failure first seen after the bake (or one whose second look could not run) still gets the second look the
# background job gives the first wave, here, before the rollback: a fresh worker baseline taken NOW, then
# HEALTH_RECHECK_SECONDS of watching. Set HEALTH_RECHECK_SECONDS=0 to roll back on the first failure as before.
if [ -n "$pending" ] && [ "${HEALTH_RECHECK_SECONDS:-90}" -gt 0 ]; then
    log "WARNING: health checks failed for: ${pending}; watching ${HEALTH_RECHECK_SECONDS:-90}s more before deciding on a rollback..."
    rm -f "${HEALTH_RESULT_FILE}.workers"
    still_failed=$(run_health_checks "${HEALTH_RECHECK_SECONDS:-90}" $(( ${HEALTH_RECHECK_SECONDS:-90} * 2 )))
    if [ -z "$still_failed" ]; then
        log "Recovered: ${pending} answered the second look (workers stable for ${HEALTH_RECHECK_SECONDS:-90}s). Not rolling back."
    else
        log "Still failing after the second look: ${still_failed}"
        failed_services=$(printf '%s %s' "$failed_services" "$still_failed" | xargs -n1 | sort -u | xargs)
    fi
elif [ -n "$pending" ]; then
    failed_services=$(printf '%s %s' "$failed_services" "$pending" | xargs -n1 | sort -u | xargs)
fi
if [ -n "$failed_services" ]; then
    log "ERROR: health checks failed for: ${failed_services}"
    journal_failed unhealthy "$failed_services"
    log "--- Container logs (${failed_services}) ---"
    # shellcheck disable=SC2086
    dc logs --tail=50 $failed_services 2>&1 || true
    # The web bake still running (DEPLOY_ASYNC_BAKE) ends first, as it did when it ran before these checks: a web
    # rollback in it is reported as one (and ends the deploy), and the non-web services roll back only after it passed.
    finish_hotswap_unvalidated
    # The rollback does not wait out the tail's health waits or a model download: the tail is asked to stop, and only
    # a `compose up` already under way is finished first (no two `compose up`s at once).
    join_best_effort_tail "rolling the non-web services back"
    if rollback_non_web; then
        update_deploy_status rolledback "${failed_services} failed health checks — non-web services restored to the previous release (web stays on this one)"
        exit 1
    fi
    update_deploy_status fail "${failed_services} failed health checks and ROLLBACK FAILED — needs a human"
    exit 1
fi

step_done

# ── Step 5c2: Apache vhost sync (best-effort, production) ────────────────────
# deploy/apache/rmhstudios.conf used to reach the host only by hand. This sandbox cannot write /etc or reload Apache,
# so when the release's vhost differs from the live one it asks root, through rmh-apache-sync.path (request/answer
# files in .deploy-run, as for the disk cleanup), to back up, copy, configtest, reload, and restore on failure
# (deploy/apache/sync-vhost.sh). NEVER fails the release: every outcome but "synced"/"in-sync" is a loud warning.
# APACHE_SITES_DIR and SYSTEMCTL_BIN are test seams; DEPLOY_APACHE_SYNC_WAIT_SECONDS bounds the wait (default 60).
if [ "$ENVIRONMENT" = "production" ]; then
    {
        _ap_sites="${APACHE_SITES_DIR:-/etc/apache2/sites-available}"
        _ap_live=""
        for _ap_name in rmhstudios.conf rmhstudios.com.conf; do
            if [ -f "$_ap_sites/$_ap_name" ]; then _ap_live="$_ap_sites/$_ap_name"; break; fi
        done
        if [ -z "$_ap_live" ]; then
            log "WARNING: no live Apache vhost at $_ap_sites/rmhstudios.conf or rmhstudios.com.conf; the vhost was not synced."
        elif cmp -s "$REPO_DIR/deploy/apache/rmhstudios.conf" "$_ap_live"; then
            log "Apache vhost is in sync with this release ($_ap_live)."
        elif ! "${SYSTEMCTL_BIN:-systemctl}" is-enabled rmh-apache-sync.path > /dev/null 2>&1; then
            log "WARNING: ⚠ the live Apache vhost ($_ap_live) differs from deploy/apache/rmhstudios.conf and"
            log "WARNING: ⚠ rmh-apache-sync.path is not installed, so it was NOT synced. Install it once (deploy/apache/README.md):"
            log "    sudo install -o root -g root -m 0755 deploy/apache/sync-vhost.sh /usr/local/sbin/rmh-apache-sync && sudo cp deploy/systemd/rmh-apache-sync.{path,service} /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now rmh-apache-sync.path"
        else
            step_start "Syncing the Apache vhost (best-effort)..." apache-sync
            _ap_dir="${DEPLOY_RUN_DIR:-$REPO_DIR/.deploy-run}"
            mkdir -p "$_ap_dir"
            _ap_nonce=$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')
            rm -f "$_ap_dir/apache-done"
            # Written beside the request and renamed into place so the path unit never sees half a file.
            printf '%s\n' "$_ap_nonce" > "$_ap_dir/.apache-request.$_ap_nonce"
            mv -f "$_ap_dir/.apache-request.$_ap_nonce" "$_ap_dir/apache-request"
            _ap_result="no answer within ${DEPLOY_APACHE_SYNC_WAIT_SECONDS:-60}s"
            for _ in $(seq 1 "${DEPLOY_APACHE_SYNC_WAIT_SECONDS:-60}"); do
                if [ -r "$_ap_dir/apache-done" ]; then
                    read -r _ap_got _ap_out < "$_ap_dir/apache-done" || true
                    if [ "${_ap_got:-}" = "$_ap_nonce" ]; then _ap_result="${_ap_out:-?}"; break; fi
                fi
                sleep 1
            done
            rm -f "$_ap_dir/apache-request"
            case "$_ap_result" in
                synced) log "Apache vhost synced from this release and Apache reloaded ($_ap_live)." ;;
                in-sync) log "Apache vhost is in sync with this release ($_ap_live)." ;;
                *)
                    log "WARNING: ⚠ the Apache vhost sync did not install this release's vhost: ${_ap_result}."
                    log "WARNING: ⚠ the live vhost is unchanged or was restored; see journalctl -u rmh-apache-sync.service." ;;
            esac
            step_done
        fi
    } 2>/dev/null || log "WARNING: the Apache vhost sync step failed; the site deploy is unaffected."
fi

# ── After `validated`: the tail, a wiki rebuild, the prunes, the host nags ──────
# Everything here is best-effort and runs after the release is recorded as a success, so none of it delays the CI
# status (release-completion waits for the journal's `success`). A failure here is a warning; it never changes the
# result. It runs under the deploy lock, so a newer deploy never pulls beside the prunes, and the prunes never remove
# the stopped container a newer deploy's bake keeps as its rollback target. But the post-deploy guard has started,
# and its rollback (deploy.sh production <previous>) waits for this lock, as does a newer push: so the work GIVES
# WAY the moment either waits (best_effort_stop_reason, BEST_EFFORT_WATCH_QUEUE=1). The tail is asked to stop, a
# wiki build under way is stopped, and what has not started (the wiki rebuild, the prunes, the hard reclaim) is left
# to the next deploy, which reclaims before its pull when the disk is short and rebuilds the wiki for the same reason.
# The longest a waiting rollback then waits is a `compose up` or a prune already under way.
#
# Patch notes (scripts/gen-patch-notes.mjs). The merged pull requests this release landed (first-parent commits since
# the previous successful release, at most 5; HEAD alone when there is none) get their member-facing notes, written
# by DeepSeek ONCE per commit and stored as published release notes, which Home's "What's new" card and
# /site-history#changes read. The host reads the commits from its checkout (the container has no .git) and pipes the
# release's copy of the script into the live web container, as the pool-sizing step does: it has `pg`, the database
# and DEEPSEEK_API_KEY. The script skips a commit that already has notes, falls back to the pull request's title when
# there is no key or the call fails, and always exits 0; this wrapper bounds it with DEPLOY_PATCH_NOTES_TIMEOUT_SECONDS
# (60) and never changes the result. DEPLOY_PATCH_NOTES=0 turns it off.
write_patch_notes() {
    local script="$REPO_DIR/scripts/gen-patch-notes.mjs" name prev out rc=0 commits added
    local -a range
    [ -f "$script" ] || return 0
    [ "${DEPLOY_PATCH_NOTES:-1}" = 1 ] || { log "Patch notes: DEPLOY_PATCH_NOTES=0, not written."; return 0; }
    [ -n "${GIT_SHA_FULL:-}" ] || return 0
    prev="${PREV_DEPLOYED_SHA:-}"
    if [ -n "$prev" ] && [ "$prev" != "$GIT_SHA_FULL" ] && "$GIT_BIN" cat-file -e "${prev}^{commit}" 2>/dev/null; then
        range=("${prev}..${GIT_SHA_FULL}")
    else
        range=("$GIT_SHA_FULL")
    fi
    # The bodies are capped before encoding, so the variable stays far under the kernel's 128 KiB argument limit.
    commits=$("$GIT_BIN" log --first-parent -n 5 --format='%x1e%H%x1f%cI%x1f%s%x1f%b' "${range[@]}" 2>/dev/null \
        | head -c 60000 | base64 -w0 2>/dev/null || true)
    added=$("$GIT_BIN" log --first-parent -n 5 -M --diff-filter=A --name-only --format='%x1e%H' "${range[@]}" \
        -- lib/catalog features 2>/dev/null | head -c 20000 | base64 -w0 2>/dev/null || true)
    [ -n "$commits" ] || { log "Patch notes: no commits could be read from the checkout; not written."; return 0; }
    name=$(live_web_container_name)
    step_start "Writing patch notes for the merged pull requests (best-effort)..." patch-notes
    out=$(timeout "${DEPLOY_PATCH_NOTES_TIMEOUT_SECONDS:-60}" "$DOCKER_BIN" exec -i -w /app \
        -e "PATCH_NOTES_COMMITS=$commits" -e "PATCH_NOTES_ADDED=$added" "$name" \
        node --input-type=module - < "$script" 2>&1) || rc=$?
    [ -z "$out" ] || printf '%s\n' "$out" | tail -n 12 | while IFS= read -r line; do log "  $line"; done
    [ "$rc" = 0 ] || log "WARNING: the patch notes step ended with exit ${rc} in ${name}; the site deploy is unaffected."
    step_done
}

post_validated_work() {
    local why
    BEST_EFFORT_WATCH_QUEUE=1
    join_best_effort_tail
    if why=$(best_effort_stop_reason); then
        log "Not writing patch notes for this release: ${why}."
    else
        write_patch_notes 2>/dev/null || log "WARNING: the patch notes step failed; the site deploy is unaffected."
    fi
    if [ -n "$WIKI_REBUILD_REASON" ] && [ "$ENVIRONMENT" = "production" ]; then
        if why=$(best_effort_stop_reason); then
            log "Not rebuilding the wiki now (${WIKI_REBUILD_REASON}): ${why}. The next deploy rebuilds it."
        else
            {
                step_start "Building and starting the wiki (best-effort; ${WIKI_REBUILD_REASON})..." wiki-build
                deploy_wiki build || true
                step_done
            } 2>/dev/null || log "WARNING: the wiki step failed; the site deploy is unaffected."
        fi
    fi

    if why=$(best_effort_stop_reason); then
        log "Leaving the image prunes and the disk reclaim to the next deploy: ${why}."
    else
        # Step 6: prune stale images.
        # The prefetch tags this release consumed, and superseded or expired ones (prune_prefetch_tags). A consumed
        # image keeps its :latest and SHA tags; a superseded one whose prefetch tag was its last is removed with it.
        prune_prefetch_tags consumed
        log "Pruning stopped containers and dangling images..."
        # The routine cleanup the pull stage runs only on a short disk (step 1b): stopped containers too.
        "$DOCKER_BIN" container prune -f > /dev/null 2>&1 || true
        "$DOCKER_BIN" image prune -f > /dev/null 2>&1 || true

        # Keep at most 2 SHA-tagged images per environment for rollback.
        prune_rollback_images 2
        "$DOCKER_BIN" builder prune -f --filter "until=${DEPLOY_BUILD_CACHE_KEEP_HOURS:-72}h" > /dev/null 2>&1 || true

        # Headroom enforcement: if disk is still under the headroom, take everything that
        # is not running or the one rollback image (all BuildKit cache, unused images).
        if [ "$(free_disk_gb)" -lt "$DEPLOY_HEADROOM_GB" ]; then
            if why=$(best_effort_stop_reason); then
                log "Only $(free_disk_gb)G free (< ${DEPLOY_HEADROOM_GB}G headroom), but ${why}: the next deploy reclaims before its pull."
            else
                log "Only $(free_disk_gb)G free (< ${DEPLOY_HEADROOM_GB}G headroom) — reclaiming everything not running."
                reclaim_disk hard "$DEPLOY_HEADROOM_GB"
                log "After reclaim: $(free_disk_gb)G disk free."
            fi
        fi
    fi

    # (Cloudflare cache rules are not applied from here: they are managed by hand in the Cloudflare dashboard. The
    #  reference for what they should say is deploy/apply-cloudflare-cache-rules.sh, which nothing runs any more.)

    # The webhook cannot edit the host vhost. Keep the Wasm policy prerequisite
    # visible after deploy; games that load WebAssembly need it.
    if [ "$ENVIRONMENT" = "production" ]; then
        {
            _wasm_csp=$(curl -fsSI --max-time 5 -H 'Host: rmhstudios.com' http://127.0.0.1/ \
                | tr -d '\r' | grep -i '^content-security-policy:' || true)
            if [ -n "$_wasm_csp" ] && ! printf '%s\n' "$_wasm_csp" \
                | grep -Eiq "script-src[^;]*'wasm-unsafe-eval'"; then
                log "WARNING: the live Apache CSP does not allow WebAssembly; games that load it in the browser will fail to start."
                log "Sync deploy/apache/rmhstudios.conf to the host vhost and validate/reload Apache (docs/architecture.md, section 3)."
            fi
        } 2>/dev/null || true
    fi

    # ── Host perf-tuning preflight (non-fatal, perf audit §1.3/§1.4) ──────────────
    # The Postgres + Apache tuning (deploy/postgres/postgresql.tuning.conf,
    # deploy/apache/mpm_event.conf) is a HOST action this deploy CANNOT perform: the
    # webhook runs sandboxed (ProtectSystem=strict — no /etc writes, no service
    # restarts). We can still DETECT whether it was applied — apply-perf-tuning.sh
    # installs two well-known files — and nag on every deploy until it is, so an
    # untuned box (stock max_connections=100, Apache MaxRequestWorkers ~400) doesn't
    # silently cap the whole fleet under load. Fully guarded: never affects the
    # deploy result.
    {
        _tuning_missing=0
        # Host Postgres only (skip when the DB is external / not on this host).
        if [ -d /etc/postgresql ]; then
            ls /etc/postgresql/*/main/conf.d/rmhstudios-tuning.conf >/dev/null 2>&1 || _tuning_missing=1
        fi
        # Host Apache MPM tuning (a2enconf symlinks into conf-enabled).
        if command -v apache2ctl >/dev/null 2>&1 || command -v apachectl >/dev/null 2>&1; then
            [ -e /etc/apache2/conf-enabled/mpm-tuning.conf ] || _tuning_missing=1
        fi
        if [ "$_tuning_missing" = "1" ]; then
            log "  ┌── ⚠  HOST PERF TUNING NOT FULLY APPLIED ──────────────────────────"
            log "  │ Postgres max_connections and/or Apache MaxRequestWorkers look like"
            log "  │ stock defaults (100 / ~400), which caps the fleet under load. This"
            log "  │ sandboxed deploy cannot change host config. Apply ONCE on the host"
            log "  │ (idempotent, needs root):"
            log "  │     sudo bash deploy/apply-perf-tuning.sh"
            log "  │ or enable the unit: deploy/systemd/rmhstudios-perf-tuning.service"
            log "  └───────────────────────────────────────────────────────────────────"
        else
            log "Host perf tuning present (Postgres + Apache tuning files installed)."
        fi
    } 2>/dev/null || true
}

# ── Done ─────────────────────────────────────────────────────────────────────
# A web bake still running beside the health checks (DEPLOY_ASYNC_BAKE) has written to its spool unread since the
# smoke gate. It is read now, without waiting: a bake that has already ended in a rollback, or one whose rollback is
# under way (`rollback-started`, which is waited for), is reported as a web rollback before validation, as if the bake
# had ended before the health checks, and the release is never recorded validated. Only a rollback that starts after
# this point is a post-validated one.
if [ "$HOTSWAP_BAKING" = 1 ]; then
    bake_poll=0
    pump_hotswap poll || bake_poll=$?
    if [ "$bake_poll" = 1 ]; then
        if [ "$hotswap_rc" = 0 ]; then
            log "The web bake has already passed."
        else
            log "The web bake ended before the release could be validated (exit ${hotswap_rc})."
            report_hotswap_outcome
        fi
    fi
fi
# Every step timed so far reaches the journal in one write, before the result (the journal refuses steps after it).
flush_deferred_steps
release_event validated
# A bake still running is journaled with the success (`bake: running`), so CI waits for its end (record_bake_end or a
# post-validated phase) before it leaves `deploy/production` at Deployed.
BAKE_PENDING_AT_SUCCESS="$HOTSWAP_BAKING"
RELEASE_BAKE_PENDING="$BAKE_PENDING_AT_SUCCESS" release_event success
DEPLOY_REPORTED=1
SUCCESS_AT=$(date +%s)
log "Release validated and recorded as a success; the notifications, the best-effort work and the cleanup follow."

# Watch the new release for 15 min and roll it back if the page/API 5xx or
# latency alarms fire on its traffic (deploy/post-deploy-guard.sh). Detached;
# the guard stands down on a newer deploy. Its rollback is a `deploy.sh
# production <previous>` that waits for this deploy's lock, which is held
# until post_validated_work below ends; that work gives way as soon as anything
# waits for the lock (best_effort_stop_reason), so the rollback waits at most
# for a step already under way.
# Off for the redeploy the guard itself starts (POST_DEPLOY_GUARD=0).
# `200>&-` keeps the guard itself from holding the lock: a detached child inherits fd 200,
# and the flock lives as long as any holder of that open file does — without it
# the guard pinned the lock for its whole 15 minutes and every deploy pushed in
# that window queued behind it (the guard only stands down once a newer release
# is live, which it could not become while waiting for the lock).
# DEPLOY_SHORT_HASH is only set when the Discord announcer ran; GIT_SHA is the same value.
GUARD_SHA="${DEPLOY_SHORT_HASH:-$GIT_SHA}"
if [ "${POST_DEPLOY_GUARD:-1}" = 1 ] && [ -x "${REPO_DIR}/deploy/post-deploy-guard.sh" ] \
   && [ -n "${PREV_DEPLOYED_SHA:-}" ] && [ "${PREV_DEPLOYED_SHA:0:7}" != "${GUARD_SHA:0:7}" ]; then
    DEPLOY_EXPECT_LIVE_ID="$DEPLOY_RELEASE_ID" setsid nohup bash "${REPO_DIR}/deploy/post-deploy-guard.sh" "$GUARD_SHA" "$PREV_DEPLOYED_SHA" "$(date +%s)" \
        >> "${GUARD_LOG:-/home/rmhstudios/post-deploy-guard.log}" 2>&1 < /dev/null 200>&- &
    log "Post-deploy guard started (15 min, rollback target ${PREV_DEPLOYED_SHA:0:12})."
fi

# The success notifications go out now, not after the work below (which can take minutes: a wiki rebuild, the
# prunes), so a deploy killed during that work has still reported its success.
#   - The graph marker and the Discord card (notify_deploy_card) go from a background job, so nothing here waits on
#     Discord's retries. It attaches a copy of the log up to this moment (cleanup deletes the log at exit); the work
#     after it is in webhook.log. The commit is read now, since the next deploy may reset the checkout while the job
#     runs, and STAGE_NOW stops the card's times at the moment of success. The job writes to DEPLOY_NOTIFY_LOG
#     (.deploy/notify.log), not to this script's output, which the webhook listener may have closed by then.
#   - The on-call resolves (D01-D04) are sent inline, while this deploy still holds the lock: from a background job
#     they could land after a queued next deploy had taken the lock and fired its own D03, and clear it. They take
#     about a second; oncall-send.sh bounds each at about 22 s when the endpoint does not answer.
NOTIFY_LOG="${DEPLOY_NOTIFY_LOG:-$(dirname "$DEPLOY_STATE_DIR")/notify.log}"
{ mkdir -p "$(dirname "$NOTIFY_LOG")" && touch "$NOTIFY_LOG"; } 2>/dev/null || NOTIFY_LOG=/dev/null
log "Sending the success card in the background (its log: ${NOTIFY_LOG})."
get_commit_info "${GIT_SHA_FULL:-HEAD}"
NOTIFY_LOG_COPY=""
if [ -f "$DEPLOY_LOG" ]; then
    if NOTIFY_LOG_COPY=$(mktemp /tmp/deploy-notify.XXXXXX 2>/dev/null) && cp "$DEPLOY_LOG" "$NOTIFY_LOG_COPY" 2>/dev/null; then
        printf '\n(The work after validation, the best-effort steps, the wiki rebuild and the prunes, is in webhook.log.)\n' \
            >> "$NOTIFY_LOG_COPY" 2>/dev/null || true
    else
        NOTIFY_LOG_COPY=""
    fi
fi
(
    exec 200>&-
    trap '' HUP
    get_commit_info() { :; }
    DEPLOY_LOG="${NOTIFY_LOG_COPY:-/nonexistent}"
    STAGE_NOW="$SUCCESS_AT"
    echo "[$(date '+%Y-%m-%d %H:%M:%S')] success card for ${DEPLOY_SHORT_HASH:-unknown} (release ${DEPLOY_RELEASE_ID:-?})"
    notify_deploy_card success "" || true
    [ -z "$NOTIFY_LOG_COPY" ] || rm -f "$NOTIFY_LOG_COPY"
) < /dev/null >> "$NOTIFY_LOG" 2>&1 &
SUCCESS_CARD_PID=$!
SUCCESS_CARD_SENT=1
oncall_deploy success "" || true
SUCCESS_ONCALL_SENT=1

# ── The rest of the web bake (DEPLOY_ASYNC_BAKE) ────────────────────────────
# The release was validated at the smoke gate and the health checks; the bake goes on, under the deploy lock, with the
# old container stopped as its rollback target. Nothing after this point runs until it ends: the prunes would remove
# that stopped container, and a newer deploy (which waits for the lock) would take its colour. A rollback in it ends
# the deploy here (finish_late_bake). The post-deploy guard started above stands down by itself after a rollback: the
# journal's live release is the previous one again.
if [ "$HOTSWAP_BAKING" = 1 ]; then
    log "Waiting for the web bake to end (the release is validated; the lock is held until the bake ends, and a rollback in it is still reported)..."
    finish_late_bake || exit 1
fi

post_validated_work || log "WARNING: the work after validation stopped early; the release stands."

log "=== Deployment complete ($ENVIRONMENT: web=$PORT_WEB, socket=$PORT_SOCKET, rmhbox=$PORT_RMHBOX, rmhtube=$PORT_RMHTUBE, status=$PORT_STATUS) ==="

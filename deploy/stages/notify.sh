# shellcheck shell=bash
# What people see of a deploy: the Discord card, the on-call alerts and the graph markers.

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

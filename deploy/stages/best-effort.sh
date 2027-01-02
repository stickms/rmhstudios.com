# shellcheck shell=bash
# Work beside the bake that can never fail the release: the wiki, the Demucs model, the exchange's health.

# The wiki, the Demucs model and the exchange's health. None can fail or roll back the release, so they run in one niced
# background job beside the bake, and give way at once to a rollback, an ending deploy or one waiting for the lock.
# wiki_rebuild_reason: why the wiki image must be rebuilt; nothing when the image on disk will do.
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
    # starts it right after (start_exchange). Here, beside the bake, `up -d` runs again: a no-op when the services stage got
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

# Once per deploy, production only: from `stage bake`, or from join_health_checks when no bake stage came.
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

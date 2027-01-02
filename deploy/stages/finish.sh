# shellcheck shell=bash
# Records the result, then tells people and starts the guard.

record_success() {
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
}

start_post_deploy_guard() {
    # Watches the release for 15 minutes and rolls it back on page or API alarms (deploy/post-deploy-guard.sh). Detached.
    # `200>&-`: without it the guard would hold the deploy lock for its whole 15 minutes.
    GUARD_SHA="${DEPLOY_SHORT_HASH:-$GIT_SHA}"
    if [ "${POST_DEPLOY_GUARD:-1}" = 1 ] && [ -x "${REPO_DIR}/deploy/post-deploy-guard.sh" ] \
       && [ -n "${PREV_DEPLOYED_SHA:-}" ] && [ "${PREV_DEPLOYED_SHA:0:7}" != "${GUARD_SHA:0:7}" ]; then
        DEPLOY_EXPECT_LIVE_ID="$DEPLOY_RELEASE_ID" setsid nohup bash "${REPO_DIR}/deploy/post-deploy-guard.sh" "$GUARD_SHA" "$PREV_DEPLOYED_SHA" "$(date +%s)" \
            >> "${GUARD_LOG:-/home/rmhstudios/post-deploy-guard.log}" 2>&1 < /dev/null 200>&- &
        log "Post-deploy guard started (15 min, rollback target ${PREV_DEPLOYED_SHA:0:12})."
    fi
}

send_success_notifications() {
    # Sent now, so a deploy killed during the work below has still reported its success. The card and graph marker go from a
    # background job (log: DEPLOY_NOTIFY_LOG). The on-call resolves go inline, under the lock: later, they could clear an
    # alert the next deploy had just fired.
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
}

finish_bake() {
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
}

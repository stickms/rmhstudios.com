# shellcheck shell=bash
# Runs on every exit, whatever ended the deploy.

cleanup() {
    local rc=$?
    # A web hotswap still running (its bake, under DEPLOY_ASYNC_BAKE, or a stop in the middle of the swap) ends before
    # this script, and so before the deploy lock is released: a newer deploy would otherwise take the spare colour,
    # which holds the bake's stopped rollback target. Its events are still journaled, and a bake that ends after the
    # release's success is reported below.
    if [ -n "${HOTSWAP_FD:-}" ] && [ "${HOTSWAP_DONE:-1}" = 0 ]; then
        log "Waiting for the web hotswap to end before exiting (exit ${rc})..."
        pump_hotswap || true
    fi
    # A prepared web container that was never flipped to is removed (the live one is never touched).
    if [ "${WEB_FLIP_STARTED:-1}" = 0 ]; then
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
    if [ -n "${TAIL_PID:-}" ]; then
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
        if [ "${BAKE_PENDING_AT_SUCCESS:-0}" = 1 ] && [ "${HOTSWAP_DONE:-0}" = 1 ]; then
            finish_late_bake || true
        fi
    fi
    [ -z "${HEALTH_RESULT_FILE:-}" ] || rm -f "$HEALTH_RESULT_FILE" "${HEALTH_RESULT_FILE}.workers" "${HEALTH_RESULT_FILE}.second" "${HEALTH_RESULT_FILE}.second.tmp"
    [ -z "$STEP_DEFER_FILE" ] || rm -f "$STEP_DEFER_FILE"
    [ -z "${HOTSWAP_SPOOL:-}" ] || rm -f "$HOTSWAP_SPOOL"
    rm -f "$DEPLOY_LOG"
}

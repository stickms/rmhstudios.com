# shellcheck shell=bash
# Stages swap and bake: the new web container, the traffic flip and its rollback.

# deploy/hotswap-web.sh `prepare` starts and warms the new web container on the spare port without touching traffic; `flip`
# moves traffic, then runs the smoke gate and the bake. The prepare runs in the background from the end of the pool sizing.
# DEPLOY_WEB_PREPARE_EARLY=0 does both at the swap stage.
# run_hotswap [--exec] <mode>: --exec replaces the calling (sub)shell, so a background job's PID is hotswap-web.sh itself.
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
    # fd 200 closed for the flock (see the log tee). Its output is printed where swap_web joins it. The job is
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
# discard_web_prepare <reason>: stops a prepare still running, then removes its container (never the live colour). TERM goes
# to hotswap-web.sh alone, never to its children: a `compose run` under way would otherwise create the container after the
# discard. Killed after DISCARD_PREPARE_WAIT_SECONDS.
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

# hotswap-web.sh reports `::deploy-stage::<key>`, `::deploy-note::<text>` and `::deploy-event::<name>` lines; its exit code
# comes last, as `::deploy-rc::<rc>`. It writes to a spool FILE that pump_hotswap reads in this shell: nothing reads it
# during the health stage, and a full pipe would block it in the middle of a rollback.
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

swap_web() {
    # Flips Apache to the prepared container. hotswap-web.sh then smoke-tests and BAKES (BAKE_SECONDS) with the old container
    # stopped as the rollback target. After the smoke gate this script goes on and validates the release while the bake runs
    # (DEPLOY_ASYNC_BAKE=0: the bake ends first). The deploy lock is held until the bake ends, and a rollback after
    # `validated` is still reported.
    stage swap
    step_start "Hotswapping web container (blue/green, smoke gate)..." swap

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
}

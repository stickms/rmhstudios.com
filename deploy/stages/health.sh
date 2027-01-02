# shellcheck shell=bash
# Stage health: the hubs and workers, and the rollback of the non-web services.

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

# The workers have no port. Healthy = running, same container, no restart, for WORKER_SETTLE_SECONDS (30), reached within
# WORKER_HEALTH_DEADLINE_SECONDS (300). Restarts on the way there do not count. WORKER_RESTARTS_TOLERATED applies only to
# the 0 s re-probe after the bake.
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

# The first wave runs in the background while web swaps and bakes. When it fails, a second look at once decides instead:
# each worker must run steadily for HEALTH_RECHECK_SECONDS (90) within twice that. Results: HEALTH_RESULT_FILE and
# HEALTH_RESULT_FILE.second. HEALTH_RECHECK_SECONDS=0 skips the second look.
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

start_health_wave() {
    HEALTH_RESULT_FILE=$(mktemp)
    export HEALTH_RESULT_FILE
    (exec 200>&-; background_health_wave) < /dev/null & BG_HEALTH_PID=$!
}

join_health_checks() {
    # Joins the wave. Web is not checked here: the hotswap proved it before the flip, and it listens on the blue/green port.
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
}

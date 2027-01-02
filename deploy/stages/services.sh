# shellcheck shell=bash
# Stage services: every container except web.

# Removes a Go supervisor container left by an old release BEFORE `up`: it would run a second Discord bot beside `jobs`.
# `stop -t 90` lets in-flight replies drain. Returns 1 when a container is still there.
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

start_services() {
    # Everything except web. `--scale web=0`: compose recreates a container in place, a gap of seconds on the web port, so web is
    # deployed blue/green by deploy/hotswap-web.sh instead. `--no-build`: the images were pulled.
    stage services
    # The candidate assets were published by CI before this release was requested; the journal keeps the phase.
    release_event assets-published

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
}

start_exchange() {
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
}

start_crossing() {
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
}

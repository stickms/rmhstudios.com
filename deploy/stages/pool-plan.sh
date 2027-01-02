# shellcheck shell=bash
# Database pools that fit the server, before anything new connects to it.

# The DB pool plan (scripts/db-connection-budget.mjs) normally comes from the web container that is already serving, asked
# in the background from the start of the pull stage and joined by size_db_pools. Any doubt falls back to a throwaway
# container from the new image. DEPLOY_POOL_PLAN_LIVE=0 turns the live answer off.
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
# Why the live container cannot answer for a new one; prints nothing when it can. The container's settings date from when
# it was CREATED, so files are compared with `.Created`, never `.State.StartedAt`. Values are compared, never printed.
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
# POOL_PLAN_FALLBACK_REASON) when size_db_pools must ask a throwaway container instead.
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

size_db_pools() {
    # Exports smaller pool sizes when the configured ones do not fit the server's real max_connections, for `dc up` and
    # hotswap-web.sh to interpolate. Non-fatal: a server that cannot be read leaves the pools as configured.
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
}

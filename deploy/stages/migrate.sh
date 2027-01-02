# shellcheck shell=bash
# Stage migrate: apply pending database migrations.

# One `scripts/db/migrate.mjs` container: applies what is pending, a no-op when there is nothing. A container that did not
# start or a database that cannot be reached is retried MIGRATION_RETRIES times. A migration that started and failed is
# NEVER retried: it can be partly applied. lock_timeout=5s makes DDL that cannot get its lock fail instead of blocking
# every query on the table; scoped to this container with `-e`.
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

migrate_database() {
    stage migrate
    step_start "Running database migrations..." migration-check

    # Extract DB host and port from DATABASE_URL for diagnostics
    DB_HOST=$(grep -oP '(?<=@)[^:/@]+(?=[:\/])' "$ENV_FILE" | head -1)
    DB_PORT=$(grep -oP '(?<=@)[^/]+' "$ENV_FILE" | head -1 | grep -oP ':\K[0-9]+')
    DB_PORT="${DB_PORT:-5432}"

    # Skip the check when no migration changed since the last successful release (deploy/migrate-policy.sh; every doubt runs
    # it). The pool sizing that follows must then reach the database, or size_db_pools runs the full check after all.
    # DEPLOY_FORCE_MIGRATE_CHECK=1 always runs it.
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
}

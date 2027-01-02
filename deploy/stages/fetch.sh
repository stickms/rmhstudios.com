# shellcheck shell=bash
# Stage fetch: check out the commit to deploy, and go on with that commit's own deploy code.

fetch_release() {
    # ── Pull latest code ────────────────────────────────────────────────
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

    # ── Self-restart when the release brings other deploy code ──
    # DEPLOY_CODE_HASH is the code this process loaded when it started, so a request that waited in the queue while another
    # deploy moved the checkout restarts too. DEPLOY_SELF_RESTARTED prevents a loop.
    if [ "$DEPLOY_CODE_HASH" != "$(deploy_code_hash)" ] && [ -z "${DEPLOY_SELF_RESTARTED:-}" ]; then
        log "The deploy code changed (deploy.sh or deploy/stages): restarting with this release's version."
        # fd 200 stays open across the exec, so the new process still holds the lock (lock_fd_inherited). Closing it here
        # would let a waiting request deploy ahead of this one.
        export DEPLOY_SELF_RESTARTED=1
        # The new process times the fetch again from the top, into its own file.
        [ -z "$STEP_DEFER_FILE" ] || rm -f "$STEP_DEFER_FILE"
        exec bash "$REPO_DIR/deploy.sh" "$ENVIRONMENT" "$DEPLOY_TARGET_SHA"
    fi
}

# The image names and the commit everything after this works on. Announces the deploy.
name_release() {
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
}

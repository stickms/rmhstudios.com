# shellcheck shell=bash
# One deploy at a time: the lock, the queue behind it, and the requests that end without deploying.

# While this release waits for the lock, pull its images by their approved digests (deploy/prefetch-images.sh). Only the
# pull runs early: tags, prunes and container changes wait for the lock. Fd 200 is closed in the child, or it would hold
# the deploy lock. DEPLOY_PREFETCH_WHILE_QUEUED=0 turns it off.
QUEUED_PREFETCH_PID=""
start_queued_prefetch() {
    local script="$REPO_DIR/deploy/prefetch-images.sh" run=0
    local -a refs
    [ "${DEPLOY_PREFETCH_WHILE_QUEUED:-1}" = 1 ] && [ -f "$script" ] || return 0
    [[ "${RELEASE_EXPECT_WEB_DIGEST:-}" =~ ^sha256:[0-9a-f]{64}$ && "${RELEASE_EXPECT_FULL_DIGEST:-}" =~ ^sha256:[0-9a-f]{64}$ ]] || return 0
    refs=("${GHCR_IMAGE}@${RELEASE_EXPECT_WEB_DIGEST}" "${GHCR_IMAGE_FULL}@${RELEASE_EXPECT_FULL_DIGEST}")
    if [[ "${RELEASE_EXPECT_EXCHANGE_DIGEST:-}" =~ ^sha256:[0-9a-f]{64}$ ]]; then
        refs+=("${GHCR_IMAGE_EXCHANGE}@${RELEASE_EXPECT_EXCHANGE_DIGEST}")
    fi
    if [[ "$DEPLOY_RELEASE_ID" =~ ^release-([0-9]{1,18})-[0-9]+$ ]]; then run="${BASH_REMATCH[1]}"; fi
    log "Pulling this release's images by digest while it waits for the lock (deploy/prefetch-images.sh)."
    PREFETCH_RUN_ID="$run" PREFETCH_LOCK_WAIT_SECONDS=0 nice -n 10 bash "$script" "${refs[@]}" 200>&- &
    QUEUED_PREFETCH_PID=$!
}
# A release that will not deploy (superseded, or it gave up on the lock) stops its prefetch. Only while
# the prefetch is still a running job of this shell: bash reaps it once it finishes, during the long
# lock wait, and its PID may by now belong to some other process, which must not be signalled.
stop_queued_prefetch() {
    local pid="$QUEUED_PREFETCH_PID" cmd=""
    QUEUED_PREFETCH_PID=""
    [ -n "$pid" ] || return 0
    jobs -pr | grep -x "$pid" >/dev/null || return 0  # no -q: an early exit would SIGPIPE `jobs` under pipefail
    if [ -r "/proc/$pid/cmdline" ]; then
        cmd=$(tr '\0' ' ' < "/proc/$pid/cmdline" 2>/dev/null) || return 0
        [[ "$cmd" == *prefetch-images.sh* ]] || return 0
    fi
    pkill -TERM -P "$pid" 2>/dev/null || true
    kill "$pid" 2>/dev/null || true
}

# The two checks that end a request without deploying. Both run once it holds the lock, and only
# then: they compare with the live release, which the deploy holding the lock can still change (it
# promotes minutes after it takes the lock, and a failed bake restores the release before it).
# A stale rollback: the post-deploy guard's (or an alarm's) rollback names the release it means to
# replace in DEPLOY_EXPECT_LIVE_ID, and a newer release is serving by now.
refuse_stale_rollback() {
    [ -n "${DEPLOY_EXPECT_LIVE_ID:-}" ] || return 0
    local current_live
    current_live=$(node "$REPO_DIR/deploy/release-state.mjs" read "$DEPLOY_STATE_DIR" live id)
    [ "$current_live" = "$DEPLOY_EXPECT_LIVE_ID" ] && return 0
    release_event superseded
    log "A newer release is serving; refusing stale rollback."
    exit 0
}
# A late push: GitHub does not deliver push events in order, and the flock only serialises deploys,
# so a webhook for an older commit can arrive after a newer one has deployed (#914 after #915 on
# 2026-10-21, which silently reverted #915). A requested SHA that is a strict ancestor of the live
# release is already contained in it: skip. An intentional rollback sets ALLOW_OLDER_DEPLOY=1.
skip_if_older_than_live() {
    [ -n "$DEPLOY_TARGET_SHA" ] && [ "${ALLOW_OLDER_DEPLOY:-0}" != "1" ] || return 0
    local live_sha target_sha
    live_sha=$(node "$REPO_DIR/deploy/release-state.mjs" read "$DEPLOY_STATE_DIR" live sha)
    target_sha=$("$GIT_BIN" rev-parse --verify --quiet "${DEPLOY_TARGET_SHA}^{commit}" 2>/dev/null || true)
    if [ -n "$live_sha" ] && [ -n "$target_sha" ] && [ "$target_sha" != "$live_sha" ] \
        && "$GIT_BIN" merge-base --is-ancestor "$target_sha" "$live_sha" 2>/dev/null; then
        log "Requested ${target_sha:0:12} is OLDER than the live ${live_sha:0:12} (an ancestor of it) — skipping so a late webhook cannot roll production back."
        log "  For an intentional rollback re-run with ALLOW_OLDER_DEPLOY=1."
        # Without an end phase CI waits for this release until it gives up, and calls the deploy incomplete.
        release_event superseded || log "WARNING: release journal could not record superseded"
        discord_close 9807270 "⏭️ skipped — already contained in the live release"
        exit 0
    fi
    return 0
}

# The queue file names the request that runs next: the newest one to find the lock held. Nothing removes it. Four lines:
#   1. the waiting deploy.sh's PID;
#   2. its DEPLOY_TARGET_SHA, empty for a branch-tip run;
#   3. its kind: `rollback` (DEPLOY_EXPECT_LIVE_ID or ALLOW_OLDER_DEPLOY=1 is set) or `push`;
#   4. the epoch second its lock wait runs out.
# Read by acquire_deploy_lock, deploy_waiting and deploy/bake-policy.sh. Renamed into place, so never half-written.
write_queue_entry() {
    local kind=push tmp="${QUEUE_FILE}.$$" deadline
    if [ -n "${DEPLOY_EXPECT_LIVE_ID:-}" ] || [ "${ALLOW_OLDER_DEPLOY:-0}" = 1 ]; then kind=rollback; fi
    deadline=$(( $(date +%s) + LOCK_WAIT_SECONDS ))
    { printf '%s\n%s\n%s\n%s\n' "$$" "$DEPLOY_TARGET_SHA" "$kind" "$deadline" > "$tmp" && mv -f "$tmp" "$QUEUE_FILE"; } || {
        rm -f "$tmp"
        log "FATAL: cannot write the deploy queue file $QUEUE_FILE."
        exit 1
    }
}

# A self-restart (below, after the fetch) execs the new deploy.sh with fd 200 still open. The flock
# belongs to that open file description, which survives exec (bash does not mark fd 200 close-on-exec),
# so this process still holds the lock: reopening fd 200 would drop it, and a request blocked on the
# lock could take it in between. Keep it; `flock -n` below then succeeds at once and this process never
# enters the wait path or the queue file. The guard's redeploy inherits DEPLOY_SELF_RESTARTED too, but
# not fd 200 (it is started with 200>&-), so it opens the lock as usual.
lock_fd_inherited() {
    [ -n "${DEPLOY_SELF_RESTARTED:-}" ] || return 1
    if [ -d "/proc/$$/fd" ]; then
        [ "/proc/$$/fd/200" -ef "$LOCKFILE" ]
    else
        { : >&200; } 2>/dev/null
    fi
}

# Returns holding the lock (fd 200), or exits: superseded, stale, or the wait ran out.
acquire_deploy_lock() {
    # Acquire deploy lock via flock (fd 200) — per-environment lock
    if ! touch "$LOCKFILE" 2>/dev/null; then
        log "FATAL: Cannot create lockfile $LOCKFILE"
        exit 1
    fi

    if lock_fd_inherited; then
        log "Restarted with the new deploy.sh; keeping the deploy lock this process already holds."
    else
        exec 200>>"$LOCKFILE"
    fi

    release_event queued
    if ! flock -n 200; then
        # Another deploy is running — signal for redeploy with our PID
        log "Deploy already in progress. Queuing for redeploy after current deploy finishes."
        discord_close 16776960 "⏳ queued behind the deploy in progress…"
        write_queue_entry
        start_queued_prefetch

        # Block until the running deploy releases the lock. A healthy deploy holds it
        # for ~10-15 min; bound the wait so a wedged holder fails this release loudly
        # (the exit trap reports it) instead of leaving it "queued" forever. A request that
        # gives up removes only its own temp file: the queue file may name a newer request by now.
        # (The running deploy's bake may end early for this request: bake_newer_release_waiting.)
        if ! flock -w "$LOCK_WAIT_SECONDS" 200; then
            log "FATAL: Failed to acquire deploy lock within ${LOCK_WAIT_SECONDS}s — another deploy is wedged (see 'fuser $LOCKFILE')."
            rm -f "${QUEUE_FILE}.$$"
            stop_queued_prefetch
            exit 1
        fi

        # Check if we're still the most recent queued instance. A newer request replaced this one in the
        # queue file, whether it is still waiting or has run since (it leaves its entry): either way this
        # one is superseded.
        queued_pid=""
        if [ ! -e "$QUEUE_FILE" ]; then
            # Nothing in this version removes it, so something else did (a hand clean-up of /tmp, or a holder
            # still running an older deploy.sh that removed it after its read). Whether a newer request
            # wrote it is unknown: deploying could run an older commit after a newer one, so stop, and say so.
            stop_queued_prefetch
            log "FATAL: the deploy queue file $QUEUE_FILE vanished while this request waited; not deploying. If it is the newest commit, deploy it again."
            discord_close 16711680 "⚠️ queue file vanished while queued; not deployed — re-run if this is the newest commit"
            exit 1
        fi
        read -r queued_pid 2>/dev/null < "$QUEUE_FILE" || true
        if [ "$queued_pid" != "$$" ]; then
            stop_queued_prefetch
            release_event superseded
            log "Superseded by a newer deploy request. Exiting."
            discord_close 9807270 "⏹️ superseded by a newer commit while queued; not deployed"
            exit 0
        fi

        # We're the latest: proceed, leaving the entry in place (see write_queue_entry). A prefetch still running
        # is left to finish: the pull stage's `docker pull` of the same digest waits on the layer downloads already
        # in flight in the daemon instead of starting them over.
        log "=== Queued deploy now executing ==="
    fi

    release_event lock-acquired
    refuse_stale_rollback
    log "=== Deploy triggered ($ENVIRONMENT, branch=$BRANCH, release=$DEPLOY_RELEASE_ID) ==="
    DEPLOY_START_TIME=$(date +%s)
}

capture_deploy_log() {
    # Capture all deploy output to log file.
    # IMPORTANT: close fd 200 (flock) inside the process substitution so the tee
    # subprocess does not inherit the deploy lock. Without this, the tee (which
    # outlives a self-restart and the deploy itself) would hold the flock after
    # the deploy exits, and the next request would wait for it.
    # Guard: only set up tee once — skip on self-restart to avoid doubled output.
    if [ -z "${DEPLOY_SELF_RESTARTED:-}" ]; then
        exec > >(exec 200>&-; tee -a "$DEPLOY_LOG") 2>&1
    fi
}

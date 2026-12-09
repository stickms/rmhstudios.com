#!/usr/bin/env bash
#
# The bake's rollback policy, as functions hotswap-web.sh sources (and
# deploy/__tests__/bake-policy.test.ts exercises): given what one probe round saw,
# should the new web container be rolled back?
#
# What it guards against is rolling back a HEALTHY release because the host was
# slow, not because the release was broken. A fresh container is cold (empty caches,
# cold DB pool, JIT), the host is busy starting the other services, and the bake
# probes the DB-backed routes (/sitemap.xml, /blog/rss.xml) that are slowest to warm.
# So:
#   - a startup GRACE window: failed rounds in the first BAKE_GRACE_SECONDS are
#     logged but not counted (the smoke gate already proved the release once);
#   - two kinds of failure. smoke-test.sh exits 1 for a BROKEN response (a 4xx/500,
#     or a 200 without the page) and 2 for a SLOW or UNREACHABLE one (a timeout, no
#     connection, a 502/503/504). Broken rolls back after BAKE_FAIL_THRESHOLD in a row;
#     slow needs BAKE_SOFT_FAIL_THRESHOLD in a row, because a timeout is evidence about the
#     host as often as the release;
#   - restarts: up to BAKE_RESTARTS_TOLERATED restarts are tolerated if the container
#     is running again (one OOM kill is not a bad release, a crash loop is), and a
#     container seen down once is retried a round before it counts. A restart also
#     LENGTHENS the bake (bake_policy_restart_watch): the bake then runs until
#     BAKE_RESTART_WATCH_SECONDS after the round that saw it, so a crash loop slower than
#     the 2-minute bake still shows its second restart before the old container is removed;
#   - the KIND of evidence (BAKE_REASON_KIND): `soft` when only slow or unreachable rounds
#     called the rollback, which a shared dependency (Redis, the DB) explains as well as the
#     release. hotswap-web.sh then flips back only to an old container whose own /api/ready
#     answers, so an outage both releases share leaves the new one live and pages a human.
#
# It also decides when the bake may END EARLY, as a pass (bake_policy_preempt). deploy.sh
# holds the deploy flock through the whole bake, so a release pushed meanwhile waits up to
# BAKE_SECONDS (120 s) for a container that has already proved itself. Once a newer release
# is waiting and this one has been watched past its startup grace plus two probe intervals
# with no counted failure at all, the rest of the bake buys little: the newer release
# replaces it minutes later, and that release runs its own smoke gate and bake. Only a waiter
# that is sure to replace this release counts (bake_newer_release_waiting): a push of a commit
# that descends from the one this deploy shipped. Not a rollback, not a late push for an older
# commit, not a duplicate of this one, not a branch-tip run, and not one whose lock wait would
# run out before this deploy is likely to finish. The waiter can still fail before it moves
# traffic (a fetch, pull or migration error), time out on the lock all the same (this deploy's
# post-bake steps ran longer than BAKE_PREEMPT_WAITER_MIN_LOCK_SECONDS), or a request that arrives
# after the cut replaces it in the queue file and runs instead; then nothing may replace this
# release, and only the post-deploy guard watches it for the rest of what would have been its bake.
#
# The counters are globals and the reason comes back in BAKE_REASON, so call these directly (not inside
# `$(...)`, whose subshell would throw the counters away).

# Sized for the 2-minute bake (hotswap-web.sh BAKE_SECONDS, 120; it was 300 with a 90 s grace and 9 slow rounds).
# The smoke gate has already proved the release once (with up to four minutes to warm up) before the bake starts,
# so a 30 s grace is enough, and it leaves about five counted rounds at the 20 s interval: three broken ones in a row
# roll back, as do four failed ones of any kind (slow or unreachable), about 80 s. Probes that time out make rounds
# longer, so a release that is only slow may finish the bake without four counted rounds; the post-deploy guard
# (deploy/post-deploy-guard.sh) watches latency and errors for 15 minutes after the deploy.
BAKE_GRACE_SECONDS="${BAKE_GRACE_SECONDS:-30}"
BAKE_FAIL_THRESHOLD="${BAKE_FAIL_THRESHOLD:-3}"
BAKE_SOFT_FAIL_THRESHOLD="${BAKE_SOFT_FAIL_THRESHOLD:-4}"
BAKE_RESTARTS_TOLERATED="${BAKE_RESTARTS_TOLERATED:-1}"
# How long the bake keeps watching after a round first sees a restart: the old 5-minute bake's window, so a crash loop
# whose restarts are up to about five minutes apart still shows its second one. A release that never restarts pays nothing.
BAKE_RESTART_WATCH_SECONDS="${BAKE_RESTART_WATCH_SECONDS:-300}"
# BAKE_PREEMPT=0 always runs the full bake. BAKE_PREEMPT_MIN_SECONDS is the least bake a
# release gets before a waiting one may cut it short: the grace window plus two probe
# intervals (30 + 2 x 20 = 70 s at the defaults), so at least two counted rounds have run.
BAKE_PREEMPT="${BAKE_PREEMPT:-1}"
BAKE_PREEMPT_MIN_SECONDS="${BAKE_PREEMPT_MIN_SECONDS:-$(( BAKE_GRACE_SECONDS + 2 * ${BAKE_INTERVAL:-20} ))}"
# The least lock-wait budget a waiting request must have left for it to cut the bake short. A waiter
# gives up on the lock DEPLOY_LOCK_WAIT_SECONDS (2700 s) after it arrived. deploy.sh runs its health
# checks (up to five minutes, plus a 90 s second look) beside the bake, but they can outlast it, and
# its clean-up, success notifications and prunes run before it releases the lock (DEPLOY_ASYNC_BAKE=0
# puts all of it after the bake); a waiter that would time out before this deploy releases the lock
# never ships.
BAKE_PREEMPT_WAITER_MIN_LOCK_SECONDS="${BAKE_PREEMPT_WAITER_MIN_LOCK_SECONDS:-900}"

bake_policy_init() {
    BAKE_REASON=""
    # hard: broken responses or the container's own state; soft: only slow or unreachable rounds.
    BAKE_REASON_KIND=""
    BAKE_RESTART_WATCHING=0
    BAKE_WATCH_END=""
    BAKE_HARD_STREAK=0
    BAKE_ANY_STREAK=0
    # Broken rounds inside the current BAKE_ANY_STREAK.
    BAKE_STREAK_BROKEN=0
    BAKE_DOWN_STREAK=0
    BAKE_RESTARTS_SEEN=0
    # Every failed round after the grace window, never reset by an OK one. The streaks above
    # decide a rollback; this one only stops a short bake (bake_policy_preempt).
    BAKE_COUNTED_FAILS=0
}

# bake_policy_probe <smoke exit code: 0 ok | 1 broken | 2 slow/unreachable> <seconds since the bake began>
# Returns 1 and sets BAKE_REASON when the release should be rolled back.
bake_policy_probe() {
    local rc=$1 elapsed=$2
    if [ "$rc" -eq 0 ]; then
        BAKE_HARD_STREAK=0
        BAKE_ANY_STREAK=0
        BAKE_STREAK_BROKEN=0
        return 0
    fi
    # The grace window neither counts a failure nor forgives the ones before it (there are none yet).
    [ "$elapsed" -ge "$BAKE_GRACE_SECONDS" ] || return 0
    BAKE_COUNTED_FAILS=$((BAKE_COUNTED_FAILS + 1))
    BAKE_ANY_STREAK=$((BAKE_ANY_STREAK + 1))
    if [ "$rc" -eq 1 ]; then
        BAKE_HARD_STREAK=$((BAKE_HARD_STREAK + 1))
        BAKE_STREAK_BROKEN=$((BAKE_STREAK_BROKEN + 1))
    else
        BAKE_HARD_STREAK=0
    fi
    if [ "$BAKE_HARD_STREAK" -ge "$BAKE_FAIL_THRESHOLD" ]; then
        BAKE_REASON="${BAKE_HARD_STREAK} consecutive broken responses during the bake"
        BAKE_REASON_KIND=hard
        return 1
    fi
    if [ "$BAKE_ANY_STREAK" -ge "$BAKE_SOFT_FAIL_THRESHOLD" ]; then
        BAKE_REASON="${BAKE_ANY_STREAK} consecutive failed rounds (slow or unreachable) during the bake"
        # Soft only if no round in the streak was broken: a mixed streak has evidence against the release itself.
        if [ "$BAKE_STREAK_BROKEN" -gt 0 ]; then BAKE_REASON_KIND=hard; else BAKE_REASON_KIND=soft; fi
        return 1
    fi
    return 0
}

# bake_policy_container <running: true|false> <restarts now> <restarts at the start of the bake>
# Returns 1 and sets BAKE_REASON when the container's own state says roll back.
bake_policy_container() {
    local running=$1 restarts=$2 restarts0=$3
    if [ "$running" != "true" ]; then
        BAKE_DOWN_STREAK=$((BAKE_DOWN_STREAK + 1))
        if [ "$BAKE_DOWN_STREAK" -ge 2 ]; then
            BAKE_REASON="the new container was down in ${BAKE_DOWN_STREAK} consecutive rounds (running=${running})"
            BAKE_REASON_KIND=hard
            return 1
        fi
        return 0
    fi
    BAKE_DOWN_STREAK=0
    if [[ "$restarts" =~ ^[0-9]+$ && "$restarts0" =~ ^[0-9]+$ ]] && [ "$restarts" -gt "$restarts0" ]; then
        BAKE_RESTARTS_SEEN=$((restarts - restarts0))
    fi
    if [[ "$restarts" =~ ^[0-9]+$ && "$restarts0" =~ ^[0-9]+$ ]] && [ $((restarts - restarts0)) -gt "$BAKE_RESTARTS_TOLERATED" ]; then
        BAKE_REASON="the new container restarted $((restarts - restarts0))x during the bake (restarts ${restarts0}→${restarts}, ${BAKE_RESTARTS_TOLERATED} tolerated)"
        BAKE_REASON_KIND=hard
        return 1
    fi
    return 0
}

# bake_policy_restart_watch <the bake's end, epoch s> <now, epoch s>
# Returns 0 and sets BAKE_WATCH_END (a later end for the bake) the first time it is called after
# bake_policy_container saw a restart, when now + BAKE_RESTART_WATCH_SECONDS is past the current end. Otherwise
# returns 1 and the end stays as it is. A second restart is a rollback, so one extension is all there is.
bake_policy_restart_watch() {
    local end=$1 now=$2
    [ "${BAKE_RESTARTS_SEEN:-0}" -gt 0 ] || return 1
    [ "${BAKE_RESTART_WATCHING:-0}" = 0 ] || return 1
    BAKE_RESTART_WATCHING=1
    [ $((now + BAKE_RESTART_WATCH_SECONDS)) -gt "$end" ] || return 1
    BAKE_WATCH_END=$((now + BAKE_RESTART_WATCH_SECONDS))
    return 0
}

# bake_policy_preempt <newer release waiting: 1|0> <seconds since the bake began> <smoke exit code of the last round>
# Returns 0 (end the bake now, as a PASS) and sets BAKE_REASON when all of these hold:
#   - BAKE_PREEMPT is not 0;
#   - a newer release is waiting for the deploy lock (bake_newer_release_waiting);
#   - the bake has run at least BAKE_PREEMPT_MIN_SECONDS;
#   - the last probe round was OK, and there has been no counted failure after the grace
#     window: not one failed round past BAKE_GRACE_SECONDS, even one an OK round followed
#     (a bake that failed at 100 s and 120 s and passed at 140 s has not proved itself), no
#     failure streak open, the container not seen down now, and no restart at all during the
#     bake (one restart is tolerated for a full bake, never for a short one).
# Otherwise returns 1 and the bake goes on. Pure: it reads the counters bake_policy_probe and
# bake_policy_container keep, and changes none of them.
bake_policy_preempt() {
    local waiting=$1 elapsed=$2 rc=$3
    [ "$BAKE_PREEMPT" != 0 ] || return 1
    [ "$waiting" = 1 ] || return 1
    [ "$elapsed" -ge "$BAKE_PREEMPT_MIN_SECONDS" ] || return 1
    [ "$rc" -eq 0 ] || return 1
    [ "${BAKE_COUNTED_FAILS:-0}" -eq 0 ] || return 1
    [ "${BAKE_ANY_STREAK:-0}" -eq 0 ] && [ "${BAKE_HARD_STREAK:-0}" -eq 0 ] && [ "${BAKE_DOWN_STREAK:-0}" -eq 0 ] || return 1
    [ "${BAKE_RESTARTS_SEEN:-0}" -eq 0 ] || return 1
    BAKE_REASON="a newer release is waiting"
    return 0
}

# bake_newer_release_waiting <deploy.sh's queue file> <this deploy's PID> <commit this deploy shipped> [repo dir]
# Returns 0 when the release waiting for the deploy lock is sure to replace this one, so the bake may
# be cut short. The lock holder decides, because it holds the lock and knows its own commit. A deploy
# that finds the lock held writes the queue file and blocks on the lock (deploy.sh), and the newest one
# to arrive replaces it; once it holds the lock, a request the queue file does not name exits
# superseded, so the request named there is the one that runs next. Lines: 1 its PID, 2 its
# DEPLOY_TARGET_SHA (empty for a branch-tip run), 3 its kind (push or rollback), 4 the epoch second its
# lock wait runs out (deploy.sh's `flock -w`). All of these must hold:
#   - line 1 is a LIVE deploy.sh other than this deploy (a PID that is gone, or reused by some other
#     program, checked through /proc where there is one, does not count);
#   - line 3 is `push`: a rollback ships only if the release it names is still live, and that
#     depends on how this deploy ends;
#   - line 2 is a full 40-hex SHA, and this deploy's commit is a strict ancestor of it. A late push
#     for an older commit, a duplicate for this one, an unrelated commit and a branch-tip run never
#     count: deploy.sh may skip them once it holds the lock, or ship something this release did not
#     contain;
#   - line 4 is at least BAKE_PREEMPT_WAITER_MIN_LOCK_SECONDS from now: a waiter that would give up on
#     the lock before this deploy finishes its health checks never ships. Checked on every call.
# A waiting commit that is not in the clone is fetched once (`timeout 20 git fetch origin <sha>`: this
# deploy holds the lock, and a fetch touches no worktree). The verdict of that check is kept per waiting
# PID and SHA (BAKE_WAITER_KEY, BAKE_WAITER_VERDICT), so each waiter costs at most one fetch; liveness
# is checked on every call. Any failure means "not waiting": the bake runs in full. BAKE_WAITER_NOTE
# says why a live waiter does not count (empty when none waits). Empty arguments mean "not waiting":
# a hand-run hotswap has no queue. Call it directly, not in `$(...)`, or the cache is thrown away.
# shellcheck disable=SC2034  # BAKE_WAITER_NOTE is read by hotswap-web.sh
bake_newer_release_waiting() {
    local queue=$1 self=$2 holder=${3:-} repo=${4:-.} pid="" sha="" kind="" deadline="" cmd key left
    BAKE_WAITER_NOTE=""
    [ -n "$queue" ] && [ -r "$queue" ] || return 1
    { IFS= read -r pid; IFS= read -r sha; IFS= read -r kind; IFS= read -r deadline; } < "$queue" 2>/dev/null || true
    [[ "$pid" =~ ^[0-9]+$ ]] || return 1
    [ "$pid" != "$self" ] || return 1
    kill -0 "$pid" 2>/dev/null || return 1
    if [ -r "/proc/$pid/cmdline" ]; then
        # Matched in the shell: `tr | grep -q` trips pipefail (hotswap-web.sh sets it) when grep exits early.
        cmd=$(tr '\0' ' ' < "/proc/$pid/cmdline" 2>/dev/null) || return 1
        [[ "$cmd" == *deploy.sh* ]] || return 1
    fi
    if [ "$kind" != push ]; then
        BAKE_WAITER_NOTE="the waiting request is a ${kind:-request of unknown kind}, not a push"
        return 1
    fi
    if ! [[ "$sha" =~ ^[0-9a-f]{40}$ ]]; then
        BAKE_WAITER_NOTE="the waiting request names no commit${sha:+ (${sha})}: a branch-tip run"
        return 1
    fi
    if ! [[ "$holder" =~ ^[0-9a-f]{40}$ ]]; then
        BAKE_WAITER_NOTE="this deploy's commit is unknown"
        return 1
    fi
    if [ "$sha" = "$holder" ]; then
        BAKE_WAITER_NOTE="the waiting request is for this same commit"
        return 1
    fi
    if ! [[ "$deadline" =~ ^[0-9]{1,12}$ ]]; then
        BAKE_WAITER_NOTE="the waiting request's lock deadline is unknown"
        return 1
    fi
    left=$(( deadline - $(date +%s) ))
    if [ "$left" -lt "$BAKE_PREEMPT_WAITER_MIN_LOCK_SECONDS" ]; then
        # No seconds count in the note: hotswap-web.sh logs it again only when it changes.
        BAKE_WAITER_NOTE="the waiting request gives up on the lock in less than the ${BAKE_PREEMPT_WAITER_MIN_LOCK_SECONDS}s this deploy may still need"
        return 1
    fi
    key="${pid}:${sha}"
    if [ "$key" != "${BAKE_WAITER_KEY:-}" ]; then
        BAKE_WAITER_KEY=$key
        BAKE_WAITER_VERDICT=0
        if bake_commit_descends "$holder" "$sha" "$repo"; then BAKE_WAITER_VERDICT=1; fi
    fi
    if [ "${BAKE_WAITER_VERDICT:-0}" != 1 ]; then
        BAKE_WAITER_NOTE="the waiting ${sha:0:12} does not descend from this deploy's ${holder:0:12} (or could not be fetched)"
        return 1
    fi
    return 0
}

# bake_commit_descends <ancestor> <descendant> <repo dir>: true when <ancestor> is a strict ancestor of
# <descendant>, both full SHAs. Fetches <descendant> once if the clone lacks it; any failure is false.
bake_commit_descends() {
    local older=$1 newer=$2 repo=$3 git="${GIT_BIN:-git}"
    if ! "$git" -C "$repo" cat-file -e "${newer}^{commit}" 2>/dev/null; then
        GIT_TERMINAL_PROMPT=0 timeout 20 "$git" -C "$repo" fetch --quiet origin "$newer" > /dev/null 2>&1 || return 1
        "$git" -C "$repo" cat-file -e "${newer}^{commit}" 2>/dev/null || return 1
    fi
    [ "$older" != "$newer" ] || return 1
    "$git" -C "$repo" merge-base --is-ancestor "$older" "$newer" > /dev/null 2>&1
}

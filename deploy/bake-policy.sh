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
#     slow needs BAKE_SOFT_FAIL_THRESHOLD in a row, about three minutes at the default
#     20 s interval, because a timeout is evidence about the host as often as the release;
#   - restarts: up to BAKE_RESTARTS_TOLERATED restarts are tolerated if the container
#     is running again (one OOM kill is not a bad release, a crash loop is), and a
#     container seen down once is retried a round before it counts.
#
# It also decides when the bake may END EARLY, as a pass (bake_policy_preempt). deploy.sh
# holds the deploy flock through the whole bake, so a release pushed meanwhile waits up to
# BAKE_SECONDS (300 s) for a container that has already proved itself. Once a newer release
# is waiting and this one has been watched past its startup grace plus two probe intervals
# with no counted failure at all, the rest of the bake buys little: the newer release
# replaces it minutes later, and that release runs its own smoke gate and bake. deploy.sh
# queues only a request that ships whatever this release does next (queue_decision): not a
# rollback, and not a commit this release or the live one already contains. The waiter can
# still fail before it moves traffic (a fetch, pull or migration error); then nothing replaces
# this release, and only the post-deploy guard watches it for the rest of what would have been its bake.
#
# The counters are globals and the reason comes back in BAKE_REASON, so call these directly (not inside
# `$(...)`, whose subshell would throw the counters away).

BAKE_GRACE_SECONDS="${BAKE_GRACE_SECONDS:-90}"
BAKE_FAIL_THRESHOLD="${BAKE_FAIL_THRESHOLD:-3}"
BAKE_SOFT_FAIL_THRESHOLD="${BAKE_SOFT_FAIL_THRESHOLD:-9}"
BAKE_RESTARTS_TOLERATED="${BAKE_RESTARTS_TOLERATED:-1}"
# BAKE_PREEMPT=0 always runs the full bake. BAKE_PREEMPT_MIN_SECONDS is the least bake a
# release gets before a waiting one may cut it short: the grace window plus two probe
# intervals (90 + 2 x 20 = 130 s at the defaults), so at least two counted rounds have run.
BAKE_PREEMPT="${BAKE_PREEMPT:-1}"
BAKE_PREEMPT_MIN_SECONDS="${BAKE_PREEMPT_MIN_SECONDS:-$(( BAKE_GRACE_SECONDS + 2 * ${BAKE_INTERVAL:-20} ))}"

bake_policy_init() {
    BAKE_REASON=""
    BAKE_HARD_STREAK=0
    BAKE_ANY_STREAK=0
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
        return 0
    fi
    # The grace window neither counts a failure nor forgives the ones before it (there are none yet).
    [ "$elapsed" -ge "$BAKE_GRACE_SECONDS" ] || return 0
    BAKE_COUNTED_FAILS=$((BAKE_COUNTED_FAILS + 1))
    BAKE_ANY_STREAK=$((BAKE_ANY_STREAK + 1))
    if [ "$rc" -eq 1 ]; then BAKE_HARD_STREAK=$((BAKE_HARD_STREAK + 1)); else BAKE_HARD_STREAK=0; fi
    if [ "$BAKE_HARD_STREAK" -ge "$BAKE_FAIL_THRESHOLD" ]; then
        BAKE_REASON="${BAKE_HARD_STREAK} consecutive broken responses during the bake"
        return 1
    fi
    if [ "$BAKE_ANY_STREAK" -ge "$BAKE_SOFT_FAIL_THRESHOLD" ]; then
        BAKE_REASON="${BAKE_ANY_STREAK} consecutive failed rounds (slow or unreachable) during the bake"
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
        return 1
    fi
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

# bake_newer_release_waiting <deploy.sh's queue file> <this deploy's PID>
# Returns 0 when the queue file names a LIVE deploy.sh process other than this deploy. A
# deploy that finds the lock held, and is going to ship, writes its PID there (first line)
# and blocks on the lock (deploy.sh), and the newest one to arrive replaces it, so a live PID
# there is the release that runs next. A PID that is gone (it timed out, or died) or reused by some other program (checked
# through /proc where there is one) does not count. Empty arguments mean "not waiting":
# a hand-run hotswap has no queue.
bake_newer_release_waiting() {
    local queue=$1 self=$2 pid cmd
    [ -n "$queue" ] && [ -r "$queue" ] || return 1
    read -r pid < "$queue" 2>/dev/null || return 1
    [[ "$pid" =~ ^[0-9]+$ ]] || return 1
    [ "$pid" != "$self" ] || return 1
    kill -0 "$pid" 2>/dev/null || return 1
    if [ -r "/proc/$pid/cmdline" ]; then
        # Matched in the shell: `tr | grep -q` trips pipefail (hotswap-web.sh sets it) when grep exits early.
        cmd=$(tr '\0' ' ' < "/proc/$pid/cmdline" 2>/dev/null) || return 1
        [[ "$cmd" == *deploy.sh* ]] || return 1
    fi
    return 0
}

#!/usr/bin/env bash
#
# Zero-downtime (blue-green) hotswap for the `web` container.
#
# WHY THIS EXISTS
# ───────────────
# The standard deploy (`deploy.sh`) builds the new image with no downtime — the
# OLD web container keeps serving the whole time `dc build web` runs. The brief
# outage users see happens LATER, at `dc up -d`, because Docker Compose recreates
# the web container in place: it STOPS the old one, then STARTS the new one, and
# there is a multi-second gap where nothing answers on the web port.
#
# This script removes that gap. It runs the new image as a SECOND container on a
# spare port, waits until it is actually healthy, then flips Apache to the new
# port with a graceful reload (in-flight requests finish on the old container).
# Only after the flip succeeds is the old container stopped. If the new container
# never gets healthy, traffic is never moved and the old one keeps serving.
#
# ADOPTING IT
# ───────────
# 1. Apache must reference the upstream port via the variable wired up in
#    deploy/apache/rmhstudios.conf (ProxyPass http://localhost:${WEB_UPSTREAM_PORT}/).
# 2. In deploy.sh, stop letting compose manage `web`: after building, scale web
#    out of the compose `up` (e.g. `dc up -d --no-build --scale web=0 ...`) and
#    call this script instead:  deploy/hotswap-web.sh
# 3. The web container must NOT publish a fixed host port in compose anymore —
#    this script publishes the blue/green ports itself.
#
# Idempotent and safe to re-run.
set -euo pipefail

# ── Config (override via env) ───────────────────────────────────────────────
PROJECT_NAME="${PROJECT_NAME:-rmhstudios-prod}"
ENV_FILE="${ENV_FILE:-.env.production}"
IMAGE_NAME="${IMAGE_NAME:-${PROJECT_NAME}-app}"
IMAGE_TAG="${IMAGE_TAG:-latest}"
BLUE_PORT="${BLUE_PORT:-7005}"
GREEN_PORT="${GREEN_PORT:-7015}"
DOCKER_BIN="${DOCKER_BIN:-$(command -v docker || echo /usr/bin/docker)}"
# The active-port include lives under the deploy user's home (which is in the
# webhook unit's ReadWritePaths), NOT under /etc — the webhook is sandboxed with
# ProtectSystem=strict + NoNewPrivileges, so it can neither write /etc nor sudo.
# Apache includes this path; a root-owned systemd path-unit watches it and runs
# `apachectl graceful` on change (see deploy/apache/README). The deploy only
# writes the file — no privilege needed.
ACTIVE_CONF="${ACTIVE_CONF:-/home/rmhstudios/rmhstudios-web-active.conf}"
NETWORK="${NETWORK:-${PROJECT_NAME}_default}"
# How long the NEW container gets to start and answer before the deploy gives up on it. Giving up
# here is the safe outcome (no traffic moved, the old container keeps serving), but a healthy
# release that merely starts slowly on a busy host should not be failed by it; a healthy one
# answers on the first probes, so a generous budget costs nothing.
HEALTH_TIMEOUT="${HEALTH_TIMEOUT:-120}"
DRAIN_SECONDS="${DRAIN_SECONDS:-8}"
# After the flip we PROVE Apache is actually routing to the new port (by stopping
# the old container and probing Apache itself) before deleting the old one. This
# bounds how long we wait for that proof before rolling back.
FLIP_VERIFY_TIMEOUT="${FLIP_VERIFY_TIMEOUT:-15}"
# Host header used when probing Apache (:80) so the request hits this vhost
# (ProxyPreserveHost is on). Override for other origins.
ORIGIN_HOST="${ORIGIN_HOST:-rmhstudios.com}"
# Post-deploy BAKE: after the flip, the old container is kept STOPPED (not
# deleted) for BAKE_SECONDS while deploy/smoke-test.sh probes the real user path
# every BAKE_INTERVAL seconds. BAKE_FAIL_THRESHOLD consecutive failed rounds (or
# the new container dying/restarting) rolls traffic back to the old container.
# Consecutive, not cumulative, so one slow probe can't trigger a rollback. What counts as a
# failure, how long a slow host is given and how restarts are treated is decided in
# deploy/bake-policy.sh (BAKE_GRACE_SECONDS, BAKE_FAIL_THRESHOLD, BAKE_SOFT_FAIL_THRESHOLD,
# BAKE_RESTARTS_TOLERATED). BAKE_SECONDS=0 disables the bake (the one-shot smoke gate right
# after the flip still runs).
BAKE_SECONDS="${BAKE_SECONDS:-120}"
BAKE_INTERVAL="${BAKE_INTERVAL:-20}"
# A newer release waiting for the deploy lock may cut the bake short (bake_policy_preempt in
# deploy/bake-policy.sh; BAKE_PREEMPT=0 turns it off), if no probe round after the startup
# grace has failed. deploy.sh passes its queue file, its own PID and the commit it shipped
# (DEPLOY_HOLDER_SHA); without them (a hand run) nothing is ever waiting and the bake runs in full.
# Only a push of a commit that descends from DEPLOY_HOLDER_SHA counts as waiting
# (bake_newer_release_waiting), never a rollback, a late or duplicate push, a branch-tip run or a
# waiter with under BAKE_PREEMPT_WAITER_MIN_LOCK_SECONDS (900 s) of its lock wait left. That waiter is
# the one that runs next, but it can still fail before it moves traffic (a fetch, pull or migration
# error, or its lock wait running out after all if this deploy's health checks run long); then only
# the post-deploy guard covers the shortened bake.
DEPLOY_QUEUE_FILE="${DEPLOY_QUEUE_FILE:-}"
DEPLOY_PID="${DEPLOY_PID:-}"
DEPLOY_HOLDER_SHA="${DEPLOY_HOLDER_SHA:-}"
# Exit codes deploy.sh tells apart: 1 = failed before traffic moved (old still
# live), 3 = shipped, failed the smoke gate/bake, rolled back to the old
# container, 4 = failed the bake AND the old container could not be brought back
# (new one left serving — needs a human).
EXIT_ROLLED_BACK=3
EXIT_ROLLBACK_FAILED=4

log() { echo "[hotswap] $*"; }
die() { echo "[hotswap] ERROR: $*" >&2; exit 1; }

# Probe Apache itself on :80 with the real vhost Host header. Succeeds only if
# the proxy reaches a LIVE upstream — our proof that the port flip actually
# landed (the reload happened AND points at a running container).
apache_serving() { curl -fsS -o /dev/null --max-time 5 -H "Host: ${ORIGIN_HOST}" http://127.0.0.1/ 2>/dev/null; }
verify_apache_flip() {
    local _i
    for _i in $(seq 1 "$FLIP_VERIFY_TIMEOUT"); do
        apache_serving && return 0
        sleep 1
    done
    return 1
}

# Run from the repo root so `docker compose` resolves docker-compose.yml (and its
# relative paths) the same way deploy.sh does. deploy.sh already cds here; this
# also makes manual standalone runs work from anywhere.
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "${REPO_DIR:-$(dirname "$SCRIPT_DIR")}" || die "cannot cd to repo root"

# How Apache gets reloaded after we rewrite the port file. Reloading needs root,
# which the sandboxed webhook can't get. We pick the best available method:
#   root     — we ARE root: run apachectl directly.
#   sudo     — `sudo -n` works (passwordless apachectl): use it.
#   external — neither: just write the file and let the root-owned systemd
#              path-unit (rmhstudios-apache-reload.path) detect the change and
#              reload. This is the expected mode under the webhook sandbox.
# HOTSWAP_RELOADER forces one (a test seam: on a CI runner `sudo -n` works, and sudo's
# secure_path would reach the real apachectl, not a stub).
if [ -n "${HOTSWAP_RELOADER:-}" ]; then
    RELOADER="$HOTSWAP_RELOADER"
    [ "$RELOADER" != sudo ] || SUDO="sudo -n"
elif [ "$(id -u)" -eq 0 ]; then
    RELOADER="root"
elif sudo -n true 2>/dev/null; then
    RELOADER="sudo"; SUDO="sudo -n"
else
    RELOADER="external"
fi
SUDO="${SUDO:-}"

# Write the active-port include. With ACTIVE_CONF under the deploy user's home
# (writable), the direct write succeeds; the sudo-tee fallback only matters for
# a root-owned path. Errors are captured + logged so failures stay diagnosable.
write_active_conf() {
    local port="$1" err
    err=$(printf 'Define WEB_UPSTREAM_PORT %s\n' "$port" 2>&1 > "$ACTIVE_CONF") && return 0
    log "  direct write to $ACTIVE_CONF failed: ${err:-permission denied}; trying sudo tee..."
    err=$(printf 'Define WEB_UPSTREAM_PORT %s\n' "$port" | $SUDO tee "$ACTIVE_CONF" 2>&1 >/dev/null) && return 0
    log "  sudo tee to $ACTIVE_CONF failed: ${err:-unknown error}"
    return 1
}

# Dump the permission/sandbox state behind an Apache-step failure so the deploy
# log explains *why* (read-only mount, wrong owner, sudo blocked) without a
# second round-trip. Best-effort; never fails the deploy itself.
diagnose_apache_perms() {
    log "  --- Apache permission diagnostics ---"
    log "    user:           $(id -un 2>/dev/null) (uid=$(id -u 2>/dev/null))"
    log "    active conf:     $ACTIVE_CONF"
    log "    conf exists:     $([ -e "$ACTIVE_CONF" ] && echo yes || echo no)"
    log "    conf writable:   $([ -w "$ACTIVE_CONF" ] && echo yes || echo no)"
    log "    conf details:    $(ls -ld "$ACTIVE_CONF" 2>&1 | head -1)"
    log "    dir writable:    $([ -w "$(dirname "$ACTIVE_CONF")" ] && echo yes || echo no) ($(dirname "$ACTIVE_CONF"))"
    if [ -n "$SUDO" ]; then
        if $SUDO true 2>/dev/null; then
            log "    sudo -n:         OK"
            log "    sudo apachectl:  $($SUDO -l /usr/sbin/apachectl 2>&1 | tail -1)"
        else
            log "    sudo -n:         BLOCKED ($($SUDO true 2>&1 | head -1))"
            log "      → webhook is likely sandboxed (NoNewPrivileges) or lacks a sudoers grant."
        fi
    else
        log "    sudo:            not needed (running as root)"
    fi
    # Surface read-only-mount / ProtectSystem situations explicitly.
    if [ -e "$ACTIVE_CONF" ] && ! [ -w "$ACTIVE_CONF" ]; then
        log "      → $ACTIVE_CONF not writable: chown it to $(id -un), or the mount is read-only"
        log "        (systemd ProtectSystem) — add ReadWritePaths=$(dirname "$ACTIVE_CONF")."
    fi
    log "  -------------------------------------"
}

# ── Determine which color is currently live (from the Apache include) ────────
current_port="$BLUE_PORT"
if [ -f "$ACTIVE_CONF" ]; then
    p=$(grep -oE 'WEB_UPSTREAM_PORT[[:space:]]+[0-9]+' "$ACTIVE_CONF" | grep -oE '[0-9]+' || true)
    [ -n "$p" ] && current_port="$p"
fi

if [ "$current_port" = "$BLUE_PORT" ]; then
    target_port="$GREEN_PORT"; target_color="green"; old_color="blue"
else
    target_port="$BLUE_PORT"; target_color="blue"; old_color="green"
fi

new_container="${PROJECT_NAME}-web-${target_color}"
old_container="${PROJECT_NAME}-web-${old_color}"
image="${IMAGE_NAME}:${IMAGE_TAG}"

log "Live port: ${current_port}. Bringing up ${target_color} on ${target_port} from ${image}."

# ── Fast path: skip the swap if the live container already runs this image ───
# The slim web image is invariant to go-services-only changes (status, assets), so
# those deploys produce a byte-for-byte identical image (same content-addressed
# ID). Spinning up a second container, waiting for health, and reloading Apache
# would all be pure overhead with nothing new to serve. We skip ONLY when the
# currently-live container is actually RUNNING the exact target image — if web is
# down, missing, or on a different image, we fall through to the normal swap.
if "$DOCKER_BIN" inspect "$old_container" >/dev/null 2>&1; then
    live_running=$("$DOCKER_BIN" inspect -f '{{.State.Running}}' "$old_container" 2>/dev/null || echo false)
    live_img=$("$DOCKER_BIN" inspect -f '{{.Image}}' "$old_container" 2>/dev/null || echo "")
    new_img=$("$DOCKER_BIN" image inspect -f '{{.Id}}' "$image" 2>/dev/null || echo "")
    if [ "$live_running" = "true" ] && [ -n "$new_img" ] && [ "$live_img" = "$new_img" ]; then
        log "Live ${old_color} container already runs ${image} — web unchanged, skipping hotswap."
        echo '::deploy-event::traffic-moved'
        exit 0
    fi
fi

# ── Start the new (target) container ────────────────────────────────────────
# Launch via `docker compose run`, NOT a hand-rolled `docker run`, so the new
# web container inherits the EXACT `web` service config from docker-compose.yml:
#   - env_file: Compose's parser strips quotes and handles interpolation;
#     docker's naive --env-file passes values (e.g. a quoted DATABASE_URL)
#     through literally, which is why a raw `docker run` couldn't reach Postgres.
#   - extra_hosts (host.docker.internal → the DB on the host), the db/ volume,
#     and the project network — all applied automatically.
# We override only PORT (the blue/green slot) and publish that port on loopback.
#   --no-deps: web has no compose deps; don't touch other services.
#   compose run forces `restart: no`; we promote it to `unless-stopped` once the
#   container is healthy (below) so it matches the service and survives reboots.
# NOTE: compose run containers carry com.docker.compose.oneoff=True, so a later
# `dc up --scale web=0 --remove-orphans` leaves them alone — exactly what we want
# for blue/green containers living outside the normal compose lifecycle.
"$DOCKER_BIN" rm -f "$new_container" >/dev/null 2>&1 || true
"$DOCKER_BIN" compose -p "$PROJECT_NAME" --env-file "$ENV_FILE" \
    run -d --no-deps \
    --name "$new_container" \
    --label "io.rmh.release-id=${DEPLOY_RELEASE_ID:-manual}" \
    --label "io.rmh.source-sha=${GIT_SHA_FULL:-unknown}" \
    -p "127.0.0.1:${target_port}:${target_port}" \
    -e "PORT=${target_port}" \
    -e "HOSTNAME=0.0.0.0" \
    web >/dev/null || die "failed to start ${new_container}"

# ── Wait until the new container actually serves traffic ────────────────────
log "Waiting up to ${HEALTH_TIMEOUT}s for ${new_container} to become healthy..."
healthy=false
for _ in $(seq 1 "$HEALTH_TIMEOUT"); do
    if curl -fsS -o /dev/null --max-time 3 "http://127.0.0.1:${target_port}/api/ready" \
        && curl -fsS -o /dev/null --max-time 3 "http://127.0.0.1:${target_port}/" \
        && "$DOCKER_BIN" exec "$new_container" node scripts/check-web-workers.mjs; then
        healthy=true; break
    fi
    # Bail early if the container died.
    if [ "$("$DOCKER_BIN" inspect -f '{{.State.Running}}' "$new_container" 2>/dev/null || echo false)" != "true" ]; then
        "$DOCKER_BIN" logs --tail=50 "$new_container" 2>&1 || true
        die "${new_container} exited during startup — keeping ${old_color} live, no traffic moved."
    fi
    sleep 1
done

if [ "$healthy" != true ]; then
    "$DOCKER_BIN" logs --tail=50 "$new_container" 2>&1 || true
    "$DOCKER_BIN" rm -f "$new_container" >/dev/null 2>&1 || true
    die "${new_container} never became healthy — keeping ${old_color} live, no traffic moved."
fi
log "${new_container} is healthy."

# Warm the DB-backed public routes BEFORE traffic moves. The health gate above
# only proves / and /api/ready; the smoke test hits /sitemap.xml and
# /blog/rss.xml only after the flip, so their first (cold-cache, cold-pool)
# requests were real traffic — including the status probes, which time out at
# 4s and page oncall. Best-effort: a slow or failing warm-up never blocks a deploy.
for warm_path in /sitemap.xml /blog/rss.xml; do
    if curl -fsS -o /dev/null --max-time 20 "http://127.0.0.1:${target_port}${warm_path}"; then
        log "  warmed ${warm_path}"
    else
        log "  WARNING: warm-up of ${warm_path} failed or timed out (continuing)"
    fi
done

# Promote the restart policy to match the compose `web` service (compose run
# defaults to `no`). Best-effort — a failure here shouldn't abort the flip.
"$DOCKER_BIN" update --restart unless-stopped "$new_container" >/dev/null 2>&1 || true

# ── Flip Apache to the new port ─────────────────────────────────────────────
log "Flipping Apache (reload mode: ${RELOADER}): writing ${ACTIVE_CONF} → port ${target_port}..."
if ! write_active_conf "$target_port"; then
    diagnose_apache_perms
    "$DOCKER_BIN" rm -f "$new_container" >/dev/null 2>&1 || true
    die "cannot write $ACTIVE_CONF — see diagnostics above."
fi

if [ "$RELOADER" = "external" ]; then
    # Reload is handled out-of-band by the root-owned systemd path-unit watching
    # ACTIVE_CONF. We can't run apachectl from the sandbox, so just give the
    # watcher a moment to fire its graceful reload before we drain the old one.
    log "  reload delegated to systemd path-unit (rmhstudios-apache-reload.path); waiting for it to apply..."
    sleep 3
else
    # We can drive Apache ourselves. configtest first so a bad vhost is visible
    # in the log (and we roll the include back instead of breaking Apache).
    configtest_out=$($SUDO apachectl configtest 2>&1) || {
        log "  apachectl configtest failed:"
        printf '%s\n' "$configtest_out" | while IFS= read -r line; do log "    $line"; done
        diagnose_apache_perms
        write_active_conf "$current_port" || true
        "$DOCKER_BIN" rm -f "$new_container" >/dev/null 2>&1 || true
        die "apachectl configtest failed — reverted, ${old_color} still live."
    }
    # `graceful` finishes in-flight requests on the old worker set, then swaps.
    reload_out=$($SUDO apachectl graceful 2>&1) || reload_out=$($SUDO systemctl reload apache2 2>&1) || {
        log "  apache reload failed:"
        printf '%s\n' "$reload_out" | while IFS= read -r line; do log "    $line"; done
        diagnose_apache_perms
        die "apache reload failed — ${old_color} still live on ${current_port}."
    }
fi
log "Apache now routing to ${target_color} (port ${target_port})."

# ── Drain in-flight requests, verify the flip landed, then retire old ───────
# We can't introspect Apache's running config in the sandboxed reload mode, so
# we PROVE the flip instead of assuming it: STOP (not remove) the old container
# and probe Apache on :80. If the site still serves, Apache is genuinely routed
# to the new port and the old container is safe to delete. If it doesn't, the
# flip never took (path-unit didn't reload, ACTIVE_CONF path doesn't match the
# port Apache includes, reload errored, ...) — so we restart the old container,
# revert the port file, and abort. That turns "503 on every route until a human
# notices" into a bounded blip that self-heals back to the old container.
sleep "$DRAIN_SECONDS"
if "$DOCKER_BIN" inspect "$old_container" >/dev/null 2>&1; then
    log "Verifying flip: stopping ${old_container}, then probing Apache (:80, Host: ${ORIGIN_HOST})..."
    "$DOCKER_BIN" stop "$old_container" >/dev/null 2>&1 || true

    if verify_apache_flip; then
        log "Apache confirmed serving via ${target_color} (port ${target_port}). Keeping ${old_container} stopped as the rollback target."
    else
        log "Apache NOT serving after flip — the reload did not route to port ${target_port}."
        log "  Rolling back: restarting ${old_container} and reverting ${ACTIVE_CONF} → ${current_port}."
        "$DOCKER_BIN" start "$old_container" >/dev/null 2>&1 || true
        write_active_conf "$current_port" || true
        if [ "$RELOADER" = "external" ]; then
            sleep 3
        else
            $SUDO apachectl graceful >/dev/null 2>&1 || $SUDO systemctl reload apache2 >/dev/null 2>&1 || true
        fi
        verify_apache_flip || log "  WARNING: site still not responding after rollback — manual intervention needed."
        "$DOCKER_BIN" rm -f "$new_container" >/dev/null 2>&1 || true
        die "flip failed verification — rolled back to ${old_color} (port ${current_port}). Check that the systemd path-unit (rmhstudios-apache-reload.path) reloads Apache, and that Apache's WEB_UPSTREAM_PORT include path matches ACTIVE_CONF (${ACTIVE_CONF})."
    fi
fi

echo '::deploy-event::traffic-moved'

# ── Smoke gate + bake, with automatic rollback ──────────────────────────────
# The checks above prove the new container ANSWERS. This proves it WORKS for a
# user — SSR renders, the DB-backed paths serve, readiness is green — first once,
# right after the flip, then continuously for BAKE_SECONDS while the old
# container waits, stopped, as an instant rollback target. A release that boots
# but breaks a real path (a bad query, a missing env var a route reads lazily, a
# crash loop after warm-up) is rolled back by the deploy instead of by whoever
# notices. Scope: this rolls back WEB only. Migrations already ran, so the old
# web must tolerate the new schema (expand/contract — never drop in the same
# release that stops using a column); the other services are not rolled back.
SMOKE="${SCRIPT_DIR}/smoke-test.sh"
# shellcheck source=deploy/bake-policy.sh
. "${SCRIPT_DIR}/bake-policy.sh"
# Progress markers for deploy.sh's Discord checklist (it strips them from the
# log); harmless noise when this script is run by hand.
progress_stage() { echo "::deploy-stage::$1"; }
progress_note() { echo "::deploy-note::$1"; }
fmt_dur() { if [ "$1" -ge 60 ]; then printf '%dm %02ds' $(($1 / 60)) $(($1 % 60)); else printf '%ds' "$1"; fi; }
smoke() { ORIGIN_HOST="$ORIGIN_HOST" bash "$SMOKE"; }

reload_apache() {
    if [ "$RELOADER" = "external" ]; then
        sleep 3
    else
        $SUDO apachectl graceful >/dev/null 2>&1 || $SUDO systemctl reload apache2 >/dev/null 2>&1 || true
    fi
}

# Bring the stopped old container back, flip Apache to it, retire the new one.
# Never flips to an old container that is not itself healthy: if both fail, the
# cause is almost certainly shared (DB, Redis, disk), and moving traffic would
# only add a second outage — so the new one stays live and a human is paged.
# rollback <reason> [soft]: `soft` says only slow or unreachable answers called it
# (BAKE_REASON_KIND), which an outage of a dependency both releases share explains as
# well as the release: a Redis outage fails /api/ready on either while `/` still renders.
# Then the old container must also pass its own /api/ready (ROLLBACK_READY_SECONDS to
# warm up) before traffic moves.
ROLLBACK_READY_SECONDS="${ROLLBACK_READY_SECONDS:-30}"
rollback() {
    local reason="$1" kind="${2:-hard}" _i
    log "ROLLBACK: ${reason}"
    progress_note "rolling back — ${reason}"
    "$DOCKER_BIN" logs --tail=50 "$new_container" 2>&1 | sed 's/^/[hotswap]   new> /' || true
    if ! "$DOCKER_BIN" inspect "$old_container" >/dev/null 2>&1; then
        log "  no ${old_container} to roll back to (first deploy?) — leaving ${target_color} live."
        exit "$EXIT_ROLLBACK_FAILED"
    fi
    "$DOCKER_BIN" start "$old_container" >/dev/null 2>&1 || true
    for _i in $(seq 1 "$HEALTH_TIMEOUT"); do
        curl -fsS -o /dev/null --max-time 3 "http://127.0.0.1:${current_port}/" && break
        sleep 1
    done
    if ! curl -fsS -o /dev/null --max-time 3 "http://127.0.0.1:${current_port}/"; then
        log "  ${old_container} did not become healthy on ${current_port} — NOT flipping back; ${target_color} stays live."
        "$DOCKER_BIN" stop "$old_container" >/dev/null 2>&1 || true
        exit "$EXIT_ROLLBACK_FAILED"
    fi
    if [ "$kind" = soft ]; then
        for _i in $(seq 1 "$ROLLBACK_READY_SECONDS"); do
            curl -fsS -o /dev/null --max-time 3 "http://127.0.0.1:${current_port}/api/ready" && break
            sleep 1
        done
        if ! curl -fsS -o /dev/null --max-time 3 "http://127.0.0.1:${current_port}/api/ready"; then
            log "  ${old_container}'s /api/ready fails too: the slow or unreachable answers point at a dependency both releases share, not at ${target_color} — NOT flipping back; ${target_color} stays live."
            "$DOCKER_BIN" stop "$old_container" >/dev/null 2>&1 || true
            exit "$EXIT_ROLLBACK_FAILED"
        fi
    fi
    write_active_conf "$current_port" || { diagnose_apache_perms; exit "$EXIT_ROLLBACK_FAILED"; }
    reload_apache
    if ! verify_apache_flip; then
        log "  WARNING: Apache not serving after rollback flip — manual intervention needed."
        exit "$EXIT_ROLLBACK_FAILED"
    fi
    sleep "$DRAIN_SECONDS"
    "$DOCKER_BIN" rm -f "$new_container" >/dev/null 2>&1 || true
    log "Rolled back: ${old_color} live again on ${current_port}; ${new_container} removed."
    echo '::deploy-event::rolledback'
    exit "$EXIT_ROLLED_BACK"
}

progress_stage bake
progress_note "smoke gate"
# One-shot gate, on a TIME budget rather than a fixed number of tries. The first requests after
# the flip land on a cold container while the host is busy with the non-web health wave and the
# old container's drain, so a slow-but-healthy release needs minutes of room, not seconds. A broken
# release fails every round for the whole budget and still rolls back, at the budget's end; one
# whose container has stopped does not wait for it (below).
GATE_BUDGET_SECONDS="${GATE_BUDGET_SECONDS:-240}"
gate_ok=false
# `soft` while the gate's failures are only slow or unreachable answers from a running container (rollback above).
gate_kind=hard
gate_end=$(( $(date +%s) + GATE_BUDGET_SECONDS ))
while :; do
    gate_rc=0
    smoke || gate_rc=$?
    if [ "$gate_rc" -eq 0 ]; then gate_ok=true; break; fi
    if [ "$gate_rc" -eq 2 ]; then gate_kind=soft; else gate_kind=hard; fi
    [ "$(date +%s)" -lt "$gate_end" ] || break
    # Only a CONFIRMED stopped container ends the wait early (an unanswered inspect is not one).
    if [ "$("$DOCKER_BIN" inspect -f '{{.State.Running}}' "$new_container" 2>/dev/null || echo unknown)" = "false" ]; then
        log "  ${new_container} is not running; not waiting out the gate budget."
        gate_kind=hard
        break
    fi
    sleep 5
done
[ "$gate_ok" = true ] || rollback "smoke test failed right after the flip (${GATE_BUDGET_SECONDS}s budget)" "$gate_kind"
log "Smoke gate passed."

if [ "$BAKE_SECONDS" -gt 0 ] && "$DOCKER_BIN" inspect "$old_container" >/dev/null 2>&1; then
    log "Baking ${target_color} for ${BAKE_SECONDS}s (probe every ${BAKE_INTERVAL}s; ${BAKE_GRACE_SECONDS}s startup grace, rollback after ${BAKE_FAIL_THRESHOLD} broken rounds or ${BAKE_SOFT_FAIL_THRESHOLD} slow ones in a row$([ "$BAKE_PREEMPT" != 0 ] && echo "; a waiting newer release may end it after ${BAKE_PREEMPT_MIN_SECONDS}s if no round has failed past the startup grace"))..."
    restarts0=$("$DOCKER_BIN" inspect -f '{{.RestartCount}}' "$new_container" 2>/dev/null) || restarts0=""
    # A baseline we could not read is adopted from the first probe that can, so
    # it can never fabricate a "restart".
    [[ "$restarts0" =~ ^[0-9]+$ ]] || restarts0=""
    bake_end=$(( $(date +%s) + BAKE_SECONDS ))
    bake_policy_init
    bake_start=$(date +%s)
    probes=0
    probes_ok=0
    bake_cut_note=""
    waiter_note_logged=""
    while [ "$(date +%s)" -lt "$bake_end" ]; do
        sleep "$BAKE_INTERVAL"
        # Only a CONFIRMED answer from the Docker daemon counts. A daemon that is
        # slow or busy (lag) used to read as `running=false` / `restarts=0` and
        # rolled back a healthy release on the spot. Now an unanswered inspect is
        # "unknown": it is retried, and if it still fails it counts as one SLOW round
        # (exit 2) instead of an immediate rollback.
        state=""
        for _i in 1 2 3; do
            state=$("$DOCKER_BIN" inspect -f '{{.State.Running}} {{.RestartCount}}' "$new_container" 2>/dev/null) && break
            state=""
            sleep 2
        done
        state_unknown=false
        if [ -z "$state" ]; then
            state_unknown=true
        else
            running="${state%% *}"; restarts="${state##* }"
            [ -n "$restarts0" ] || restarts0="$restarts"
            if bake_policy_container "$running" "$restarts" "$restarts0"; then
                [ "$running" = "true" ] && [ "$restarts" = "$restarts0" ] || log "  ${new_container}: running=${running}, restarts ${restarts0}→${restarts} (within tolerance)"
                # A restart the policy tolerates still lengthens the bake, so a crash loop slower than the
                # bake shows its second restart while the old container can still take traffic back.
                if bake_policy_restart_watch "$bake_end" "$(date +%s)"; then
                    bake_end=$BAKE_WATCH_END
                    log "  ${new_container} restarted during the bake: watching it ${BAKE_RESTART_WATCH_SECONDS}s more (bake now $(fmt_dur $(( bake_end - bake_start )))) before the old container is removed."
                fi
            else
                rollback "$BAKE_REASON" "$BAKE_REASON_KIND"
            fi
        fi
        probes=$((probes + 1))
        smoke_rc=2
        if [ "$state_unknown" = false ]; then QUIET=1 smoke && smoke_rc=0 || smoke_rc=$?; fi
        elapsed=$(( $(date +%s) - bake_start ))
        if [ "$smoke_rc" -eq 0 ]; then
            probes_ok=$((probes_ok + 1))
        else
            log "  bake probe failed ($([ "$smoke_rc" -eq 1 ] && echo broken || echo 'slow or unreachable')$([ "$state_unknown" = true ] && echo ', docker inspect did not answer')$([ "$elapsed" -lt "$BAKE_GRACE_SECONDS" ] && echo ", within the ${BAKE_GRACE_SECONDS}s startup grace, not counted"))"
        fi
        bake_policy_probe "$smoke_rc" "$elapsed" || rollback "$BAKE_REASON" "$BAKE_REASON_KIND"
        progress_note "$(fmt_dur "$elapsed")/$(fmt_dur $(( bake_end - bake_start ))) · ${probes_ok}/${probes} probes ok"
        # Look for a waiting release only once the policy could act on it: a file read and kill -0, plus
        # one ancestry check (and at most one fetch) per waiting request, which it caches.
        waiting=0
        if [ "$BAKE_PREEMPT" != 0 ] && [ "$elapsed" -ge "$BAKE_PREEMPT_MIN_SECONDS" ]; then
            if bake_newer_release_waiting "$DEPLOY_QUEUE_FILE" "$DEPLOY_PID" "$DEPLOY_HOLDER_SHA" "$PWD"; then
                waiting=1
            elif [ -n "$BAKE_WAITER_NOTE" ] && [ "$BAKE_WAITER_NOTE" != "${waiter_note_logged:-}" ]; then
                log "  a request waits for the deploy lock, but the bake runs in full: ${BAKE_WAITER_NOTE}"
            fi
            waiter_note_logged=$BAKE_WAITER_NOTE
        fi
        if bake_policy_preempt "$waiting" "$elapsed" "$smoke_rc"; then
            bake_cut_note="bake cut short at $(fmt_dur "$elapsed"): ${BAKE_REASON} (${probes_ok}/${probes} probes ok)"
            break
        fi
    done
    if [ -n "${bake_cut_note:-}" ]; then
        # A pass, not a rollback: the release keeps traffic and deploy.sh goes on to the health checks. The
        # note and the event put the shortened bake on the Discord checklist and in the release journal.
        log "Bake passed early — ${bake_cut_note}. The waiting release gets the deploy lock when this deploy finishes, and runs its own smoke gate and bake; if it fails before moving traffic, only the post-deploy guard watches this release from here."
        progress_note "$bake_cut_note"
        echo '::deploy-event::bake-cut-short'
    else
        log "Bake passed."
    fi
fi

"$DOCKER_BIN" rm -f "$old_container" >/dev/null 2>&1 || true
log "Hotswap complete: ${target_color} live on ${target_port}, zero downtime."

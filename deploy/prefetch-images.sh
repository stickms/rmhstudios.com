#!/usr/bin/env bash
#
# Pull a release's images by digest BEFORE its deploy runs, so deploy.sh's pull stage
# finds them on disk.
#
# WHY: merge to live was 9-15 min, and about 50 s of it was deploy.sh pulling images that
# CI had pushed minutes earlier (the CI gate, the integration suite and the release
# request all run after the push). Two callers start this script:
#   - webhook-server.cjs, on CI's signed `prefetch` request, sent as soon as the build job
#     has pushed the images (.github/scripts/release-webhook.mjs prefetch);
#   - deploy.sh, for its own images, while it waits for the deploy lock behind a running
#     release (it would otherwise just sleep through that release's bake).
# When deploy.sh then pulls the same digest, the daemon finds every layer and only asks
# the registry for the manifest: 1.0-1.15 s against GHCR (measured 2026-12-08 with the
# exchange image), against 50 s for a cold pull of the web image on the VPS.
#
# What it does and does NOT do:
#   - pulls only `<repository>@sha256:<64 hex>` references (anything else is refused), and
#     skips one already on disk without asking the registry;
#   - tags each pulled image `<repository>:prefetch-<run id>-<epoch>-<digest 12 hex>`. An
#     image pulled by digest has no tag, and on the classic image store an untagged image
#     is "dangling": the `docker image prune -f` every deploy runs (reclaim_disk) would
#     delete it before it was used. The run id (CI's GITHUB_RUN_ID, 0 when unknown) and the
#     epoch let deploy.sh's prune_prefetch_tags drop the tag once a release has consumed or
#     superseded it;
#   - checks free disk the way deploy.sh does before its pull (DEPLOY_HEADROOM_GB +
#     DEPLOY_PULL_RESERVE_GB on the filesystem behind Docker's data root) and SKIPS when it
#     is short. It never cleans anything up to make room: freeing space is deploy.sh's job,
#     under the deploy lock, where it knows what the running release still needs;
#   - never touches a container, and never the :latest, :rollback or SHA tags. Everything
#     that retags or prunes for a release stays in deploy.sh, under the deploy lock.
#
# Single flight: one prefetch pulls at a time (PREFETCH_LOCKFILE). A newer request WAITS for
# the running one and then runs, and of several waiting only the newest runs (the older
# ones exit "superseded"). It does not kill the running pull: consecutive releases share
# most layers (the base, Chromium, node_modules), so the running pull's work is mostly work
# the newer one needs, and an interrupted layer download is thrown away and fetched again.
# PREFETCH_LOCK_WAIT_SECONDS bounds the wait (default 900); 0 skips at once when another
# prefetch is running (deploy.sh's own call: the running one is most likely CI's for the
# same release).
#
# Priority: the script runs under nice/ionice when its caller has them, but the layer
# download and extraction happen inside dockerd, which neither reaches. It is cheap by
# design instead: one pull at a time, and nothing at all when the images are on disk.
#
# Usage: prefetch-images.sh <repository>@sha256:<digest> [...]
# Env:   PREFETCH_RUN_ID (CI run id, default 0) · PREFETCH_LOCKFILE · PREFETCH_LOCK_WAIT_SECONDS
#        DEPLOY_HEADROOM_GB (2) · DEPLOY_PULL_RESERVE_GB (6) · DOCKER_BIN
# Always exits 0 for a skip; 1 only for refused arguments or a failed pull.
set -uo pipefail

DOCKER_BIN="${DOCKER_BIN:-$(command -v docker || echo /usr/bin/docker)}"
# Not /tmp/autodeploy-*.lock: deploy/disk-cleanup.sh reads those as "a deploy is running".
PREFETCH_LOCKFILE="${PREFETCH_LOCKFILE:-/tmp/rmh-prefetch-images.lock}"
PREFETCH_QUEUE_FILE="${PREFETCH_QUEUE_FILE:-${PREFETCH_LOCKFILE}.queue}"
PREFETCH_LOCK_WAIT_SECONDS="${PREFETCH_LOCK_WAIT_SECONDS:-900}"
PREFETCH_RUN_ID="${PREFETCH_RUN_ID:-0}"
[[ "$PREFETCH_RUN_ID" =~ ^[0-9]{1,20}$ ]] || PREFETCH_RUN_ID=0
DEPLOY_HEADROOM_GB="${DEPLOY_HEADROOM_GB:-2}"
DEPLOY_PULL_RESERVE_GB="${DEPLOY_PULL_RESERVE_GB:-6}"

log() { echo "[$(date '+%Y-%m-%d %H:%M:%S')] [prefetch] $*"; }

[ "$#" -gt 0 ] || { log "ERROR: no image references given."; exit 1; }
for ref in "$@"; do
    if ! [[ "$ref" =~ ^[a-z0-9][a-z0-9._/-]*@sha256:[0-9a-f]{64}$ ]]; then
        log "ERROR: refusing '${ref}': only <repository>@sha256:<64 hex> references are prefetched."
        exit 1
    fi
done

# Same measurement as deploy.sh's free_disk_gb: whole GB free on the filesystem behind Docker's data root.
free_disk_gb() {
    local root
    root=$("$DOCKER_BIN" info --format '{{.DockerRootDir}}' 2>/dev/null)
    [ -d "$root" ] || root="/"
    df -BG --output=avail "$root" 2>/dev/null | tail -1 | tr -dc '0-9' || echo 0
}

# ── Single flight: wait for a running prefetch; the newest waiter wins ──────
exec 9>>"$PREFETCH_LOCKFILE" || { log "cannot open ${PREFETCH_LOCKFILE}; skipping."; exit 0; }
if ! flock -n 9; then
    if [ "$PREFETCH_LOCK_WAIT_SECONDS" -le 0 ]; then
        log "another prefetch is running; skipping (it is most likely pulling the same release)."
        exit 0
    fi
    printf '%s\n' "$$" > "${PREFETCH_QUEUE_FILE}.$$" && mv -f "${PREFETCH_QUEUE_FILE}.$$" "$PREFETCH_QUEUE_FILE"
    log "another prefetch is running; waiting up to ${PREFETCH_LOCK_WAIT_SECONDS}s for it..."
    if ! flock -w "$PREFETCH_LOCK_WAIT_SECONDS" 9; then
        log "still running after ${PREFETCH_LOCK_WAIT_SECONDS}s; skipping (the deploy pulls what it needs)."
        exit 0
    fi
    if [ "$(cat "$PREFETCH_QUEUE_FILE" 2>/dev/null)" != "$$" ]; then
        log "superseded by a newer prefetch while waiting; skipping."
        exit 0
    fi
    rm -f "$PREFETCH_QUEUE_FILE"
fi

# ── What is missing, and is there room for it? ─────────────────────────────
missing=()
for ref in "$@"; do
    "$DOCKER_BIN" image inspect "$ref" > /dev/null 2>&1 || missing+=("$ref")
done
if [ "${#missing[@]}" -gt 0 ]; then
    need=$(( DEPLOY_HEADROOM_GB + DEPLOY_PULL_RESERVE_GB ))
    free=$(free_disk_gb)
    if [ "${free:-0}" -lt "$need" ]; then
        log "only ${free:-0}G free (need >= ${need}G, as deploy.sh does before a pull); skipping. Nothing was removed: the deploy reclaims space under its lock."
        exit 0
    fi
fi

# ── Pull (one at a time) and tag ────────────────────────────────────────────
rc=0
now=$(date +%s)
for ref in "$@"; do
    repo="${ref%@*}"
    digest="${ref##*@sha256:}"
    tag="${repo}:prefetch-${PREFETCH_RUN_ID}-${now}-${digest:0:12}"
    t0=$(date +%s)
    if [[ " ${missing[*]-} " == *" ${ref} "* ]]; then
        if ! "$DOCKER_BIN" pull -q "$ref" > /dev/null; then
            log "WARNING: pull of ${ref} failed; the deploy will pull it itself."
            rc=1
            continue
        fi
        log "pulled ${ref} in $(( $(date +%s) - t0 ))s."
    else
        # Asked twice (CI's request, then the queued deploy's): one prefetch tag per digest is enough.
        tags=" $("$DOCKER_BIN" images "$repo" --format '{{.Tag}}' 2> /dev/null | tr '\n' ' ')"
        if [[ "$tags" == *" prefetch-"*"-${digest:0:12} "* ]]; then
            log "${ref} is already on disk and tagged for prefetch."
            continue
        fi
        log "${ref} is already on disk."
    fi
    # The tag is what keeps the image from being pruned as dangling. A deploy's `image prune -f` can land between
    # the pull and the tag; then the image is gone, so pull it once more (its layers are still there) and tag again.
    if ! "$DOCKER_BIN" tag "$ref" "$tag" 2> /dev/null; then
        if "$DOCKER_BIN" pull -q "$ref" > /dev/null && "$DOCKER_BIN" tag "$ref" "$tag"; then
            log "re-pulled ${ref} after it was pruned before it could be tagged."
        else
            log "WARNING: could not tag ${ref}; the deploy will pull it itself."
            rc=1
            continue
        fi
    fi
    log "tagged ${tag}."
done
exit "$rc"

#!/usr/bin/env bash
#
# Pull a release's images by digest BEFORE its deploy runs, so deploy.sh's pull stage
# finds them on disk.
#
# WHY: merge to live was 9-15 min, and about 50 s of it was deploy.sh pulling images that
# CI had pushed minutes earlier (the CI gate, the integration suite and the release
# request all run after the push). Three callers start this script:
#   - webhook-server.cjs, on CI's signed `prefetch` request for a merge, sent as soon as
#     the images exist (deploy.yml: `changes` once promotion decided, or the build job);
#   - webhook-server.cjs, on a pull request's signed `prefetch` request, sent when its
#     candidate images passed their tests and it is set to merge (candidate-image.yml), so
#     the images are on disk minutes before the merge, however soon the release follows it;
#   - deploy.sh, for its own images, while it waits for the deploy lock behind a running
#     release (it would otherwise just sleep through that release's bake).
# When deploy.sh then pulls the same digest, the daemon finds every layer and only asks
# the registry for the manifest: 1.0-1.15 s against GHCR (measured 2026-12-08 with the
# exchange image), against 50 s for a cold pull of the web image on the VPS.
#
# What it does and does NOT do:
#   - pulls only `<repository>@sha256:<64 hex>` references (anything else is refused), and
#     skips one already on disk without asking the registry. The missing ones are pulled
#     side by side, as deploy.sh pulls them: they share most layers, and one image's
#     unique layers download while another's extract;
#   - tags each pulled image so it is not "dangling": an image pulled by digest has no tag,
#     and on the classic image store the `docker image prune -f` every deploy runs
#     (reclaim_disk) would delete it before it was used. A merge's prefetch tags
#     `<repository>:prefetch-<run id>-<epoch>-<digest 12 hex>`; the run id (CI's
#     GITHUB_RUN_ID, 0 when unknown) and the epoch let deploy.sh's prune_prefetch_tags drop
#     the tag once a release has consumed or superseded it. A pull request's prefetch
#     (PREFETCH_PR) tags `<repository>:prefetch-pr<n>-<epoch>-<digest 12 hex>`, its own
#     namespace, which deploy.sh's superseded-run rule never reads (other open pull requests'
#     run ids are lower than a release's): it drops those only once a release ships their
#     images, or when they expire (PREFETCH_TAG_TTL_SECONDS, default 7200);
#   - keeps pull requests' prefetches few, on a 45 GB disk ("don't go overboard, clear them
#     when done"). After a pull request's prefetch it removes that pull request's older set
#     (its newer candidate replaces it), expired sets, and every set beyond the newest
#     PREFETCH_PR_KEEP pull requests (default 3). `--drop-pr <n>` removes pull request n's
#     set (it closed unmerged). A removal is `docker rmi` on a prefetch-pr tag: an untag
#     while the image has other tags, and the image with its layers when it was the last
#     one; Docker refuses either while a container uses the image, and this script never
#     forces it. An image a removal left with no tag at all is removed too, unforced.
#     None of it runs while a deploy holds its lock (PREFETCH_DEPLOY_LOCKS): a release
#     between its pull and its tags must not lose an image; the next prefetch, deploy.sh
#     or the expiry removes what was left;
#   - checks free disk the way deploy.sh does before its pull (DEPLOY_HEADROOM_GB +
#     DEPLOY_PULL_RESERVE_GB on the filesystem behind Docker's data root) and SKIPS when it
#     is short. It never cleans anything up to make room: freeing space is deploy.sh's job,
#     under the deploy lock, where it knows what the running release still needs;
#   - never touches a container, and never the :latest, :rollback or SHA tags. Everything
#     that retags or prunes for a release stays in deploy.sh, under the deploy lock.
#
# Single flight: one prefetch pulls at a time (PREFETCH_LOCKFILE). A newer request WAITS for
# the running one and then runs, and of several waiting only the newest runs (the older
# ones exit "superseded"). Merges and pull requests queue apart (PREFETCH_QUEUE_FILE and its
# `.pr` twin), so a pull request's speculative prefetch never supersedes a merge's. It does
# not kill the running pull: consecutive releases share most layers (the base, Chromium,
# node_modules), so the running pull's work is mostly work the newer one needs, and an
# interrupted layer download is thrown away and fetched again. PREFETCH_LOCK_WAIT_SECONDS
# bounds the wait (default 900); 0 skips at once when another prefetch is running
# (deploy.sh's own call: the running one is most likely CI's for the same release). A drop
# waits its turn too but never supersedes anything.
#
# Priority: the script runs under nice/ionice when its caller has them, but the layer
# download and extraction happen inside dockerd, which neither reaches. It is cheap by
# design instead: one prefetch at a time, and nothing at all when the images are on disk.
#
# Usage: prefetch-images.sh <repository>@sha256:<digest> [...]
#        prefetch-images.sh --drop-pr <n>
# Env:   PREFETCH_RUN_ID (CI run id, default 0) · PREFETCH_PR (pull request number, unset for a
#        merge) · PREFETCH_PR_KEEP (3) · PREFETCH_TAG_TTL_SECONDS (7200) · PREFETCH_REPOSITORIES
#        (where pull requests' tags are looked for; the listener's three, default the refs')
#        PREFETCH_LOCKFILE · PREFETCH_LOCK_WAIT_SECONDS · PREFETCH_DEPLOY_LOCKS
#        DEPLOY_HEADROOM_GB (2) · DEPLOY_PULL_RESERVE_GB (6) · DOCKER_BIN
# Always exits 0 for a skip; 1 only for refused arguments or a failed pull.
set -uo pipefail

DOCKER_BIN="${DOCKER_BIN:-$(command -v docker || echo /usr/bin/docker)}"
# Not /tmp/autodeploy-*.lock: deploy/disk-cleanup.sh reads those as "a deploy is running".
PREFETCH_LOCKFILE="${PREFETCH_LOCKFILE:-/tmp/rmh-prefetch-images.lock}"
PREFETCH_LOCK_WAIT_SECONDS="${PREFETCH_LOCK_WAIT_SECONDS:-900}"
PREFETCH_RUN_ID="${PREFETCH_RUN_ID:-0}"
[[ "$PREFETCH_RUN_ID" =~ ^[0-9]{1,20}$ ]] || PREFETCH_RUN_ID=0
PREFETCH_PR="${PREFETCH_PR:-}"
[[ "$PREFETCH_PR" =~ ^[0-9]{1,10}$ ]] || PREFETCH_PR=""
PREFETCH_PR_KEEP="${PREFETCH_PR_KEEP:-3}"
[[ "$PREFETCH_PR_KEEP" =~ ^[0-9]{1,3}$ ]] && [ "$PREFETCH_PR_KEEP" -ge 1 ] || PREFETCH_PR_KEEP=3
PREFETCH_TAG_TTL_SECONDS="${PREFETCH_TAG_TTL_SECONDS:-7200}"
[[ "$PREFETCH_TAG_TTL_SECONDS" =~ ^[0-9]{1,9}$ ]] || PREFETCH_TAG_TTL_SECONDS=7200
# deploy.sh's lock (DEPLOY_LOCKFILE, default /tmp/autodeploy-<environment>.lock), in the listener's /tmp.
PREFETCH_DEPLOY_LOCKS="${PREFETCH_DEPLOY_LOCKS:-/tmp/autodeploy-*.lock}"
DEPLOY_HEADROOM_GB="${DEPLOY_HEADROOM_GB:-2}"
DEPLOY_PULL_RESERVE_GB="${DEPLOY_PULL_RESERVE_GB:-6}"

log() { echo "[$(date '+%Y-%m-%d %H:%M:%S')] [prefetch] $*"; }

DROP_PR=""
if [ "${1:-}" = "--drop-pr" ]; then
    if [ "$#" -ne 2 ] || ! [[ "$2" =~ ^[0-9]{1,10}$ ]]; then
        log "ERROR: --drop-pr takes one pull request number."
        exit 1
    fi
    DROP_PR="$2"
    shift 2
else
    [ "$#" -gt 0 ] || { log "ERROR: no image references given."; exit 1; }
    for ref in "$@"; do
        if ! [[ "$ref" =~ ^[a-z0-9][a-z0-9._/-]*@sha256:[0-9a-f]{64}$ ]]; then
            log "ERROR: refusing '${ref}': only <repository>@sha256:<64 hex> references are prefetched."
            exit 1
        fi
    done
fi

# Where pull requests' prefetch tags live: the listener's repositories, else the ones the refs name.
repositories=()
for repo in ${PREFETCH_REPOSITORIES:-}; do
    [[ "$repo" =~ ^[a-z0-9][a-z0-9._/-]*$ ]] && repositories+=("$repo")
done
if [ "${#repositories[@]}" -eq 0 ]; then
    for ref in "$@"; do repositories+=("${ref%@*}"); done
fi

# Same measurement as deploy.sh's free_disk_gb: whole GB free on the filesystem behind Docker's data root.
free_disk_gb() {
    local root
    root=$("$DOCKER_BIN" info --format '{{.DockerRootDir}}' 2>/dev/null)
    [ -d "$root" ] || root="/"
    df -BG --output=avail "$root" 2>/dev/null | tail -1 | tr -dc '0-9' || echo 0
}

# Whether a deploy holds its lock now (as deploy/disk-cleanup.sh asks it).
deploy_running() {
    local lock
    for lock in $PREFETCH_DEPLOY_LOCKS; do
        [ -e "$lock" ] || continue
        flock -n "$lock" true 2>/dev/null || return 0
    done
    return 1
}

# Every pull request prefetch tag: "<repository> <tag> <pull request> <epoch>" per line.
pr_tags() {
    local repo tag
    for repo in "${repositories[@]}"; do
        while read -r tag; do
            [[ "$tag" =~ ^prefetch-pr([0-9]{1,10})-([0-9]{1,12})-[0-9a-f]{12}$ ]] || continue
            echo "${repo} ${tag} ${BASH_REMATCH[1]} ${BASH_REMATCH[2]}"
        done < <("$DOCKER_BIN" images "$repo" --format '{{.Tag}}' 2>/dev/null || true)
    done
}

# Remove one pull request prefetch tag (why: $3), and the image when that left it with no tag at all. Never forced:
# Docker refuses while a container uses the image. Returns 1 (and removes nothing) while a deploy holds its lock.
remove_pr_tag() {
    local repo="$1" tag="$2" why="$3" id tags
    [[ "$tag" =~ ^prefetch-pr[0-9]{1,10}-[0-9]{1,12}-[0-9a-f]{12}$ ]] || return 0
    if deploy_running; then
        log "a deploy is running; leaving ${repo}:${tag} (${why}) to the next prefetch, the deploy or its expiry."
        return 1
    fi
    id=$("$DOCKER_BIN" image inspect -f '{{.Id}}' "${repo}:${tag}" 2>/dev/null || true)
    if ! "$DOCKER_BIN" rmi "${repo}:${tag}" > /dev/null 2>&1; then
        log "kept ${repo}:${tag} (${why}): Docker refused to remove it (a container uses it?)."
        return 0
    fi
    log "removed ${repo}:${tag} (${why})."
    if [[ "$id" =~ ^sha256:[0-9a-f]{64}$ ]] && tags=$("$DOCKER_BIN" image inspect -f '{{len .RepoTags}}' "$id" 2>/dev/null) \
        && [ "$tags" = 0 ]; then
        "$DOCKER_BIN" rmi "$id" > /dev/null 2>&1 && log "removed the untagged image ${id:0:19}."
    fi
    return 0
}

# After pull request $1's prefetch tagged at $2 (both empty for none): its older sets, expired sets, and every
# pull request's set beyond the newest PREFETCH_PR_KEEP (pull request $1 counts as the newest).
tidy_pr_prefetches() {
    local current="$1" stamp="$2" now repo tag pr epoch keep=" "
    now=$(date +%s)
    while read -r repo tag pr epoch; do
        [ -n "$repo" ] || continue
        if [ "$pr" = "$current" ] && [ "$epoch" != "$stamp" ]; then
            remove_pr_tag "$repo" "$tag" "replaced by pull request #${pr}'s newer prefetch" || return 0
        elif [ "$pr" != "$current" ] && [ $((now - epoch)) -gt "$PREFETCH_TAG_TTL_SECONDS" ]; then
            remove_pr_tag "$repo" "$tag" "expired: prefetched $(( (now - epoch) / 60 )) min ago" || return 0
        fi
    done < <(pr_tags)
    [ -n "$current" ] && keep=" ${current} "
    while read -r _ pr; do
        [ "$(wc -w <<< "$keep")" -ge "$PREFETCH_PR_KEEP" ] && break
        [[ "$keep" == *" ${pr} "* ]] || keep="${keep}${pr} "
    done < <(pr_tags | awk '{ if (!($3 in newest) || $4 > newest[$3]) newest[$3] = $4 } END { for (p in newest) print newest[p], p }' | sort -rn)
    while read -r repo tag pr epoch; do
        [ -n "$repo" ] || continue
        [[ "$keep" == *" ${pr} "* ]] && continue
        remove_pr_tag "$repo" "$tag" "only the newest ${PREFETCH_PR_KEEP} pull requests' prefetches are kept" || return 0
    done < <(pr_tags)
}

# ── Single flight: wait for a running prefetch; the newest waiter wins ──────
exec 9>>"$PREFETCH_LOCKFILE" || { log "cannot open ${PREFETCH_LOCKFILE}; skipping."; exit 0; }
if [ -n "$DROP_PR" ]; then
    # A drop takes its turn but joins no queue: it must never supersede a waiting prefetch.
    if ! flock -w "$PREFETCH_LOCK_WAIT_SECONDS" 9; then
        log "another prefetch is still running after ${PREFETCH_LOCK_WAIT_SECONDS}s; not dropping pull request #${DROP_PR}'s prefetch (it expires)."
        exit 0
    fi
    found=0
    while read -r repo tag pr _; do
        [ "$pr" = "$DROP_PR" ] || continue
        found=1
        remove_pr_tag "$repo" "$tag" "pull request #${DROP_PR} closed" || break
    done < <(pr_tags)
    [ "$found" = 1 ] || log "pull request #${DROP_PR} has no prefetched images."
    exit 0
fi
if [ -n "$PREFETCH_PR" ]; then
    PREFETCH_QUEUE_FILE="${PREFETCH_QUEUE_FILE:-${PREFETCH_LOCKFILE}.queue}.pr"
else
    PREFETCH_QUEUE_FILE="${PREFETCH_QUEUE_FILE:-${PREFETCH_LOCKFILE}.queue}"
fi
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

# ── Pull (side by side) ─────────────────────────────────────────────────────
pull_one() {
    local ref="$1" t0
    t0=$(date +%s)
    if "$DOCKER_BIN" pull -q "$ref" > /dev/null; then
        log "pulled ${ref} in $(( $(date +%s) - t0 ))s."
        return 0
    fi
    log "WARNING: pull of ${ref} failed; the deploy will pull it itself."
    return 1
}
pids=()
for ref in ${missing[@]+"${missing[@]}"}; do
    pull_one "$ref" & pids+=("$!")
done
failed=" "
for i in "${!pids[@]}"; do
    wait "${pids[$i]}" || failed="${failed}${missing[$i]} "
done

# ── Tag ─────────────────────────────────────────────────────────────────────
rc=0
now=$(date +%s)
for ref in "$@"; do
    repo="${ref%@*}"
    digest="${ref##*@sha256:}"
    if [ -n "$PREFETCH_PR" ]; then
        tag="${repo}:prefetch-pr${PREFETCH_PR}-${now}-${digest:0:12}"
    else
        tag="${repo}:prefetch-${PREFETCH_RUN_ID}-${now}-${digest:0:12}"
    fi
    if [[ "$failed" == *" ${ref} "* ]]; then
        rc=1
        continue
    fi
    if [[ " ${missing[*]-} " != *" ${ref} "* ]]; then
        # Asked twice (CI's request, then the queued deploy's): one merge prefetch tag per digest is enough. A pull
        # request's prefetch always tags anew: its older set is removed below, and this tag must outlive it.
        tags=" $("$DOCKER_BIN" images "$repo" --format '{{.Tag}}' 2> /dev/null | tr '\n' ' ')"
        if [ -z "$PREFETCH_PR" ] && [[ "$tags" == *" prefetch-"[0-9]*"-${digest:0:12} "* ]]; then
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

# ── A pull request's prefetch: keep the set small ───────────────────────────
if [ -n "$PREFETCH_PR" ]; then
    tidy_pr_prefetches "$PREFETCH_PR" "$now"
fi
exit "$rc"

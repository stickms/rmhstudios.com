# shellcheck shell=bash
# Disk space: what may be removed, in which order, and how much is free.

# prune_rollback_images [keep]: removes all but the newest [keep] SHA-tagged images of each repository (default 1).
# `docker image prune` never touches them, because they are tagged.
prune_rollback_images() {
    # Default keep=1 (one rollback target per image). These images are LARGE
    # (this monorepo's node_modules + ~1.5GB .output + Chromium on the slim image),
    # and on the small root disk each retained SHA is several GB of unique layers.
    # Keeping 1 instead of 2 frees a full image set and is the cheapest way to stop
    # the disk-pressure cache wipes. Callers pass an explicit count to override.
    local keep="${1:-1}"
    # Both the slim (${IMAGE_NAME}) and full (${FULL_IMAGE_NAME}) images are
    # SHA-tagged each deploy; trim each repo to its N newest tags. They share
    # most layers on disk, so this is mostly about untagging — but untagged old
    # SHAs are what let `image prune` reclaim the unique layers underneath.
    # Prefetch tags (deploy/prefetch-images.sh) are on the GHCR repositories, not these, so they never count as rollback
    # images; the `prefetch-` filter keeps it so if one is ever put here. prune_prefetch_tags owns them.
    local img
    for img in "${IMAGE_NAME}" "${FULL_IMAGE_NAME:-${IMAGE_NAME}-full}" "${EXCHANGE_IMAGE_NAME:-${PROJECT_NAME}-exchange}"; do
        "$DOCKER_BIN" images "${img}" --format '{{.Tag}} {{.CreatedAt}}' 2>/dev/null | \
            grep -v 'latest' | grep -v '^prefetch-' | sort -k2 -r | tail -n +$((keep + 1)) | awk -v img="$img" '{print img ":" $1}' | \
            xargs -r "$DOCKER_BIN" rmi 2>/dev/null || true
    done
}

# prune_prefetch_tags [consumed]: drops tags deploy/prefetch-images.sh left that are superseded (an older CI run) or older
# than PREFETCH_TAG_TTL_SECONDS. With `consumed`, this release's own too: pass it only once the release's tags name them.
prune_prefetch_tags() {
    local consumed="${1:-}" now mine=0 own=" " ids=" " d img repo tag id run epoch hex why
    now=$(date +%s)
    if [[ "${DEPLOY_RELEASE_ID:-}" =~ ^release-([0-9]{1,18})-[0-9]+$ ]]; then mine="${BASH_REMATCH[1]}"; fi
    for d in "${RELEASE_EXPECT_WEB_DIGEST:-}" "${RELEASE_EXPECT_FULL_DIGEST:-}" "${RELEASE_EXPECT_EXCHANGE_DIGEST:-}"; do
        if [[ "$d" =~ ^sha256:([0-9a-f]{12}) ]]; then own="${own}${BASH_REMATCH[1]} "; fi
    done
    if [ "$consumed" = consumed ]; then
        for img in "${IMAGE_NAME}:latest" "${FULL_IMAGE_NAME}:latest" "${EXCHANGE_IMAGE_NAME}:latest"; do
            ids="${ids}$("$DOCKER_BIN" image inspect -f '{{.Id}}' "$img" 2>/dev/null || true) "
        done
    fi
    for repo in "$GHCR_IMAGE" "$GHCR_IMAGE_FULL" "$GHCR_IMAGE_EXCHANGE"; do
        while read -r tag id; do
            if [[ "$tag" =~ ^prefetch-pr[0-9]{1,10}-([0-9]{1,12})-([0-9a-f]{12})$ ]]; then
                # A pull request's prefetch (candidate-image.yml): no run id, so only `consumed` and the age rule apply.
                run=0; epoch="${BASH_REMATCH[1]}"; hex="${BASH_REMATCH[2]}"
            elif [[ "$tag" =~ ^prefetch-([0-9]{1,18})-([0-9]{1,12})-([0-9a-f]{12})$ ]]; then
                run="${BASH_REMATCH[1]}"; epoch="${BASH_REMATCH[2]}"; hex="${BASH_REMATCH[3]}"
            else
                continue
            fi
            why=""
            if [ "$consumed" = consumed ] && { [[ "$own" == *" $hex "* ]] || [[ -n "$id" && "$ids" == *" $id "* ]]; }; then
                why="consumed by this release"
            elif [[ "$own" == *" $hex "* ]]; then
                continue
            elif [ "$run" -gt 0 ] && [ "$mine" -gt 0 ] && [ "$run" -lt "$mine" ]; then
                why="superseded: CI run ${run} is older than this release's ${mine}"
            elif [ $((now - epoch)) -gt "${PREFETCH_TAG_TTL_SECONDS:-7200}" ]; then
                why="expired: prefetched $(( (now - epoch) / 60 )) min ago"
            fi
            [ -n "$why" ] || continue
            log "  dropping prefetch tag ${repo}:${tag} (${why})"
            "$DOCKER_BIN" rmi "${repo}:${tag}" > /dev/null 2>&1 || true
        done < <("$DOCKER_BIN" images "$repo" --no-trunc --format '{{.Tag}} {{.ID}}' 2>/dev/null || true)
    done
    return 0
}

# Whether this release's images, by their approved digests, are already on disk (a prefetch pulled them). Then the
# pull needs no transient room for layers, only the headroom. A release without digests (a manual run) says no.
release_images_on_disk() {
    local ref
    [[ "${RELEASE_EXPECT_WEB_DIGEST:-}" =~ ^sha256:[0-9a-f]{64}$ && "${RELEASE_EXPECT_FULL_DIGEST:-}" =~ ^sha256:[0-9a-f]{64}$ ]] || return 1
    for ref in "${GHCR_IMAGE}@${RELEASE_EXPECT_WEB_DIGEST}" "${GHCR_IMAGE_FULL}@${RELEASE_EXPECT_FULL_DIGEST}" \
        ${RELEASE_EXPECT_EXCHANGE_DIGEST:+"${GHCR_IMAGE_EXCHANGE}@${RELEASE_EXPECT_EXCHANGE_DIGEST}"}; do
        "$DOCKER_BIN" image inspect "$ref" > /dev/null 2>&1 || return 1
    done
}

# reclaim_disk gentle: stopped containers, dangling images, old BuildKit cache. Always safe.
# reclaim_disk hard [target_gb]: one tier at a time until target_gb is free: (1) all BuildKit cache, (2) host files, as
# root through deploy/host-cleanup-request.sh, (3) rollback images down to 1, (4) every unused image, which also takes
# the :rollback images the non-web rollback needs, so it is the last resort. Sets HOST_CLEANUP_OUTCOME.
HOST_CLEANUP_OUTCOME="host cleanup not needed"
reclaim_disk() {
    local tier="${1:-gentle}" target="${2:-0}" rc
    # Superseded and expired prefetches first: never this release's own, nor a newer one's (see prune_prefetch_tags).
    prune_prefetch_tags
    "$DOCKER_BIN" container prune -f > /dev/null 2>&1 || true
    "$DOCKER_BIN" image prune -f > /dev/null 2>&1 || true
    if [ "$tier" = hard ]; then
        "$DOCKER_BIN" builder prune -af > /dev/null 2>&1 || true
        log "Reclaim tier 1 (all BuildKit cache): $(free_disk_gb)G free."
        [ "$target" -gt 0 ] && [ "$(free_disk_gb)" -ge "$target" ] && return 0
        if [ "$target" -gt 0 ]; then
            [ -f "$REPO_DIR/deploy/host-cleanup-request.sh" ] && . "$REPO_DIR/deploy/host-cleanup-request.sh"
            if declare -F request_host_cleanup > /dev/null; then
                log "Reclaim tier 2: asking root for host cleanup (up to ${DEPLOY_HOST_CLEANUP_WAIT_SECONDS:-300}s)..."
                request_host_cleanup "$target" && rc=0 || rc=$?
                log "Reclaim tier 2 (${HOST_CLEANUP_OUTCOME}): $(free_disk_gb)G free."
                if [ "$rc" -eq 2 ]; then
                    log "  To let deploys clean host files too: sudo cp deploy/systemd/rmh-disk-cleanup-urgent.{path,service} /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now rmh-disk-cleanup-urgent.path"
                fi
            else
                HOST_CLEANUP_OUTCOME="host cleanup unavailable (deploy/host-cleanup-request.sh missing)"
            fi
            [ "$(free_disk_gb)" -ge "$target" ] && return 0
        fi
        prune_rollback_images 1
        log "Reclaim tier 3 (rollback images trimmed to 1): $(free_disk_gb)G free."
        [ "$target" -gt 0 ] && [ "$(free_disk_gb)" -ge "$target" ] && return 0
        "$DOCKER_BIN" image prune -af > /dev/null 2>&1 || true
        log "Reclaim tier 4 (all unused images): $(free_disk_gb)G free."
    else
        "$DOCKER_BIN" builder prune -f --filter "until=${DEPLOY_BUILD_CACHE_KEEP_HOURS:-72}h" > /dev/null 2>&1 || true
        prune_rollback_images
    fi
    return 0
}

# ── Helper: free space (whole GB) on the filesystem backing Docker's data dir ─
# Falls back to / if the Docker root can't be determined.
free_disk_gb() {
    local root
    root=$("$DOCKER_BIN" info --format '{{.DockerRootDir}}' 2>/dev/null)
    [ -d "$root" ] || root="/"
    df -BG --output=avail "$root" 2>/dev/null | tail -1 | tr -dc '0-9' || echo 0
}

# ── Helper: total size (whole GB) of the filesystem backing Docker's data dir ─
# Used to self-calibrate the build-cache caps to the actual disk so they never
# exceed available space (the headroom guarantee). Falls back to / .
total_disk_gb() {
    local root
    root=$("$DOCKER_BIN" info --format '{{.DockerRootDir}}' 2>/dev/null)
    [ -d "$root" ] || root="/"
    df -BG --output=size "$root" 2>/dev/null | tail -1 | tr -dc '0-9' || echo 0
}

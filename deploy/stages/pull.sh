# shellcheck shell=bash
# Stage pull: make room, then pull this release's images and tag them.

# A prefetch (deploy/prefetch-images.sh) may already have pulled this release's images. Their layers then take space
# that the reserve was meant for, and asking for the reserve on top would send a healthy host into the hard reclaim
# below, whose last tier deletes those very images; so with them on disk the pull only needs the headroom.
pull_need_gb() {
    if release_images_on_disk; then echo "$DEPLOY_HEADROOM_GB"; else echo $(( DEPLOY_HEADROOM_GB + DEPLOY_PULL_RESERVE_GB )); fi
}

# An image this release names by its approved digest that is already on disk (a prefetch pulled it, by that digest:
# release_images_on_disk's test, per image) is not pulled again. `docker pull <repo>@<digest>` would only re-read the
# manifest from GHCR, and Docker verified the content against that digest when it stored it. A tag (a manual run, the
# exchange's best-effort fallback) is always pulled: what it names can move.
pull_unless_on_disk() {
    if [[ "$1" == *@sha256:* ]] && "$DOCKER_BIN" image inspect "$1" > /dev/null 2>&1; then
        echo "$1 is already on disk (pulled by its digest before this release); not pulling it again."
        return 0
    fi
    "$DOCKER_BIN" pull "$1"
}
# Sets web_pull_ok / full_pull_ok (0 = pulled) and PULL_NO_SPACE (1 = a pull died
# because the disk filled, which reclaiming space can fix; anything else cannot).
pull_images() {
    local web_log full_log exchange_log
    web_log=$(mktemp /tmp/pull-web.XXXXXX)
    full_log=$(mktemp /tmp/pull-full.XXXXXX)
    exchange_log=$(mktemp /tmp/pull-exchange.XXXXXX)
    pull_unless_on_disk "$WEB_PULL_REF"  > "$web_log" 2>&1 & local pull_web=$!
    pull_unless_on_disk "$FULL_PULL_REF" > "$full_log" 2>&1 & local pull_full=$!
    local pull_exchange=""
    if [ -n "$EXCHANGE_PULL_REF" ]; then
        pull_unless_on_disk "$EXCHANGE_PULL_REF" > "$exchange_log" 2>&1 & pull_exchange=$!
    fi
    web_pull_ok=0; full_pull_ok=0; exchange_pull_ok=0; PULL_NO_SPACE=0
    wait "$pull_web"  || web_pull_ok=1
    wait "$pull_full" || full_pull_ok=1
    if [ -n "$pull_exchange" ]; then wait "$pull_exchange" || exchange_pull_ok=1; fi
    cat "$web_log" "$full_log" "$exchange_log"
    if [ "$web_pull_ok" -ne 0 ] || [ "$full_pull_ok" -ne 0 ] || [ "$exchange_pull_ok" -ne 0 ]; then
        if grep -qi 'no space left' "$web_log" "$full_log" "$exchange_log" 2>/dev/null; then PULL_NO_SPACE=1; fi
        if grep -qiE 'zstd|unsupported media type|unknown media type' "$web_log" "$full_log" "$exchange_log" 2>/dev/null; then
            log "HINT: this Docker engine cannot pull zstd image layers. Nothing was changed on this host. Fix: set the repo variable DEPLOY_IMAGE_COMPRESSION=gzip and re-run the deploy (or upgrade Docker Engine to >= 23.0)."
        fi
    fi
    rm -f "$web_log" "$full_log" "$exchange_log"
}

# reclaim_disk, journaled as a step of its own. It runs inside another step, whose time includes it: disk-check took
# 96 s on 2027-01-02, against 0-1 s in the six releases before, and the journal could not say what the time went to.
timed_reclaim() {
    local key="$1" t0
    shift
    t0=$(date +%s)
    reclaim_disk "$@"
    journal_step "$key" $(( $(date +%s) - t0 ))
}

check_disk_before_pull() {
    # Room for the incoming image layers, reclaiming only when there is not enough.
    #   DEPLOY_HEADROOM_GB     free space the deploy must always leave (default 2)
    #   DEPLOY_PULL_RESERVE_GB transient space the incoming layers need (default 6)
    stage pull
    step_start "Reading the host's memory..." host-memory
    record_host_memory || true
    step_done
    step_start "Checking disk before the pull..." disk-check
    # The pool sizing (size_db_pools) asks the live web container while the pull runs; see start_pool_plan_in_live_web.
    start_pool_plan_in_live_web

    DEPLOY_HEADROOM_GB="${DEPLOY_HEADROOM_GB:-2}"
    DEPLOY_PULL_RESERVE_GB="${DEPLOY_PULL_RESERVE_GB:-6}"
    DISK_TOTAL_GB=$(total_disk_gb)

    NEED_FREE_GB=$(pull_need_gb)
    DISK_FREE_GB=$(free_disk_gb)
    if [ "${DISK_FREE_GB:-0}" -lt "$NEED_FREE_GB" ]; then
        log "Disk: ${DISK_FREE_GB}G free, under the ${NEED_FREE_GB}G the pull needs — running the routine cleanup first."
        timed_reclaim reclaim-gentle gentle
    fi
    NEED_FREE_GB=$(pull_need_gb)
    DISK_FREE_GB=$(free_disk_gb)
    if [ "$NEED_FREE_GB" = "$DEPLOY_HEADROOM_GB" ] && [ "$DEPLOY_PULL_RESERVE_GB" != 0 ]; then
        log "This release's images are already on disk (prefetched by digest); the pull needs no ${DEPLOY_PULL_RESERVE_GB}G reserve."
    fi
    log "Disk: ${DISK_FREE_GB}G free of ${DISK_TOTAL_GB}G (need ≥ ${NEED_FREE_GB}G to pull and keep ${DEPLOY_HEADROOM_GB}G headroom)."
    if [ "${DISK_FREE_GB:-0}" -lt "$NEED_FREE_GB" ]; then
        log "Low disk — reclaiming BuildKit cache, then host files (as root), then rollback images, then unused images, until ${NEED_FREE_GB}G is free."
        timed_reclaim reclaim-hard hard "$NEED_FREE_GB"
        # The last tier removes unused images, prefetched ones included: then the pull needs its reserve again.
        NEED_FREE_GB=$(pull_need_gb)
        DISK_FREE_GB=$(free_disk_gb)
        # Fail closed on the full requirement, not just the headroom: pulling into less
        # than the incoming layers need fills the disk MID-pull, which takes down
        # Postgres and every container's writable layer with it (2026-10-25).
        if [ "${DISK_FREE_GB:-0}" -lt "$NEED_FREE_GB" ]; then
            log "ERROR: only ${DISK_FREE_GB}G free after reclaiming — need ≥ ${NEED_FREE_GB}G to pull safely (${HOST_CLEANUP_OUTCOME}). Refusing; nothing was changed."
            log "  Find the space: bash deploy/disk-report.sh; sudo du -xh / --max-depth=2 | sort -h | tail -25"
            update_deploy_status fail "insufficient disk to pull safely"
            exit 1
        fi
        log "After reclaim: ${DISK_FREE_GB}G free."
    else
        log "Disk healthy (the routine cleanup runs after the release)."
    fi
    step_done
}

pull_release_images() {
    # Pulls this commit's images, built by .github/workflows/deploy.yml, and retags them to the names docker-compose.yml uses.
    step_start "Pulling images from GHCR (${GHCR_IMAGE}:${GIT_SHA_FULL})..." pull-images

    if [ -z "$GIT_SHA_FULL" ]; then
        log "ERROR: could not determine the commit SHA to pull."
        update_deploy_status fail "no image tag to pull"
        exit 1
    fi

    # Authenticate to GHCR when a token is available. If the packages are public the
    # pull succeeds without a login, so a missing/failed login is only a warning — we
    # still attempt the (possibly anonymous) pull and let it be the hard gate.
    if [ -n "$GHCR_TOKEN" ]; then
        if ! printf '%s' "$GHCR_TOKEN" | "$DOCKER_BIN" login "$GHCR_REGISTRY" -u "$GHCR_USER" --password-stdin > /dev/null 2>&1; then
            log "WARNING: docker login to ${GHCR_REGISTRY} failed — attempting an unauthenticated pull (works only if the package is public)."
        fi
    else
        log "No GHCR_TOKEN set — attempting an unauthenticated pull (works only if the package is public)."
    fi

    # Pull both images CONCURRENTLY. They are separate repos but share most base
    # layers; the full image's unique layers (Go bins) can transfer
    # while the web image's layers extract, instead of strictly after. Docker's
    # per-layer locking makes shared-layer pulls safe to overlap. Each pull's log is
    # captured to its own file so a failure still reports WHICH image and why, exactly
    # as the old serial version did.
    WEB_PULL_REF="${GHCR_IMAGE}:${GIT_SHA_FULL}"
    FULL_PULL_REF="${GHCR_IMAGE_FULL}:${GIT_SHA_FULL}"
    if [ -n "${RELEASE_EXPECT_WEB_DIGEST:-}" ] || [ -n "${RELEASE_EXPECT_FULL_DIGEST:-}" ]; then
        [[ "$RELEASE_EXPECT_WEB_DIGEST" =~ ^sha256:[0-9a-f]{64}$ ]] || exit 1
        [[ "$RELEASE_EXPECT_FULL_DIGEST" =~ ^sha256:[0-9a-f]{64}$ ]] || exit 1
        WEB_PULL_REF="${GHCR_IMAGE}@${RELEASE_EXPECT_WEB_DIGEST}"
        FULL_PULL_REF="${GHCR_IMAGE_FULL}@${RELEASE_EXPECT_FULL_DIGEST}"
    fi
    # The exchange image: by its approved digest when the release carries one. Otherwise, with the exchange on, by the commit's
    # tag and best-effort: EXCHANGE_PULL_OPTIONAL=1 makes a failed pull a warning.
    EXCHANGE_PULL_REF=""
    EXCHANGE_PULL_OPTIONAL=0
    if [ -n "${RELEASE_EXPECT_EXCHANGE_DIGEST:-}" ]; then
        [[ "$RELEASE_EXPECT_EXCHANGE_DIGEST" =~ ^sha256:[0-9a-f]{64}$ ]] || exit 1
        EXCHANGE_PULL_REF="${GHCR_IMAGE_EXCHANGE}@${RELEASE_EXPECT_EXCHANGE_DIGEST}"
    elif exchange_enabled; then
        EXCHANGE_PULL_REF="${GHCR_IMAGE_EXCHANGE}:${GIT_SHA_FULL}"
        EXCHANGE_PULL_OPTIONAL=1
        log "WARNING: this release carries no approved exchange digest (RELEASE_EXPECT_EXCHANGE_DIGEST is empty). CI sends one with every build, so the host's webhook listener (webhook-server.cjs) is probably stale: restart it from this checkout. Pulling ${EXCHANGE_PULL_REF} instead (best-effort)."
    fi

    pull_images
    # The up-front check estimates what a pull needs; layers can still outgrow it. A pull
    # that dies on "no space left" is retried ONCE after reclaiming everything not needed
    # (layers already downloaded are kept, so the retry is cheap). Other failures are not.
    if [ "$PULL_NO_SPACE" = 1 ]; then
        log "Pull ran out of disk (${DISK_FREE_GB:-?}G free beforehand) — reclaiming and retrying once..."
        timed_reclaim reclaim-hard hard "${NEED_FREE_GB:-0}"
        log "$(free_disk_gb)G free after reclaim."
        pull_images
    fi

    if [ "$web_pull_ok" -ne 0 ]; then
        log "ERROR: failed to pull ${GHCR_IMAGE}:${GIT_SHA_FULL}."
        update_deploy_status fail "image pull failed (web)"
        exit 1
    fi
    if [ "$full_pull_ok" -ne 0 ]; then
        log "ERROR: failed to pull ${GHCR_IMAGE_FULL}:${GIT_SHA_FULL}."
        update_deploy_status fail "image pull failed (full)"
        exit 1
    fi
    if [ "$exchange_pull_ok" -ne 0 ]; then
        # Once the exchange is on (RMX_INTERNAL_SECRET set), its image is part of the release like web and full. Until
        # then a failed pull must not hold up the site: warn and leave the host's exchange image as it is.
        if exchange_enabled && [ "$EXCHANGE_PULL_OPTIONAL" != 1 ]; then
            log "ERROR: failed to pull ${EXCHANGE_PULL_REF}."
            update_deploy_status fail "image pull failed (exchange)"
            exit 1
        fi
        if [ "$EXCHANGE_PULL_OPTIONAL" = 1 ]; then
            log "WARNING: failed to pull ${EXCHANGE_PULL_REF} (best-effort fallback: no approved digest); the deploy goes on with the exchange image this host already has, if any."
        else
            log "WARNING: failed to pull ${EXCHANGE_PULL_REF}; the exchange is off (no RMX_INTERNAL_SECRET), so the deploy goes on without it."
        fi
        EXCHANGE_PULL_REF=""
    fi

    "$DOCKER_BIN" tag "$WEB_PULL_REF" "${GHCR_IMAGE}:${GIT_SHA_FULL}"
    "$DOCKER_BIN" tag "$FULL_PULL_REF" "${GHCR_IMAGE_FULL}:${GIT_SHA_FULL}"
    export RELEASE_WEB_DIGEST=$("$DOCKER_BIN" image inspect -f '{{index .RepoDigests 0}}' "$WEB_PULL_REF")
    export RELEASE_FULL_DIGEST=$("$DOCKER_BIN" image inspect -f '{{index .RepoDigests 0}}' "$FULL_PULL_REF")
    export RELEASE_CONFIG_HASH=$("$DOCKER_BIN" image inspect -f '{{index .Config.Labels "io.rmh.public-config-hash"}}' "$WEB_PULL_REF")
    release_event pulled

    # Before :latest moves, keep what it pointed at as :rollback — the release the
    # non-web services are restored to if they fail their health checks after
    # `compose up` (rollback_non_web below). Absent on a first deploy: no rollback.
    for img in "$IMAGE_NAME" "$FULL_IMAGE_NAME"; do
        if "$DOCKER_BIN" image inspect "${img}:latest" >/dev/null 2>&1; then
            "$DOCKER_BIN" tag "${img}:latest" "${img}:rollback" || true
        fi
    done

    # Retag the pulled images to the local names docker-compose.yml references — both
    # :latest (the compose `image:`) and :${GIT_SHA} (instant rollback target).
    # Layers are shared, so the extra tags cost almost no disk.
    "$DOCKER_BIN" tag "${GHCR_IMAGE}:${GIT_SHA_FULL}"      "${IMAGE_NAME}:latest"
    "$DOCKER_BIN" tag "${GHCR_IMAGE}:${GIT_SHA_FULL}"      "${IMAGE_NAME}:${GIT_SHA}"
    "$DOCKER_BIN" tag "${GHCR_IMAGE_FULL}:${GIT_SHA_FULL}" "${FULL_IMAGE_NAME}:latest"
    "$DOCKER_BIN" tag "${GHCR_IMAGE_FULL}:${GIT_SHA_FULL}" "${FULL_IMAGE_NAME}:${GIT_SHA}"
    if [ -n "$EXCHANGE_PULL_REF" ]; then
        "$DOCKER_BIN" tag "$EXCHANGE_PULL_REF" "${GHCR_IMAGE_EXCHANGE}:${GIT_SHA_FULL}"
        "$DOCKER_BIN" tag "$EXCHANGE_PULL_REF" "${EXCHANGE_IMAGE_NAME}:latest"
        "$DOCKER_BIN" tag "$EXCHANGE_PULL_REF" "${EXCHANGE_IMAGE_NAME}:${GIT_SHA}"
    fi
    step_done
}

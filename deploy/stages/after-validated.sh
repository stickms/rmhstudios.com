# shellcheck shell=bash
# Work after the release is recorded as a success: patch notes, a wiki rebuild, the prunes, host warnings.

# Everything here is best-effort, under the deploy lock, after the release is recorded as a success. It gives way as soon as
# a rollback or a newer deploy waits for the lock (best_effort_stop_reason).
# write_patch_notes: member-facing notes for the merged pull requests this release landed, written once per commit by
# scripts/gen-patch-notes.mjs in the live web container. DEPLOY_PATCH_NOTES=0 turns it off.
write_patch_notes() {
    local script="$REPO_DIR/scripts/gen-patch-notes.mjs" name prev out rc=0 commits added
    local -a range
    [ -f "$script" ] || return 0
    [ "${DEPLOY_PATCH_NOTES:-1}" = 1 ] || { log "Patch notes: DEPLOY_PATCH_NOTES=0, not written."; return 0; }
    [ -n "${GIT_SHA_FULL:-}" ] || return 0
    prev="${PREV_DEPLOYED_SHA:-}"
    if [ -n "$prev" ] && [ "$prev" != "$GIT_SHA_FULL" ] && "$GIT_BIN" cat-file -e "${prev}^{commit}" 2>/dev/null; then
        range=("${prev}..${GIT_SHA_FULL}")
    else
        range=("$GIT_SHA_FULL")
    fi
    # The bodies are capped before encoding, so the variable stays far under the kernel's 128 KiB argument limit.
    commits=$("$GIT_BIN" log --first-parent -n 5 --format='%x1e%H%x1f%cI%x1f%s%x1f%b' "${range[@]}" 2>/dev/null \
        | head -c 60000 | base64 -w0 2>/dev/null || true)
    added=$("$GIT_BIN" log --first-parent -n 5 -M --diff-filter=A --name-only --format='%x1e%H' "${range[@]}" \
        -- lib/catalog features 2>/dev/null | head -c 20000 | base64 -w0 2>/dev/null || true)
    [ -n "$commits" ] || { log "Patch notes: no commits could be read from the checkout; not written."; return 0; }
    name=$(live_web_container_name)
    step_start "Writing patch notes for the merged pull requests (best-effort)..." patch-notes
    out=$(timeout "${DEPLOY_PATCH_NOTES_TIMEOUT_SECONDS:-60}" "$DOCKER_BIN" exec -i -w /app \
        -e "PATCH_NOTES_COMMITS=$commits" -e "PATCH_NOTES_ADDED=$added" "$name" \
        node --input-type=module - < "$script" 2>&1) || rc=$?
    [ -z "$out" ] || printf '%s\n' "$out" | tail -n 12 | while IFS= read -r line; do log "  $line"; done
    [ "$rc" = 0 ] || log "WARNING: the patch notes step ended with exit ${rc} in ${name}; the site deploy is unaffected."
    step_done
}

post_validated_work() {
    local why
    BEST_EFFORT_WATCH_QUEUE=1
    join_best_effort_tail
    if why=$(best_effort_stop_reason); then
        log "Not writing patch notes for this release: ${why}."
    else
        write_patch_notes 2>/dev/null || log "WARNING: the patch notes step failed; the site deploy is unaffected."
    fi
    if [ -n "$WIKI_REBUILD_REASON" ] && [ "$ENVIRONMENT" = "production" ]; then
        if why=$(best_effort_stop_reason); then
            log "Not rebuilding the wiki now (${WIKI_REBUILD_REASON}): ${why}. The next deploy rebuilds it."
        else
            {
                step_start "Building and starting the wiki (best-effort; ${WIKI_REBUILD_REASON})..." wiki-build
                deploy_wiki build || true
                step_done
            } 2>/dev/null || log "WARNING: the wiki step failed; the site deploy is unaffected."
        fi
    fi

    if why=$(best_effort_stop_reason); then
        log "Leaving the image prunes and the disk reclaim to the next deploy: ${why}."
    else
        # Prune stale images.
        # The prefetch tags this release consumed, and superseded or expired ones (prune_prefetch_tags). A consumed
        # image keeps its :latest and SHA tags; a superseded one whose prefetch tag was its last is removed with it.
        prune_prefetch_tags consumed
        log "Pruning stopped containers and dangling images..."
        # The routine cleanup the pull stage runs only on a short disk (check_disk_before_pull): stopped containers too.
        "$DOCKER_BIN" container prune -f > /dev/null 2>&1 || true
        "$DOCKER_BIN" image prune -f > /dev/null 2>&1 || true

        # Keep at most 2 SHA-tagged images per environment for rollback.
        prune_rollback_images 2
        "$DOCKER_BIN" builder prune -f --filter "until=${DEPLOY_BUILD_CACHE_KEEP_HOURS:-72}h" > /dev/null 2>&1 || true

        # Headroom enforcement: if disk is still under the headroom, take everything that
        # is not running or the one rollback image (all BuildKit cache, unused images).
        if [ "$(free_disk_gb)" -lt "$DEPLOY_HEADROOM_GB" ]; then
            if why=$(best_effort_stop_reason); then
                log "Only $(free_disk_gb)G free (< ${DEPLOY_HEADROOM_GB}G headroom), but ${why}: the next deploy reclaims before its pull."
            else
                log "Only $(free_disk_gb)G free (< ${DEPLOY_HEADROOM_GB}G headroom) — reclaiming everything not running."
                reclaim_disk hard "$DEPLOY_HEADROOM_GB"
                log "After reclaim: $(free_disk_gb)G disk free."
            fi
        fi
    fi

    # (Cloudflare cache rules are not applied from here: they are managed by hand in the Cloudflare dashboard. The
    #  reference for what they should say is deploy/apply-cloudflare-cache-rules.sh, which nothing runs any more.)

    # The webhook cannot edit the host vhost. Keep the Wasm policy prerequisite
    # visible after deploy; games that load WebAssembly need it.
    if [ "$ENVIRONMENT" = "production" ]; then
        {
            _wasm_csp=$(curl -fsSI --max-time 5 -H 'Host: rmhstudios.com' http://127.0.0.1/ \
                | tr -d '\r' | grep -i '^content-security-policy:' || true)
            if [ -n "$_wasm_csp" ] && ! printf '%s\n' "$_wasm_csp" \
                | grep -Eiq "script-src[^;]*'wasm-unsafe-eval'"; then
                log "WARNING: the live Apache CSP does not allow WebAssembly; games that load it in the browser will fail to start."
                log "Sync deploy/apache/rmhstudios.conf to the host vhost and validate/reload Apache (docs/architecture.md, section 3)."
            fi
        } 2>/dev/null || true
    fi

    # ── Host perf-tuning preflight (non-fatal, perf audit §1.3/§1.4) ──────────────
    # The Postgres + Apache tuning (deploy/postgres/postgresql.tuning.conf,
    # deploy/apache/mpm_event.conf) is a HOST action this deploy CANNOT perform: the
    # webhook runs sandboxed (ProtectSystem=strict — no /etc writes, no service
    # restarts). We can still DETECT whether it was applied — apply-perf-tuning.sh
    # installs two well-known files — and nag on every deploy until it is, so an
    # untuned box (stock max_connections=100, Apache MaxRequestWorkers ~400) doesn't
    # silently cap the whole fleet under load. Fully guarded: never affects the
    # deploy result.
    {
        _tuning_missing=0
        # Host Postgres only (skip when the DB is external / not on this host).
        if [ -d /etc/postgresql ]; then
            ls /etc/postgresql/*/main/conf.d/rmhstudios-tuning.conf >/dev/null 2>&1 || _tuning_missing=1
        fi
        # Host Apache MPM tuning (a2enconf symlinks into conf-enabled).
        if command -v apache2ctl >/dev/null 2>&1 || command -v apachectl >/dev/null 2>&1; then
            [ -e /etc/apache2/conf-enabled/mpm-tuning.conf ] || _tuning_missing=1
        fi
        if [ "$_tuning_missing" = "1" ]; then
            log "  ┌── ⚠  HOST PERF TUNING NOT FULLY APPLIED ──────────────────────────"
            log "  │ Postgres max_connections and/or Apache MaxRequestWorkers look like"
            log "  │ stock defaults (100 / ~400), which caps the fleet under load. This"
            log "  │ sandboxed deploy cannot change host config. Apply ONCE on the host"
            log "  │ (idempotent, needs root):"
            log "  │     sudo bash deploy/apply-perf-tuning.sh"
            log "  │ or enable the unit: deploy/systemd/rmhstudios-perf-tuning.service"
            log "  └───────────────────────────────────────────────────────────────────"
        else
            log "Host perf tuning present (Postgres + Apache tuning files installed)."
        fi
    } 2>/dev/null || true
}

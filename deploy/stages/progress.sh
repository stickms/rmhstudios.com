# shellcheck shell=bash
# Timed steps, the release journal and the live checklist on the Discord card.

# step_start <label> [key] / step_done: time a step, log it and journal it under `key` (default: the label, slugged).
# Timings collect in STEP_DEFER_FILE and reach the journal in ONE write, just before the result is recorded: the journal
# refuses steps after it. Without that file this shell journals each step at once, and background jobs' are lost.
STEP_KEY=""
STEP_DEFER_FILE=""
step_start() {
    STEP_START_TIME=$(date +%s)
    STEP_KEY="${2:-$(printf '%s' "$1" | tr '[:upper:]' '[:lower:]' | sed -E 's/[^a-z0-9]+/-/g; s/^-+//' | cut -c1-48 | sed -E 's/-+$//')}"
    log "$1"
}

step_done() {
    local elapsed=$(( $(date +%s) - STEP_START_TIME ))
    log "  └─ done in ${elapsed}s"
    journal_step "$STEP_KEY" "$elapsed"
}

journal_step() {
    local name="$1" seconds="$2" sha="${GIT_SHA_FULL:-$DEPLOY_TARGET_SHA}" now
    [[ "$name" =~ ^[a-z][a-z0-9-]{0,47}$ && "$seconds" =~ ^[0-9]+$ ]] || return 0
    if [ -n "$STEP_DEFER_FILE" ]; then
        # bash's own clock, not `date +%s%3N`: the date of Ubuntu 26.04 (uutils 0.10) prints .007 s as 700, and the
        # journal is sorted by these times. Empty before bash 5: then the step gets the time of the write.
        now="${EPOCHREALTIME:-}"; now="${now/[.,]/}"
        printf '%s %s %s\n' "$name" "$seconds" "${now%???}" >> "$STEP_DEFER_FILE" 2>/dev/null || true
        return 0
    fi
    [ "${BASHPID:-$$}" = "$$" ] && [ "$DEPLOY_REPORTED" = 0 ] && [[ "$sha" =~ ^[0-9a-f]{40}$ ]] || return 0
    node "$REPO_DIR/deploy/release-state.mjs" step "$DEPLOY_STATE_DIR" "$DEPLOY_RELEASE_ID" "$sha" "$name" "$seconds" 2>/dev/null || true
}

# Journals every step timed so far (see journal_step) in one write. The file is renamed away first, so a background
# job that times a step meanwhile starts a new file instead of losing its line to the truncation.
flush_deferred_steps() {
    local sha="${GIT_SHA_FULL:-$DEPLOY_TARGET_SHA}" batch
    [ -n "$STEP_DEFER_FILE" ] && [ -s "$STEP_DEFER_FILE" ] || return 0
    [ "${BASHPID:-$$}" = "$$" ] && [ "$DEPLOY_REPORTED" = 0 ] && [[ "$sha" =~ ^[0-9a-f]{40}$ ]] || return 0
    batch="${STEP_DEFER_FILE}.flush"
    mv -f "$STEP_DEFER_FILE" "$batch" 2>/dev/null || return 0
    node "$REPO_DIR/deploy/release-state.mjs" steps "$DEPLOY_STATE_DIR" "$DEPLOY_RELEASE_ID" "$sha" "$batch" 2>/dev/null || true
    rm -f "$batch"
}

# One line of host pressure for the log: load, free memory, swap in use, and the kernel's I/O stall share when
# it exposes one (/proc/pressure/io). Diagnostic only: the migration check takes 2-4 s on an idle host and 33-36 s
# inside a deploy (webhook.log), and this shows what the host was doing while it ran.
host_load_summary() {
    local load avail swap_used io
    load=$(cut -d' ' -f1-3 /proc/loadavg 2>/dev/null || echo '?')
    avail=$(awk '/^MemAvailable:/ {printf "%d", $2/1024}' /proc/meminfo 2>/dev/null)
    swap_used=$(awk '/^SwapTotal:/ {t=$2} /^SwapFree:/ {f=$2} END {printf "%d", (t-f)/1024}' /proc/meminfo 2>/dev/null)
    io=$(awk '/^some/ {print $2}' /proc/pressure/io 2>/dev/null)
    echo "load ${load}, ${avail:-?} MB available, ${swap_used:-?} MB swap used${io:+, io stall ${io}}"
}

# ── Discord pipeline checklist ──────────────────────────────────────────────
# The deploy's Discord embed carries a live checklist of these stages, edited in
# place as each one starts (`stage <key>`), so the channel shows WHERE a deploy
# is — not just "deploying…" for six minutes. Coarser than step_start on
# purpose: these are the phases a human cares about. `stage_note` adds detail to
# the current line (the bake countdown, a rollback reason). Progress edits are
# ONE short best-effort request each — never curl_retry — so a slow or down
# Discord can't stretch a deploy; the final update_deploy_status keeps retries.
STAGE_KEYS=(fetch pull migrate services swap bake health)
STAGE_LABELS=("Fetch code" "Pull images" "Migrate database" "Start services" "Swap web (blue/green)" "Smoke test + bake" "Health checks")
STAGE_CUR=-1
STAGE_T0=0
STAGE_DUR=()
STAGE_NOTE=""
# Progress edits wait until send_deploy_started has announced THIS commit — the
# fetch stage runs before the reset, when HEAD is still the previous release.
DEPLOY_ANNOUNCED=0

fmt_dur() {
    if [ "$1" -ge 60 ]; then printf '%dm %02ds' $(($1 / 60)) $(($1 % 60)); else printf '%ds' "$1"; fi
}

# stage_fields_json <running|success|fail|rolledback> — the embed's fields: the kept CI line, then the Pipeline.
stage_fields_json() {
    local state="$1" i icon line lines="" now
    now="${STAGE_NOW:-$(date +%s)}"
    for i in "${!STAGE_KEYS[@]}"; do
        if [ "$STAGE_CUR" -lt 0 ] || [ "$i" -gt "$STAGE_CUR" ]; then
            line="⬜ ${STAGE_LABELS[$i]}"
        elif [ "$i" -lt "$STAGE_CUR" ]; then
            line="✅ ${STAGE_LABELS[$i]} · $(fmt_dur "${STAGE_DUR[$i]:-0}")"
        else
            case "$state" in
                success) icon="✅" ;; fail) icon="❌" ;; rolledback) icon="↩️" ;; *) icon="🔄" ;;
            esac
            line="${icon} ${STAGE_LABELS[$i]}"
            [ "$state" != "running" ] && line="${line} · $(fmt_dur $((now - STAGE_T0)))"
            [ -n "$STAGE_NOTE" ] && line="${line} · ${STAGE_NOTE}"
        fi
        lines="${lines}${lines:+\\n}${line}"
    done
    printf '[%s{"name":"Pipeline","value":"%s"}]' "${DEPLOY_CI_FIELD:+$DEPLOY_CI_FIELD,}" "$lines"
}

discord_progress() {
    [ -n "$DISCORD_WEBHOOK" ] && [ -n "$DEPLOY_MSG_ID" ] && [ "$DEPLOY_ANNOUNCED" = 1 ] || return 0
    [ "$STAGE_CUR" -ge 0 ] || return 0
    # Once the result is reported (the bake goes on after `validated`), a progress edit would turn the final card back
    # into a running checklist.
    [ "$DEPLOY_REPORTED" = 0 ] || return 0
    local env_label payload
    env_label=$(echo "$ENVIRONMENT" | tr '[:lower:]' '[:upper:]')
    payload=$(printf '{"embeds":[{"title":"%s","description":"%s","color":%d,"fields":%s,"footer":{"text":"%s · elapsed %s"}}]}' \
        "[$env_label] Commit $DEPLOY_SHORT_HASH - deploying · $((STAGE_CUR + 1))/${#STAGE_KEYS[@]} ${STAGE_LABELS[$STAGE_CUR]}" \
        "$DEPLOY_COMMIT_MSG" 10181046 "$(stage_fields_json running)" "$DEPLOY_AUTHOR" \
        "$(fmt_dur $(( $(date +%s) - DEPLOY_START_TIME )))")
    curl -s -o /dev/null --max-time 5 -X PATCH -H "Content-Type: application/json" \
        -d "$payload" "${DISCORD_WEBHOOK}/messages/${DEPLOY_MSG_ID}" 2>/dev/null || true
}

stage() {
    release_event "$1"
    local i now
    now=$(date +%s)
    for i in "${!STAGE_KEYS[@]}"; do
        [ "${STAGE_KEYS[$i]}" = "$1" ] || continue
        [ "$STAGE_CUR" -ge 0 ] && STAGE_DUR[STAGE_CUR]=$((now - STAGE_T0))
        STAGE_CUR=$i
        STAGE_T0=$now
        STAGE_NOTE=""
        discord_progress
        # The best-effort tail runs beside the bake (start_best_effort_tail).
        if [ "$1" = bake ]; then start_best_effort_tail; fi
        return 0
    done
}

# Stripped of JSON metacharacters: the note is spliced into the payload raw.
stage_note() {
    STAGE_NOTE=$(printf '%s' "$1" | tr -d '"\\')
    discord_progress
}

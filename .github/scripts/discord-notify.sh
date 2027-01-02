#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# Post or edit ONE Discord embed that tracks the push → build → deploy pipeline.
#
# GitHub Actions posts the embed at build-start (capturing the message id, which
# it then hands to the VPS in the trigger payload), and BOTH Actions and
# deploy.sh EDIT that same message — so the whole story lives in a single embed
# that evolves: 🟡 build started → 🔵 images pushed → 🟣 deploying on VPS →
# ✅ deployed / ❌ failed.
#
# Best-effort by design: Discord being unreachable must NEVER fail the build, so
# every path exits 0.
#
# Usage:
#   discord-notify.sh post         <color> <title> <description> <footer>
#   discord-notify.sh card         <color> <title> <description> <footer>
#   discord-notify.sh edit         <color> <title> <description> <footer>
#   discord-notify.sh edit-or-post <color> <title> <description> <footer>
#
# `card` opens the commit's pipeline embed. A commit can deploy twice (i18n-translate.yml redeploys a merge once its
# strings are translated; a run can be re-run), and each deploy used to post its own embed: `card` edits the one the
# commit's earlier deploy posted, and posts only when there is none. The id is left as a notice annotation titled
# "Discord card" on the job's check run, where the next deploy of the commit looks. `post` is for a separate alert.
#
# `edit-or-post` edits the tracked embed when DISCORD_MSG_ID is set, else posts a
# fresh message. Use it for failure/stall alerts: if the build job died (or was
# cancelled) before it ever posted the 🟡 embed there is no id to edit, but the
# error must still reach Discord instead of silently vanishing.
#
# Env:
#   DISCORD_WEBHOOK_URL  when unset the script no-ops (the feature is simply off)
#   GH_TOKEN             `card` only, checks:read: finds the earlier embed; without it a new one is posted
#   DISCORD_MSG_ID       required for `edit`; `post` and `card` append it to $GITHUB_ENV so
#                        later steps (and the trigger payload) can read it
#   DISCORD_FIELDS       optional JSON array of embed fields (the CI checklist —
#                        see ci-checklist.sh); omitted from the embed when unset
# ─────────────────────────────────────────────────────────────────────────────
set -uo pipefail

mode="${1:-}"
color="${2:-0}"
title="${3:-}"
description="${4:-}"
footer="${5:-}"

if [ -z "${DISCORD_WEBHOOK_URL:-}" ]; then
    echo "DISCORD_WEBHOOK_URL not set — skipping Discord notification."
    exit 0
fi

fields="${DISCORD_FIELDS:-[]}"
jq -e 'type == "array"' <<<"$fields" >/dev/null 2>&1 || fields='[]'

payload=$(jq -nc \
    --arg t "$title" \
    --arg d "$description" \
    --arg f "$footer" \
    --argjson c "$color" \
    --argjson fl "$fields" \
    '{embeds:[{title:$t, description:$d, color:$c, footer:{text:$f}} + (if ($fl | length) > 0 then {fields:$fl} else {} end)]}') || {
    echo "Could not build Discord payload — skipping."
    exit 0
}

# The embed an earlier deploy of this commit posted, from its jobs' check runs; empty when there is none. A push's first
# attempt is the commit's first deploy, so it does not ask: that is the path where seconds count.
earlier_card() {
    [ -n "${GH_TOKEN:-}" ] && [ -n "${GITHUB_SHA:-}" ] || return 0
    [ "${GITHUB_EVENT_NAME:-}" != push ] || [ "${GITHUB_RUN_ATTEMPT:-1}" != 1 ] || return 0
    local name run
    for name in build release-promoted deploy-gate; do
        gh api "repos/${GITHUB_REPOSITORY}/commits/${GITHUB_SHA}/check-runs?check_name=${name}&filter=all&per_page=100" \
            --jq '.check_runs[] | select(.output.annotations_count > 0) | .id' 2>/dev/null || true
    done | sort -rn | head -n 5 | while read -r run; do
        gh api "repos/${GITHUB_REPOSITORY}/check-runs/${run}/annotations?per_page=50" \
            --jq '.[] | select(.title == "Discord card") | .message' 2>/dev/null || true
    done | grep -E '^[0-9]{5,25}$' | head -n 1
}

if [ "$mode" = card ]; then
    mode=post
    card=1
    id=$(earlier_card || true)
    if [ -n "$id" ]; then
        # Without the earlier deploy's log, which deploy.sh attached. A deleted message answers 404: post a new one.
        code=$(curl -sS --max-time 15 -o /dev/null -w '%{http_code}' -X PATCH "${DISCORD_WEBHOOK_URL}/messages/${id}" \
            -H 'Content-Type: application/json' -d "$(jq -c '. + {attachments: []}' <<<"$payload")" 2>/dev/null) || code=000
        if [ "$code" != 404 ]; then
            [ -z "${GITHUB_ENV:-}" ] || echo "DISCORD_MSG_ID=$id" >> "$GITHUB_ENV"
            echo "::notice title=Discord card::$id"
            echo "Reopened Discord message ${id} (HTTP ${code})."
            exit 0
        fi
    fi
fi

case "$mode" in
    post)
        # ?wait=true makes Discord return the created message so we can grab its id.
        resp=$(curl -sS --max-time 15 -X POST "${DISCORD_WEBHOOK_URL}?wait=true" \
            -H 'Content-Type: application/json' -d "$payload" 2>/dev/null) || {
            echo "Discord POST failed — continuing."
            exit 0
        }
        id=$(printf '%s' "$resp" | jq -r '.id // empty' 2>/dev/null || true)
        if [ -n "$id" ] && [ -n "${GITHUB_ENV:-}" ]; then
            echo "DISCORD_MSG_ID=$id" >> "$GITHUB_ENV"
        fi
        if [ -n "$id" ] && [ "${card:-0}" = 1 ]; then echo "::notice title=Discord card::$id"; fi
        echo "Posted Discord message ${id:-<none>}."
        ;;
    edit)
        if [ -z "${DISCORD_MSG_ID:-}" ]; then
            echo "No DISCORD_MSG_ID to edit — skipping."
            exit 0
        fi
        curl -sS --max-time 15 -X PATCH "${DISCORD_WEBHOOK_URL}/messages/${DISCORD_MSG_ID}" \
            -H 'Content-Type: application/json' -d "$payload" >/dev/null 2>&1 ||
            echo "Discord PATCH failed — continuing."
        echo "Edited Discord message ${DISCORD_MSG_ID}."
        ;;
    edit-or-post)
        # Edit the tracked pipeline embed if we know its id; otherwise POST a fresh
        # one so the alert is never lost when the build job died before posting 🟡.
        if [ -n "${DISCORD_MSG_ID:-}" ]; then
            curl -sS --max-time 15 -X PATCH "${DISCORD_WEBHOOK_URL}/messages/${DISCORD_MSG_ID}" \
                -H 'Content-Type: application/json' -d "$payload" >/dev/null 2>&1 ||
                echo "Discord PATCH failed — continuing."
            echo "Edited Discord message ${DISCORD_MSG_ID}."
        else
            curl -sS --max-time 15 -X POST "$DISCORD_WEBHOOK_URL" \
                -H 'Content-Type: application/json' -d "$payload" >/dev/null 2>&1 ||
                echo "Discord POST failed — continuing."
            echo "Posted new Discord message (no id to edit)."
        fi
        ;;
    *)
        echo "Usage: discord-notify.sh {post|card|edit|edit-or-post} <color> <title> <description> <footer>" >&2
        exit 0
        ;;
esac

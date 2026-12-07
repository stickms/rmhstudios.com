#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# Print the one-line Discord description for a commit: the PR title beside its
# number, the number linked to the pull request on GitHub.
#
#   squash merge   "Fix the thing (#2082)"                    → [#2082](…/pull/2082) — Fix the thing
#   merge commit   "Merge pull request #2079 from owner/br"
#                  + body "Fix the thing"                     → [#2079](…/pull/2079) — Fix the thing
#   anything else  "Direct push"                              → Direct push
#
# Reads git only (no API call, no token), so it works in Actions and on the VPS.
# Output is Discord markdown, unescaped: callers JSON-encode it.
#
# Usage: commit-summary.sh [rev]   (default HEAD)
# Env:   REPO_URL  default $GITHUB_SERVER_URL/$GITHUB_REPOSITORY, else the
#                  production repository
# ─────────────────────────────────────────────────────────────────────────────
set -uo pipefail

rev="${1:-HEAD}"
repo_url="${REPO_URL:-}"
if [ -z "$repo_url" ] && [ -n "${GITHUB_REPOSITORY:-}" ]; then
    repo_url="${GITHUB_SERVER_URL:-https://github.com}/${GITHUB_REPOSITORY}"
fi
repo_url="${repo_url:-https://github.com/stickms/rmhstudios.com}"

subject=$(git log -1 --pretty=%s "$rev" 2>/dev/null) || subject=""
[ -n "$subject" ] || { echo "(no commit message)"; exit 0; }

pr="" title=""
if [[ "$subject" =~ ^Merge\ pull\ request\ \#([0-9]+)\  ]]; then
    pr="${BASH_REMATCH[1]}"
    # GitHub puts the PR title on the first line of the merge commit's body.
    title=$(git log -1 --pretty=%b "$rev" 2>/dev/null | sed '/^[[:space:]]*$/d' | head -n1)
    [ -n "$title" ] || title="$subject"
elif [[ "$subject" =~ ^(.*)\ \(\#([0-9]+)\)$ ]]; then
    title="${BASH_REMATCH[1]}"
    pr="${BASH_REMATCH[2]}"
fi

# Discord rejects an embed description over 4096 characters; a subject is far
# shorter, but clip anyway so one odd commit can never stop the card updating.
if [ -n "$pr" ]; then
    printf '[#%s](%s/pull/%s) — %s\n' "$pr" "$repo_url" "$pr" "$(printf '%s' "$title" | cut -c1-300)"
else
    printf '%s\n' "$(printf '%s' "$subject" | cut -c1-300)"
fi

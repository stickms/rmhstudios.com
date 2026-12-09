#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# The CI half of the deploy embed's checklist (deploy.yml).
#
# The checks run as PARALLEL jobs (`ci`, `integration`, `go-test`, `build`; the first three
# are reusable-workflow calls, whose jobs list as "<caller> / <job>", matched by full name), so no single
# job knows the others' state — and several jobs editing one Discord message
# would overwrite each other's partial views. Instead the checklist is rendered
# from the GitHub API's view of THIS run's jobs and steps (the source of truth),
# and exactly one process — the `build` job's background watcher — edits the
# message. `deploy-gate` renders it once more for the final red/blue state.
#
# After a promoted push (deploy.yml's release-promoted ships the pull request's tested images) `ci`, `integration`
# and `build` are skipped, and their rows say so; nothing watches in the background then (the release takes seconds),
# and release-promoted renders the checklist once before its hand-off. The full check set then runs in
# ci-after-promotion.yml, a separate workflow run, so it has no rows here: the embed tracks what the release waits on,
# and the release does not wait on that run.
#
# Usage:
#   ci-checklist.sh fields   print {"fields":[…],"state":"running|success|failure"}
#   ci-checklist.sh watch    poll every 10s, edit the embed when the checklist
#                            changes, exit when every check has finished
#                            (or after WATCH_TIMEOUT seconds, default 1800)
#
# Env: GH_TOKEN (actions:read), GITHUB_REPOSITORY, GITHUB_RUN_ID; for `watch`
# also DISCORD_WEBHOOK_URL / DISCORD_MSG_ID / COMMIT_SHORT / COMMIT_MSG /
# COMMIT_AUTHOR / BUILD_START_EPOCH. Best-effort like discord-notify.sh: it
# never fails the job.
# ─────────────────────────────────────────────────────────────────────────────
set -uo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# Each row: label, job name, step name, and which duration to show — "step"
# (just that step) or "job" (the whole job: setup + build + the check, i.e. how
# long the deploy actually waited on it). The two test rows use "job": their
# step alone is seconds (the integration suite is ~4 s of HTTP against a local
# server) while the job around it is minutes. Typecheck/Lint share `ci` with
# the unit tests, whose row carries that job's total; Images keeps its step
# time because the build job also waits for the other checks. A step that
# never ran because its job died earlier takes the job's conclusion, so a
# failed install cannot leave a row spinning forever.
CHECKLIST_JQ='
def row($label; $job; $step; $timing):
  ((.jobs | map(select(.name == $job)) | first) // {status: "queued", steps: []}) as $j
  | (($j.steps // []) | map(select(.name == $step)) | first) as $s
  | (if $s and ($s.status == "completed" or $j.status != "completed") then $s
     elif $j.status == "completed" then {status: "completed", conclusion: $j.conclusion}
     else {status: "queued"} end) as $r
  | (if $timing == "job" then $j else $r end) as $t
  # A check step its own job skipped on purpose (go-test skips Bazel when a push
  # touches no Go) is done, not pending: once the job passed, the row is a pass,
  # labelled as such, rather than a ⏭️ that reads as "never ran".
  | (($r.status == "completed" and $r.conclusion == "skipped"
      and $j.status == "completed" and $j.conclusion == "success")) as $unneeded
  | {label: (if $unneeded then $label + " (no changes)" else $label end),
     status: $r.status, conclusion: (if $unneeded then "success" else $r.conclusion end),
     secs: (if $r.status == "completed" and $t.started_at and $t.completed_at
            then (($t.completed_at | fromdate) - ($t.started_at | fromdate)) else null end)};
def icon:
  if .status != "completed" then (if .status == "in_progress" then "🔄" else "⬜" end)
  elif .conclusion == "success" then "✅"
  elif .conclusion == "skipped" then "⏭️"
  elif .conclusion == "cancelled" then "⏹️"
  else "❌" end;
def dur:
  if .secs == null then ""
  elif .secs >= 60 then " · \(.secs / 60 | floor)m \(.secs % 60 | tostring | if length == 1 then "0" + . else . end)s"
  else " · \(.secs)s" end;
# The unit shards are read from the run, not listed by hand: the rows used to name
# "ci / test (1/2)" and "(2/2)" after ci-checks.yml went to three shards, so those
# rows matched no job and sat at ⬜ forever. A matrix that was skipped lists one
# job with the unexpanded "${{ matrix.shard }}" name; it is not a shard.
([.jobs[].name | select(startswith("ci / test (") and (contains("${{") | not))] | unique) as $shards
# A promoted push (deploy.yml) skips `ci`, so its matrix is that one unexpanded job: the row shows it skipped.
| ([.jobs[].name | select(startswith("ci / test ("))] | first) as $anyShard
# A promoted push ships the pull request'"'"'s tested images from release-promoted instead of building (build is skipped);
# the Images row then follows that job'"'"'s verdict step, which fails when the push is blocked (go-test, the assets or a
# malformed digest) and comes before its hand-off to the VPS.
| (.jobs | map(select(.name == "release-promoted" and .conclusion != "skipped")) | length > 0) as $promoted
| [ row("Typecheck"; "ci / typecheck"; "Typecheck"; "step"),
  row("Lint"; "ci / lint"; "Lint"; "step"),
  row("Lint ratchets"; "ci / lint"; "Accessibility ratchet (jsx-a11y findings only go down)"; "step"),
  (if ($shards | length) > 0
   then $shards[] as $n | row("Unit tests " + ($n | ltrimstr("ci / test (") | rtrimstr(")")); $n; "Test"; "job")
   else row("Unit tests"; ($anyShard // "ci / test (1/3)"); "Test"; "job") end),
  row("Dependency audit"; "ci / audit"; "Production dependency audit"; "step"),
  row("Integration tests"; "integration / integration"; "Integration tests"; "job"),
  row("Go tests"; "go-test / go-test"; "build + test (bazel)"; "job"),
  row("Candidate smoke"; "build"; "Smoke the published production images"; "step"),
  (if $promoted
   then row("Images promoted (tested on the pull request)"; "release-promoted"; "Decide whether this push ships"; "step")
   else row("Images built + pushed"; "build"; "Build + push the images (bake, single graph; exchange is rmx-server)"; "step") end) ]
| { fields: [{name: "CI", value: (map("\(icon) \(.label)\(dur)") | join("\n"))}],
    state: (if any(.[]; .status == "completed" and .conclusion != "success" and .conclusion != "skipped") then "failure"
            elif all(.[]; .status == "completed") then "success"
            else "running" end) }'

render() {
    gh api "repos/${GITHUB_REPOSITORY}/actions/runs/${GITHUB_RUN_ID}/jobs?per_page=100" 2>/dev/null |
        jq -c "$CHECKLIST_JQ" 2>/dev/null
}

case "${1:-}" in
    fields)
        out=$(render) || out=""
        [ -n "$out" ] || out='{"fields":[],"state":"running"}'
        printf '%s\n' "$out"
        ;;
    watch)
        deadline=$(( $(date +%s) + ${WATCH_TIMEOUT:-1800} ))
        last=""
        while [ "$(date +%s)" -lt "$deadline" ]; do
            out=$(render) || out=""
            if [ -n "$out" ] && [ "$out" != "$last" ]; then
                last="$out"
                state=$(jq -r '.state' <<<"$out")
                elapsed=$(( $(date +%s) - ${BUILD_START_EPOCH:-$(date +%s)} ))
                dur="$(( elapsed / 60 ))m $(( elapsed % 60 ))s"
                case "$state" in
                    success) color=3447003;  title="🔵 [PRODUCTION] Commit ${COMMIT_SHORT:-} — checks passed + images pushed in ${dur}, handing off to the VPS…" ;;
                    failure) color=15158332; title="🔴 [PRODUCTION] Commit ${COMMIT_SHORT:-} — a check failed; nothing will ship" ;;
                    *)       color=16776960; title="🟡 [PRODUCTION] Commit ${COMMIT_SHORT:-} — building + checking…" ;;
                esac
                DISCORD_FIELDS=$(jq -c '.fields' <<<"$out") \
                    bash "$SCRIPT_DIR/discord-notify.sh" edit "$color" "$title" "${COMMIT_MSG:-}" "${COMMIT_AUTHOR:-}" >/dev/null
                [ "$state" != "running" ] && exit 0
            fi
            sleep 10
        done
        echo "ci-checklist: gave up after ${WATCH_TIMEOUT:-1800}s"
        ;;
    *)
        echo "Usage: ci-checklist.sh {fields|watch}" >&2
        ;;
esac
exit 0

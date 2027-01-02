#!/usr/bin/env bash
# For a deploy that may not ship: prints `superseded` when a newer push merely cancelled it, else `fail`.
#
# Usage: blocked-or-superseded.sh <needed job's result>...
#
# superseded takes all three: no needed job failed, one was cancelled, and a newer deploy.yml run exists on main. The
# last tells a newer push from a run cancelled by hand, or a job its own time limit ended. Any doubt says `fail`.
# Env: GH_TOKEN (actions:read), GITHUB_REPOSITORY, GITHUB_RUN_NUMBER.
set -uo pipefail

state=fail
case " $* " in
    *" failure "*) ;;
    *" cancelled "*)
        newest=$(gh api "repos/${GITHUB_REPOSITORY}/actions/workflows/deploy.yml/runs?branch=main&per_page=20" \
            --jq '[.workflow_runs[].run_number] | max' 2>/dev/null) || newest=""
        if [[ "$newest" =~ ^[0-9]+$ ]] && [ "$newest" -gt "${GITHUB_RUN_NUMBER:-$newest}" ]; then state=superseded; fi
        ;;
esac
echo "$state"

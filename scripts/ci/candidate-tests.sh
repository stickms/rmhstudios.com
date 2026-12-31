#!/usr/bin/env bash
# The candidate images' three checks, run at once instead of one after another (.github/actions/candidate-test):
#   - the production smoke (scripts/ci/candidate-smoke.sh) in the background, on its own Postgres container and ports
#     (SMOKE_PG_PORT 5433, SMOKE_PORT 7006), so it never shares a database or a port with the suite;
#   - the exchange image's refusal without its secret, a few seconds;
#   - the integration suite against the web image (scripts/ci/integration-against-image.sh) in the foreground, on
#     5432 and 7005 as ci-checks.yml's `integration` job has them; its output streams to the step log.
# Each check writes its own log under $RUNNER_TEMP/candidate-tests; the smoke's and the exchange check's are printed
# afterwards, each in its own group, with one line per check saying how it ended. The step fails when any check
# failed, and every check runs to its end first, so one failure never hides another.
#
#   candidate-tests.sh prepare   starts the smoke's Postgres on SMOKE_PG_PORT (the action does this before setup-deps)
#   candidate-tests.sh           runs the three checks
#
# Needs IMAGE_WEB, IMAGE_FULL, IMAGE_EXCHANGE, GIT_SHA, WEB_REF and EXCHANGE_REF (WEB_DIGEST and FULL_DIGEST for
# pushed images); the smoke and integration scripts can be replaced (CANDIDATE_SMOKE_SCRIPT,
# CANDIDATE_INTEGRATION_SCRIPT) for lib/__tests__/ci-promotion.test.ts.
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
smoke_script="${CANDIDATE_SMOKE_SCRIPT:-$here/candidate-smoke.sh}"
integration_script="${CANDIDATE_INTEGRATION_SCRIPT:-$here/integration-against-image.sh}"
export SMOKE_PG_PORT="${SMOKE_PG_PORT:-5433}" SMOKE_PORT="${SMOKE_PORT:-7006}"
run_shared_checks=true
if [ -n "${INTEGRATION_SHARD:-}" ] && [ "${INTEGRATION_SHARD%%/*}" != 1 ]; then
  run_shared_checks=false
fi
if [ "${1:-}" = prepare ]; then
  if [ "$run_shared_checks" = true ]; then exec bash "$smoke_script" prepare; fi
  exit 0
fi
: "${IMAGE_EXCHANGE:?}" "${WEB_REF:?}" "${EXCHANGE_REF:?}"
logs="${RUNNER_TEMP:-$(mktemp -d)}/candidate-tests"
mkdir -p "$logs"

smoke_pid=
printed=true
show_smoke() { [ "$printed" = true ] || { echo "--- production smoke (so far) ---"; cat "$logs/smoke.log" 2>/dev/null || true; }; }
trap show_smoke EXIT

exchange=0
smoke=0
if [ "$run_shared_checks" = true ]; then
  printed=false
  bash "$smoke_script" > "$logs/smoke.log" 2>&1 &
  smoke_pid=$!

  exchange_check() {
    local out
    out=$(docker run --rm "$EXCHANGE_REF" 2>&1) && { echo "expected a refusal, got: $out"; return 1; }
    echo "$out" | grep -q 'RMX_INTERNAL_SECRET is required' || { echo "unexpected output: $out"; return 1; }
    echo "rmx-server refused to start without RMX_INTERNAL_SECRET"
    docker image ls --digests "${IMAGE_EXCHANGE}" --format 'exchange image: {{.Size}}'
  }
  exchange_check > "$logs/exchange.log" 2>&1 || exchange=$?
fi

integration=0
bash "$integration_script" || integration=$?

if [ "$run_shared_checks" = true ]; then
  wait "$smoke_pid" || smoke=$?
  printed=true
  for check in smoke exchange; do
    echo "::group::${check} log"
    cat "$logs/${check}.log"
    echo "::endgroup::"
  done
fi
verdict() { if [ "$2" = 0 ]; then echo "ok      $1"; else echo "FAILED  $1 (exit $2)"; fi; }
if [ "$run_shared_checks" = true ]; then
  verdict 'production smoke (candidate-smoke.sh)' "$smoke"
  verdict 'exchange refuses without its secret' "$exchange"
else
  echo "skipped production smoke and exchange check (runs on integration shard 1)"
fi
verdict 'integration suite against the web image' "$integration"
for check in "smoke:$smoke" "exchange:$exchange" "integration:$integration"; do
  [ "${check#*:}" = 0 ] || echo "::error::candidate ${check%%:*} check failed (exit ${check#*:})"
done
[ "$smoke" = 0 ] && [ "$exchange" = 0 ] && [ "$integration" = 0 ]

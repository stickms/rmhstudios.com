#!/usr/bin/env bash
# The integration suite (vitest.integration.config.ts, testing/integration/) against a production web IMAGE, not a
# runner build: candidate-image.yml runs it on the pull request's candidate, so a tree's `tree-<tree>` tag (which lets
# deploy.yml ship those images without rebuilding) is only ever added to images this suite passed against.
#
#   WEB_REF=ghcr.io/stickms/rmhstudios-app@sha256:… bash scripts/ci/integration-against-image.sh
#
# Mirrors ci-checks.yml's `integration` job: the same Postgres (pgvector/pgvector:pg16) and Redis (redis:7.4-alpine,
# the casino restart test's table store), `prisma migrate deploy` before the app starts, the same app environment
# including the fake DeepSeek port, readiness on /api/ready, then `pnpm test:integration` from the runner (its
# node_modules come from setup-deps). Where it differs, and why:
#   - The migration runs from the image (its own prisma CLI), as candidate-smoke.sh and deploy.sh do.
#   - The app runs as the image's process (server/web-cluster.mjs) with NITRO_CLUSTER_WORKERS=1, so it is ONE server
#     process, as the runner's `node .output/server/index.mjs` was: rate limits and the tier cache are per process
#     (lib/rate-limit.ts), and the suite budgets its requests against one process's counters.
#   - Inside the container the database is 127.0.0.1, not localhost: Alpine may resolve localhost to ::1 first, and
#     Postgres is published on 127.0.0.1 only. The tests on the runner keep DATABASE_URL as the job had it.
# Needs Docker and node_modules; leaves nothing running.
set -euo pipefail
: "${WEB_REF:?WEB_REF must name the web image to test}"

# ci-checks.yml `integration` env, unchanged.
export NODE_OPTIONS="${NODE_OPTIONS:---max-old-space-size=8192}"
export DATABASE_URL=postgresql://postgres:postgres@localhost:5432/rmh
export BETTER_AUTH_SECRET=ci-integration-not-a-real-secret-00000000000
export BETTER_AUTH_URL=http://localhost:7005
export PORT=7005
export MEDSCHOOLS_DEDUPE_SECRET=ci-integration-medschools-dedupe-0123456789
export INTEGRATION_BASE_URL=http://localhost:7005
export INTEGRATION_AI_FAKE_PORT=7798
export INTEGRATION_REDIS_STATE_URL=redis://127.0.0.1:6379
export STRIPE_WEBHOOK_SECRET=whsec_ci_integration_not_a_real_secret
export STRIPE_STARTER_PRICE_ID=price_ci_starter
export STRIPE_PRO_PRICE_ID=price_ci_pro

pg=integration-pg
redis=integration-redis
web=integration-web
log_dir="${RUNNER_TEMP:-$(mktemp -d)}"
cleanup() {
  status=$?
  if [ "$status" != 0 ]; then
    echo "--- web container log (last 200 lines) ---"
    docker logs "$web" 2>&1 | tail -200 || true
  fi
  docker rm -f "$web" "$pg" "$redis" >/dev/null 2>&1 || true
  exit "$status"
}
trap cleanup EXIT
docker rm -f "$web" "$pg" "$redis" >/dev/null 2>&1 || true

docker run -d --name "$pg" -p 127.0.0.1:5432:5432 \
  -e POSTGRES_USER=postgres -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB=rmh pgvector/pgvector:pg16 >/dev/null
docker run -d --name "$redis" -p 127.0.0.1:6379:6379 \
  redis:7.4-alpine redis-server --appendonly yes --maxmemory-policy noeviction >/dev/null

wait_for() {
  local what=$1; shift
  for i in $(seq 1 60); do
    if "$@" >/dev/null 2>&1; then echo "$what ready (${i}s into the wait)"; return 0; fi
    sleep 1
  done
  echo "$what never became ready" >&2
  return 1
}
wait_for postgres docker exec "$pg" pg_isready -U postgres -h 127.0.0.1

# The app's environment: the job's, with the database at 127.0.0.1 (see the header).
app_env=(
  -e DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:5432/rmh
  -e BETTER_AUTH_SECRET -e BETTER_AUTH_URL -e PORT -e MEDSCHOOLS_DEDUPE_SECRET
  -e STRIPE_WEBHOOK_SECRET -e STRIPE_STARTER_PRICE_ID -e STRIPE_PRO_PRICE_ID
)
docker run --rm --network host "${app_env[@]}" --entrypoint node "$WEB_REF" node_modules/prisma/build/index.js migrate deploy
wait_for redis sh -c "docker exec $redis redis-cli ping | grep -q PONG"

# A placeholder, not a secret: it makes `isAiConfigured()` true and sends every model call to the fake provider the
# Q&A integration test hosts on INTEGRATION_AI_FAKE_PORT. Nothing here can reach api.deepseek.com.
docker run -d --name "$web" --network host "${app_env[@]}" \
  -e NITRO_CLUSTER_WORKERS=1 \
  -e DEEPSEEK_API_KEY=integration-fake -e DEEPSEEK_BASE_URL="http://127.0.0.1:${INTEGRATION_AI_FAKE_PORT}/v1" \
  "$WEB_REF" >/dev/null
ready=false
for i in $(seq 1 90); do
  if curl -fs -o /dev/null --max-time 3 "$INTEGRATION_BASE_URL/api/ready"; then echo "server ready after ${i}s"; ready=true; break; fi
  if [ "$(docker inspect -f '{{.State.Running}}' "$web" 2>/dev/null)" != true ]; then echo "the web container exited" >&2; break; fi
  sleep 1
done
[ "$ready" = true ] || { echo "server did not become ready" >&2; exit 1; }

pnpm test:integration 2>&1 | tee "$log_dir/integration-against-image.log"

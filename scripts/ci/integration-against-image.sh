#!/usr/bin/env bash
# The integration suite (vitest.integration.config.ts, testing/integration/) against a production web IMAGE, not a
# runner build: candidate-image.yml runs it on the pull request's candidate, so the ci/candidate-* statuses (the digests
# deploy.yml may ship without rebuilding) are only ever posted for images this suite passed against.
#
#   WEB_REF=ghcr.io/stickms/rmhstudios-app@sha256:… bash scripts/ci/integration-against-image.sh
#   bash scripts/ci/integration-against-image.sh prepare ghcr.io/stickms/rmhstudios-app:latest
#
# `prepare` (candidate-image.yml's test job starts it in the background while build builds) starts the suite's Postgres
# and migrates it with main's released image, whose migrations are almost all the candidate's: the run that follows
# reuses that database, and the candidate's own migration run applies only what the pull request adds, as it would on
# the production database. Applying all 560-odd migrations from scratch took about 9 s of the required check's path.
# Main's image is used only when every file of its drizzle/ is in this checkout's, byte for byte (a re-run
# days later can meet a newer `latest`, and a pull request can edit or remove an old migration): otherwise the
# database is left empty and the candidate migrates it from scratch, as before. A prepare that failed, or is still
# running after PREPARE_WAIT_SECONDS (120), is stopped with everything it started and the run starts a fresh database. The from-scratch path
# runs every night in ci-checks.yml's `integration` job, which builds the app and migrates an empty database.
#
# Mirrors ci-checks.yml's `integration` job: the same Postgres (pgvector/pgvector:pg16), `scripts/db/migrate.mjs` before
# the app starts, the same app environment including the fake DeepSeek port, readiness on /api/ready, then
# `pnpm test:integration` from the runner (its node_modules come from setup-deps). The casino restart test is not in
# that suite (vitest.integration.config.ts): it never reaches the app, so it runs in ci-checks.yml's `casino-restart`
# job instead of here, where it was 65 s of a 90 s run spent on nothing the image does. Where it differs, and why:
#   - The migration runs from the image (its own scripts and SQL), as candidate-smoke.sh and deploy.sh do.
#   - The app runs as the image's process (server/web-cluster.mjs) with NITRO_CLUSTER_WORKERS=1, so it is ONE server
#     process, as the runner's `node .output/server/index.mjs` was: rate limits and the tier cache are per process
#     (lib/rate-limit.ts), and the suite budgets its requests against one process's counters.
#   - Inside the container the database is 127.0.0.1, not localhost: Alpine may resolve localhost to ::1 first, and
#     Postgres is published on 127.0.0.1 only. The tests on the runner keep DATABASE_URL as the job had it.
# Needs Docker and node_modules; leaves nothing running (`prepare` leaves the database for the run).
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
migrations_dir="${MIGRATIONS_DIR:-$here/../../drizzle}"
# What `prepare` left for the run: its state (running, migrated, empty or failed) and its pid. RUNNER_TEMP is the same
# directory in every step of a job.
state_dir="${INTEGRATION_STATE_DIR:-${RUNNER_TEMP:-/tmp}}"
state="$state_dir/integration-pg.state"
[ "${1:-}" = prepare ] || : "${WEB_REF:?WEB_REF must name the web image to test}"

# ci-checks.yml `integration` env, unchanged.
export NODE_OPTIONS="${NODE_OPTIONS:---max-old-space-size=8192}"
export DATABASE_URL=postgresql://postgres:postgres@localhost:5432/rmh
export BETTER_AUTH_SECRET=ci-integration-not-a-real-secret-00000000000
export BETTER_AUTH_URL=http://localhost:7005
export PORT=7005
export MEDSCHOOLS_DEDUPE_SECRET=ci-integration-medschools-dedupe-0123456789
export INTEGRATION_BASE_URL=http://localhost:7005
export INTEGRATION_AI_FAKE_PORT=7798
export INTEGRATION_OSM_FAKE_PORT=7797
export STRIPE_WEBHOOK_SECRET=whsec_ci_integration_not_a_real_secret
export STRIPE_STARTER_PRICE_ID=price_ci_starter
export STRIPE_PRO_PRICE_ID=price_ci_pro

pg=integration-pg
web=integration-web
redis=integration-redis
compared=integration-web-redis
prepare_migrate=integration-prepare-migrate

run_postgres() {
  docker run -d --name "$pg" -p 127.0.0.1:5432:5432 \
    -e POSTGRES_USER=postgres -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB=rmh pgvector/pgvector:pg16 >/dev/null
}
# A stopped prepare's own `docker run` of this container can still be in flight (its request sent, or the pgvector pull
# shared with this one) and take the name first: then that container is removed and this one created once more.
start_postgres() {
  docker rm -f "$web" "$pg" "$prepare_migrate" >/dev/null 2>&1 || true
  if ! run_postgres; then
    echo "could not create $pg; removing whatever holds the name and trying once more"
    docker rm -f "$pg" >/dev/null 2>&1 || true
    run_postgres
  fi
  wait_for postgres docker exec "$pg" pg_isready -U postgres -h 127.0.0.1
}

# Every process under $1, children before their own children.
descendants() {
  local child
  for child in $(pgrep -P "$1" 2>/dev/null); do
    echo "$child"
    descendants "$child"
  done
}

wait_for() {
  local what=$1; shift
  for i in $(seq 1 60); do
    if "$@" >/dev/null 2>&1; then echo "$what ready (${i}s into the wait)"; return 0; fi
    sleep 1
  done
  echo "$what never became ready" >&2
  return 1
}

# The app's environment: the job's, with the database at 127.0.0.1 (see the header).
app_env=(
  -e DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:5432/rmh
  -e BETTER_AUTH_SECRET -e BETTER_AUTH_URL -e PORT -e MEDSCHOOLS_DEDUPE_SECRET
  -e STRIPE_WEBHOOK_SECRET -e STRIPE_STARTER_PRICE_ID -e STRIPE_PRO_PRICE_ID
)

# Every file under drizzle/, with its sha256, from the checkout or (with an image) from that image's /app.
migration_sums() {
  if [ -n "${1:-}" ]; then
    docker run --rm --entrypoint sh "$1" -c 'cd /app/drizzle && find . -type f | LC_ALL=C sort | xargs sha256sum'
  else
    (cd "$migrations_dir" && find . -type f | LC_ALL=C sort | xargs sha256sum)
  fi
}

if [ "${1:-}" = prepare ]; then
  ref="${2:?prepare needs the image to migrate with}"
  echo running > "$state"
  echo $$ > "$state.pid"
  trap 'status=$?; [ "$status" = 0 ] || echo "failed (exit ${status})" > "$state"; exit "$status"' EXIT
  start_postgres
  image_sums=$(migration_sums "$ref")
  [ -n "$image_sums" ] || { echo "no migrations listed in $ref" >&2; exit 1; }
  extra=$(LC_ALL=C comm -23 <(LC_ALL=C sort <<< "$image_sums") <(migration_sums | LC_ALL=C sort))
  if [ -n "$extra" ]; then
    echo "$ref has migrations this checkout does not (or not byte for byte):"
    echo "$extra" | head -20
    echo "empty: ${ref}'s migrations differ from the checkout's" > "$state"
    exit 0
  fi
  docker run --rm --name "$prepare_migrate" --network host "${app_env[@]}" --entrypoint node "$ref" \
    scripts/db/migrate.mjs
  echo "migrated with $ref" > "$state"
  exit 0
fi

log_dir="${RUNNER_TEMP:-$(mktemp -d)}"
cleanup() {
  status=$?
  if [ "$status" != 0 ]; then
    echo "--- web container log (last 200 lines) ---"
    docker logs "$web" 2>&1 | tail -200 || true
    docker logs "$compared" 2>&1 | tail -50 || true
  fi
  docker rm -f "$compared" "$redis" >/dev/null 2>&1 || true
  docker rm -f "$web" "$pg" "$prepare_migrate" >/dev/null 2>&1 || true
  rm -f "$state" "$state.pid"
  exit "$status"
}
trap cleanup EXIT

# The database `prepare` left, when it finished and Postgres answers; otherwise a fresh one.
prepared=
if [ -f "$state" ]; then
  for _ in $(seq 1 "${PREPARE_WAIT_SECONDS:-120}"); do
    [ "$(cat "$state")" != running ] && break
    sleep 1
  done
  prepared=$(cat "$state")
  echo "prepared database: ${prepared}"
  case "$prepared" in
    migrated* | empty*)
      docker exec "$pg" pg_isready -U postgres -h 127.0.0.1 >/dev/null 2>&1 || { echo "its Postgres does not answer"; prepared=; } ;;
    running)
      # Its children too: a bash killed while it waits on a foreground command leaves that command running (a docker
      # run of the database, a migration), and its EXIT trap never runs. The tree is read before anything is
      # killed, since an orphan is no longer under the prepare.
      pid=$(cat "$state.pid" 2>/dev/null || true)
      if [[ "$pid" =~ ^[0-9]+$ ]] && grep -qa integration-against-image "/proc/$pid/cmdline" 2>/dev/null; then
        tree=$(descendants "$pid")
        # shellcheck disable=SC2086 # one pid per word
        kill "$pid" $tree 2>/dev/null || true
      fi
      prepared= ;;
    *) prepared= ;;
  esac
fi
if [ -z "$prepared" ]; then
  start_postgres
fi

docker run --rm --network host "${app_env[@]}" --entrypoint node "$WEB_REF" scripts/db/migrate.mjs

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

integration_args=()
if [ -n "${INTEGRATION_SHARD:-}" ]; then
  integration_args+=(--shard="$INTEGRATION_SHARD")
  echo "running integration shard ${INTEGRATION_SHARD}"
fi
pnpm test:integration "${integration_args[@]}" 2>&1 | tee "$log_dir/integration-against-image.log"

# Every endpoint takes the better part of an hour here. Each run compares a twelfth, and the next run the next one;
# RUST_API_PART=1/1 compares them all. Each integration shard compares its own quarter of that twelfth, so the shards
# finish together and none carries the whole comparison.
# What Rust answers of the API is compared with Node's (testing/integration/rust-api.test.ts, docs/rust-api.md). The two
# share a Redis in production, and only there can the test empty what they keep, so this run has one, and an app of its
# own beside it: the suite above was written for an app without. Node listens 10,000 above the app's port.
docker rm -f "$compared" "$redis" >/dev/null 2>&1 || true
docker run -d --name "$redis" -p 127.0.0.1:6379:6379 redis:7.4-alpine >/dev/null
wait_for redis docker exec "$redis" redis-cli ping
export REDIS_URL=redis://127.0.0.1:6379 PORT=7006 BETTER_AUTH_URL=http://localhost:7006
export INTEGRATION_BASE_URL=http://localhost:7006
docker rm -f "$web" >/dev/null 2>&1 || true
docker run -d --name "$compared" --network host "${app_env[@]}" -e REDIS_URL -e NITRO_CLUSTER_WORKERS=1 \
  -e OSM_NOMINATIM_URL="http://127.0.0.1:${INTEGRATION_OSM_FAKE_PORT}" \
  -e OSM_OSRM_URL="http://127.0.0.1:${INTEGRATION_OSM_FAKE_PORT}" \
  "$WEB_REF" >/dev/null
wait_for "the app with a Redis" curl -fs -o /dev/null --max-time 3 "$INTEGRATION_BASE_URL/api/ready"
# Until its database has answered, Rust leaves everything to Node.
rust_answers() {
  curl -fsS -o /dev/null -D - --max-time 3 "$INTEGRATION_BASE_URL/api/news/stories" | grep -qi '^server-timing:.*rust'
}
if ! wait_for "the API in Rust" rust_answers; then
  echo "::error title=The API in Rust answers nothing::Node answers /api/news/stories in the image. Look for [rmh-web] and [api] in the log below: they say why Rust left the API to it." >&2
  exit 1
fi
if [ -z "${RUST_API_PART:-}" ]; then
  shard_at="${INTEGRATION_SHARD:-}"; shard_of="${shard_at##*/}"; shard_at="${shard_at%%/*}"
  shard_at="${shard_at:-1}"; shard_of="${shard_of:-1}"
  RUST_API_PART="$(( (${GITHUB_RUN_NUMBER:-0} % 12) * shard_of + shard_at ))/$(( 12 * shard_of ))"
fi
export RUST_API_PART
echo "comparing part ${RUST_API_PART} of the endpoints in Rust with Node's"
if ! pnpm test:integration testing/integration/rust-api.test.ts 2>&1 | tee "$log_dir/rust-api-against-image.log"; then
  echo "::error title=Rust and Node answer differently::Part ${RUST_API_PART} of testing/integration/rust-api.test.ts. Each failure above names the endpoint, the reader and both answers. WEB_RS_API_OFF gives one endpoint back to Node." >&2
  exit 1
fi

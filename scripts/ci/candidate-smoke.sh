#!/usr/bin/env bash
# Runs the actual ARM64 Alpine candidate and production cluster primary.
#
# SMOKE_PG_PORT (5432) and SMOKE_PORT (7005) are the host ports of its Postgres and of the web cluster. The candidate
# tests (scripts/ci/candidate-tests.sh) move them to 5433 and 7006, so this runs beside the integration suite, which
# keeps 5432 and 7005; deploy.yml's smoke of main's images keeps the defaults.
set -euo pipefail
: "${IMAGE_WEB:?}" "${IMAGE_FULL:?}" "${GIT_SHA:?}"
pg_port="${SMOKE_PG_PORT:-5432}"
port="${SMOKE_PORT:-7005}"
[[ "$pg_port" =~ ^[0-9]+$ && "$port" =~ ^[0-9]+$ ]] || { echo "[smoke] bad SMOKE_PG_PORT/SMOKE_PORT" >&2; exit 2; }
name="candidate-${GIT_SHA:0:12}"
web_ref="${IMAGE_WEB}:${GIT_SHA}"
full_ref="${IMAGE_FULL}:${GIT_SHA}"
[ -z "${WEB_DIGEST:-}" ] || web_ref="${IMAGE_WEB}@${WEB_DIGEST}"
[ -z "${FULL_DIGEST:-}" ] || full_ref="${IMAGE_FULL}@${FULL_DIGEST}"
pg="${name}-pg"
work=$(mktemp -d)
collected=false
cleanup() {
  docker rm -f "$name" "$pg" >/dev/null 2>&1 || true
  # An early exit still shows what the background checks printed.
  [ "$collected" = true ] || cat "$work"/*.log 2>/dev/null || true
  rm -rf "$work"
}
# The workflows start `prepare` in the background, and the smoke run that follows starts Postgres itself when the
# container is not there yet. Both can be pulling the image at once (a node_modules cache hit makes the steps in
# between take seconds), so the second `docker run` can find the name taken by the first: that container is the one
# wanted, and only a container that is still missing is an error. Docker reserves the name before the container can
# be inspected, so the loser waits (up to PG_CONTAINER_WAIT_SECONDS, 30) for the winner's container to appear.
start_postgres() {
  local out
  out=$(docker run -d --name "$pg" -p "127.0.0.1:${pg_port}:5432" \
    -e POSTGRES_USER=postgres -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB=rmh pgvector/pgvector:pg16 2>&1) && return 0
  for _ in $(seq 1 "${PG_CONTAINER_WAIT_SECONDS:-30}"); do
    docker inspect "$pg" >/dev/null 2>&1 && return 0
    sleep 1
  done
  docker inspect "$pg" >/dev/null 2>&1 && return 0
  echo "$out" >&2
  return 1
}
if [ "${1:-}" = prepare ]; then start_postgres; exit 0; fi
trap cleanup EXIT
docker inspect "$pg" >/dev/null 2>&1 || start_postgres
# Start both image pulls now, alongside Postgres coming up. The published images are not in the local daemon
# (bake --push does not load them), and the full image used to be pulled only at the very end. A PR's
# --load build already has them locally, so nothing is pulled there.
pull_if_missing() { docker image inspect "$1" >/dev/null 2>&1 || docker pull -q "$1" >/dev/null; }
pull_if_missing "$web_ref" & pull_web=$!
pull_if_missing "$full_ref" & pull_full=$!
for _ in $(seq 1 60); do
  docker exec "$pg" pg_isready -U postgres >/dev/null 2>&1 && break
  sleep 1
done
envs=(-e "DATABASE_URL=postgresql://postgres:postgres@127.0.0.1:${pg_port}/rmh"
  -e BETTER_AUTH_SECRET=ci-candidate-not-a-runtime-secret-0000000000
  -e "BETTER_AUTH_URL=http://localhost:${port}" -e NITRO_CLUSTER_WORKERS=2 -e "PORT=${port}")
wait "$pull_web" || { echo "[smoke] could not pull $web_ref" >&2; exit 1; }
docker run --rm --network host "${envs[@]}" --entrypoint node \
  "$web_ref" node_modules/prisma/build/index.js migrate deploy
docker run -d --name "$name" --network host "${envs[@]}" "$web_ref" >/dev/null

# The full-image check and the Chromium render need neither the web container nor each other, so they run
# while the cluster boots (the readiness loop below is mostly waiting) and are collected at the end.
wait "$pull_full" || { echo "[smoke] could not pull $full_ref" >&2; exit 1; }
full_check() {
  # The full image carries the two Go services. The supervisor and the Go discord-bot were deleted
  # (the bot runs in the Node jobs worker, D3); a binary of either here means a stale build.
  docker run --rm --entrypoint sh "$full_ref" -ec \
    'test -x /app/bin/status && test -x /app/bin/assets && test ! -e /app/bin/supervisor && test ! -e /app/bin/discord-bot'
}
# Chromium lives in the slim image now: the Node `jobs` worker renders vibe thumbnails with
# Playwright against the OS Chromium (D3). Launch it the way lib/rmhvibe/vibe-screenshot.server.ts
# does, under the jobs service's runtime (read-only root, /tmp tmpfs, HOME=/tmp), and take a real
# screenshot, so a Playwright/Alpine-Chromium mismatch fails here instead of in production.
chromium_check() {
  docker run --rm --read-only --tmpfs /tmp -e HOME=/tmp --entrypoint node "$web_ref" -e '
  const { chromium } = require("playwright");
  (async () => {
    const b = await chromium.launch({
      headless: true,
      args: ["--no-sandbox", "--disable-setuid-sandbox", "--disable-dev-shm-usage"],
      executablePath: process.env.PLAYWRIGHT_CHROMIUM_EXECUTABLE_PATH || undefined,
    });
    const page = await b.newPage({ viewport: { width: 1200, height: 750 } });
    await page.setContent("<h1>smoke</h1>");
    const png = await page.screenshot();
    await b.close();
    if (png.length < 1000) throw new Error("screenshot too small: " + png.length);
    console.log("[smoke] ok   chromium thumbnail render (" + png.length + " bytes)");
  })().catch((e) => { console.error(e); process.exit(1); });'
}
full_check > "$work/full.log" 2>&1 & full_pid=$!
chromium_check > "$work/chromium.log" 2>&1 & chromium_pid=$!
ready=false
for _ in $(seq 1 60); do
  if curl -fsS --max-time 3 "http://127.0.0.1:${port}/api/ready" >/dev/null \
    && docker exec "$name" node scripts/check-web-workers.mjs; then ready=true; break; fi
  sleep 1
done
if [ "$ready" != true ]; then docker logs "$name"; exit 1; fi
BASE_URL="http://127.0.0.1:${port}" ORIGIN_HOST= bash deploy/smoke-test.sh
status=0
wait "$full_pid" || status=1
wait "$chromium_pid" || status=1
cat "$work/full.log" "$work/chromium.log"
collected=true
exit "$status"

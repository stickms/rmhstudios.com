#!/usr/bin/env bash
# A machine of its own for work on the Rust pages (docs/web-rs.md, "Working on it"). Everything it makes is in ~/.rmh, in
# web-rs/target and in .output; nothing it changes is tracked.
#
#   bash scripts/web-rs/machine.sh setup           # once: tools, packages, database, the Node app, the first build
#   bash scripts/web-rs/machine.sh up              # after an edit under web-rs/: builds quickly and serves on 7431
#   bash scripts/web-rs/machine.sh app             # after an edit to TypeScript or the site's CSS: builds the Node app too
#   bash scripts/web-rs/machine.sh game <id>       # after an edit to a game in web-rs/games/ (docs/rust-games.md)
#   bash scripts/web-rs/machine.sh games-check     # clippy and tests of the games alone
#   bash scripts/web-rs/machine.sh check           # fmt, clippy for the server and the browser, tests
#   bash scripts/web-rs/machine.sh api [part of an endpoint's name]   # the API: builds, serves, compares it with Node's
#   bash scripts/web-rs/machine.sh sql <method> <path> [cookie] [body]  # the SQL that Node's endpoint runs
#   bash scripts/web-rs/machine.sh e2e chromium|firefox <file under testing/e2e> [its options]
#
# `. ~/.rmh/env` gives a shell the same Node, Rust, database and secrets.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# Two working trees on one machine: MACHINE=1 gives the second its own ports, database, Redis and Node app.
N=${MACHINE:-0}
HOME_DIR="$HOME/.rmh$( [ "$N" = 0 ] || echo "$N" )"
LOGS="$HOME_DIR/logs"
PORT=$((7431 + N))
# The API alone.
API_PORT=$((7441 + N))
REDIS_PORT=$((6390 + N))
DATABASE=rmh$( [ "$N" = 0 ] || echo "$N" )
mkdir -p "$LOGS"
cd "$ROOT"

step() {
  local name=$1 from=$SECONDS
  shift
  if "$@" > "$LOGS/$name.log" 2>&1; then
    echo "$name: $((SECONDS - from)) s"
  else
    echo "$name FAILED after $((SECONDS - from)) s ($LOGS/$name.log):"
    tail -40 "$LOGS/$name.log"
    return 1
  fi
}

tools() {
  local node wasm
  node=$(cat .nvmrc)
  wasm=$(grep -A1 '^name = "wasm-bindgen"$' web-rs/Cargo.lock | sed -n 's/^version = "\(.*\)"$/\1/p')
  [ -x "$HOME_DIR/node/node_modules/node/bin/node" ] || npm install --silent --prefix "$HOME_DIR/node" "node@$node"
  [ -x "$HOME_DIR/node/node_modules/.bin/wasm-opt" ] || npm install --silent --prefix "$HOME_DIR/node" binaryen
  (cd web-rs && rustup toolchain install)
  if ! wasm-bindgen --version 2> /dev/null | grep -qF "$wasm"; then
    local name="wasm-bindgen-$wasm-x86_64-unknown-linux-musl"
    curl -fsSL "https://github.com/wasm-bindgen/wasm-bindgen/releases/download/$wasm/$name.tar.gz" | tar -xz -C "$HOME_DIR" \
      && install "$HOME_DIR/$name"/wasm-* "$HOME/.cargo/bin/" \
      || (cd web-rs && cargo install --locked wasm-bindgen-cli --version "=$wasm")
  fi
  command -v wasm-split-cli > /dev/null \
    || (cd web-rs && cargo install --locked wasm_split_cli_support --version 0.2.5 --features build-binary)
}

environment() {
  cat > "$HOME_DIR/env" << ENV
export PATH="$HOME_DIR/bin:$HOME_DIR/node/node_modules/.bin:$HOME/.cargo/bin:\$PATH"
export NODE_OPTIONS= TZ=UTC pnpm_config_verify_deps_before_run=false
export DATABASE_URL=postgres://rmh:rmh@127.0.0.1:5432/$DATABASE REDIS_URL=redis://127.0.0.1:$REDIS_PORT
export BETTER_AUTH_SECRET=0123456789abcdef0123456789abcdef BETTER_AUTH_URL=http://127.0.0.1:$PORT
export MEDSCHOOLS_DEDUPE_SECRET=ci-integration-medschools-dedupe-0123456789
export BASE_URL=http://127.0.0.1:$PORT LIBGL_ALWAYS_SOFTWARE=1
export REACT_URL=http://127.0.0.1:1$PORT
export FIREFOX_PATH="\$(ls -d $HOME_DIR/browsers/firefox-*/firefox/firefox 2> /dev/null | sort -V | tail -1)"
# A machine that came with a Chromium has it here, whichever build Playwright would look for.
export CHROMIUM_PATH="\${CHROMIUM_PATH:-\$(ls /opt/pw-browsers/chromium 2> /dev/null)}"
ENV
  mkdir -p "$HOME_DIR/bin"
  ln -sf "$HOME_DIR/node/node_modules/node/bin/node" "$HOME_DIR/bin/node"
}

packages() {
  pnpm install --frozen-lockfile
  # The checks under testing/e2e import Playwright, which the machine has and the repository does not install.
  local own
  own="$(dirname "$(readlink -f "$(command -v playwright || echo /opt/node22/lib/node_modules/playwright/cli.js)")")"
  [ -e node_modules/playwright ] || ln -s "$own" node_modules/playwright
  # The Firefox of the Playwright that the checks import, which may be a newer one than the machine's. It is there
  # already after the first time.
  PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD= PLAYWRIGHT_BROWSERS_PATH="$HOME_DIR/browsers" node node_modules/playwright/cli.js install firefox
}

services() {
  pg_isready -q || service postgresql start || pg_ctlcluster 16 main start
  for _ in $(seq 40); do pg_isready -q && break || sleep 0.5; done
  if ! psql -q "$DATABASE_URL" -c 'select 1' > /dev/null 2>&1; then
    su postgres -c "psql -qc \"create role rmh login superuser password 'rmh'\"" 2> /dev/null || true
    su postgres -c "psql -qc 'create database $DATABASE owner rmh'"
  fi
  redis-cli -p "$REDIS_PORT" ping > /dev/null 2>&1 || redis-server --port "$REDIS_PORT" --save '' --daemonize yes > /dev/null
}

database() {
  psql -Atq "$DATABASE_URL" -c "select 1 from pg_available_extensions where name = 'vector'" | grep -q 1 \
    || apt-get install -y postgresql-16-pgvector || { apt-get update && apt-get install -y postgresql-16-pgvector; }
  node scripts/db/migrate.mjs
}

node_app() {
  export NODE_OPTIONS=--max-old-space-size=8192 NITRO_PRESET=node-cluster
  pnpm run gen:code
  pnpm build:islands
  pnpm exec vite build
  pnpm run web-rs:bridge
}

stop() {
  local pid="$HOME_DIR/$1.pid"
  [ -f "$pid" ] || return 0
  kill "$(cat "$pid")" 2> /dev/null || true
  for _ in $(seq 40); do kill -0 "$(cat "$pid")" 2> /dev/null && sleep 0.25 || break; done
  rm -f "$pid"
}

ready() {
  for _ in $(seq 120); do curl -sf -o /dev/null "$1" && return 0 || sleep 0.5; done
  echo "$1 never answered"
  tail -30 "$LOGS/$2.log"
  return 1
}

serve_app() {
  stop app
  PORT=1$PORT WEB_RS=0 NITRO_CLUSTER_WORKERS=1 NODE_ENV=production LOG_LEVEL=error \
    setsid nohup node server/web-cluster.mjs > "$LOGS/app.log" 2>&1 < /dev/null 3>&- &
  echo $! > "$HOME_DIR/app.pid"
  ready "http://127.0.0.1:1$PORT/api/ready" app
}

serve_rust() {
  stop rust
  WEB_RS_MEMBERS=1 WEB_RS_UNFINISHED=1 PORT=$PORT APP_PORT=1$PORT WEB_RS_CLIENT="$HOME_DIR/client" \
    WEB_RS_BUILD=.output/server/web-rs.json \
    setsid nohup web-rs/target/quick/debug/rmh-web > "$LOGS/rust.log" 2>&1 < /dev/null 3>&- &
  echo $! > "$HOME_DIR/rust.pid"
  ready "http://127.0.0.1:$PORT/privacy" rust
}

# The compiler works on one thread and spends most of its time on Leptos's types, a new one for every element of every
# page. `erase_components` gives them all one type, and `-Zthreads` (which a stable compiler takes only with
# RUSTC_BOOTSTRAP) uses the other cores: 20 s after an edit in place of 158. For looking only. What ships has neither.
quick() {
  RUSTC_BOOTSTRAP=1 RUSTFLAGS='--cfg erase_components -Zthreads=4' CARGO_PROFILE_DEV_DEBUG=0 \
    CARGO_TARGET_DIR="$ROOT/web-rs/target/quick" "$@"
}
rust_server() { (cd web-rs && quick cargo build --locked -p site-server); }
rust_client() {
  quick env CARGO_TARGET_DIR="$ROOT/web-rs/target/quick-browser" node scripts/web-rs/client.mjs --quick "$HOME_DIR/client"
}
rust_api() { (cd web-rs && cargo build --locked -p site-api --example serve); }
serve_api() {
  stop "api-$API_PORT"
  APP_PORT=1$PORT PORT=$API_PORT WEB_RS_BUILD=.output/server/web-rs.json \
    setsid nohup "${CARGO_TARGET_DIR:-web-rs/target}/debug/examples/serve" > "$LOGS/api-$API_PORT.log" 2>&1 < /dev/null &
  echo $! > "$HOME_DIR/api-$API_PORT.pid"
  ready "http://127.0.0.1:$API_PORT/api/viewer" "api-$API_PORT"
}
# Both at once. Two builds in one folder would wait for each other.
rust_both() {
  step server rust_server &
  local server=$!
  step client rust_client
  wait "$server"
}
clippy_server() { (cd web-rs && cargo clippy --all-targets --locked -- -D warnings); }
clippy_client() { (cd web-rs && cargo clippy -p site-client --target wasm32-unknown-unknown --locked -- -D warnings); }
# Each game is a crate that nothing else depends on (docs/rust-games.md). In a folder of their own: `machine.sh game`
# may be building one.
every_game() { for game in "$ROOT"/web-rs/games/*/; do printf -- "-p %s " "$(basename "$game")"; done; echo "-p kit-proof -p gl-proof -p live"; }
clippy_games() {
  local -x CARGO_TARGET_DIR="$ROOT/web-rs/target/games"
  # shellcheck disable=SC2046
  (cd web-rs && cargo clippy --all-targets --locked $(every_game) -- -D warnings \
    && cargo clippy --target wasm32-unknown-unknown --locked $(every_game) -- -D warnings)
}
# shellcheck disable=SC2046
game_tests() { (cd web-rs && CARGO_TARGET_DIR="$ROOT/web-rs/target/games" cargo test --locked $(every_game)); }
# As CI does it: with a type for each element, the pages' tests alone are more than 16 GB.
rust_tests() { (cd web-rs && RUSTFLAGS='--cfg erase_components' CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked -j 2); }

# What Postgres is asked while Node answers one request. Statements it has kept in a cache do not show, so Redis and
# the workers' memory are emptied first.
sql_of() {
  local log
  log=$(ls /var/log/postgresql/postgresql-*-main.log | tail -1)
  redis-cli -p "$REDIS_PORT" flushall > /dev/null
  step serve-app serve_app > /dev/null
  psql -q "$DATABASE_URL" -c "alter system set log_statement = 'all'" -c 'select pg_reload_conf()' > /dev/null
  sleep 1
  local from
  from=$(wc -c < "$log")
  curl -s -X "$1" -H "x-forwarded-for: 198.18.255.1" ${3:+-H "cookie: $3"} ${4:+-H 'content-type: application/json' -d "$4"} \
    -w '\n%{http_code}\n' "http://127.0.0.1:1$PORT$2"
  sleep 0.5
  psql -q "$DATABASE_URL" -c 'alter system reset log_statement' -c 'select pg_reload_conf()' > /dev/null
  tail -c +"$((from + 1))" "$log" | grep -v 'log_statement\|pg_reload_conf\|configuration file\|pgboss' | cut -d: -f4-
}

[ -f "$HOME_DIR/env" ] || environment
. "$HOME_DIR/env"

case "${1:-}" in
  setup)
    step tools tools
    environment
    . "$HOME_DIR/env"
    step packages packages
    step services services
    step database database
    step node-app node_app
    step serve-app serve_app
    rust_both
    serve_rust
    echo "http://127.0.0.1:$PORT is up"
    ;;
  up)
    services
    curl -sf -o /dev/null "http://127.0.0.1:1$PORT/api/ready" || step serve-app serve_app
    rust_both
    serve_rust
    echo "http://127.0.0.1:$PORT is up"
    ;;
  app)
    services
    step node-app node_app
    step serve-app serve_app
    serve_rust
    ;;
  game)
    services
    curl -sf -o /dev/null "http://127.0.0.1:1$PORT/api/ready" || step serve-app serve_app
    step bridge pnpm run web-rs:bridge &
    # A folder for its builds of its own: the pages' build has other flags.
    step game quick env CARGO_TARGET_DIR="$ROOT/web-rs/target/quick-browser" \
      node scripts/web-rs/games.mjs --quick --out "$HOME_DIR/client/games" "${@:2}"
    wait $!
    [ -x web-rs/target/quick/debug/rmh-web ] || step server rust_server
    serve_rust
    echo "http://127.0.0.1:$PORT is up"
    ;;
  games-check)
    (cd web-rs && cargo fmt)
    step clippy-games clippy_games
    step game-tests game_tests
    ;;
  check)
    (cd web-rs && cargo fmt)
    step clippy-client clippy_client
    step clippy-server clippy_server
    step rust-tests rust_tests
    step clippy-games clippy_games
    step game-tests game_tests
    ;;
  api)
    services
    curl -sf -o /dev/null "http://127.0.0.1:1$PORT/api/ready" || step serve-app serve_app
    step api rust_api
    serve_api
    WEB_RS=1 INTEGRATION_BASE_URL="http://127.0.0.1:$API_PORT" RUST_API_NODE="http://127.0.0.1:1$PORT" RUST_API="${2:-}" \
      pnpm exec vitest run --config vitest.integration.config.ts testing/integration/rust-api.test.ts
    ;;
  sql)
    sql_of "${2:?a method}" "${3:?a path}" "${4:-}" "${5:-}"
    ;;
  e2e)
    browser=${2:?chromium or firefox} file=${3:?a file under testing/e2e}
    shift 3
    export PLAYWRIGHT_BROWSERS_PATH="$HOME_DIR/browsers"
    if [ "$browser" = firefox ]; then
      xvfb-run -a -s '-screen 0 1800x1100x24' node "testing/e2e/$file" --browser firefox "$@"
    else
      node "testing/e2e/$file" --browser "$browser" "$@"
    fi
    ;;
  *)
    sed -n '2,15p' "${BASH_SOURCE[0]}"
    exit 1
    ;;
esac

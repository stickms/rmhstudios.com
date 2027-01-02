# shellcheck shell=bash
# docker compose for this project, and what the env file turns on.

# ── Helper: docker compose with project config ──────────────────────────────
dc() {
    "$DOCKER_BIN" compose -p "$PROJECT_NAME" --env-file "$ENV_FILE" "$@"
}

# The value of KEY in the env file (the last assignment wins, quotes stripped); empty when unset.
env_file_value() {
    grep -E "^$1=" "$ENV_FILE" 2>/dev/null | tail -n1 | cut -d= -f2- | sed -e 's/^"//' -e 's/"$//' -e "s/^'//" -e "s/'$//" || true
}

# RMexcHange runs when the env file carries its secret: web uses it to reach rmx-server, and rmx-server refuses to
# start without it. One switch for the pull, the start and the roll below.
exchange_enabled() {
    [ -n "$(env_file_value RMX_INTERNAL_SECRET)" ]
}

# HMAC-SHA256 of the label $2 under the secret $1, hex: a key for one service that says nothing about the secret.
# openssl takes the key on its argv for the instant it runs, as in deploy/oncall-send.sh.
derive_key() {
    printf '%s' "$2" | openssl dgst -sha256 -hmac "$1" -r 2>/dev/null | cut -d' ' -f1
}

# The crossing (hosted worlds, docs/hosted-worlds.md) runs when the env file names the host that players reach it under.
crossing_enabled() {
    [ -n "$(env_file_value CROSSING_HOST)" ]
}

# Its key is derived from BETTER_AUTH_SECRET as lib/worlds/tickets.server.ts derives it for web, unless the env file has
# one. The crossing gets the key alone: that secret signs every site session, and this service faces the internet.
crossing_export_key() {
    local key secret
    key=$(env_file_value CROSSING_SECRET)
    if [ -z "$key" ]; then
        secret=$(env_file_value BETTER_AUTH_SECRET)
        [ -n "$secret" ] && command -v openssl > /dev/null 2>&1 || return 1
        key=$(derive_key "$secret" 'rmhstudios crossing v1')
        [[ "$key" =~ ^[0-9a-f]{64}$ ]] || return 1
    fi
    export CROSSING_SECRET="$key"
}

# Whether the running crossing is the one this release would start: the same binary under the same settings.
crossing_is_current() {
    local container="${PROJECT_NAME}-crossing" binary=/app/web-rs/rmh-crossing want have
    [ "$("$DOCKER_BIN" inspect -f '{{.State.Running}}' "$container" 2>/dev/null)" = true ] || return 1
    want=$(dc --profile crossing config --hash crossing 2>/dev/null | awk '{print $2}')
    have=$("$DOCKER_BIN" inspect -f '{{index .Config.Labels "com.docker.compose.config-hash"}}' "$container" 2>/dev/null)
    [ -n "$want" ] && [ "$want" = "$have" ] || return 1
    want=$("$DOCKER_BIN" run --rm --network none --entrypoint sha256sum "${IMAGE_NAME}:latest" "$binary" 2>/dev/null)
    have=$("$DOCKER_BIN" exec "$container" sha256sum "$binary" 2>/dev/null)
    [ -n "$want" ] && [ "$want" = "$have" ]
}

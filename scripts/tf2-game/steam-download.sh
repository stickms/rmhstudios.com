#!/usr/bin/env bash
# Downloads a Steam app that needs an account: steam-download.sh <app id> <install dir> <file it leaves>...
# It tries again while any of the files is missing, and fails without the first.
#
# Reads STEAM_USER, STEAM_PASS and, for an account with the Steam Guard mobile authenticator,
# STEAM_SHARED_SECRET (steam_guard.py makes the code; each sign-in gets one of its own, as Steam takes a code
# once). Up to three attempts, but none after a refusal that trying again would only make worse: Steam locks
# sign-ins out for a while after a few wrong ones.
set -uo pipefail

app="$1" dir="$2"
shift 2
here="$(cd "$(dirname "$0")" && pwd)"
steamcmd="${STEAMCMD:-$HOME/steamcmd/steamcmd.sh}"
log="$(mktemp)"
trap 'rm -f "$log"' EXIT

complete() {
  local file
  for file in "$@"; do [ -f "$dir/$file" ] || return 1; done
}

for attempt in 1 2 3; do
  login=("$STEAM_USER" "$STEAM_PASS")
  if [ -n "${STEAM_SHARED_SECRET:-}" ]; then
    code="$(python3 -B "$here/steam_guard.py")" || exit 1
    echo "::add-mask::$code"
    login+=("$code")
  fi
  # No input: without a code steamcmd would wait for someone to type one.
  "$steamcmd" +force_install_dir "$dir" +login "${login[@]}" +app_update "$app" validate +quit < /dev/null > "$log" 2>&1
  grep -i -E 'success|error|fail|guard|two-factor|rate limit' "$log" | grep -v -i 'ILocalize' | tail -5
  complete "$@" && exit 0
  if grep -q -i -E 'invalid password|rate limit|account (logon|login) denied' "$log"; then
    echo "::error::Steam refused the sign-in for app $app: check STEAM_USER and STEAM_PASS, or wait an hour if it says rate limit"
    exit 1
  fi
  if [ -z "${STEAM_SHARED_SECRET:-}" ] && grep -q -i 'steam guard' "$log"; then
    echo "::error::The Steam account has Steam Guard: set the secret STEAM_SHARED_SECRET to its authenticator's shared_secret"
    exit 1
  fi
  [ "$attempt" = 3 ] && break
  echo "attempt $attempt did not finish; retrying"
  sleep "${STEAM_RETRY_SECONDS:-31}" # past the code just used
done
complete "$1" && exit 0
echo "::error::Steam app $app did not download completely: does the account own it?"
exit 1

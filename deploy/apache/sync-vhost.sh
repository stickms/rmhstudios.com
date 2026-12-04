#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# sync-vhost.sh — root side of a deploy's "install the vhost from this release" request.
#
# Run as root by rmh-apache-sync.service, which rmh-apache-sync.path starts when deploy.sh
# (sandboxed: it cannot write /etc or reload Apache) writes
#   <REPO_DIR>/.deploy-run/apache-request    one line:  "<nonce>"
# The request carries no paths: the only source is deploy/apache/rmhstudios.conf in this
# checkout and the only destination is the existing live vhost,
# /etc/apache2/sites-available/rmhstudios.conf (or rmhstudios.com.conf). It refuses a
# symlink on either side, a source that resolves outside the checkout, and a vhost that
# would run programs, load code or include other files (piped logs, RewriteMap prg:, LoadModule/LoadFile,
# Include): the checkout is writable by the deploy user, so its vhost is untrusted input.
# Then: back up the live file, copy, `apache2ctl configtest`, reload Apache; when the test
# fails, restore the backup and reload. It answers by atomically writing
#   <REPO_DIR>/.deploy-run/apache-done       one line:  "<nonce> <result>"
# result: synced · in-sync · no-vhost · refused · configtest-failed-restored ·
#         reload-failed · restore-failed
#
# Root runs an installed, root-owned COPY of this script (/usr/local/sbin/rmh-apache-sync), never the checkout's:
# the deploy user can rewrite the checkout, and a root unit executing it would hand that user root. Reinstall the
# copy after changing this file (deploy/apache/README.md).
#
# Env (set only by the unit; also test seams): REPO_DIR (the checkout, physical path) · REQUEST_DIR ·
#   APACHE_SITES_DIR · APACHE2CTL_BIN · SYSTEMCTL_BIN
# ─────────────────────────────────────────────────────────────────────────────
set -uo pipefail

REPO_DIR="${REPO_DIR:-/home/rmhstudios/rmhstudios.com}"
REQUEST_DIR="${REQUEST_DIR:-$REPO_DIR/.deploy-run}"
SITES="${APACHE_SITES_DIR:-/etc/apache2/sites-available}"
APACHE2CTL="${APACHE2CTL_BIN:-/usr/sbin/apache2ctl}"
SYSTEMCTL="${SYSTEMCTL_BIN:-/usr/bin/systemctl}"
src="$REPO_DIR/deploy/apache/rmhstudios.conf"
request="$REQUEST_DIR/apache-request"
done_file="$REQUEST_DIR/apache-done"

log() { echo "[apache-sync $(date -u +%H:%M:%S)] $*"; }

# Root never writes by name into the deploy-writable REQUEST_DIR: a name there can be swapped for a symlink between
# any check and the write. The answer is written as the directory's owner (setpriv), so a planted link gets nothing
# root could write. Run unprivileged (tests), it writes as the caller.
answer() {
  local writer=()
  if [ "$(id -u)" = 0 ]; then
    writer=(setpriv --reuid="$(stat -c %u "$REQUEST_DIR")" --regid="$(stat -c %g "$REQUEST_DIR")" --clear-groups)
  fi
  ${writer[@]+"${writer[@]}"} bash -c 'umask 022; t=$(mktemp "$1/.apache-done.XXXXXX") && printf "%s\n" "$2" > "$t" && mv -f -- "$t" "$1/apache-done"' \
    _ "$REQUEST_DIR" "$nonce $1" || log "could not write the answer"
  log "done: $nonce $1"
  exit 0
}

umask 077
priv=$(mktemp -d) || exit 1
trap 'rm -rf -- "$priv"' EXIT

if [ -L "$REQUEST_DIR" ] || [ ! -d "$REQUEST_DIR" ] || [ "$(cd "$REQUEST_DIR" && pwd -P)" != "$REQUEST_DIR" ]; then
  log "request dir $REQUEST_DIR is not a real directory at that path — ignoring"
  exit 0
fi
if [ ! -e "$request" ] && [ ! -L "$request" ]; then
  log "no request file — nothing to do"
  exit 0
fi
if [ -L "$request" ] || [ ! -f "$request" ]; then
  log "request is not a regular file — ignoring"
  rm -f -- "$request"
  exit 0
fi
line=$(head -c 100 -- "$request" 2>/dev/null | head -n 1)
# Consume the request first, so a bad or repeated one cannot re-trigger the path unit.
rm -f -- "$request"
if ! [[ "$line" =~ ^([0-9a-f]{8,64})$ ]]; then
  log "malformed request — ignoring"
  exit 0
fi
nonce="${BASH_REMATCH[1]}"

# Source: exactly <checkout>/deploy/apache/rmhstudios.conf. Read ONCE, without following a symlink, into a root-private
# copy; every check below and the install use that copy, so swapping the checkout's file mid-run changes nothing.
if [ "$(cd "$REPO_DIR/deploy/apache" 2>/dev/null && pwd -P)" != "$REPO_DIR/deploy/apache" ] \
  || ! perl -MFcntl -e 'sysopen(my $f, $ARGV[0], O_RDONLY|O_NOFOLLOW) or exit 1; -f $f or exit 1;
       open(my $o, ">", $ARGV[1]) or exit 1; binmode $f; binmode $o; local $/; print $o scalar(<$f>) or exit 1;
       close $o or exit 1' "$src" "$priv/vhost.conf"; then
  log "REFUSED: $src is not a regular file inside the checkout"
  answer refused
fi
# Defense in depth, not a sandbox: the live vhost already IncludeOptional's the deploy-writable
# /home/rmhstudios/rmhstudios-web-active.conf (blue/green port). Continuation lines are joined first.
joined=$(sed -e ':a' -e '/\\$/N; s/\\\n//; ta' "$priv/vhost.conf")
if printf '%s\n' "$joined" | grep -Eiq \
  -e '^[[:space:]]*(LoadModule|LoadFile)[[:space:]]' \
  -e '^[[:space:]]*[A-Za-z]*Log[[:space:]]+["'"'"']?\|' \
  -e 'RewriteMap[[:space:]].*prg:' \
  || printf '%s\n' "$joined" | grep -Ei '^[[:space:]]*Include(Optional)?[[:space:]]' \
     | grep -Evq '^[[:space:]]*IncludeOptional[[:space:]]+/home/rmhstudios/rmhstudios-web-active\.conf[[:space:]]*$'; then
  log "REFUSED: $src has a directive that runs a program, loads code or includes another file"
  answer refused
fi

# Destination: the vhost that already exists. This never creates a new site.
live=""
for name in rmhstudios.conf rmhstudios.com.conf; do
  if [ -e "$SITES/$name" ] || [ -L "$SITES/$name" ]; then live="$SITES/$name"; break; fi
done
if [ -z "$live" ]; then
  log "no live vhost in $SITES (rmhstudios.conf or rmhstudios.com.conf) — nothing to sync"
  answer no-vhost
fi
if [ -L "$live" ] || [ ! -f "$live" ]; then
  log "REFUSED: $live is not a regular file"
  answer refused
fi
if cmp -s -- "$priv/vhost.conf" "$live"; then
  answer in-sync
fi

backup="$live.bak-deploy"
rm -f -- "$backup"
cp -p -- "$live" "$backup" || { log "could not back up $live"; answer refused; }
cp -- "$priv/vhost.conf" "$live" || { cp -p -- "$backup" "$live"; log "could not copy the vhost"; answer restore-failed; }
if "$APACHE2CTL" configtest; then
  "$SYSTEMCTL" reload apache2 || answer reload-failed
  log "installed $src as $live (backup: $backup)"
  answer synced
fi
log "configtest FAILED: restoring $backup"
cp -p -- "$backup" "$live" || answer restore-failed
"$SYSTEMCTL" reload apache2 || answer restore-failed
answer configtest-failed-restored

# shellcheck shell=bash
# Installs this release's Apache vhost, through root's path unit.

# ── Apache vhost sync (best-effort, production) ────────────────────
# deploy/apache/rmhstudios.conf used to reach the host only by hand. This sandbox cannot write /etc or reload Apache,
# so when the release's vhost differs from the live one it asks root, through rmh-apache-sync.path (request/answer
# files in .deploy-run, as for the disk cleanup), to back up, copy, configtest, reload, and restore on failure
# (deploy/apache/sync-vhost.sh). NEVER fails the release: every outcome but "synced"/"in-sync" is a loud warning.
# APACHE_SITES_DIR and SYSTEMCTL_BIN are test seams; DEPLOY_APACHE_SYNC_WAIT_SECONDS bounds the wait (default 60).

sync_apache_vhost() {
    if [ "$ENVIRONMENT" = "production" ]; then
        {
            _ap_sites="${APACHE_SITES_DIR:-/etc/apache2/sites-available}"
            _ap_live=""
            for _ap_name in rmhstudios.conf rmhstudios.com.conf; do
                if [ -f "$_ap_sites/$_ap_name" ]; then _ap_live="$_ap_sites/$_ap_name"; break; fi
            done
            if [ -z "$_ap_live" ]; then
                log "WARNING: no live Apache vhost at $_ap_sites/rmhstudios.conf or rmhstudios.com.conf; the vhost was not synced."
            elif cmp -s "$REPO_DIR/deploy/apache/rmhstudios.conf" "$_ap_live"; then
                log "Apache vhost is in sync with this release ($_ap_live)."
            elif ! "${SYSTEMCTL_BIN:-systemctl}" is-enabled rmh-apache-sync.path > /dev/null 2>&1; then
                log "WARNING: ⚠ the live Apache vhost ($_ap_live) differs from deploy/apache/rmhstudios.conf and"
                log "WARNING: ⚠ rmh-apache-sync.path is not installed, so it was NOT synced. Install it once (deploy/apache/README.md):"
                log "    sudo install -o root -g root -m 0755 deploy/apache/sync-vhost.sh /usr/local/sbin/rmh-apache-sync && sudo cp deploy/systemd/rmh-apache-sync.{path,service} /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now rmh-apache-sync.path"
            else
                step_start "Syncing the Apache vhost (best-effort)..." apache-sync
                _ap_dir="${DEPLOY_RUN_DIR:-$REPO_DIR/.deploy-run}"
                mkdir -p "$_ap_dir"
                _ap_nonce=$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')
                rm -f "$_ap_dir/apache-done"
                # Written beside the request and renamed into place so the path unit never sees half a file.
                printf '%s\n' "$_ap_nonce" > "$_ap_dir/.apache-request.$_ap_nonce"
                mv -f "$_ap_dir/.apache-request.$_ap_nonce" "$_ap_dir/apache-request"
                _ap_result="no answer within ${DEPLOY_APACHE_SYNC_WAIT_SECONDS:-60}s"
                for _ in $(seq 1 "${DEPLOY_APACHE_SYNC_WAIT_SECONDS:-60}"); do
                    if [ -r "$_ap_dir/apache-done" ]; then
                        read -r _ap_got _ap_out < "$_ap_dir/apache-done" || true
                        if [ "${_ap_got:-}" = "$_ap_nonce" ]; then _ap_result="${_ap_out:-?}"; break; fi
                    fi
                    sleep 1
                done
                rm -f "$_ap_dir/apache-request"
                case "$_ap_result" in
                    synced) log "Apache vhost synced from this release and Apache reloaded ($_ap_live)." ;;
                    in-sync) log "Apache vhost is in sync with this release ($_ap_live)." ;;
                    *)
                        log "WARNING: ⚠ the Apache vhost sync did not install this release's vhost: ${_ap_result}."
                        log "WARNING: ⚠ the live vhost is unchanged or was restored; see journalctl -u rmh-apache-sync.service." ;;
                esac
                step_done
            fi
        } 2>/dev/null || log "WARNING: the Apache vhost sync step failed; the site deploy is unaffected."
    fi
}

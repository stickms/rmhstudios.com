# `deploy/apache/` — the front door

Apache is the public entry point: TLS is terminated at Cloudflare, Apache
receives the forwarded request, adds the security headers, and proxies to the
Node web container and the realtime hubs.

| File | What it is | Who installs it |
| ---- | ---------- | --------------- |
| `rmhstudios.conf` | The main vhost — security headers, CSP, and every `ProxyPass` (web, `/socket/`, `/rmhbox-ws/`, `/rmhtube-ws/`, `/exchange-ws/`). | **The deploy**, through the root `rmh-apache-sync.path` unit, once that unit is installed (below). |
| `status.rmhstudios.com.conf` | The status subdomain's vhost (the Go `status` service on 7008). | A human, by hand. |
| `wiki.rmhstudios.com.conf` | The wiki subdomain's vhost (the MediaWiki `mediawiki` service on 7010; `docs/wiki.md`). | A human, by hand. |
| `mpm_event.conf` | Worker/connection tuning. Paired with the Postgres tuning — see `deploy/postgres/`. | A human, by hand. |
| `rmhstudios-web-active.conf.example` | Template for the blue/green port include. | Copied once; **rewritten by every deploy** thereafter. |
| `rmhstudios-tls.conf.example` | The planned TLS 1.3 origin: the block that turns the :80 vhost into `*:443` with a Cloudflare Origin CA certificate, the `X25519MLKEM768` post-quantum group and Authenticated Origin Pulls, plus the deny-all :80 vhost for after the cutover. Today the Cloudflare → origin hop is plaintext; the plan is `docs/security/post-quantum.md`. | Nobody yet: a human, by hand, at the cutover. |

## The one thing to know

**A deploy installs `rmhstudios.conf` only through `rmh-apache-sync.path`.**

The deploy webhook is sandboxed (`ProtectSystem=strict`, `NoNewPrivileges`), so `deploy.sh` can neither write
`/etc` nor `sudo` (sudo is setuid, and `NoNewPrivileges` disables setuid). When this release's
`deploy/apache/rmhstudios.conf` differs from the live vhost, `deploy.sh` (step 5c2) writes a request into
`.deploy-run/` in the checkout, and a root-owned path unit does the install:

```
deploy.sh
  └─ writes /home/rmhstudios/rmhstudios.com/.deploy-run/apache-request   ("<nonce>")
       └─ rmh-apache-sync.path  (root)
            └─ rmh-apache-sync.service → /usr/local/sbin/rmh-apache-sync  (a root-owned copy of sync-vhost.sh)
                 1. read deploy/apache/rmhstudios.conf once, refusing a symlink, into a root-private copy
                 2. refuse a vhost that runs programs, loads code or includes other files
                 3. back up the live vhost to <live>.bak-deploy
                 4. copy, then `apache2ctl configtest`
                 5. pass → `systemctl reload apache2`; fail → restore the backup and reload
                 6. answer "<nonce> <result>" in .deploy-run/apache-done
```

The live vhost is `/etc/apache2/sites-available/rmhstudios.conf`, or `rmhstudios.com.conf` when that is the one on
the host. The script never creates a site, and refuses a symlink on either side. `deploy.sh` waits up to
`DEPLOY_APACHE_SYNC_WAIT_SECONDS` (60) for the answer and logs it. **It never fails the web release**: anything
but `synced` / `in-sync` is a `WARNING: ⚠` line in `webhook.log`, and an uninstalled unit prints the install line
below on every deploy whose vhost differs. Details: `journalctl -u rmh-apache-sync.service`.

### Install once (as root, from the checkout)

```bash
sudo install -o root -g root -m 0755 deploy/apache/sync-vhost.sh /usr/local/sbin/rmh-apache-sync
sudo cp deploy/systemd/rmh-apache-sync.{path,service} /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now rmh-apache-sync.path
```

Re-run the first line whenever `deploy/apache/sync-vhost.sh` changes. The unit runs that installed copy, never the
checkout's: the deploy user can rewrite the checkout, and a root unit that executed it would hand that user root.

**Trust note.** The vhost itself still comes from the deploy-writable checkout, so the content guard in step 2 is
defense in depth, not a sandbox. The deploy user can already reach the root Apache config today: the vhost
`IncludeOptional`s `/home/rmhstudios/rmhstudios-web-active.conf`, which the deploy writes on every blue/green flip.

### The blue/green include

`deploy.sh` → `deploy/hotswap-web.sh` also writes one Apache file:
`/home/rmhstudios/rmhstudios-web-active.conf`, which contains a single line —

```apache
Define WEB_UPSTREAM_PORT 7015
```

— to flip the vhost between the blue (7005) and green (7015) web containers.
The vhost picks it up through `IncludeOptional` with a 7005 fallback, so a
missing file degrades to the non-hotswap layout rather than failing.

Until `rmh-apache-sync.path` is installed, **any edit to the vhost itself — a header, a CSP directive, a new
`ProxyPass` — is inert until somebody installs it by hand** (below). This has bitten more than once: a
`Permissions-Policy` line denying `microphone` and `geolocation` to every origin including our own sat in production
breaking voice messages, voice calls, Massive March squad chat and rideshare location, and on 2026-12-04 the
`/exchange-ws/` `ProxyPass` was merged but not live.

## Installing a vhost change by hand

```bash
# On the VPS, from the repo checkout (deploy.sh leaves it at the deployed SHA):
sudo cp deploy/apache/rmhstudios.conf /etc/apache2/sites-available/rmhstudios.conf
sudo apachectl configtest        # ALWAYS. A broken vhost takes the site down.
sudo apachectl graceful          # finishes in-flight requests, then reloads
```

Verify from outside, because a reload that silently kept the old config is the
failure mode worth catching:

```bash
curl -sSI https://rmhstudios.com | grep -i permissions-policy
```

`apachectl graceful` over `restart`: graceful lets existing connections finish,
which matters because the WebSocket hubs are proxied through this vhost and a
hard restart drops every live game.

## How the blue/green reload works

The deploy webhook is sandboxed (`ProtectSystem=strict`, `NoNewPrivileges`), so
it can neither write `/etc` nor `sudo`. That is why the port include lives in
the deploy user's **home** rather than `/etc`, and why the reload is a separate
root-owned watcher rather than something the deploy calls:

```
deploy.sh
  └─ deploy/hotswap-web.sh
       └─ writes /home/rmhstudios/rmhstudios-web-active.conf
            └─ rmhstudios-apache-reload.path  (root-owned systemd watcher)
                 └─ rmhstudios-apache-reload.service → apachectl graceful
```

`hotswap-web.sh` picks the best reload it can get — `apachectl` directly as
root, `sudo -n` if that is granted, otherwise it just writes the file and
leaves it to the path-unit. That last case is the expected one in production.

### How the deploy knows the reload landed

The vhost answers a request **from loopback** that carries `X-RMH-Probe` with
`X-RMH-Upstream: <WEB_UPSTREAM_PORT>`, the port it routes to (the `Header always
set X-RMH-Upstream` line beside `ProxyPass /`). The deploy asks for
`/__rmh-upstream`, which the vhost answers itself (`ProxyPass /__rmh-upstream !`
and `Redirect 204`), so the answer never waits on the backend: a cold container
slower than the probe's 3 s cap would otherwise read as a flip that did not
land. A vhost from before that path proxies it to the app, which answers with
the header all the same. `hotswap-web.sh` asks it once
before the flip; when it names the live port, the flip polls it every 0.5 s
(`FLIP_RELOAD_TIMEOUT`, 25 s) until it names the new port. That is the proof:
the old container keeps serving until it is in, then drains (the swap waits
until nothing is connected to its port, at most `DRAIN_SECONDS`) and is stopped
beside the smoke gate. If Apache never names the new port, the include is put
back and the old container was never stopped. A rollback is proven the same way.

A vhost without the line (one not synced yet) gives no header, and the deploy
uses its older proof: wait 3 s for the path unit, stop the old container, and
probe Apache, restarting the old one if the site stopped answering. The deploy
syncs this vhost itself (`rmh-apache-sync.path`, below), and `sync-vhost.sh`
restores the old file when `configtest` fails, so the header arrives with the
first deploy after the sync unit is installed. Cloudflare traffic never comes
from `127.0.0.0/8`, so the public never sees the header.

### The watcher is not in this repository

`rmhstudios-apache-reload.{path,service}` exist **only on the VPS**. Nothing
here defines them, so a rebuilt host would deploy green/blue containers that
Apache never flips to — and the symptom is a deploy that reports success while
serving the old code.

Reconstructed from the contract in `hotswap-web.sh`, they need to do this:

```ini
# /etc/systemd/system/rmhstudios-apache-reload.path
[Unit]
Description=Reload Apache when the active web-upstream port changes
[Path]
PathModified=/home/rmhstudios/rmhstudios-web-active.conf
[Install]
WantedBy=multi-user.target
```

```ini
# /etc/systemd/system/rmhstudios-apache-reload.service
[Unit]
Description=Graceful Apache reload after a blue/green port flip
[Service]
Type=oneshot
ExecStartPre=/usr/sbin/apachectl configtest
ExecStart=/usr/sbin/apachectl graceful
```

**Diff these against the host before installing them anywhere** — the above is
derived from what `hotswap-web.sh` expects, not copied from the running units,
and a watcher that differs from the real one is worse than a missing README.
Once confirmed, they belong in `deploy/systemd/` beside the backup timer.

## Gotchas

- **`configtest` before every `graceful`.** Apache will happily keep running
  the old config and log the error where nobody looks.
- **No `X-Frame-Options`, on purpose.** The site is embedded as a Discord
  Activity; clickjacking is controlled by the CSP `frame-ancestors` allowlist
  instead. The vhost says so where it matters — do not "fix" it.
- **`Permissions-Policy` is deny-by-default and easy to get backwards.** An
  empty allowlist (`microphone=()`) denies the feature to *every* origin
  including ours; allowing our own origin is `microphone=(self)`.
  `lib/__tests__/permissions-policy.test.ts` cross-checks this line against the
  browser APIs the codebase actually calls, so the header cannot drift away
  from the product again — but that gate runs in CI, and CI cannot tell whether
  the file was installed on the host.
- **The status vhost is separate.** It serves a different subdomain and needs
  none of the main site's permissions; leave its header alone.
- **The Demucs model is served from disk, not by the app.** `deploy.sh` (the best-effort tail, `deploy/ensure-demucs-model.sh`)
  downloads the pinned 180 MB `htdemucs.<sha12>.onnx` into `/home/rmhstudios/models/demucs/` when it is missing, and
  the vhost's `Alias /vendor/demucs/` + `ProxyPass /vendor/demucs/ !` serve it. That block only takes effect after the
  operator syncs the vhost (needs `mod_headers`, already enabled). Apache's user must be able to traverse
  `/home/rmhstudios` (`chmod o+x /home/rmhstudios`; the model dir itself is 755 and the file 644). `deploy.sh` curls
  the file through the local Apache after downloading and logs a WARNING when it does not answer 200, which is the
  signal that the vhost was not synced. A missing model only disables stem separation in the browser.

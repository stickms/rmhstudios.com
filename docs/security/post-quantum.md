# Post-quantum readiness

Assessed 2026-12-09 against this repository. It covers what cryptography the site uses, which of it a quantum computer
would break, what was changed, and the staged plan for the parts that need the VPS, Cloudflare or a product decision.
Code and deploy files win over this page when they disagree.

## The short version

- **The real exposure is the Cloudflare to origin hop, and it has nothing to do with quantum.** The main, wiki and
  status vhosts listen on plaintext `:80` (`deploy/apache/rmhstudios.conf`, "TLS is terminated by Cloudflare"). Every
  request leaves the Cloudflare edge for the VPS unencrypted, carrying session cookies, passwords, TOTP codes, developer
  API keys and the raw session tokens in socket.io handshakes. Fixing it with TLS 1.3 and `X25519MLKEM768` makes the hop
  post-quantum at the same time. It needs the VPS and the Cloudflare dashboard (see
  [Cloudflare to origin](#cloudflare-to-origin)).
- **Browser to Cloudflare** is post-quantum already, on Cloudflare's default, for browsers that offer `X25519MLKEM768`
  (current Chrome, Edge and Firefox, and recent Safari). Confirm it once with the check under [Verify](#verify).
- **Outbound calls from Node and Go offer `X25519MLKEM768` by default.** Node 26 bundles OpenSSL 3.5, and Go has enabled
  the hybrid since 1.24. Nothing in the repo overrides either default. `lib/__tests__/post-quantum-tls.test.ts` pins the
  Node side.
- **Data at rest:** nightly database dumps can now be encrypted to a post-quantum `age` recipient before they leave the
  host. This is opt-in until the key is installed. Provider OAuth tokens are now stored encrypted. The remaining
  symmetric primitives are 256-bit and need nothing.
- **Signatures** (passkeys, Web Push, certificates, webhook verification for Discord) are classical everywhere. Each is
  fixed by a standard or a provider, so there is nothing to change here until those move. Unlike key exchange, a
  signature cannot be "harvested now and broken later": it only matters once a quantum computer exists.

## Threat model in one paragraph

A cryptographically relevant quantum computer breaks RSA, finite-field and elliptic-curve Diffie-Hellman, ECDSA and
EdDSA (Shor). It weakens symmetric ciphers and hashes only by a square root (Grover): AES-256, ChaCha20 and HMAC-SHA256
keep about 128-bit security, which is enough. The urgent part is **key exchange**: an adversary can record TLS traffic
today and decrypt it once such a machine exists ("harvest now, decrypt later"). That is why the transport sections come
first. The hybrid `X25519MLKEM768` (ML-KEM-768, FIPS 203, combined with X25519) is the group browsers, Cloudflare,
OpenSSL 3.5, Go and Node all speak. **Signatures** only need replacing before such a machine exists, not before the
traffic is recorded. SHA-1 collisions are a classical problem, unrelated to quantum, and are listed because they are in
the inventory.

## Inventory

Status: **PQ** = already post-quantum or quantum-safe at its key size; **classical** = broken by a quantum computer;
**n/a** = not a security use.

| Primitive                                                                                                                                       | Where                                                                                                                                                                                                                                                                                                             | Quantum status                                                                                                                                                 | Action                                                                                                                        |
| ----------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| TLS 1.3, browser to Cloudflare edge                                                                                                             | Every page, API call and WebSocket (`wss://`)                                                                                                                                                                                                                                                                     | **PQ** on Cloudflare's default, when the browser offers `X25519MLKEM768`                                                                                       | Verify once; keep edge minimum TLS at 1.2+ and TLS 1.3 on                                                                     |
| Plain HTTP, Cloudflare edge to Apache `:80`                                                                                                     | `deploy/apache/rmhstudios.conf`, `wiki.rmhstudios.com.conf`, `status.rmhstudios.com.conf`                                                                                                                                                                                                                         | **None**: not even classical TLS                                                                                                                               | Origin TLS 1.3 with `X25519MLKEM768`, or a cloudflared tunnel ([below](#cloudflare-to-origin))                                |
| Apache to `rmh-web`, Node, Postgres, Redis                                                                                                      | `localhost` / the compose network on the same host                                                                                                                                                                                                                                                                | No network hop                                                                                                                                                 | None                                                                                                                          |
| Outbound TLS from Node (Stripe, Discord, R2 via `lib/storage/s3-client.server.ts`, AI provider, OAuth token exchange, web push delivery, email) | Node 26.15.1, OpenSSL 3.5.10, `tls.DEFAULT_ECDH_CURVE = 'auto'`                                                                                                                                                                                                                                                   | **PQ offered** by default; negotiated where the server supports it, else X25519                                                                                | Pinned by `lib/__tests__/post-quantum-tls.test.ts`; never set `ecdhCurve` without `X25519MLKEM768`                            |
| Outbound TLS from Go (`status`, `assets`)                                                                                                       | `go-services/go.mod`: go 1.26.8, toolchain go1.27.5                                                                                                                                                                                                                                                               | **PQ offered**: `crypto/tls` enables `X25519MLKEM768` when `CurvePreferences` is nil (Go 1.24+)                                                                | Never set `CurvePreferences` without it, or `GODEBUG=tlsmlkem=0`                                                              |
| Host tools: `aws` CLI (backup upload), `curl` (on-call check-ins)                                                                               | System OpenSSL on the VPS                                                                                                                                                                                                                                                                                         | Classical on an OpenSSL 3.0 host                                                                                                                               | Backups are now encrypted before upload (below); OS upgrade to OpenSSL 3.5 fixes the rest                                     |
| Database dumps to R2                                                                                                                            | `deploy/backup/pg-backup.sh`                                                                                                                                                                                                                                                                                      | Was plaintext (R2 server-side encryption only). Now **PQ** when `BACKUP_AGE_RECIPIENTS_FILE` is set: age 1.3+, `age1pq1` (ML-KEM-768 + X25519) recipients only | Install age and the recipient, then set `BACKUP_REQUIRE_ENCRYPTION=1` (`deploy/backup/README.md`, "Encrypt the dumps")        |
| Provider OAuth access/refresh/id tokens                                                                                                         | `account` table; `lib/auth.ts` `account.encryptOAuthTokens`                                                                                                                                                                                                                                                       | Were plaintext. Now XChaCha20-Poly1305, key = SHA-256(`BETTER_AUTH_SECRET`): **PQ** (256-bit)                                                                  | Old rows are re-encrypted on the user's next provider sign-in; optional one-off cleanup below                                 |
| TOTP secrets, 2FA backup codes                                                                                                                  | Better Auth `twoFactor` (`storeBackupCodes: 'encrypted'`)                                                                                                                                                                                                                                                         | Symmetric, 256-bit key: **PQ**                                                                                                                                 | None                                                                                                                          |
| Session cookies (`__Secure-better-auth.session_token`, `session_data`)                                                                          | Better Auth, HMAC-SHA256 with `BETTER_AUTH_SECRET`                                                                                                                                                                                                                                                                | **PQ**                                                                                                                                                         | None                                                                                                                          |
| Session tokens as hub credentials                                                                                                               | `server/shared/session-auth.ts` looks up the raw `session.token`                                                                                                                                                                                                                                                  | Not a cipher question: a database copy holds working hub credentials                                                                                           | Long-term: short-lived HMAC socket tickets or hashed lookup (stage 5)                                                         |
| Passwords                                                                                                                                       | Better Auth default scrypt                                                                                                                                                                                                                                                                                        | Hash, memory-hard: **PQ**                                                                                                                                      | None                                                                                                                          |
| Email OTPs, password-reset identifiers                                                                                                          | Stored hashed (`storeOTP: 'hashed'`)                                                                                                                                                                                                                                                                              | **PQ**                                                                                                                                                         | None                                                                                                                          |
| Sign in with RMH Studios, access and refresh tokens                                                                                             | `lib/auth/oauth-provider.server.ts`; stored as SHA-256 hashes (`lib/auth/oauth-token.server.ts`)                                                                                                                                                                                                                  | **PQ**                                                                                                                                                         | None                                                                                                                          |
| Sign in with RMH Studios, ID tokens                                                                                                             | Better Auth `jwt` plugin, EdDSA (Ed25519), private key stored encrypted                                                                                                                                                                                                                                           | **Classical** signature                                                                                                                                        | Follow the plugin when it offers ML-DSA; nothing to harvest meanwhile                                                         |
| Hosted-world tickets, crossing tokens                                                                                                           | `lib/worlds/tickets.server.ts`, `web-rs/crates/crossing/src/packet.rs`, HMAC-SHA256                                                                                                                                                                                                                               | **PQ**                                                                                                                                                         | None                                                                                                                          |
| Hosted-world passwords                                                                                                                          | `lib/worlds/password.server.ts`, salted scrypt                                                                                                                                                                                                                                                                    | **PQ**                                                                                                                                                         | None                                                                                                                          |
| Hosted-world game traffic                                                                                                                       | UDP through `web-rs/crates/crossing`, passed on unread                                                                                                                                                                                                                                                            | The crossing adds no encryption: what the packets hold is as private as the game makes it                                                                      | The game's own ([hosted worlds](../hosted-worlds.md))                                                                         |
| Developer API keys                                                                                                                              | `lib/api/developer-auth.server.ts`, SHA-256 of a high-entropy key                                                                                                                                                                                                                                                 | **PQ**                                                                                                                                                         | None                                                                                                                          |
| Webhook signatures (outbound developer webhooks)                                                                                                | `lib/webhooks/signature.ts`, HMAC-SHA256                                                                                                                                                                                                                                                                          | **PQ**                                                                                                                                                         | Signing secrets are stored in plaintext: a database copy can forge them (stage 5)                                             |
| Exchange stream tokens, wiki SSO, unsubscribe links, Slice It run tokens, Toolbox media tokens, IP hashing, party contracts, on-call signing    | HMAC-SHA256 (`lib/exchange/stream-token.server.ts`, `lib/wiki/sso.server.ts`, `lib/email/unsubscribe.ts`, `features/slice-it/engine/run-token.server.ts`, `lib/toolbox/social/media-token.server.ts`, `lib/hash-ip.server.ts`, `server/socket-server/party-contract.ts`, `deploy/oncall-watchdog/src/signing.ts`) | **PQ**                                                                                                                                                         | None                                                                                                                          |
| Internal server-to-server auth                                                                                                                  | `lib/internal-auth.ts`, shared secret compared via SHA-256 + `timingSafeEqual`                                                                                                                                                                                                                                    | **PQ**                                                                                                                                                         | None                                                                                                                          |
| Stripe webhook verification                                                                                                                     | Stripe SDK, HMAC-SHA256                                                                                                                                                                                                                                                                                           | **PQ**                                                                                                                                                         | None                                                                                                                          |
| TURN credentials                                                                                                                                | `lib/call/api/calls.ice.server.ts`, `server/socket-server/handlers/tf2-p2p.ts`, `features/balatro/server/p2p.ts`, `features/hearthworks/server/p2p.ts`, HMAC-SHA1 (TURN REST API)                                                                                                                                 | HMAC-SHA1 is still a sound MAC: **PQ** at its key size                                                                                                         | None (fixed by the TURN spec)                                                                                                 |
| TOTP codes (Toolbox)                                                                                                                            | `lib/toolbox/totp.ts`, HMAC-SHA1 (RFC 6238)                                                                                                                                                                                                                                                                       | Sound as a MAC                                                                                                                                                 | None                                                                                                                          |
| P2P room passwords                                                                                                                              | `server/socket-server/p2p/room-password.ts`, salted scrypt, in memory                                                                                                                                                                                                                                             | **PQ**                                                                                                                                                         | None                                                                                                                          |
| Résumé encryption (RMHLadder)                                                                                                                   | `lib/rmhladder/resume/crypto.server.ts`, AES-256-GCM                                                                                                                                                                                                                                                              | **PQ**                                                                                                                                                         | None                                                                                                                          |
| Passkeys / WebAuthn                                                                                                                             | `@better-auth/passkey` (ES256, EdDSA, RS256)                                                                                                                                                                                                                                                                      | **Classical** signatures                                                                                                                                       | Wait for ML-DSA COSE algorithms in WebAuthn and authenticators; nothing to harvest meanwhile                                  |
| Web Push (VAPID, payload encryption)                                                                                                            | `lib/push/send.server.ts` via `web-push` (ECDSA P-256, ECDH P-256 + AES-128-GCM)                                                                                                                                                                                                                                  | **Classical**: payloads are harvestable                                                                                                                        | Fixed by RFC 8291/8292; keep push payloads free of secrets (they carry notification text, which can include message previews) |
| Discord interaction signatures                                                                                                                  | `deploy/oncall-watchdog/src/discord.ts`, Ed25519 verify                                                                                                                                                                                                                                                           | **Classical**                                                                                                                                                  | Provider-defined                                                                                                              |
| Certificates (edge, Origin CA, Authenticated Origin Pulls)                                                                                      | Cloudflare                                                                                                                                                                                                                                                                                                        | **Classical** today                                                                                                                                            | Adopt ML-DSA certificates as Cloudflare and browsers ship them                                                                |
| TF2 HUD blob addresses                                                                                                                          | `lib/tf2-hud/hud.server.ts`, SHA-1 content address, global first-writer-wins                                                                                                                                                                                                                                      | SHA-1 collisions are practical (classical)                                                                                                                     | **Fixed here:** a dedupe links only when the stored bytes are identical; SHA-256 addressing is stage 6                        |
| ETags, cache keys, fingerprints                                                                                                                 | SHA-1 in `lib/api/handler.server.ts`, `lib/sitemap-serve.server.ts`, `lib/tf2-loadout/stored-cache.server.ts`, `lib/og/api/og.replay.$id.server.ts`, `lib/ops/error-inbox.server.ts`, `lib/sohumtracker/stream.server.ts`; MD5 `Content-MD5` in `lib/exchange/archive.server.ts`                                  | **n/a**                                                                                                                                                        | None                                                                                                                          |
| Game randomness (casino shoes, Hold'em deck, roulette, table codes)                                                                             | `features/casino/engine/*/logic.ts`, `features/casino/server/room-seats.ts`                                                                                                                                                                                                                                       | Was `Math.random` (xorshift128+, state recoverable from dealt cards). Now **CSPRNG** (`crypto.getRandomValues` with rejection sampling)                        | Gated by `features/casino/server/__tests__/casino-rng.test.ts`                                                                |

## Transport

### Browser to Cloudflare

Cloudflare negotiates `X25519MLKEM768` with any client that offers it, on every proxied zone, by default, over TLS 1.3
for HTTP/1.1, HTTP/2 and HTTP/3. Clients that do not offer it get classical X25519. Nothing in the repo controls this;
the zone settings to keep are TLS 1.3 on and a minimum TLS version of 1.2.

Confirm once (see [Verify](#verify)) and record the date here: _not yet confirmed from a browser_.

### Cloudflare to origin

Today: Apache on plaintext `:80`, so Cloudflare must be in **Flexible** mode. Cloudflare offers `X25519MLKEM768` to
origins that speak TLS 1.3, but this origin speaks no TLS. Two ways to fix it; both need the VPS and the Cloudflare
dashboard.

**Option A: Apache `:443` with an Origin CA certificate.** The block is
[`deploy/apache/rmhstudios-tls.conf.example`](../../deploy/apache/rmhstudios-tls.conf.example):

- `SSLEngine on`, a Cloudflare Origin CA certificate covering `rmhstudios.com` and `*.rmhstudios.com`, and
  `SSLProtocol -all +TLSv1.3`.
- `SSLOpenSSLConfCmd Groups X25519MLKEM768:X25519:secp256r1`. This needs Apache's `mod_ssl` linked against **OpenSSL 3.5
  or later**: Debian 13 ships it; Ubuntu 24.04 LTS ships 3.0, which has no ML-KEM. Check `openssl version` and
  `ldd /usr/lib/apache2/modules/mod_ssl.so | grep libssl` first. An unknown group name stops `mod_ssl` from starting.
- OpenSSL 3.5 can also express "prefer the hybrid even if the client's first key share is classical" with its tuple
  syntax, `X25519MLKEM768 / X25519:secp256r1`, which makes the server ask for an ML-KEM key share with a
  HelloRetryRequest. Use it if the check under [Verify](#verify) shows Cloudflare negotiating X25519. Cloudflare also
  has a zone setting that makes the edge send its ML-KEM key share first; see Cloudflare's "post-quantum between
  Cloudflare and origin servers" documentation for its current name.
- **Authenticated Origin Pulls** (`SSLVerifyClient require`, `SSLVerifyDepth 1`, `SSLCACertificateFile` = the
  origin-pull CA), so only Cloudflare can complete a handshake. Zone-level AOP uses a CA every Cloudflare customer
  shares; per-hostname AOP with your own client certificate also stops another Cloudflare zone from pointing at this IP.
- Then switch the SSL/TLS mode to **Full (strict)**. The mode is zone-wide: the wiki and status hosts need their `:443`
  vhost first, or a Configuration Rule that sets the mode per hostname. Then close `:80` and allow `:443` only from
  [Cloudflare's ranges](https://www.cloudflare.com/ips/).
- `deploy/apache/sync-vhost.sh`'s content guard accepts SSL directives. Once the live vhost is `*:443`, commit the same
  change to `rmhstudios.conf`, or the next deploy syncs the `:80` vhost back.

**Option B: a cloudflared tunnel.** This option does not depend on the host's OpenSSL.

- Add a `cloudflared` service (`tunnel --no-autoupdate run`, token from a root-only env file). It needs host networking,
  or a route to Apache on `127.0.0.1:80`.
- Recent cloudflared releases use post-quantum key agreement on their QUIC connection to the edge by default.
  `--post-quantum` makes that strict, with no classical fallback.
- Bind Apache to `127.0.0.1:80` and close `:80` and `:443` to the internet, so the origin has no public web listener.
- Add `RemoteIPTrustedProxy 127.0.0.1 ::1` next to the Cloudflare ranges. `CF-Connecting-IP` still carries the client
  address.
- The hop from cloudflared to Apache is loopback only.

Either way the crossing for hosted worlds stays apart. It needs UDP 24600 to 25000 open and a DNS name that is not
proxied, which shows this machine's address
([enabling the crossing](../../deploy/README.md#enabling-the-crossing-hosted-worlds)).

Choose A if the VPS already has OpenSSL 3.5 (or is moving to Debian 13), and B otherwise. B also removes the
firewall-allowlist upkeep that the current mod_remoteip comment depends on.

### Outbound

- **Node.** Every outbound HTTPS call uses Node's TLS defaults. Nothing in `lib/`, `server/`, `app/`, `features/` or
  `scripts/` sets `ecdhCurve` or a custom `secureContext`. The one custom undici `Agent` (`lib/ssrf-guard.server.ts`)
  overrides only the DNS lookup.
- Node 26.15.1 bundles OpenSSL 3.5.10, whose default group list sends an `X25519MLKEM768` key share first.
  `lib/__tests__/post-quantum-tls.test.ts` reads the key shares out of the first message a client sends to a loopback
  socket (offline, no certificate) and fails if the runtime stops sending it first. Bun 1.5.0 (BoringSSL) sends it too.
- The production images run the same Node version (`node:26.15.1-alpine`). To confirm their OpenSSL, run
  `docker compose exec web node -p process.versions.openssl`.
- **Go.** `crypto/tls` offers `X25519MLKEM768` by default when `Config.CurvePreferences` is nil (Go 1.24+; the module is
  on go 1.26). No Go code sets `CurvePreferences` or `GODEBUG=tlsmlkem=0`.
- **Host.** The `aws` CLI and `curl` on the VPS use the system OpenSSL, which is classical on 3.0. The database dump is
  now encrypted before upload, so the classical TLS session carries ciphertext.

## Staged checklist

**Stage 0: in the repo (this change)**

- [x] Casino shoes, the Hold'em deck, roulette spins and table codes come from a CSPRNG, not `Math.random`.
- [x] TF2 HUD blob dedupe compares bytes before linking an uploader to an existing SHA-1 (no cross-user substitution by
      collision).
- [x] Provider OAuth tokens stored encrypted (`account.encryptOAuthTokens`).
- [x] `pg-backup.sh`: `umask 077`, a private `mktemp -d` work dir, and one EXIT trap (the old second trap silenced the
      failure alert). Also opt-in age encryption to `age1pq1` recipients only, and `BACKUP_REQUIRE_ENCRYPTION`.
      `restore-drill.sh` decrypts `.dump.age`.
- [x] `rmh-db-backup.service`: `UMask=0077`, `PrivateTmp=yes`, `NoNewPrivileges=yes`, `ProtectSystem=full`.
- [x] `/security` no longer claims "managed databases ... encrypted at rest".
- [x] The Node default-group test, the example TLS vhost, and this page.

**Stage 1: confirm the edge (minutes, no risk)**

- [ ] Check a browser session and record the result above (see [Verify](#verify)).
- [ ] Dashboard: TLS 1.3 on, minimum TLS 1.2, Always Use HTTPS on.

**Stage 2: encrypt Cloudflare to origin (the priority)**

- [ ] Decide A or B ([above](#cloudflare-to-origin)). Read `openssl version` on the VPS.
- [ ] A: `a2enmod ssl`; install the Origin CA certificate and the origin-pull CA. Add the TLS block to the main, wiki
      and status vhosts, then run `apache2ctl configtest` and reload. Set **Full (strict)**, then turn on
      **Authenticated Origin Pulls**. Replace `:80` with the deny vhost and firewall `:443` to Cloudflare's ranges.
      Commit the `*:443` vhost to `deploy/apache/rmhstudios.conf`, and update its header comments and
      `deploy/terraform/dns.tf`'s wiki comment.
- [ ] B: create the tunnel and route the three hostnames to it. Add the `cloudflared` service with `--post-quantum`.
      Bind Apache to loopback, trust `127.0.0.1` in mod_remoteip, and close `:80`/`:443`.
- [ ] Verify the origin negotiates `X25519MLKEM768`, then record it here.

**Stage 3: post-quantum backups**

- [ ] Install age 1.3+ on the VPS. Run `age-keygen -pq` **offline**, and put the `age1pq1` recipient in
      `/etc/rmhstudios/backup-recipients.txt`.
- [ ] Set `BACKUP_AGE_RECIPIENTS_FILE` and `BACKUP_REQUIRE_ENCRYPTION=1` in `/etc/rmhstudios/db-backup.env`.
- [ ] Re-copy `deploy/systemd/rmh-db-backup.service` and run `systemctl daemon-reload` (the unit is installed by hand).
- [ ] Run the restore drill with the identity brought in for the drill only.
- [ ] Delete the plaintext dumps already in the bucket, or let retention age them out (30 days; 12 months for
      monthlies).

**Stage 4: database hygiene (optional, needs a migration or a one-off statement)**

- [ ] Clear provider tokens written before stage 0. Nothing in the site reads them:
      `UPDATE "account" SET "accessToken" = NULL, "refreshToken" = NULL, "idToken" = NULL WHERE "providerId" <> 'credential';`
- [ ] Encrypt the Postgres volume, or state plainly on `/security` that the database is self-hosted.

**Stage 5: credentials a database copy would hand over (design work)**

- [ ] Hubs: authenticate with a short-lived HMAC socket ticket minted by an API route, or look sessions up by token
      hash, so a dump holds no working hub credential.
- [ ] Encrypt developer webhook signing secrets at rest, the way TOTP secrets are.

**Stage 6: TF2 HUD content addressing**

- [ ] Add a nullable `sha256` column to `Tf2HudBlob` (migration). Write it for new blobs and compare it on dedupe;
      later, switch the client manifest and storage key to SHA-256 and keep SHA-1 as a legacy lookup.

**Stage 7: watch list (signatures)**

- [ ] WebAuthn ML-DSA algorithms, once authenticators ship them.
- [ ] Cloudflare ML-DSA certificates, at the edge and for Authenticated Origin Pulls.
- [ ] A post-quantum successor to VAPID and Web Push encryption.

## Verify

- **Edge, from a browser.** Open the site in current Chrome or Edge. DevTools > Security (or Privacy and security) >
  Connection should show the key exchange as `X25519MLKEM768`.
- **Edge, from a shell with OpenSSL 3.5.** Run
  `openssl s_client -connect rmhstudios.com:443 -servername rmhstudios.com -groups X25519MLKEM768 </dev/null`. The
  handshake succeeds only if the edge speaks the hybrid, and the output names the negotiated group.
- **Origin, on the VPS (option A).** Run
  `openssl s_client -connect 127.0.0.1:443 -servername rmhstudios.com -groups X25519MLKEM768 </dev/null`. With
  Authenticated Origin Pulls on, the server rejects the connection for want of a client certificate, but the group is
  agreed before that and is printed.
- **Cloudflare to origin.** Temporarily set `Groups X25519MLKEM768`, alone, on the origin and load the site through
  Cloudflare. If it loads, the edge negotiated the hybrid with the origin. Then restore the fallbacks.
- **Tunnel (option B).** Run with `--post-quantum`. A tunnel that cannot agree a post-quantum key refuses to connect, so
  "connected" is the proof.
- **Backups.** `aws s3 ls s3://<bucket>/daily/ --recursive | tail -1` ends in `.dump.age`, and the restore drill passes.

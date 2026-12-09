# rmh on-call watchdog

A Cloudflare Worker that pages `@oncall` in Discord `#rmh-oncall`. It runs
**off the VPS** on purpose: the in-house status service lives on the box it
monitors, so the box dying was the one outage nothing would report.

| Path | Caller | Gate |
|---|---|---|
| cron, every minute | Cloudflare | — (probes `/`, `/api/ready`, status freshness; heartbeats; re-pages) |
| `POST /interactions` | Discord (Ack / Escalate buttons) | Discord Ed25519 signature; buttons work only in the on-call channel; anyone there can ✅ Acknowledge, while 🔺 Escalate and ✔️ Resolve need `@oncall` |
| `POST /v1/alert`, `POST /v1/heartbeat/<name>`, `GET /v1/alarms` | the VPS | HMAC-SHA256 signature over timestamp + nonce + method + path + body with `ONCALL_SIGNING_SECRET`; ±5 min window; each nonce accepted once (replay-proof). Fails closed if the secret is unset — see `src/signing.ts` |

It is deployed to its own Cloudflare account on a `workers.dev` URL, not on
the `rmhstudios.com` zone — on-call only needs it to be off the VPS. Set
`ONCALL_URL` to that URL wherever a sender needs it.

**Cross-check with the status page.** When the site or readiness probe fails, the
watchdog asks the status service's `/api/status` (the VPS-side prober behind the
status page) what it sees. If that data is fresh and reports the same component
(`Website` / `App readiness`) up or degraded, the failure is treated as specific
to the watchdog's network path and pages only after 15 consecutive minutes
instead of 3, with the disagreement spelled out in the alert. An unreachable or
stale status service never excuses a failure.

Severity follows the Sev1–5 policy: **Sev2 is the page** (mentions `@oncall`,
re-mentions every 10 min until someone presses ✅ Acknowledge). Sev1 is only
ever a human pressing 🔺 Escalate. Sev3–5 post without a mention.

All state (alarms, acks, probe counters, heartbeats) is in one SQLite-backed
Durable Object, so a click and a cron tick can never lose each other's write.

## Alarm API (`POST /v1/alert`)

```json
{ "state": "firing", "id": "A05", "instance": "primary", "sev": 2,
  "title": "Postgres down", "detail": "SELECT 1 failed twice", "source": "status",
  "runbook": "A05" }
```

`state: "resolved"` with the same `id` (+ `instance`) clears it. Re-sending
`firing` while it is open updates it in place — no duplicate page. `sev: 1` is
rejected (humans escalate). Heartbeats (`status`, `pg-backup`) only arm after
their first check-in, so silence can't page before the sender exists.

**Attachments.** `detail` is capped (3500 chars stored, 4000 shown in the embed,
and a resolve echoes it into a reply capped at 2000). Long evidence goes in an
optional text file instead:

```json
{ "...": "...", "attachment": { "name": "diagnostics-content-feed-180349.txt", "content": "…" } }
```

`name` is letters, digits and `. _ -` ending in `.txt`; `content` is 1–40000
characters. The file is posted with the new alert message, as a quiet
"📎 Updated diagnostics" reply when an alarm that is already firing sends one,
and with the resolve reply. It is never stored. The echoed resolve note is
clamped to 1500 characters. A Worker that predates the field ignores it, so
sender and Worker can be deployed in either order (`wrangler deploy --config
deploy/oncall-watchdog/wrangler.toml`, with the pinned wrangler from step 4;
files appear once the Worker is redeployed).

## One-time setup

Do these **in this order** — the gates are proven closed before anything real
is sent to them.

1. **Discord app** (developer portal → New Application `RMH Oncall`): note the
   Application ID and Public Key (not secret); Bot → Reset Token (**secret** —
   never paste it anywhere but step 4). OAuth2 URL Generator → scope `bot`,
   permissions View Channel / Send Messages / Read Message History / Embed
   Links → add it to the server. Make sure it can post in `#rmh-oncall`.
2. **Fill the vars** in `wrangler.toml`: `DISCORD_APPLICATION_ID`,
   `DISCORD_PUBLIC_KEY`, `ONCALL_CHANNEL_ID` (Developer Mode → right-click the
   channel → Copy ID), optionally `ESCALATION_ROLE_ID`.
3. **Signing secret** — one random value shared by the Worker and the VPS:
   ```bash
   openssl rand -hex 32    # store it in a password manager; never in git or chat
   ```
   It goes into `wrangler secret put ONCALL_SIGNING_SECRET` (step 4) and the
   VPS `.env.production` as `ONCALL_SIGNING_SECRET=…`.
4. **Deploy + secrets** (from the repo root). wrangler comes from this
   folder's own `pnpm-lock.yaml`, so it and everything under it are pinned by
   integrity hash, as in the workflow; never `npx wrangler@…`, which resolves
   its dependencies fresh while holding your Cloudflare login:
   ```bash
   pnpm install --dir deploy/oncall-watchdog --frozen-lockfile --ignore-workspace
   wrangler() { deploy/oncall-watchdog/node_modules/.bin/wrangler "$@"; }
   wrangler login
   wrangler deploy --config deploy/oncall-watchdog/wrangler.toml
   wrangler secret put DISCORD_BOT_TOKEN     --config deploy/oncall-watchdog/wrangler.toml
   wrangler secret put ONCALL_SIGNING_SECRET --config deploy/oncall-watchdog/wrangler.toml
   wrangler secret put ONCALL_WEBHOOK_URL    --config deploy/oncall-watchdog/wrangler.toml   # fallback
   ```
   To move wrangler, change its exact version in `package.json` and run
   `pnpm install --dir deploy/oncall-watchdog --ignore-workspace --lockfile-only`.
5. **Verify the gates reject unsigned callers — before anything else:**
   ```bash
   # Must be 401 {"error":"missing or malformed signature headers"}
   # (a 503 "signing secret not configured" means step 4's secret is missing).
   curl -si -X POST https://rmh-oncall-watchdog.<subdomain>.workers.dev/v1/alert -d '{}' | head -1
   # Must be 401 "invalid request signature".
   curl -si -X POST https://rmh-oncall-watchdog.<subdomain>.workers.dev/interactions -d '{}' | head -1
   # Anything else must 404.
   curl -si https://rmh-oncall-watchdog.<subdomain>.workers.dev/ | head -1
   ```
6. **Point Discord at it:** developer portal → General Information →
   Interactions Endpoint URL = `https://rmh-oncall-watchdog.<subdomain>.workers.dev/interactions` →
   Save (Discord verifies the signature check live; it refuses to save if it
   fails).
7. **Send a test page** (reads `ONCALL_SIGNING_SECRET` from the env or `.env.production`):
   ```bash
   deploy/oncall-watchdog/scripts/test-alert.sh firing   # pages @oncall with Ack/Escalate buttons
   deploy/oncall-watchdog/scripts/test-alert.sh resolved
   ```

## Deploys after the first

`.github/workflows/oncall-watchdog.yml` tests every PR that touches this
directory and deploys on merge to `main`. It needs two repo (or
`oncall-watchdog` environment) secrets — named apart from the site's own
`CLOUDFLARE_API_TOKEN`, which belongs to a different account:

- `ONCALL_CLOUDFLARE_API_TOKEN` — Cloudflare → My Profile → API Tokens →
  *Edit Cloudflare Workers* template, scoped to the watchdog's account.
- `ONCALL_CLOUDFLARE_ACCOUNT_ID` — Workers & Pages → Account details → Account ID.

CI never sets Worker secrets; those stay as put by hand in step 4.

## `/page` — cutting a ticket by hand

Any member of the server can type `/page` in Discord: pick a severity (SEV1–5),
a title, optional details. It becomes a `TICKET:<id>` alarm in `#rmh-oncall`
like any other — SEV1/SEV2 ping `@oncall` (SEV1 also the escalation role) and
re-ping until acknowledged — plus a **Resolve** button, since nothing clears a
person's ticket automatically. Only `@oncall` can press the buttons. Each person
can cut 5 tickets an hour. The confirmation is visible only to the reporter.

Register (or update) the command once per change to its definition:

```bash
DISCORD_BOT_TOKEN=… node deploy/oncall-watchdog/scripts/register-commands.mjs <application id> <guild id>
```

## Operating notes

- Logs: `wrangler tail --config deploy/oncall-watchdog/wrangler.toml` (the
  pinned wrangler, step 4).
- Current alarms: `GET /v1/alarms` (signed, like every /v1 call).
- Rotating the signing secret: `wrangler secret put` the new value and update
  `.env.production` together; requests signed with the old one fail until both match.
- If the bot token breaks, alerts still arrive through the fallback webhook
  (plain message, no buttons) — ack in the dashboard instead.
- Who's on call is just who holds the `@oncall` role — rotate by moving it.

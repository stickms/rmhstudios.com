# Status page (status.rmhstudios.com)

The standalone Go service in `go-services/internal/status` (binary `go-services/cmd/status`, port 7008, Compose service
`status`). It probes every surface of the platform every 15 seconds, keeps the history, and serves the dashboard, the
incident and maintenance record, and a set of machine-readable APIs. It is its own process on purpose: it has to be up
when everything else isn't.

## The design: the field

The owner asked on 2026-12-30 for a page "beyond any type of design", "ingrained into the human brain as much as it is
an interface". Every HTML surface (`/`, `/services/{slug}`, `/history`, `/incidents/{id}`, `/report`, the not-found
page), the embed, the badge and the favicon are made from one figure, the field, drawn the way the eye hands a picture
to the brain. Sources, timings and measured cost are in
[`go-services/internal/status/REFERENCES.md`](../go-services/internal/status/REFERENCES.md).

- **One eye.** The page opens on a disc of words in a field of marks. The centre is now, and the only place with words.
  Outward is the past, coarser as it goes: the last 60 checks, then 90 hours, then 90 days. Each service is one arm,
  named on the rim. The other pages point the same eye at something else: one service through time, a year of days, one
  incident's minutes, one month.
- **Marks.** Shape carries the state and colour repeats it. A dot is well; a dot with a pinhole is well but for a stray
  failure; an open ring is trouble; a slit is down; a bar lying across is planned work; a speck is nothing recorded. The
  same six are used in the field, the strips, the symbols beside words, the badge and the favicon (`symbols.go`). Down
  also turns the centre inside out, light on dark for dark on light.
- **Reading it.** Scrolling moves through time and never takes the scroll away from the page. Pointing at a mark, or
  walking there with the arrow keys, puts its words in the centre. "Read it in words" goes to the same facts as text and
  tables, which is also what a screen reader is given. "Listen" (or `l`) plays one chord, a voice for each service.
- **Alive only when it is.** The field breathes while the page is live, sends out a ripple when a check arrives, and
  holds its breath when it is paused or offline.
- **Colour.** One declaration in `style.go` `styleCore`: Night is `#16161D`, Day `#ECEEF4`, well is blue, trouble
  yellow. `TestContrastTokens` holds text at 4.5:1 and marks and control edges at 3:1.
- **Type.** Radio Canada Big, one embedded variable file.
- **Still.** The Display menu's "Still motion" (`m`, `rmh-status:motion`, settable with `?motion=still`) stops all
  movement; the page is complete without it. As on the main site, the system's own reduced-motion setting is not read.
- **Right to left.** `?dir=rtl` mirrors the layout; text and figures take their direction from their own content
  (`unicode-bidi: plaintext`), so an English time or "237 ms" stays readable in a mirrored page.
- **Known gap: languages.** The service is English only. Page text goes through `T()` in `copy.go`, the stand-in for a
  catalogue, but there is no Arabic or other catalogue, and the words the script writes at the centre and in its toasts
  are literal English in `assets/page.js`.

### How it is drawn

`field.go` builds the field (`timeField`, `daysField`, `monthField`, `incidentField`) and draws it as a still SVG, which
is all a reader without a script or WebGL gets. `assets/field.js` draws the same data in one WebGL triangle; the two
share one geometry, which `TestFieldGeometry` holds together. `assets/page.js` is everything else the page does. Both
are embedded, joined and served as one file at `/_/page-<hash>.js`, cached for good, so the 30-second refresh asks for
the document alone.

## See it without a stack

From `go-services/`, with nothing else running:

```bash
STATUS_SERVE_ADDR=127.0.0.1:7999 go test -run TestServeFixture -timeout 0 ./internal/status   # serve it, with made-up data
STATUS_RENDER_DUMP=/tmp/status.html go test -run TestDumpDashboard ./internal/status          # or write the page to a file
STATUS_PLAYWRIGHT_DIR=<a folder with playwright in node_modules> go test -run TestFirstScreenFits ./internal/status
```

The last one checks in a browser that the first screen fits at three window sizes; without Playwright it is skipped.
`TestBudgetBytes` holds the size: at most 120 KB for a first load with the font, and gzipped at most 40 KB of HTML, 14
KB of script and 10 KB of CSS.

## What it probes

`buildTargets` in `cmd/status/main.go` is the list. Website, App readiness, Content feed and Sitemap go through the
public address, as a visitor does. Realtime / Games, RMHbox and RMHtube are asked for `/health` inside the Compose
network. Database is there with `DATABASE_URL`, RMexcHange with `STATUS_EXCHANGE_URL`. The Node jobs worker has no port,
so it is not a tile: `workers.go` reads the freshness of its jobs from the database and raises the alarms A19, B06 and
B07.

## How the numbers are computed

- **A check** is one probe of one service: `up`, `degraded` (answered, but wrong content, a 4xx/5xx, or over its latency
  budget) or `down` (no answer). `unknown` (not configured) is never recorded.
- **Uptime** is `up ÷ (up + degraded + down)` over a window. **Availability** counts a degraded answer as answered.
  Checks taken inside a maintenance window are recorded separately and count toward neither.
- **Windows**: 1h comes from the raw ring of recent checks (exact); 24h from the hourly buckets; 7d/30d/90d from the
  daily rollups. The number under each strip is the whole retained hourly window (90h by default) — the same number
  `/api/status` serves as `uptimePct`.
- **Bars** are classified by the _share_ of their checks that failed (`BarSeverity` in `view.go`): none → a dot; under
  2% → a dot with a pinhole (a _blip_ — at most 4 of the 240 checks in an hour); 10% or more hard-down → a slit
  (_major_); anything else → an open ring (_partial_). Before this, a bar went red if a single check in it failed, so a
  service at 99.4% uptime — one stray timeout an hour — rendered as a wall of red. The strip and the percentage now say
  the same thing.
- **Strips are aligned to the wall clock**: slot _n_ is always "n hours ago", so a gap in the prober's own history shows
  as an empty slot rather than quietly compressing time.
- **Incidents** open automatically when a failure streak reaches `STATUS_INCIDENT_OPEN_AFTER` checks (default 4, i.e.
  60s) and are dated from the first failed check; `STATUS_INCIDENT_CLOSE_AFTER` good checks resolve them. Shorter
  streaks are counted as _blips_.
- **Percentiles**: exact (nearest-rank) over the last hour's raw checks; estimated from a 14-bin latency histogram over
  24h, clamped to the observed min/max.

### The 0% Sitemap

`/sitemap.xml` became a **sitemap index** (`<sitemapindex>`, see `app/routes/sitemap[.]xml.ts`) when it outgrew a single
`<urlset>`, but the probe kept asserting `<urlset`. Every check failed the content assertion, so the tile sat at
"Degraded" with 0.00% uptime while the sitemap was served correctly. The target now uses
`ExpectAny: ["<sitemapindex", "<urlset"]`, and `TestSitemapProbeAcceptsTheIndex` pins it.

### The degraded Website

From 1 December 2026 the Website read "Degraded" while it was well. The probe looks for a marker in the page and read
only its first 64 KB; the home page had grown past that before the marker appeared. A probe now reads on until it has
found what it expects, up to 4 MB (`readUntilMatch` in `probe.go`), and stops there, so a page is not read whole for
nothing. `TestExpectContentFarDownThePage` pins it.

### Short sitemap timeout bursts

The index used to fan out database counts on every request, including every 15-second status check. Catching rejected
counts did not protect against slow ones: the request could wait beyond the probe's four-second timeout.
`lib/sitemap.server.ts` now uses the shared single-flight SWR cache per section: counts are fresh for ten minutes and
usable for another hour while refreshing in the background. Cold requests wait at most one second for counts; slow
queries remain deduplicated and can warm the cache after that response. Sections without an available count are omitted,
with the static pages and healthy sections retained. Partial indexes use `max-age=60` so crawlers retry soon; complete
indexes retain the existing hourly cache policy. Only chunk counts are cached here; child sitemaps still enforce their
visibility rules. The status probe's timeout and incident thresholds are unchanged.

## The verdict headline

The H1, the title and the embed say one of: "All systems operational", "Some systems degraded", "Partial outage", "Major
outage", "Maintenance in progress" or "Status unknown". The words follow the services' states alone; an announcement, an
open incident or a maintenance window never rewrites them. "Partial outage" (new: it used to read "Major outage") is
some but not all services down; "Major outage" is every service down, or every service in the Core tier down. The band
colour rules are unchanged (any down service gets the red band). The JSON `indicator` is unchanged.

## Persistence

All three files live in `STATUS_DATA_DIR` (`/app/db` in Compose) and are written atomically (temp file + rename):

| File                    | Contents                                                                                                                                                                      |
| ----------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `status-history.json`   | Hourly buckets. Still readable by the old Node service: every field added since (`latN`, `latSum`, `latMin`, `latMax`, `latHist`, `maint`) is optional.                       |
| `status-extended.json`  | Daily rollups, the recent-check ring, per-service counters. Saved once a minute and on shutdown. On first boot without it, the daily view is rebuilt from the hourly history. |
| `status-incidents.json` | Incidents, maintenance windows, announcements. Saved on every change.                                                                                                         |

## Managing incidents and maintenance

Set `STATUS_ADMIN_TOKEN` to enable the write API. Without it every `/api/admin/*` route answers 404. All bodies are
JSON; times are Unix milliseconds.

```bash
TOKEN=…; S=https://status.rmhstudios.com

# Declare an incident (impact: none|minor|major|critical)
curl -sX POST $S/api/admin/incidents -H "Authorization: Bearer $TOKEN" \
  -d '{"title":"Sign-in errors","impact":"minor","components":["Website"],"body":"Investigating."}'

# Post an update (state: investigating|identified|monitoring|resolved)
curl -sX POST $S/api/admin/incidents/<id>/updates -H "Authorization: Bearer $TOKEN" \
  -d '{"state":"resolved","body":"Fixed by rotating the OAuth secret."}'

# Attach a postmortem, or edit title/impact/components
curl -sX PATCH $S/api/admin/incidents/<id> -H "Authorization: Bearer $TOKEN" \
  -d '{"postmortem":"Root cause: …"}'

# Schedule maintenance (omit components for a platform-wide window)
curl -sX POST $S/api/admin/maintenance -H "Authorization: Bearer $TOKEN" \
  -d '{"title":"Postgres upgrade","components":["Database"],"startsAt":1761100000000,"endsAt":1761103600000}'
curl -sX POST $S/api/admin/maintenance/<id>/cancel -H "Authorization: Bearer $TOKEN"

# Banner (level: info|warning|critical; link: https:// or a path)
curl -sX POST $S/api/admin/announcements -H "Authorization: Bearer $TOKEN" \
  -d '{"message":"Scheduled maintenance tonight","level":"warning"}'

# Check webhook delivery
curl -sX POST $S/api/admin/test-webhook -H "Authorization: Bearer $TOKEN"
```

`DELETE` exists for incidents, maintenance windows and announcements, for removing mistakes rather than rewriting
history.

## Diagnostics in on-call alarms

Every automatic-incident alarm sent to the on-call watchdog carries evidence built by `internal/status/diagnostics.go`,
in two forms of the same facts:

- a **compact summary** (≤1400 bytes) in the alarm's embed, as a code fence: the failing probe (target path, streak, DNS
  / connect / TLS / first-byte timings, address family and connect-attempt count, HTTP code and protocol), how many
  services are not up and which, the prober's cycle time, the status process (uptime, goroutines, heap, GC, build
  revision) and the host (load, `/proc/pressure` CPU / IO / memory stall, container CPU quota, memory against its limit,
  and CPU throttling during the failure, sampled once per cycle);
- the **full report** (≤32000 bytes) as a `diagnostics-<service>-<HHMMSS>.txt` attachment: all of the above plus the
  service's last 30 checks, **every service's state and last-probe timings side by side** (a shared front-door stall
  shows as Website, App readiness, Content feed and Sitemap failing together), the state-change timeline and the
  lifetime error / HTTP-code counters.

A resolve carries only the file: the watchdog echoes a resolve's detail into a reply capped at 2000 characters, so the
summary is left out of it.

Built from an allowlist. It never includes environment values, headers, cookies, bodies, resolved or peer IP addresses,
internal hostnames or URLs, or file paths; free-text probe errors are scrubbed of IP literals, URL hosts, control
characters and backticks first. Missing `/proc` or cgroup files just drop their line. Files appear once the watchdog
Worker is redeployed (see `deploy/oncall-watchdog/README.md`); until then only the summary shows.

## Public endpoints

| Path                                                                                                                                                                      | What                                                                      |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------- |
| `/`                                                                                                                                                                       | The dashboard                                                             |
| `/services/{slug}`                                                                                                                                                        | One service: its checks, windows, latency, failures and probe detail      |
| `/history` (`?component=slug`)                                                                                                                                            | Incident and maintenance archive by month                                 |
| `/incidents/{id}`                                                                                                                                                         | One incident: timeline, affected components, postmortem                   |
| `/report` (`?month=YYYY-MM`)                                                                                                                                              | Monthly uptime report against the SLO target                              |
| `/embed`, `/embed.js`                                                                                                                                                     | Iframe widget; script that renders a status pill into `[data-rmh-status]` |
| `/api/status`                                                                                                                                                             | Node-compatible current status (unchanged shape)                          |
| `/api/slo`                                                                                                                                                                | Error budgets and burn rates                                              |
| `/api/dashboard` (`?compact=1`)                                                                                                                                           | Everything the page shows                                                 |
| `/api/services`, `/api/services/{slug}`                                                                                                                                   | Per-service windows, latency, probe detail, history                       |
| `/api/uptime`                                                                                                                                                             | Multi-window uptime, per service and platform                             |
| `/api/history` (`?range=hourly\|daily\|recent&service=slug`), `/api/history.csv`                                                                                          | History, as JSON or CSV                                                   |
| `/api/incidents` (`?status=open\|resolved&component=slug`), `/api/incidents/{id}`                                                                                         | Incidents                                                                 |
| `/api/maintenance`, `/api/announcements`                                                                                                                                  | Windows and banners                                                       |
| `/api/v2/{status,summary,components,incidents,scheduled-maintenances}.json`, `/api/v2/incidents/unresolved.json`, `/api/v2/scheduled-maintenances/{upcoming,active}.json` | Statuspage.io-compatible API                                              |
| `/metrics`                                                                                                                                                                | Prometheus exposition                                                     |
| `/badge.svg`, `/badge/{slug}.svg` (`?style=uptime&window=7d&label=…`)                                                                                                     | SVG badges                                                                |
| `/feed.rss`, `/feed.atom`, `/maintenance.ics`                                                                                                                             | Feeds and the maintenance calendar                                        |
| `/health`, `/manifest.webmanifest`, `/robots.txt`                                                                                                                         | The service's own health, the web app manifest, crawling rules            |

Any page takes `?motion=still` and `?dir=rtl`. Public reads send `Access-Control-Allow-Origin: *`; responses are gzipped
for clients that accept it.

## Configuration

The _Status Page_ block in `.env.example` lists the common ones; the Compose service reads them from `.env.production`
through `env_file`. `cmd/status/main.go` reads these too:

| Variable                                                | Default                            | What                                                      |
| ------------------------------------------------------- | ---------------------------------- | --------------------------------------------------------- |
| `STATUS_SLO_TARGET`                                     | `0.999`                            | The uptime target, as a fraction and not a percentage     |
| `STATUS_SLO_FAST_WINDOW`, `STATUS_SLO_SLOW_WINDOW`      | `1h`, `6h`                         | The two burn-rate windows                                 |
| `STATUS_SLO_BUDGET_WINDOW`                              | `720h`                             | The error budget's window                                 |
| `STATUS_RESPONSE_CACHE_TTL`                             | `2s`                               | How long a drawn answer is reused; `0s` turns it off      |
| `STATUS_PAGE_NAME`                                      | `RMH Studios`                      | The name in the API, the feeds and the calendar           |
| `STATUS_PUBLIC_ORIGIN`                                  | the origin of `STATUS_WEBSITE_URL` | What App readiness, Content feed and Sitemap are asked on |
| `STATUS_{READY,FEED,SITEMAP,SOCKET,RMHBOX,RMHTUBE}_URL` |                                    | One probe's address                                       |

## Feature catalogue

What the October 2026 overhaul added, for reference when changing any of it. Since the field, the panels of one service
(99 to 109) and the switch from hours to days (97, `g`) are on `/services/{slug}`; pause, compact density and "Listen"
are on `/` alone; and tiers fold one at a time, so 122 is gone.

**Correctness** — 1. Sitemap probe accepts the sitemap index · 2. Bars classified by share of failed checks (blip /
partial / major) · 3. Strips aligned to wall-clock slots.

**Tracking** — 4. Per-bucket latency mean/min/max · 5. Per-bucket latency histogram · 6. 90 days of daily rollups · 7.
Daily backfill from existing hourly history · 8. Ring of the last 240 raw checks · 9. Request timing phases (DNS,
connect, TLS, server wait, transfer) · 10. Connection-reuse detection · 11. TLS certificate expiry, issuer, subject and
version · 12. HTTP protocol, response size and content type · 13. Status-class counters · 14. Failure categories
(timeout, DNS, refused, reset, TLS, network, 5xx, 4xx, content, slow, probe error) · 15. `ExpectAny` multi-marker
content assertions · 16. Success/failure streaks with start times · 17. Last up, last failure (with reason), last state
change · 18. State-change log and flap detection · 19. Blip counter · 20. Monitored-since and lifetime check count · 21.
Extended state persistence · 22. Prober self-monitoring.

**Statistics** — 23. Uptime over 1h/24h/7d/30d/90d · 24. Availability beside strict uptime · 25. Estimated downtime per
window · 26. Partial-window flag · 27. Exact p50/p95/p99 over the last hour · 28. Estimated percentiles over 24h · 29.
Apdex · 30. Latency trend (1h vs 24h) · 31. Uptime delta (24h vs the 24h before) · 32. MTTR (per service and platform)
· 33. MTBF · 34. Per-tier rollups · 35. Platform-wide uptime windows · 36. Error budget expressed as time of failure
left.

**Incidents** — 37. Automatic detection with a debounce · 38. Automatic resolution with duration and failed-check count
· 39. Automatic escalation from degraded to outage · 40. Impact derived from state and tier · 41. Declared (manual)
incidents · 42. Investigating / identified / monitoring / resolved lifecycle · 43. Update timelines · 44. Affected
components · 45. Postmortems · 46. Persistence · 47. Incident pages · 48. Monthly archive · 49. Archive filter by
component.

**Maintenance and announcements** — 50. Scheduled windows · 51. Automatic scheduled → in progress → completed · 52.
Cancel, edit and post updates · 53. "Maintenance" component state · 54. Excluded from uptime, error budgets and incident
detection · 55. In-progress banner and live countdowns · 56. iCal feed · 57. Scheduled announcement banners · 58. Static
banner from env · 59. Dismissible banners.

**Notifications** — 60. Outbound webhooks for incidents, maintenance and announcements · 61. Native Discord embeds · 62.
Native Slack messages · 63. HMAC-signed generic JSON · 64. Non-blocking queue with one retry · 65. Test-delivery
endpoint · 66. Opt-in browser notifications on state change · 67. In-page toasts on state change.

**APIs** — 68. `/api/dashboard` · 69. `/api/services[/{slug}]` · 70. `/api/uptime` · 71. `/api/history` · 72. CSV export
· 73. `/api/incidents` with filters · 74. `/api/maintenance` · 75. `/api/announcements` · 76–80. Statuspage v2 status,
summary, components (with groups), incidents and scheduled maintenances · 81. Prometheus `/metrics` · 82. Status badges
· 83. Uptime badges · 84. RSS · 85. Atom · 86. CORS on public reads · 87. Gzip · 88. Token-guarded admin API.

**Dashboard** — 89. Live refresh in place (scroll and open panels survive) · 90. Live / paused / offline indicator with
backoff · 91. Pause, resume and refresh now · 92. Next-update countdown and "updated … ago" · 93. Refresh paused in
background tabs · 94. KPI tiles · 95. Ongoing-incident banners · 96. Tier chips · 97. 90-hour ↔ 90-day history toggle
· 98. Bar tooltips with checks, uptime and latency · 99. Per-card latency sparkline with failure ticks · 100. Card chips
(incident, flapping, TLS expiry, failing streak, maintenance) · 101. Per-card stat row · 102. Expandable details · 103.
Uptime-by-window table · 104. Latency chart (mean, p95, budget line) · 105. Latency distribution · 106. Request-timing
bar · 107. Status-class bar · 108. Failures by cause · 109. Recent checks log · 110. Incident list with filters · 111.
Maintenance section · 112. 90-day platform calendar · 113. 24h latency heatmap · 114. Response-time leaderboard · 115.
Error-budget meters · 116. Monitoring-health panel · 117. Subscribe & integrate section with copyable snippets · 118.
Search · 119. Issues-only filter · 120. Sort · 121. Collapsible tiers · 122. Expand/collapse all · 123. Theme switch
(auto / light / dark, no flash) · 124. UTC ↔ local time · 125. Compact density · 126. Keyboard shortcuts and help · 127.
Status-coloured favicon and issue count in the title · 128. Deep links with highlight and copy-link · 129. Copy status
summary · 130. Print / save-as-PDF stylesheet.

**Pages** — 131. Monthly uptime report with met/missed and daily strips · 132. Iframe widget · 133. `embed.js` · 134.
Web-app manifest · 135. `robots.txt` · 136. Skip link and labelled controls throughout.

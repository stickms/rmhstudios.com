// Command status is the Go port of server/status/index.ts: the standalone
// RMH Studios status page service. It periodically probes every other service's
// /health endpoint and serves an auto-refreshing HTML dashboard at / and a JSON
// API at /api/status. It runs as its own process so the status page stays up
// even when the rest of the stack is down.
package main

import (
	"fmt"
	"net/url"
	"os"
	"strconv"
	"strings"
	"time"

	"github.com/rmhstudios/rmh-go/internal/status"
	"github.com/rmhstudios/rmh-go/pkg/config"
	"github.com/rmhstudios/rmh-go/pkg/httpx"
	"github.com/rmhstudios/rmh-go/pkg/log"
	"github.com/rmhstudios/rmh-go/pkg/oncall"
)

func main() {
	logger := log.New("status", config.GetString("LOG_LEVEL", "info"))

	ctx, cancel := httpx.SignalContext()
	defer cancel()

	// The WEB-FACING surfaces are probed through the PUBLIC origin so the status
	// reflects the real user path (DNS → CDN → edge proxy → service), not just
	// internal container reachability. STATUS_PUBLIC_ORIGIN names that origin;
	// unset, it's derived from STATUS_WEBSITE_URL so a single env configures every
	// public probe (prod → rmhstudios.com).
	websiteURL := config.GetString("STATUS_WEBSITE_URL", "https://rmhstudios.com/")
	publicOrigin := config.GetString("STATUS_PUBLIC_ORIGIN", "")
	if publicOrigin == "" {
		publicOrigin = originOf(websiteURL)
	}

	// Everything else is probed on internal compose DNS. That includes the three
	// realtime hubs, which USED to be probed at <origin>/socket/health,
	// /rmhbox-ws/health and /rmhtube-ws/health — public paths that only resolve
	// once the health rewrites in deploy/apache/rmhstudios.conf are installed on
	// the VPS. The Apache vhost is hand-installed (deploy.sh never touches
	// /etc/apache2), so those three paths fell through to the web app's catch-all
	// proxy and answered HTTP 404 on every cycle: three permanently "Degraded"
	// tiles, and 0.00% uptime, for three hubs that were serving traffic the whole
	// time. A status page that reports an outage nobody is having is worse than no
	// status page.
	//
	// The edge is still covered — Website, App readiness, Content feed and Sitemap
	// all traverse the same DNS → Cloudflare → Apache → container path, so an edge
	// failure still turns the board red. What the hub rows answer now is the
	// question they were added for: is the hub process itself healthy. Point them
	// back at the public paths with STATUS_SOCKET_URL / STATUS_RMHBOX_URL /
	// STATUS_RMHTUBE_URL once the rewrites are live.
	//
	// The Gateway and standalone-RMHmusic probes are GONE. They described the
	// k3s/Helm Go realtime topology, which was deleted in the rewrite (design
	// §5.2): there is no Go gateway, and the RMHmusic listening-party hub is
	// retired too (RMHMusic is now a learning app served by the web tier alone,
	// which the Website probe covers). Probing them was either dead
	// configuration or — worse — a green tile for a service that does not exist.
	// The Go `assets` origin left for the same reason: heavy media moved to
	// Cloudflare R2 behind cdn.rmhstudios.com (lib/storage/asset.ts), so under
	// compose that container is a dev/smoke-test convenience on no user's path.
	urls := probeURLs{
		Website: websiteURL,
		Ready:   config.GetString("STATUS_READY_URL", publicOrigin+"/api/ready"),
		// /blog/rss.xml, NOT /blog.rss.xml. The route file is named
		// `blog.rss[.]xml.ts`, where the FIRST dot is a path separator and only the
		// bracketed one is a literal — so the served path has a slash in it
		// (app/routeTree.gen.ts: path '/blog/rss.xml'). The old spelling 404'd,
		// which is the other half of the permanent-degradation bug above.
		Feed:    config.GetString("STATUS_FEED_URL", publicOrigin+"/blog/rss.xml"),
		Sitemap: config.GetString("STATUS_SITEMAP_URL", publicOrigin+"/sitemap.xml"),
		Socket:  config.GetString("STATUS_SOCKET_URL", hubHealthURL("socket", "SOCKET_PORT", "7001")),
		RMHBox:  config.GetString("STATUS_RMHBOX_URL", hubHealthURL("rmhbox", "RMHBOX_PORT", "7676")),
		RMHTube: config.GetString("STATUS_RMHTUBE_URL", hubHealthURL("rmhtube", "RMHTUBE_PORT", "7003")),

		// e.g. http://exchange:7020/health once the exchange service runs in production.
		Exchange: config.GetString("STATUS_EXCHANGE_URL", ""),
		// No "Background workers" probe: it pointed at the Go supervisor's
		// /health, and the supervisor is gone with its last worker (the Discord
		// bot runs in the Node jobs worker, D3). The jobs worker has no port; its
		// health is the A16 check-in alarm and, for the bot, B07 below.
	}

	probeInterval := time.Duration(config.GetInt("STATUS_PROBE_INTERVAL_MS", 15000)) * time.Millisecond
	probeTimeout := time.Duration(config.GetInt("STATUS_PROBE_TIMEOUT_MS", 4000)) * time.Millisecond
	bucketDur := time.Duration(config.GetInt("STATUS_BUCKET_MS", 60*60*1000)) * time.Millisecond
	maxBuckets := config.GetInt("STATUS_MAX_BUCKETS", 90)

	dbProbeLogger = logger.Logger
	targets := buildTargets(urls, probeTimeout)

	// Multi-window burn-rate alerting (E14). The defaults are the standard
	// Google SRE pair — 99.9% availability, 1h/6h windows, a 30-day budget —
	// which is also what docs/performance-slo.md publishes, so the page and the
	// document cannot drift without someone changing an env var on purpose.
	//
	// STATUS_SLO_TARGET is a FRACTION (0.999), not a percentage: a status page
	// that quietly reads "99.9" as 99.9× the error budget would report a full
	// budget forever. Out-of-range values fall back to the default rather than
	// producing a nonsense report.
	sloCfg := status.SLOConfig{
		Target:       sloTarget("STATUS_SLO_TARGET", 0.999),
		FastWindow:   config.GetDuration("STATUS_SLO_FAST_WINDOW", time.Hour),
		SlowWindow:   config.GetDuration("STATUS_SLO_SLOW_WINDOW", 6*time.Hour),
		BudgetWindow: config.GetDuration("STATUS_SLO_BUDGET_WINDOW", 30*24*time.Hour),
	}

	cfg := status.Config{
		Targets:       targets,
		ProbeInterval: probeInterval,
		ProbeTimeout:  probeTimeout,
		BucketDur:     bucketDur,
		MaxBuckets:    maxBuckets,
		MaxDays:       config.GetInt("STATUS_MAX_DAYS", 90),
		RecentSamples: config.GetInt("STATUS_RECENT_SAMPLES", 240),
		// A failure streak must reach this many consecutive checks (60s at the
		// default cadence) before it is an incident; anything shorter is
		// counted as a blip on the service instead of paging a timeline. 2 (30s)
		// paged on routine self-healing probe timeouts (e.g. the Content feed's
		// DB-backed render), each one a Sev2 open + resolve pair in #oncall.
		IncidentOpenAfter:  config.GetInt("STATUS_INCIDENT_OPEN_AFTER", 4),
		IncidentCloseAfter: config.GetInt("STATUS_INCIDENT_CLOSE_AFTER", 2),
		HistoryPath:        status.ResolveHistoryPath(config.GetString("STATUS_DATA_DIR", "")),
		Logger:             logger,
		SLO:                sloCfg,
		// 2 s default; STATUS_RESPONSE_CACHE_TTL=0s disables (see internal/status/cache.go).
		ResponseCacheTTL: config.GetDuration("STATUS_RESPONSE_CACHE_TTL", 2*time.Second),
		PageURL:          config.GetString("STATUS_PAGE_URL", "https://status.rmhstudios.com"),
		PageName:         config.GetString("STATUS_PAGE_NAME", "RMH Studios"),
		// Empty disables the write API (incidents, maintenance, announcements)
		// entirely — its routes then 404.
		AdminToken: config.GetString("STATUS_ADMIN_TOKEN", ""),
		// Discord / Slack incoming-webhook URLs get native messages; anything
		// else gets JSON signed with STATUS_WEBHOOK_SECRET.
		WebhookURLs:   config.GetCSV("STATUS_WEBHOOK_URLS"),
		WebhookSecret: config.GetString("STATUS_WEBHOOK_SECRET", ""),
		// On-call watchdog (deploy/oncall-watchdog): heartbeat + incident
		// alarms. Unset (or a secret under 32 chars) = disabled.
		Oncall: oncall.New(config.GetString("ONCALL_URL", ""), config.GetString("ONCALL_SIGNING_SECRET", "")),
		// Jobs that moved to the Node `jobs` worker (D3) report freshness through
		// pg-boss's own job table (needs DATABASE_URL; unset = those B06 alarms are off).
		JobLastSuccess:  jobFreshness(os.Getenv("DATABASE_URL"), probeTimeout),
		PuzzlesReadyFor: puzzlesReadyFor(os.Getenv("DATABASE_URL"), probeTimeout),
		// B07: the Discord bot (Node jobs worker) completes a pg-boss heartbeat
		// job every minute while its gateway is READY; read the same way as B06.
		DiscordGateway:    discordHeartbeat(os.Getenv("DATABASE_URL"), probeTimeout),
		Announcement:      config.GetString("STATUS_ANNOUNCEMENT", ""),
		AnnouncementLevel: config.GetString("STATUS_ANNOUNCEMENT_LEVEL", "info"),
		AnnouncementLink:  config.GetString("STATUS_ANNOUNCEMENT_LINK", ""),
	}

	svc := status.New(cfg)
	svc.Start(ctx)

	addr := ":" + config.GetString("STATUS_PORT", "7008")
	if err := httpx.NewServer(addr, svc.Handler(), logger).Run(30 * time.Second); err != nil {
		logger.Error("server error", "error", err)
	}
}

// probeURLs holds the resolved URL for every HTTP probe target. Each is
// resolved by main() from a default plus a STATUS_<svc>_URL override. The
// web-facing ones point at the PUBLIC origin (DNS → edge → active container);
// the rest (the three hubs) at compose DNS names.
//
// Ready/Feed/Sitemap are FUNCTIONAL probes, not liveness ones: they exercise
// the database, the render path and the SEO surface through the same route a
// visitor takes, so the dashboard can tell "the process is up" apart from "the
// website works".
//
// Every functional probe target must be reachable ANONYMOUSLY. That rules out
// the obvious candidates — /api/pulse and /api/search both require a session
// and would pin a probe at HTTP 401 (a permanent false "degraded") — which is
// why the content probe is the public blog feed rather than the search API.
type probeURLs struct {
	Website string
	Ready   string
	Feed    string
	Sitemap string
	Socket  string
	RMHBox  string
	RMHTube string

	// Exchange is the RMexcHange engine's /health (compose service `exchange`). Empty = not probed:
	// the service sits behind a compose profile until the deploy runs it.
	Exchange string
}

// hubHealthURL builds a realtime hub's internal health URL from its compose
// service name and the env var that carries its port, so the probe and the
// container it points at can't drift apart when a port is remapped
// (docker-compose.yml passes the same PORT_* values into both).
//
// All three Node hubs serve `{"status":"ok","uptime":N}` at the ROOT /health of
// their own listener (server/socket-server, server/rmhbox, server/rmhtube) — the
// public /<prefix>/health paths are an Apache rewrite ONTO this one, not a
// second endpoint.
func hubHealthURL(service, portEnv, defaultPort string) string {
	return fmt.Sprintf("http://%s:%s/health", service, config.GetString(portEnv, defaultPort))
}

// Latency budgets. Past these a target is reported `degraded` even though it
// answered: an SSR page that takes 4s or a hub health check that takes 2s is a
// user-visible problem, and a status page that calls it "Operational" is the
// one telling the lie. Values are deliberately generous — they mark
// pathological slowness, not a missed performance target (docs/performance-slo.md
// owns those).
const (
	websiteBudget = 4 * time.Second
	apiBudget     = 2500 * time.Millisecond
	// The hubs are probed container-to-container over the compose network, where
	// a healthy answer is single-digit milliseconds. 1500ms is still the right
	// number: it is not a performance target, it is the point past which a hub is
	// so busy (or so swapped) that a WebSocket handshake is failing for someone.
	hubBudget = 1500 * time.Millisecond
)

// buildTargets assembles the probe target list for the topology that actually
// runs (docker-compose on the VPS behind Apache/Cloudflare):
//
//   - Core: the SSR web app, its readiness endpoint, and Postgres. These probe
//     the real user path through the public origin, and assert on CONTENT — a
//     200 with an empty shell is degraded, not up.
//   - Realtime: the three Node hubs, on their own /health over compose DNS.
//   - Content: the public feed + sitemap, which prove the DB-backed render and
//     the SEO surface still work. These break independently of the homepage and
//     used to fail silently.
//
// When DATABASE_URL is set the Database probe (same SELECT 1 check) is
// appended; unset, it is omitted so cmd/status starts cleanly without a DB.
func buildTargets(u probeURLs, probeTimeout time.Duration) []status.Target {
	targets := []status.Target{
		{
			Name:        "Website",
			Description: "Main rmhstudios.com web app (server-rendered)",
			Group:       "Core",
			URL:         u.Website,
			// The site shell's skip-link target. Present in every server-rendered
			// page under the site layout, absent from an error page or a blank
			// shell — so this is the cheapest honest "did the app render?" check.
			Expect:        `id="main-content"`,
			DegradedAfter: websiteBudget,
			FreshConn:     true, // public origin: exercise DNS/TCP/TLS each cycle
		},
		{
			Name:        "App readiness",
			Description: "Web tier's dependencies: database connectivity and client/schema agreement",
			Group:       "Core",
			URL:         u.Ready,
			// /api/ready reports its own aggregate; anything but "ok" (slow
			// component, unreachable dependency) fails the assertion and lands
			// here as degraded.
			Expect:        `"status":"ok"`,
			DegradedAfter: apiBudget,
			FreshConn:     true,
		},
	}

	if dsn := os.Getenv("DATABASE_URL"); dsn != "" {
		targets = append(targets, status.Target{
			Name:        "Database",
			Description: "PostgreSQL (direct connection, SELECT 1)",
			Group:       "Core",
			Probe:       newDBProbe(dsn, probeTimeout),
		})
	}

	targets = append(targets,
		status.Target{
			Name:          "Realtime / Games",
			Description:   "Socket server: multiplayer games, presence",
			Group:         "Realtime",
			URL:           u.Socket,
			DegradedAfter: hubBudget,
		},
		status.Target{
			Name:          "RMHbox",
			Description:   "Party-game WebSocket server",
			Group:         "Realtime",
			URL:           u.RMHBox,
			DegradedAfter: hubBudget,
		},
		status.Target{
			Name:          "RMHtube",
			Description:   "Watch-together WebSocket server",
			Group:         "Realtime",
			URL:           u.RMHTube,
			DegradedAfter: hubBudget,
		},

		status.Target{
			Name:          "Content feed",
			Description:   "Public blog RSS — proves the database-backed render path",
			Group:         "Content",
			URL:           u.Feed,
			Expect:        "<rss",
			DegradedAfter: apiBudget,
			FreshConn:     true,
		},
		status.Target{
			Name:        "Sitemap",
			Description: "Generated sitemap.xml — the discovery surface search engines read",
			Group:       "Content",
			URL:         u.Sitemap,
			// /sitemap.xml is a sitemap INDEX (app/routes/sitemap[.]xml.ts) — it
			// outgrew one <urlset> and now points at /sitemaps/{section}.xml. The
			// probe asserted `<urlset` long after that change, so every answer
			// failed the content check: a permanently degraded tile and 0.00%
			// uptime for a sitemap that was being served correctly the whole
			// time. Either root element is a working sitemap.
			ExpectAny:     []string{"<sitemapindex", "<urlset"},
			DegradedAfter: apiBudget,
			FreshConn:     true,
		},
	)

	if u.Exchange != "" {
		targets = append(targets, status.Target{
			Name:          "RMexcHange",
			Description:   "Exchange engine: markets, orders and the market-data WebSocket",
			Group:         "Realtime",
			URL:           u.Exchange,
			DegradedAfter: hubBudget,
		})
	}

	return targets
}

// sloTarget reads an availability target as a FRACTION in (0, 1).
//
// pkg/config has no float getter and this is the only place in the fleet that
// wants one, so it is parsed here rather than widening a shared package for one
// caller. Anything outside the open interval — "99.9", "1", "0", a typo —
// falls back to the default: a target of 1.0 makes the error budget zero and
// every burn rate infinite, and 99.9 makes it negative, either of which turns
// the whole report into confident nonsense.
func sloTarget(key string, fallback float64) float64 {
	raw, ok := os.LookupEnv(key)
	if !ok || raw == "" {
		return fallback
	}
	v, err := strconv.ParseFloat(strings.TrimSpace(raw), 64)
	if err != nil || v <= 0 || v >= 1 {
		return fallback
	}
	return v
}

// originOf returns the scheme://host origin of a URL (stripping any path/query),
// used to derive the public probe origin from STATUS_WEBSITE_URL. If raw can't
// be parsed into a scheme+host it is returned trimmed of any trailing slash, so
// a value that is already a bare origin still works.
func originOf(raw string) string {
	if u, err := url.Parse(raw); err == nil && u.Scheme != "" && u.Host != "" {
		return u.Scheme + "://" + u.Host
	}
	return strings.TrimRight(raw, "/")
}

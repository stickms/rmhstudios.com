package main

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"testing"
	"time"

	"github.com/jackc/pgx/v5/pgconn"

	"github.com/rmhstudios/rmh-go/internal/status"
)

// default*URL mirror the corresponding env defaults in main(): the WEB-FACING
// surfaces are probed through the PUBLIC origin (so the probe traverses DNS →
// CDN → Apache → container, the same path a visitor takes), while the services
// with no public route — the three hubs — use compose DNS names.
const (
	publicOrigin      = "https://rmhstudios.com"
	defaultReadyURL   = publicOrigin + "/api/ready"
	defaultFeedURL    = publicOrigin + "/blog/rss.xml"
	defaultSitemapURL = publicOrigin + "/sitemap.xml"
	defaultSocketURL  = "http://socket:7001/health"
	defaultRMHBoxURL  = "http://rmhbox:7676/health"
	defaultRMHTubeURL = "http://rmhtube:7003/health"
)

// defaultURLs returns the default URL set used by main(), so each test starts
// from the same baseline and overrides only what it exercises.
func defaultURLs() probeURLs {
	return probeURLs{
		Website: publicOrigin + "/",
		Ready:   defaultReadyURL,
		Feed:    defaultFeedURL,
		Sitemap: defaultSitemapURL,
		Socket:  defaultSocketURL,
		RMHBox:  defaultRMHBoxURL,
		RMHTube: defaultRMHTubeURL,
	}
}

// httpTargetNames are every HTTP (non-Database) target buildTargets emits.
var httpTargetNames = []string{
	"Website", "App readiness", "Realtime / Games", "RMHbox", "RMHtube",
	"Content feed", "Sitemap",
}

// TestBuildTargetsOmitsDatabaseWithoutDSN asserts that with DATABASE_URL unset
// the Database probe target is omitted, and the HTTP targets are all present.
func TestBuildTargetsOmitsDatabaseWithoutDSN(t *testing.T) {
	t.Setenv("DATABASE_URL", "")

	targets := buildTargets(defaultURLs(), 4*time.Second)

	if len(targets) != len(httpTargetNames) {
		t.Fatalf("expected %d targets without DATABASE_URL, got %d", len(httpTargetNames), len(targets))
	}
	for _, name := range httpTargetNames {
		if findTarget(targets, name) == nil {
			t.Fatalf("missing expected target %q", name)
		}
	}
	if findTarget(targets, "Database") != nil {
		t.Fatalf("Database target must be omitted when DATABASE_URL is unset")
	}
}

// TestBuildTargetsIncludesDatabaseWithDSN asserts that with DATABASE_URL set the
// Database probe target is appended with an injected Probe func, and that HTTP
// targets carry no Probe func.
func TestBuildTargetsIncludesDatabaseWithDSN(t *testing.T) {
	t.Setenv("DATABASE_URL", "postgres://user:pass@localhost:5432/db")

	targets := buildTargets(defaultURLs(), 4*time.Second)

	if len(targets) != len(httpTargetNames)+1 {
		t.Fatalf("expected %d targets with DATABASE_URL, got %d", len(httpTargetNames)+1, len(targets))
	}

	db := findTarget(targets, "Database")
	if db == nil {
		t.Fatal("Database target missing when DATABASE_URL is set")
	}
	if db.Probe == nil {
		t.Fatal("Database target must have an injected Probe func")
	}
	if db.Group != "Core" {
		t.Fatalf("Database target group = %q, want Core", db.Group)
	}
	for _, name := range httpTargetNames {
		if tg := findTarget(targets, name); tg != nil && tg.Probe != nil {
			t.Fatalf("HTTP target %q unexpectedly has a Probe func", name)
		}
	}
}

// TestRemovedTopologyTargetsAreGone is the regression guard for the reason this
// service was retargeted: it used to probe a Go `gateway` and a standalone
// `RMHmusic` hub, both DELETED with the Go realtime topology (rewrite §5.2).
// A probe for a service that does not exist is either dead config or a green
// tile for nothing — neither belongs on a status page.
func TestRemovedTopologyTargetsAreGone(t *testing.T) {
	t.Setenv("DATABASE_URL", "")

	targets := buildTargets(defaultURLs(), 4*time.Second)

	// "Assets" joins that list: the Go assets origin still runs under compose, but
	// the heavy media it was written to serve moved to Cloudflare R2 behind
	// cdn.rmhstudios.com (lib/storage/asset.ts) — so no visitor's request ever
	// reaches it, and a tile for it is a health signal about nothing.
	for _, gone := range []string{"Gateway", "RMHmusic", "Recap runner", "Assets", "Background workers"} {
		if findTarget(targets, gone) != nil {
			t.Fatalf("target %q belongs to the removed Go realtime topology and must not be probed", gone)
		}
	}
	for _, tg := range targets {
		for _, dead := range []string{"gateway", "rmhmusic-ws", "recap", ":7004", ":7002", "assets:", "supervisor", ":9090"} {
			if strings.Contains(tg.URL, dead) {
				t.Fatalf("target %q still points at removed infrastructure: %q", tg.Name, tg.URL)
			}
		}
	}
}

// TestProbeURLsAreReachablePaths is the regression guard for the bug this page
// shipped with: four of its rows were pinned at "Degraded / 0.00% uptime" for
// days because the URLs behind them 404'd, while every one of those services was
// serving traffic normally.
//
// Two distinct mistakes, one symptom:
//
//   - the content feed was probed at /blog.rss.xml, but the route file
//     `app/routes/blog.rss[.]xml.ts` serves /blog/rss.xml (only the BRACKETED dot
//     is a literal; the first one is a path separator).
//   - the three realtime hubs were probed at public paths (/socket/health,
//     /rmhbox-ws/health, /rmhtube-ws/health) that exist only as rewrites in
//     deploy/apache/rmhstudios.conf — a file deploy.sh never installs. Unrewritten,
//     they fall through to the web app's catch-all and answer 404 forever.
//
// So: no probe URL may contain the dotted feed spelling, and no probe may depend
// on an Apache rewrite that the deploy does not own.
func TestProbeURLsAreReachablePaths(t *testing.T) {
	t.Setenv("DATABASE_URL", "")

	targets := buildTargets(defaultURLs(), 4*time.Second)

	feed := findTarget(targets, "Content feed")
	if feed == nil {
		t.Fatal("missing Content feed target")
	}
	if !strings.HasSuffix(feed.URL, "/blog/rss.xml") {
		t.Fatalf("Content feed URL = %q, want the served route .../blog/rss.xml", feed.URL)
	}

	for _, name := range []string{"Realtime / Games", "RMHbox", "RMHtube"} {
		tg := findTarget(targets, name)
		if tg == nil {
			t.Fatalf("missing hub target %q", name)
		}
		for _, rewritten := range []string{"/socket/health", "/rmhbox-ws/health", "/rmhtube-ws/health"} {
			if strings.HasSuffix(tg.URL, rewritten) {
				t.Fatalf("hub %q is probed at %q, a path that only resolves via a hand-installed Apache rewrite", name, tg.URL)
			}
		}
		if !strings.HasSuffix(tg.URL, "/health") {
			t.Fatalf("hub %q URL = %q, want the hub's own /health", name, tg.URL)
		}
	}
}

// TestHubURLsTrackPortEnv asserts the internal hub URLs are built from the same
// PORT_* env docker-compose passes into the hub containers, so remapping a port
// in one place can't leave the probe pointing at the old one.
func TestHubURLsTrackPortEnv(t *testing.T) {
	t.Setenv("SOCKET_PORT", "8001")
	t.Setenv("RMHBOX_PORT", "8676")
	t.Setenv("RMHTUBE_PORT", "8003")

	for _, c := range []struct{ service, env, def, want string }{
		{"socket", "SOCKET_PORT", "7001", "http://socket:8001/health"},
		{"rmhbox", "RMHBOX_PORT", "7676", "http://rmhbox:8676/health"},
		{"rmhtube", "RMHTUBE_PORT", "7003", "http://rmhtube:8003/health"},
	} {
		if got := hubHealthURL(c.service, c.env, c.def); got != c.want {
			t.Errorf("hubHealthURL(%q) = %q, want %q", c.service, got, c.want)
		}
	}

	// Unset → the compose default for that hub.
	t.Setenv("SOCKET_PORT", "")
	if got := hubHealthURL("socket", "SOCKET_PORT", "7001"); got != "http://socket:7001/health" {
		t.Errorf("unset SOCKET_PORT = %q, want the 7001 default", got)
	}
}

// TestFunctionalProbesAssertContent is the core of the "actually test the
// website" change: the user-path targets must assert on RESPONSE BODY, not just
// on a status code. Without these, a web container serving a 200 empty shell
// with a dead database reads as fully operational.
func TestFunctionalProbesAssertContent(t *testing.T) {
	t.Setenv("DATABASE_URL", "")

	targets := buildTargets(defaultURLs(), 4*time.Second)

	for _, c := range []struct{ name, want string }{
		{"Website", `id="main-content"`},
		{"App readiness", `"status":"ok"`},
		{"Content feed", "<rss"},
	} {
		tg := findTarget(targets, c.name)
		if tg == nil {
			t.Fatalf("missing functional target %q", c.name)
		}
		if tg.Expect != c.want {
			t.Fatalf("%q Expect = %q, want %q", c.name, tg.Expect, c.want)
		}
	}
}

// TestSitemapProbeAcceptsTheIndex pins the 0%-uptime bug: /sitemap.xml serves
// a <sitemapindex> (app/routes/sitemap[.]xml.ts), and the probe used to demand
// a <urlset>, so a correctly served sitemap failed every single check. Both
// shapes are a working sitemap; an error page is neither.
func TestSitemapProbeAcceptsTheIndex(t *testing.T) {
	t.Setenv("DATABASE_URL", "")
	tg := findTarget(buildTargets(defaultURLs(), 4*time.Second), "Sitemap")
	if tg == nil {
		t.Fatal("missing Sitemap target")
	}
	for _, c := range []struct {
		body string
		ok   bool
	}{
		{`<?xml version="1.0"?><sitemapindex xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"><sitemap><loc>https://rmhstudios.com/sitemaps/pages.xml</loc></sitemap></sitemapindex>`, true},
		{`<?xml version="1.0"?><urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9"></urlset>`, true},
		{`<!doctype html><title>Not found</title>`, false},
	} {
		if got := tg.MatchesBody([]byte(c.body)); got != c.ok {
			t.Errorf("MatchesBody(%.40q) = %v, want %v", c.body, got, c.ok)
		}
	}
}

// TestLatencyBudgetsSet asserts every HTTP target on the user path carries a
// DegradedAfter budget, so a service that answers but crawls is reported
// degraded rather than green. The Database probe (a Probe func) is exempt.
func TestLatencyBudgetsSet(t *testing.T) {
	t.Setenv("DATABASE_URL", "")

	targets := buildTargets(defaultURLs(), 4*time.Second)

	for _, tg := range targets {
		if tg.Probe != nil {
			continue
		}
		if tg.DegradedAfter <= 0 {
			t.Fatalf("user-path target %q has no latency budget", tg.Name)
		}
	}
}

// TestEveryTargetIsGrouped asserts the dashboard's section headings have data
// to work with — an ungrouped target would silently render in the wrong block.
func TestEveryTargetIsGrouped(t *testing.T) {
	t.Setenv("DATABASE_URL", "postgres://user:pass@localhost:5432/db")

	valid := map[string]bool{"Core": true, "Realtime": true, "Content": true}
	for _, tg := range buildTargets(defaultURLs(), 4*time.Second) {
		if !valid[tg.Group] {
			t.Fatalf("target %q has unexpected group %q", tg.Name, tg.Group)
		}
	}
}

// TestBuildTargetsURLsFlowThrough asserts every target carries the resolved URL
// passed in (default → STATUS_<svc>_URL override) unchanged.
func TestBuildTargetsURLsFlowThrough(t *testing.T) {
	t.Setenv("DATABASE_URL", "")

	targets := buildTargets(defaultURLs(), 4*time.Second)
	for _, c := range []struct{ name, want string }{
		{"Website", publicOrigin + "/"},
		{"App readiness", defaultReadyURL},
		{"Realtime / Games", defaultSocketURL},
		{"RMHbox", defaultRMHBoxURL},
		{"RMHtube", defaultRMHTubeURL},
		{"Content feed", defaultFeedURL},
		{"Sitemap", defaultSitemapURL},
	} {
		if tg := findTarget(targets, c.name); tg == nil || tg.URL != c.want {
			t.Fatalf("%q URL = %+v, want %q", c.name, tg, c.want)
		}
	}

	// Overrides (e.g. probing another origin) flow through unchanged.
	overridden := buildTargets(probeURLs{
		Website: "https://preview.rmhstudios.com/",
		Ready:   "https://preview.rmhstudios.com/api/ready",
		Feed:    "https://preview.rmhstudios.com/blog/rss.xml",
		Sitemap: "https://preview.rmhstudios.com/sitemap.xml",
		Socket:  "http://socket-server:7001/health",
		RMHBox:  "http://rmhbox-preview:7676/health",
		RMHTube: "http://rmhtube-preview:7003/health",
	}, 4*time.Second)
	for _, c := range []struct{ name, want string }{
		{"Website", "https://preview.rmhstudios.com/"},
		{"Realtime / Games", "http://socket-server:7001/health"},
		{"RMHbox", "http://rmhbox-preview:7676/health"},
		{"RMHtube", "http://rmhtube-preview:7003/health"},
	} {
		if tg := findTarget(overridden, c.name); tg == nil || tg.URL != c.want {
			t.Fatalf("override %q URL = %+v, want %q", c.name, tg, c.want)
		}
	}
}

// TestOriginOf asserts the public-origin derivation used to build the public
// probe URLs from STATUS_WEBSITE_URL: scheme://host with any path/slash dropped.
func TestOriginOf(t *testing.T) {
	cases := []struct{ in, want string }{
		{"https://rmhstudios.com/", "https://rmhstudios.com"},
		{"https://rmhstudios.com", "https://rmhstudios.com"},
		{"https://preview.rmhstudios.com/some/path", "https://preview.rmhstudios.com"},
		{"http://localhost:7005/", "http://localhost:7005"},
		// Not a parseable scheme+host → trimmed as-is.
		{"rmhstudios.com/", "rmhstudios.com"},
	}
	for _, c := range cases {
		if got := originOf(c.in); got != c.want {
			t.Errorf("originOf(%q) = %q, want %q", c.in, got, c.want)
		}
	}
}

func findTarget(targets []status.Target, name string) *status.Target {
	for i := range targets {
		if targets[i].Name == name {
			return &targets[i]
		}
	}
	return nil
}

// TestDiscordHeartbeatQuery pins the B07 read against the bot's queue name and
// pg-boss's tables: scheduled-ness from the schedule table, the newest
// COMPLETED heartbeat from the job table (a failed one is a minute down).
func TestDiscordHeartbeatQuery(t *testing.T) {
	q := discordHeartbeatQuery("pgboss")
	for _, want := range []string{"FROM pgboss.schedule WHERE name = $1", "max(completed_on) FROM pgboss.job WHERE name = $1 AND state = 'completed'"} {
		if !strings.Contains(q, want) {
			t.Fatalf("heartbeat query missing %q:\n%s", want, q)
		}
	}
	if status.JobQueueDiscordHeartbeat != "discord-bot.gateway-heartbeat" {
		t.Fatalf("queue name drifted from server/discord-bot/jobs.ts: %q", status.JobQueueDiscordHeartbeat)
	}
	if discordHeartbeat("", time.Second) != nil {
		t.Fatal("no DATABASE_URL must disable B07")
	}
	t.Setenv("PGBOSS_SCHEMA", "bad; drop")
	if discordHeartbeat("postgres://x", time.Second) != nil {
		t.Fatal("a non-identifier schema must disable the read, never be interpolated")
	}
}

// TestDatabaseProbeNeverPublishesTheConnectionError: the Database probe's
// detail is served by the public /api/status and dashboard, and a pgx connect
// error names the role, the database and the internal host. A real refused
// connection (nothing listens on 127.0.0.1:1) must come back as a fixed string.
func TestDatabaseProbeNeverPublishesTheConnectionError(t *testing.T) {
	const dsn = "postgres://secretrole:secretpw@127.0.0.1:1/secretdb?connect_timeout=2&sslmode=disable"
	res := newDBProbe(dsn, 3*time.Second)(context.Background())
	if res.Status != status.StatusDown {
		t.Fatalf("status = %q, want down", res.Status)
	}
	for _, leak := range []string{"secretrole", "secretpw", "secretdb", "127.0.0.1", "failed to connect"} {
		if strings.Contains(res.Detail, leak) {
			t.Fatalf("detail %q leaks %q", res.Detail, leak)
		}
	}
	if res.Detail != "connection failed" && res.Detail != "timeout" {
		t.Fatalf("detail = %q, want a fixed public string", res.Detail)
	}

	// The raw error really does carry those names: the mapping is what hides them.
	_, err := pgconn.Connect(context.Background(), dsn)
	if err == nil || !strings.Contains(err.Error(), "secretrole") {
		t.Fatalf("expected a connect error naming the role, got %v", err)
	}
	if got := publicDBDetail(err); got != "connection failed" {
		t.Fatalf("publicDBDetail(connect error) = %q", got)
	}
}

func TestPublicDBDetail(t *testing.T) {
	cases := []struct {
		err  error
		want string
	}{
		{context.DeadlineExceeded, "timeout"},
		{fmt.Errorf("wrapped: %w", context.DeadlineExceeded), "timeout"},
		{&pgconn.PgError{Code: "57P01", Message: `terminating connection for user "secretrole"`}, "query failed (SQLSTATE 57P01)"},
		{errors.New(`dial tcp db.internal:5432: user "secretrole"`), "query failed"},
	}
	for _, c := range cases {
		if got := publicDBDetail(c.err); got != c.want {
			t.Fatalf("publicDBDetail(%v) = %q, want %q", c.err, got, c.want)
		}
	}
	if _, err := pgconn.ParseConfig("postgres://secretrole@[bad"); err == nil {
		t.Fatal("expected a parse error")
	} else if got := publicDBDetail(err); got != "configuration error" {
		t.Fatalf("publicDBDetail(parse error) = %q", got)
	}
}

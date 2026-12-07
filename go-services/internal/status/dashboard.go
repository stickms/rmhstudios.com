package status

import (
	"encoding/json"
	"fmt"
	"html"
	"math"
	"net/http"
	"sort"
	"strconv"
	"strings"
	"time"
)

// dashboard is the HTTP handler for the status service.
type dashboard struct {
	svc *Service
}

// newDashboard constructs the handler mux for the status service.
func newDashboard(s *Service) http.Handler {
	d := &dashboard{svc: s}
	mux := http.NewServeMux()
	mux.HandleFunc("/", d.handleRoot)
	mux.HandleFunc("GET /_/{file}", d.handleStatic)
	mux.HandleFunc("GET /services/{slug}", d.handleServicePage)
	mux.HandleFunc("/api/status", d.handleAPIStatus)
	// A SEPARATE endpoint, not extra keys on /api/status: that payload is
	// byte-compatible with the Node original this service replaced, and staying
	// that way is the reason nothing downstream had to change when it did. Every
	// endpoint added since follows the same rule.
	mux.HandleFunc("/api/slo", d.handleAPISLO)
	mux.HandleFunc("/health", d.handleHealth)

	get := func(pattern string, h http.HandlerFunc) {
		mux.HandleFunc("GET "+pattern, h)
		mux.HandleFunc("OPTIONS "+pattern, func(w http.ResponseWriter, r *http.Request) {
			cors(w)
			w.WriteHeader(http.StatusNoContent)
		})
	}
	get("/api/dashboard", d.handleAPIDashboard)
	get("/api/services", d.handleAPIServices)
	get("/api/services/{slug}", d.handleAPIService)
	get("/api/uptime", d.handleAPIUptime)
	get("/api/history", d.handleAPIHistory)
	get("/api/history.csv", d.handleHistoryCSV)
	get("/api/incidents", d.handleAPIIncidents)
	get("/api/incidents/{id}", d.handleAPIIncident)
	get("/api/maintenance", d.handleAPIMaintenance)
	get("/api/announcements", d.handleAPIAnnouncements)
	get("/api/v2/{doc}", d.handleV2)
	get("/api/v2/{kind}/{doc}", d.handleV2Sub)
	get("/metrics", d.handleMetrics)
	get("/badge.svg", d.handleBadge)
	get("/badge/{file}", d.handleBadge)
	get("/feed.rss", d.handleRSS)
	get("/feed.atom", d.handleAtom)
	get("/maintenance.ics", d.handleICS)
	get("/history", d.handleHistoryPage)
	get("/incidents/{id}", d.handleIncidentPage)
	get("/report", d.handleReportPage)
	get("/embed", d.handleEmbed)
	get("/embed.js", d.handleEmbedJS)
	get("/manifest.webmanifest", d.handleManifest)
	get("/robots.txt", d.handleRobots)

	mux.HandleFunc("POST /api/admin/incidents", d.admin(d.adminCreateIncident))
	mux.HandleFunc("POST /api/admin/incidents/{id}/updates", d.admin(d.adminIncidentUpdate))
	mux.HandleFunc("PATCH /api/admin/incidents/{id}", d.admin(d.adminPatchIncident))
	mux.HandleFunc("DELETE /api/admin/incidents/{id}", d.admin(d.adminDeleteIncident))
	mux.HandleFunc("POST /api/admin/maintenance", d.admin(d.adminCreateMaintenance))
	mux.HandleFunc("PATCH /api/admin/maintenance/{id}", d.admin(d.adminPatchMaintenance))
	mux.HandleFunc("POST /api/admin/maintenance/{id}/cancel", d.admin(d.adminCancelMaintenance))
	mux.HandleFunc("DELETE /api/admin/maintenance/{id}", d.admin(d.adminDeleteMaintenance))
	mux.HandleFunc("GET /api/admin/announcements", d.admin(d.adminListAnnouncements))
	mux.HandleFunc("POST /api/admin/announcements", d.admin(d.adminCreateAnnouncement))
	mux.HandleFunc("DELETE /api/admin/announcements/{id}", d.admin(d.adminDeleteAnnouncement))
	mux.HandleFunc("POST /api/admin/test-webhook", d.admin(d.adminTestWebhook))
	return mux
}

func (d *dashboard) view() *View { return d.svc.View(time.Now()) }

// handleAPISLO serves the multi-window burn-rate report at /api/slo (E14).
//
// Publishing the remaining error budget is not decoration. A budget nobody can
// see is a budget nobody defends; a number on the public status page is a
// forcing function, and it is the same number the paging rule reads, so the
// alert and the page can never disagree about how much is left.
func (d *dashboard) handleAPISLO(w http.ResponseWriter, r *http.Request) {
	report := d.svc.prober.SLO(d.svc.cfg.SLO, time.Now())

	w.Header().Set("Content-Type", "application/json")
	w.Header().Set("Cache-Control", "no-store")
	// 200 even when Page is true. This endpoint reports a BUDGET position, and a
	// non-2xx here would make every uptime checker pointed at it treat "we are
	// burning budget" as "the status service is down".
	w.WriteHeader(http.StatusOK)
	enc := json.NewEncoder(w)
	enc.SetIndent("", "  ")
	_ = enc.Encode(report)
}

// handleAPIStatus serves the JSON API at /api/status.
func (d *dashboard) handleAPIStatus(w http.ResponseWriter, r *http.Request) {
	snap := d.svc.prober.Snapshot()
	overall := overallStatus(snap)
	checkedAt := latestCheckedAt(snap)

	// Serialise via a struct (not a map) so the top-level key order — status,
	// checkedAt, services — matches the Node source exactly. ServiceStatus's own
	// JSON tags already match the per-service contract (description omitted when
	// empty; latencyMs / uptimePct emitted as explicit null; internal Up is
	// json:"-").
	if snap.Services == nil {
		snap.Services = []ServiceStatus{}
	}
	body := struct {
		Status    Status          `json:"status"`
		CheckedAt string          `json:"checkedAt"`
		Services  []ServiceStatus `json:"services"`
	}{
		Status:    overall,
		CheckedAt: checkedAt,
		Services:  snap.Services,
	}

	code := http.StatusOK
	if overall == StatusDown {
		code = http.StatusServiceUnavailable
	}

	w.Header().Set("Content-Type", "application/json")
	w.Header().Set("Cache-Control", "no-store")
	w.WriteHeader(code)
	enc := json.NewEncoder(w)
	enc.SetIndent("", "  ")
	_ = enc.Encode(body)
}

// handleHealth serves a simple liveness probe at /health.
func (d *dashboard) handleHealth(w http.ResponseWriter, r *http.Request) {
	// Match Node's `{ status: 'ok', uptime: process.uptime() }`: uptime is the
	// number of seconds (a float) since the service started.
	body := struct {
		Status string  `json:"status"`
		Uptime float64 `json:"uptime"`
	}{
		Status: "ok",
		Uptime: time.Since(d.svc.startedAt).Seconds(),
	}
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(http.StatusOK)
	_ = json.NewEncoder(w).Encode(body)
}

// overallStatus derives the platform status from the snapshot — matching the
// Node logic in index.ts exactly.
func overallStatus(snap Snapshot) Status {
	for _, ss := range snap.Services {
		if ss.Status == StatusDown {
			return StatusDown
		}
	}
	for _, ss := range snap.Services {
		if ss.Status == StatusDegraded {
			return StatusDegraded
		}
	}
	hasUp := false
	for _, ss := range snap.Services {
		if ss.Status == StatusUp {
			hasUp = true
		} else if ss.Status != StatusUnknown {
			return StatusUnknown
		}
	}
	if hasUp {
		return StatusUp
	}
	return StatusUnknown
}

// latestCheckedAt returns the most recent checkedAt among services, or the Node
// epoch sentinel ("1970-01-01T00:00:00.000Z") when there are no results yet —
// matching Node's lastCheckedAt initialization.
func latestCheckedAt(snap Snapshot) string {
	if len(snap.Services) == 0 {
		return epochSentinel
	}
	latest := snap.Services[0].CheckedAt
	for _, ss := range snap.Services[1:] {
		if ss.CheckedAt > latest {
			latest = ss.CheckedAt
		}
	}
	return latest
}

// ─── HTML rendering ──────────────────────────────────────────────────────────
//
// The pages are server-rendered Go string builders (home.go, station.go); this
// file keeps the handlers, the shared formatters and the strip builder. See
// docs/status-page.md and style.go for the design.

type statusMeta struct {
	// label is the human word for the state, shown in the pill. Colour lives in
	// CSS, keyed off `data-status` — nothing here emits a hardcoded colour.
	label string
	// headline is the top-of-page verdict when this is the OVERALL state.
	headline string
}

var statusMetaMap = map[Status]statusMeta{
	StatusUp:          {label: "Operational", headline: "All systems operational"},
	StatusDegraded:    {label: "Degraded", headline: "Some systems degraded"},
	StatusDown:        {label: "Down", headline: "Major outage"},
	StatusUnknown:     {label: "Unknown", headline: "Status unknown"},
	StatusMaintenance: {label: "Maintenance", headline: "Scheduled maintenance in progress"},
}

func formatSpan(bucketDur time.Duration, maxBuckets int) string {
	ms := bucketDur.Milliseconds() * int64(maxBuckets)
	h := int(math.Round(float64(ms) / 3_600_000))
	if h < 48 {
		return fmt.Sprintf("%dh", h)
	}
	return fmt.Sprintf("%dd", int(math.Round(float64(h)/24)))
}

// severityLabel is the tooltip word for a bar severity.
var severityLabel = map[string]string{
	"up":       "No issues",
	"blip":     "Brief blip",
	"degraded": "Partial disruption",
	"down":     "Major outage",
	"maint":    "Maintenance",
	"empty":    "No data",
}

var esc = html.EscapeString

func fmtPct(p *float64) string {
	if p == nil {
		return "—"
	}
	if *p >= 100 {
		return "100%"
	}
	// Never round a non-perfect record UP to 100: 99.996% is not 100%.
	v := math.Floor(*p*100) / 100
	return strconv.FormatFloat(v, 'f', 2, 64) + "%"
}

func fmtMs(p *float64) string {
	if p == nil {
		return "—"
	}
	if *p < 10 {
		return strconv.FormatFloat(*p, 'f', 1, 64) + " ms"
	}
	return strconv.FormatFloat(math.Round(*p), 'f', 0, 64) + " ms"
}

func fmtSecs(p *int64) string {
	if p == nil {
		return "—"
	}
	return HumanDuration(time.Duration(*p) * time.Second)
}

func fmtCount(n int) string {
	s := strconv.Itoa(n)
	if n < 10000 {
		return s
	}
	var b strings.Builder
	pre := len(s) % 3
	if pre > 0 {
		b.WriteString(s[:pre])
	}
	for i := pre; i < len(s); i += 3 {
		if b.Len() > 0 {
			b.WriteByte(',')
		}
		b.WriteString(s[i : i+3])
	}
	return b.String()
}

func fmtBytes(n int64) string {
	switch {
	case n <= 0:
		return "—"
	case n < 1024:
		return fmt.Sprintf("%d B", n)
	case n < 1<<20:
		return fmt.Sprintf("%.1f KB", float64(n)/1024)
	}
	return fmt.Sprintf("%.1f MB", float64(n)/(1<<20))
}

const (
	layoutDateTime = "2 Jan 2006, 15:04 UTC"
	layoutTime     = "15:04:05 UTC"
	layoutDate     = "2 Jan 2006"
	layoutClock    = "15:04 UTC"
	layoutDay      = "2 Jan"
	layoutIssue    = "15:04 UTC, 2 January"
)

// timeTag renders a UTC timestamp the script can re-render in local time.
func timeTag(ms int64, layout string) string {
	if ms == 0 {
		return "—"
	}
	kind := "datetime"
	switch layout {
	case layoutTime:
		kind = "time"
	case layoutDate:
		kind = "date"
	case layoutClock:
		kind = "clock"
	case layoutDay:
		kind = "day"
	case layoutIssue:
		kind = "issue"
	}
	t := time.UnixMilli(ms).UTC()
	return fmt.Sprintf(`<time datetime="%s" data-ts="%d" data-fmt="%s">%s</time>`,
		t.Format(isoMillis), ms, kind, esc(t.Format(layout)))
}

// relAgo renders "3m ago" (the script keeps it ticking).
func relAgo(ms, now int64) string {
	if ms == 0 {
		return "never"
	}
	return fmt.Sprintf(`<span data-ago="%d">%s ago</span>`, ms, HumanDuration(time.Duration(now-ms)*time.Millisecond))
}

// ── Strips ──────────────────────────────────────────────────────────────────

// barTip is the tooltip text for one bucket.
func barTip(b Bucket, start time.Time, layout string) string {
	sev := BarSeverity(b)
	parts := []string{start.Format(layout), severityLabel[sev]}
	if t := b.Total(); t > 0 {
		failed := b.Degraded + b.Down
		parts = append(parts, fmt.Sprintf("%s up · %d of %d checks failed", fmtPct(fptr(float64(b.Up)/float64(t)*100)), failed, t))
		if b.Down > 0 && b.Degraded > 0 {
			parts = append(parts, fmt.Sprintf("%d down · %d degraded", b.Down, b.Degraded))
		}
	}
	if b.Maint > 0 {
		parts = append(parts, fmt.Sprintf("%d checks in maintenance", b.Maint))
	}
	if b.LatN > 0 {
		parts = append(parts, fmt.Sprintf("avg %s · p95 ≈ %s", fmtMs(fptr(float64(b.LatSum)/float64(b.LatN))), fmtMs(fptr(histQuantile(b, 0.95)))))
	}
	return strings.Join(parts, " — ")
}

// renderStrip emits one uptime strip, aligned to wall-clock slots: slot i is
// the bucket starting i steps before the current one, so every service's strip
// lines up down the page AND a gap in the prober's own history (a restart, a
// deploy) shows as an empty slot rather than silently compressing time.
func renderStrip(buckets []Bucket, slots int, step time.Duration, now time.Time, class, layout string) string {
	stepMs := step.Milliseconds()
	if stepMs <= 0 || slots <= 0 {
		return ""
	}
	bySlot := make(map[int64]Bucket, len(buckets))
	for _, b := range buckets {
		k := floorTo(b.T, stepMs)
		cur := bySlot[k]
		cur.T = k
		cur.merge(b)
		bySlot[k] = cur
	}
	current := floorTo(now.UnixMilli(), stepMs)
	var sb strings.Builder
	for i := slots - 1; i >= 0; i-- {
		t := current - int64(i)*stepMs
		b, ok := bySlot[t]
		if !ok {
			sb.WriteString(`<span class="` + class + `" data-b="empty"></span>`)
			continue
		}
		sev := BarSeverity(b)
		if sev == "up" {
			// An up bar says nothing a neighbour does not: no tooltip, about 85% less markup.
			sb.WriteString(`<span class="` + class + `" data-b="up"></span>`)
			continue
		}
		fmt.Fprintf(&sb, `<span class="%s" data-b="%s" title="%s"></span>`, class, sev, esc(barTip(b, time.UnixMilli(t).UTC(), layout)))
	}
	return sb.String()
}

// tally counts how many services are in each display state.
func tally(svcs []ServiceView) (up, degraded, down, maint, unknown int) {
	for _, s := range svcs {
		switch s.Display {
		case StatusUp:
			up++
		case StatusDegraded:
			degraded++
		case StatusDown:
			down++
		case StatusMaintenance:
			maint++
		default:
			unknown++
		}
	}
	return
}

// ── Service cards ───────────────────────────────────────────────────────────

// renderDistribution draws a stacked bar of counts by key.
func renderDistribution(title string, counts map[string]int, order []string) string {
	total := 0
	for _, k := range order {
		total += counts[k]
	}
	if total == 0 {
		return ""
	}
	var sb strings.Builder
	fmt.Fprintf(&sb, `<p class="dist__title">%s</p><div class="dist" role="img" aria-label="%s">`, esc(title), esc(title))
	var legend strings.Builder
	for _, k := range order {
		n := counts[k]
		if n == 0 {
			continue
		}
		pct := float64(n) / float64(total) * 100
		fmt.Fprintf(&sb, `<span class="dist__seg" data-k="%s" style="width:%.3f%%" title="%s: %s (%.2f%%)"></span>`, esc(k), pct, esc(k), fmtCount(n), pct)
		fmt.Fprintf(&legend, `<li><span class="dist__key" data-k="%s"></span>%s <b>%s</b></li>`, esc(k), esc(k), fmtCount(n))
	}
	sb.WriteString(`</div><ul class="dist__legend">` + legend.String() + `</ul>`)
	return sb.String()
}

// renderCategories lists failure categories, most frequent first.
func renderCategories(errs map[string]int) string {
	if len(errs) == 0 {
		return `<p class="dim">No failures recorded.</p>`
	}
	keys := sortedKeys(errs)
	sort.SliceStable(keys, func(i, j int) bool { return errs[keys[i]] > errs[keys[j]] })
	top := errs[keys[0]]
	var sb strings.Builder
	sb.WriteString(`<p class="dist__title">Failures by cause</p><ul class="cats">`)
	for _, k := range keys {
		fmt.Fprintf(&sb, `<li><span class="cats__label">%s</span><span class="cats__bar"><span style="width:%.1f%%"></span></span><span class="cats__n">%s</span></li>`,
			esc(CategoryLabel(k)), float64(errs[k])/float64(top)*100, fmtCount(errs[k]))
	}
	sb.WriteString(`</ul>`)
	return sb.String()
}

// ── Page sections ───────────────────────────────────────────────────────────

func impactLevel(impact string) string {
	switch impact {
	case ImpactCritical, ImpactMajor:
		return "critical"
	case ImpactMinor:
		return "warning"
	}
	return "info"
}

// pctState colours an uptime figure against the SLO target.
func pctState(p *float64, target float64) string {
	switch {
	case p == nil:
		return "unknown"
	case *p >= target*100:
		return "up"
	case *p >= 99:
		return "degraded"
	}
	return "down"
}

func boolState(ok bool) string {
	if ok {
		return "up"
	}
	return "degraded"
}

func pctBudgetState(r SLOReport) string {
	switch {
	case r.Page || r.WorstRemaining <= 0:
		return "down"
	case r.WorstRemaining < 0.25:
		return "degraded"
	}
	return "up"
}

func renderIncidentRow(inc Incident, now time.Time) string {
	state := "open"
	sofar := " so far"
	if inc.Resolved() {
		state, sofar = "resolved", ""
	}
	latest := ""
	if len(inc.Updates) > 0 {
		latest = inc.Updates[len(inc.Updates)-1].Body
	}
	comps := ""
	if len(inc.Components) > 0 {
		comps = ` · <span class="inc__comps">` + esc(strings.Join(inc.Components, ", ")) + `</span>`
	}
	return fmt.Sprintf(`<li class="inc glass-fill" data-impact="%s" data-state="%s" data-kind="%s"><div class="inc__head"><span class="impact" data-impact="%s">%s</span><a class="inc__title" href="/incidents/%s">%s</a><span class="inc__state">%s</span></div><p class="inc__meta">%s · lasted %s%s%s</p><p class="inc__body">%s</p></li>`,
		esc(inc.Impact), state, esc(inc.Kind), esc(inc.Impact), esc(titleCase(inc.Impact)), esc(inc.ID), esc(inc.Title), esc(titleCase(inc.State)),
		timeTag(inc.StartedAt, layoutDateTime), HumanDuration(inc.Duration(now)), sofar,
		comps, esc(truncate(latest, 300)))
}

// budgetStatus maps a remaining-budget fraction onto the page's existing status
// vocabulary, so the error-budget section inherits the same colours as
// everything else instead of inventing a second language for the same idea.
//
// The bands are deliberately pessimistic: a quarter of the budget left is
// already a bad month, and reporting that in the same green as "untouched" is
// how a budget gets spent without anyone noticing. Paging overrides the band —
// burning fast on a full budget is still the thing you were paged for.
func budgetStatus(s ServiceSLO) Status {
	switch {
	case s.Page || s.BudgetRemaining <= 0:
		return StatusDown
	case s.BudgetRemaining < 0.25:
		return StatusDegraded
	default:
		return StatusUp
	}
}

package status

import (
	"fmt"
	"net/http"
	"strconv"
	"strings"
	"time"
)

// The station sheet: `/services/{slug}`. The record sheet for one service, in
// numbered blocks, with the plots the dashboard used to carry inside every row.
// Splitting it out is what lets `/` be a few tens of KB: a service has a stable
// URL, a JSON API and a badge already, and this is its page.

// renderShell wraps a body in the sheet's chrome: topbar (preferences only),
// issue line, footer, toast and help. The page is not live.
func renderShell(v *View, title, surface string, display Status, first eye, body string) string {
	return renderPage(v, title, "Uptime, latency and recent checks for one RMH Studios service.", surface, display, first, body)
}

// renderPage is the one shell the station sheet, the archive, an incident, the
// monthly report and the 404 share: the page's own field, then its words.
func renderPage(v *View, title, desc, surface string, display Status, first eye, body string) string {
	var b strings.Builder
	first.foot = issueLine(v, false)
	b.WriteString(docHead(title, desc, display, surface, v.GeneratedAt.UnixMilli(), "words", "prefs"))
	b.WriteString(`<main id="main-content">` + first.render() + `<div class="words" id="words"><div class="wrap">` + body + `</div></div></main>` + footerHTML(v) + helpDialog(surface) + `
</body>
</html>`)
	return b.String()
}

func (d *dashboard) handleServicePage(w http.ResponseWriter, r *http.Request) {
	v := d.view()
	s := v.Service(r.PathValue("slug"))
	if s == nil || s.Slug != r.PathValue("slug") {
		var sb strings.Builder
		sb.WriteString(`<ul>`)
		for _, o := range v.Services {
			fmt.Fprintf(&sb, `<li><a href="/services/%s" dir="auto">%s</a></li>`, esc(o.Slug), esc(o.Name))
		}
		sb.WriteString(`</ul>`)
		writeHTML(w, http.StatusNotFound, withDir(renderMissing(v, T("station.nosvc.t"), T("station.nosvc"), T("station.nosvc.d"), sb.String()), r))
		return
	}
	writeHTML(w, http.StatusOK, withDir(renderServicePage(v, s), r))
}

func (b Bucket) failed() int { return b.Degraded + b.Down }

// renderBarTable lists every bar of a strip as a row, newest first: the figures
// behind the shapes, for screen readers and for anyone who cannot hover.
func renderBarTable(buckets []Bucket, slots int, step time.Duration, now time.Time, layout string) string {
	stepMs := step.Milliseconds()
	if stepMs <= 0 || slots <= 0 {
		return ""
	}
	by := map[int64]Bucket{}
	for _, b := range buckets {
		k := floorTo(b.T, stepMs)
		cur := by[k]
		cur.T = k
		cur.merge(b)
		by[k] = cur
	}
	current := floorTo(now.UnixMilli(), stepMs)
	var sb strings.Builder
	sb.WriteString(`<div class="scroll" tabindex="0" role="region" aria-label="Every bar, scrolls sideways"><table class="dt dt--bars"><thead><tr><th scope="col">Time</th><th scope="col">State</th><th scope="col">Up</th><th scope="col">Failed</th><th scope="col">Down</th><th scope="col">Degraded</th><th scope="col">Maintenance</th><th scope="col">Mean</th><th scope="col">p95</th></tr></thead><tbody>`)
	empty := 0
	for i := 0; i < slots; i++ {
		t := current - int64(i)*stepMs
		b, ok := by[t]
		if !ok || (b.Total() == 0 && b.Maint == 0) {
			empty++
			continue
		}
		up := "—"
		if tot := b.Total(); tot > 0 {
			up = fmtPct(fptr(float64(b.Up) / float64(tot) * 100))
		}
		avg, p95 := "—", "—"
		if b.LatN > 0 {
			avg, p95 = fmtMs(fptr(float64(b.LatSum)/float64(b.LatN))), fmtMs(fptr(histQuantile(b, 0.95)))
		}
		fmt.Fprintf(&sb, `<tr><th scope="row">%s</th><td>%s</td><td>%s</td><td>%d of %d</td><td>%d</td><td>%d</td><td>%d</td><td>%s</td><td>%s</td></tr>`,
			esc(time.UnixMilli(t).UTC().Format(layout)), esc(severityLabel[BarSeverity(b)]), up, b.failed(), b.Total(), b.Down, b.Degraded, b.Maint, avg, p95)
	}
	sb.WriteString(`</tbody></table></div>`)
	if empty > 0 {
		fmt.Fprintf(&sb, `<p class="dim t13">%d bars have no data and are left out.</p>`, empty)
	}
	return sb.String()
}

func renderRecent(samples []Sample, n int) string {
	if len(samples) == 0 {
		return `<p class="dim">` + esc(T("nodata")) + ` No checks have been recorded.</p>`
	}
	var sb strings.Builder
	sb.WriteString(`<ol class="checks">`)
	for i := len(samples) - 1; i >= 0 && i >= len(samples)-n; i-- {
		s := samples[i]
		st := s.S
		if s.M {
			st = StatusMaintenance
		}
		lat := "—"
		if s.L != nil {
			lat = fmt.Sprintf("%d ms", *s.L)
		}
		info := []string{`<b>` + esc(stateWord(st)) + `</b>`}
		if s.C > 0 {
			info = append(info, "HTTP "+strconv.Itoa(s.C))
		}
		if s.E != "" {
			info = append(info, esc(CategoryLabel(s.E)))
		}
		if s.D != "" && !strings.HasPrefix(s.D, "HTTP ") {
			info = append(info, `<span dir="auto">`+esc(s.D)+`</span>`)
		}
		fmt.Fprintf(&sb, `<li data-status="%s">%s%s<span>%s</span><span class="checks__info">%s</span></li>`,
			st, stateSym(st), timeTag(s.T, layoutTime), lat, strings.Join(info, " · "))
	}
	sb.WriteString(`</ol>`)
	return sb.String()
}

func blk(n int, title, cls, body string) string {
	return fmt.Sprintf(`<section class="blk %s" aria-labelledby="b%d"><header><span class="blk__n">%d</span><h2 id="b%d">%s</h2></header><div class="blk__body">%s</div></section>`, cls, n, n, n, esc(title), body)
}

func renderServicePage(v *View, s *ServiceView) string {
	now := v.GeneratedAt.UnixMilli()
	var sb strings.Builder

	// Header: the name, the one-sentence state, the 30-day figure.
	fmt.Fprintf(&sb, `<header class="st__head"><p class="kicker st__crumb">%s · <a href="/">%s</a> · <a href="/history?component=%s">%s</a></p><p class="st__run lede" data-status="%s">%s</p>`,
		esc(T("svc.kicker")), esc(T("link.all")), esc(s.Slug), esc(T("link.history")), s.Display, runIn(s, now))
	if s.Description != "" {
		fmt.Fprintf(&sb, `<p class="dim" dir="auto">%s</p>`, esc(s.Description))
	}
	big, bigUnit := "—", ""
	if len(s.Windows) >= 4 && s.Windows[3].UptimePct != nil {
		big = strings.TrimSuffix(fmtPct(s.Windows[3].UptimePct), "%")
		bigUnit = "%"
	}
	apdex := "—"
	if s.Apdex != nil {
		apdex = strconv.FormatFloat(*s.Apdex, 'f', 2, 64)
	}
	trend := "—"
	if s.LatencyTrendPct != nil {
		trend = fmt.Sprintf("%+.0f%%", *s.LatencyTrendPct)
	}
	fmt.Fprintf(&sb, `<div class="st__fig"><div><p class="st__big">%s<small>%s</small></p><p class="st__cap">uptime over 30 days</p></div><dl class="st__dl">`, big, bigUnit)
	if len(s.Windows) >= 5 {
		for _, w := range []UptimeWindow{s.Windows[1], s.Windows[2], s.Windows[4]} {
			fmt.Fprintf(&sb, `<div><dt>Uptime, %s</dt><dd>%s</dd></div>`, esc(w.Label), fmtPct(w.UptimePct))
		}
	}
	fmt.Fprintf(&sb, `<div><dt>p95, 1 h</dt><dd>%s</dd></div><div><dt>Apdex (T = %d ms)</dt><dd>%s</dd></div><div><dt>Latency trend</dt><dd>%s</dd></div></dl></div></header>`,
		fmtMs(s.Latency1h.P95), s.ApdexTMs, apdex, trend)

	// The two strips, tall, with their legends, and the bars as tables.
	pctLabel, dayLabel := "no data", "no data"
	if s.UptimePct != nil {
		pctLabel = fmtPct(s.UptimePct) + " up"
	}
	if len(s.Windows) >= 5 && s.Windows[4].UptimePct != nil {
		dayLabel = fmtPct(s.Windows[4].UptimePct) + " up"
	}
	fmt.Fprintf(&sb, `<section class="st__strips" style="margin-block-start:2rem"><div class="seg" role="radiogroup" aria-label="History range"><input type="radio" name="range" id="r-hours" value="hours" checked><label for="r-hours">%s</label><input type="radio" name="range" id="r-days" value="days"><label for="r-days">%d days</label></div><div style="margin-block-start:1rem" class="page-range">`, esc(v.Span), v.MaxDays)
	fmt.Fprintf(&sb, `<div class="strip" style="--h:36px" data-range="hours" role="img" aria-label="Last %s. %s. %s.">%s</div><div class="strip" style="--h:36px" data-range="days" role="img" aria-label="Last %d days. %s. %s.">%s</div>`,
		v.Span, esc(pctLabel), esc(worstBar(s.Hourly, "hour", "Mon 2 Jan 15:04 UTC")), renderStrip(s.Hourly, v.MaxBuckets, v.BucketDur, v.GeneratedAt, "bar", "Mon 2 Jan 15:04 UTC"),
		v.MaxDays, esc(dayLabel), esc(worstBar(s.Daily, "day", "Mon 2 Jan")), renderStrip(s.Daily, v.MaxDays, 24*time.Hour, v.GeneratedAt, "bar", "Mon 2 Jan 2006"))
	fmt.Fprintf(&sb, `<div class="svc__legend" data-range="hours"><span>%s ago</span><span class="svc__uptime">%s</span><span>now</span></div><div class="svc__legend" data-range="days"><span>%d d ago</span><span class="svc__uptime">%s</span><span>today</span></div></div>`, v.Span, esc(pctLabel), v.MaxDays, esc(dayLabel))
	sb.WriteString(`<details class="every" data-range="hours"><summary>Every hourly bar as a table</summary>` + renderBarTable(s.Hourly, v.MaxBuckets, v.BucketDur, v.GeneratedAt, "Mon 2 Jan 15:04 UTC") + `</details>`)
	sb.WriteString(`<details class="every" data-range="days"><summary>Every daily bar as a table</summary>` + renderBarTable(s.Daily, v.MaxDays, 24*time.Hour, v.GeneratedAt, "Mon 2 Jan 2006") + `</details></section>`)

	// 1 Uptime by window.
	var t1 strings.Builder
	t1.WriteString(`<table class="dt stack"><thead><tr><th>Window</th><th>Uptime</th><th>Availability</th><th>Checks</th><th>Failed</th><th>Downtime</th></tr></thead><tbody>`)
	for _, win := range s.Windows {
		partial := ""
		if win.Partial && win.Checks > 0 {
			partial = ` <span class="dim">(partial)</span>`
		}
		fmt.Fprintf(&t1, `<tr><th scope="row">%s%s</th><td data-l="Uptime">%s</td><td data-l="Availability">%s</td><td data-l="Checks">%s</td><td data-l="Failed">%d</td><td data-l="Downtime">%s</td></tr>`,
			esc(win.Label), partial, fmtPct(win.UptimePct), fmtPct(win.AvailabilityPct), fmtCount(win.Checks), win.Failed, dur(time.Duration(win.DowntimeSec)*time.Second))
	}
	t1.WriteString(`</tbody></table>`)
	delta := ""
	if s.UptimeDeltaPct != nil {
		delta = fmt.Sprintf(`<p class="dim">The last 24 h against the 24 h before: %+.2f percentage points. Uptime counts a degraded check as failed; availability counts it as up.</p>`, *s.UptimeDeltaPct)
	}
	sb.WriteString(blk(1, "Uptime by window", "", t1.String()+`<div>`+delta+`</div>`))

	// 2 Response time.
	var t2 strings.Builder
	t2.WriteString(`<table class="dt stack"><thead><tr><th></th><th>Mean</th><th>p50</th><th>p95</th><th>p99</th><th>Min</th><th>Max</th><th>n</th></tr></thead><tbody>`)
	for _, ls := range []LatencyStats{s.Latency1h, s.Latency24h} {
		label := esc(ls.Window)
		if ls.Estimated {
			label += ` <span class="dim">(estimated)</span>`
		}
		fmt.Fprintf(&t2, `<tr><th scope="row">%s</th><td data-l="Mean">%s</td><td data-l="p50">%s</td><td data-l="p95">%s</td><td data-l="p99">%s</td><td data-l="Min">%s</td><td data-l="Max">%s</td><td data-l="n">%s</td></tr>`,
			label, fmtMs(ls.Avg), fmtMs(ls.P50), fmtMs(ls.P95), fmtMs(ls.P99), fmtMs(ls.Min), fmtMs(ls.Max), fmtCount(ls.Samples))
	}
	t2.WriteString(`</tbody></table>`)
	budget := ""
	if s.BudgetMs > 0 {
		budget = fmt.Sprintf(" A check is degraded past %d ms.", s.BudgetMs)
	}
	sb.WriteString(blk(2, "Response time", "", t2.String()+fmt.Sprintf(`<p class="dim">Apdex counts a response under %d ms as satisfied.%s</p>`, s.ApdexTMs, budget)))

	// 3 The plots.
	plots := renderLatencyPlot(s.Hourly, v.BucketDur, v.GeneratedAt, 48, s.BudgetMs)
	if hist := renderHistogram(s.Hourly, v.BucketDur, v.GeneratedAt); hist != "" {
		plots += hist
	}
	if strings.Contains(plots, "Not enough") {
		plots = `<p class="dim">` + esc(T("nodata")) + ` The plots appear once an hour of latency has been recorded.</p>`
	}
	sb.WriteString(blk(3, "Latency, last 48 hours", "", plots))

	// 4 Last request.
	var t4 strings.Builder
	if s.Probe.Kind == "http" {
		t4.WriteString(renderPhases(s.Probe.Phases))
		t4.WriteString(`<dl class="kvl">`)
		kv := func(k, val string) { fmt.Fprintf(&t4, `<div><dt>%s</dt><dd>%s</dd></div>`, k, val) }
		code := "—"
		if s.Probe.Code > 0 {
			code = strconv.Itoa(s.Probe.Code)
		}
		kv("Status code", esc(code))
		kv("Protocol", esc(orDash(s.Probe.Proto)))
		kv("Size", fmtBytes(s.Probe.Bytes))
		kv("Content type", esc(orDash(s.Probe.ContentType)))
		if t := s.Probe.TLS; t != nil {
			kv("TLS", esc(orDash(t.Version)))
			kv("Certificate", fmt.Sprintf("%s, issued by %s", esc(orDash(t.Subject)), esc(orDash(t.Issuer))))
			days := "—"
			if s.TLSDaysLeft != nil {
				days = fmt.Sprintf("%d days, on %s", *s.TLSDaysLeft, timeTag(t.NotAfter, layoutDate))
			}
			kv("Expires in", days)
		}
		t4.WriteString(`</dl>`)
	} else {
		t4.WriteString(`<p class="dim">Not an HTTP probe.</p>`)
	}
	sb.WriteString(blk(4, "Last request", "", t4.String()))

	// 5 Reliability.
	c := s.Counters
	var t5 strings.Builder
	t5.WriteString(`<dl class="kvl">`)
	kv := func(k, val string) { fmt.Fprintf(&t5, `<div><dt>%s</dt><dd>%s</dd></div>`, k, val) }
	streak := "—"
	switch {
	case c.ConsecUp > 0:
		streak = fmt.Sprintf("%s good checks, since %s", fmtCount(c.ConsecUp), timeTag(c.UpStreakStart, layoutDateTime))
	case c.ConsecFail > 0:
		streak = fmt.Sprintf("%d failed checks, since %s", c.ConsecFail, timeTag(c.FailStreakStart, layoutDateTime))
	}
	kv("Current streak", streak)
	kv("Last up", relAgo(c.LastUpAt, now))
	lastFail := relAgo(c.LastFailAt, now)
	if c.LastFailText != "" {
		lastFail += ` <span class="dim" dir="auto">· ` + esc(c.LastFailText) + `</span>`
	}
	kv("Last failure", lastFail)
	kv("Last state change", relAgo(c.LastChangeAt, now))
	kv("State changes, 1 h", strconv.Itoa(s.Changes1h))
	kv("Incidents, 30 d", strconv.Itoa(s.Incidents30d))
	kv("Mean time to recovery", fmtSecs(s.MTTRSec))
	kv("Mean time between failures", fmtSecs(s.MTBFSec))
	kv("Blips", fmtCount(c.Blips))
	kv("Checks recorded", fmtCount(c.Checks))
	if c.FirstSeenAt > 0 {
		kv("Monitored since", timeTag(c.FirstSeenAt, layoutDate))
	}
	t5.WriteString(`</dl><div>` + renderDistribution("Responses by status class", c.Codes, []string{"2xx", "3xx", "4xx", "5xx", "none"}) + renderCategories(c.Errors) + `</div>`)
	sb.WriteString(blk(5, "Reliability", "blk--2", t5.String()))

	// 6 Recent checks.
	sb.WriteString(blk(6, "Recent checks", "", renderRecent(s.Recent, 20)))

	fmt.Fprintf(&sb, `<p class="links"><a href="/api/services/%[1]s">JSON</a><a href="/api/history?service=%[1]s&amp;range=daily">Daily history</a><a href="/badge/%[1]s.svg">Badge</a><a href="/history?component=%[1]s">Incidents</a><button type="button" class="linkish" data-js data-copy-url>Copy link</button></p>`, esc(s.Slug))
	line := esc(stateWord(s.Display))
	if s.Display == StatusUp && s.LatencyMs != nil {
		line += esc(fmt.Sprintf(", answers in %d ms.", *s.LatencyMs))
	} else if ms := sinceMs(s); ms > 0 && s.Display != StatusUp {
		line += " " + esc(T("fovea.for", dur(time.Duration(now-ms)*time.Millisecond))) + "."
	}
	first := eye{f: serviceField(v, s), centre: centreHTML(s.Name, "st__h1", line)}
	return renderShell(v, s.Name+" details", "station", s.Display, first, sb.String())
}

// centreHTML is the centre of a page's field: its H1, set smaller the longer it
// is so that it stays inside the ring, and one line, already escaped.
func centreHTML(title, class, line string) string {
	cls := "pg__h1"
	if class != "" {
		cls += " " + class
	}
	switch n := len([]rune(title)); {
	case n > 64:
		cls += " pg__h1--long pg__h1--longer"
	case n > 38:
		cls += " pg__h1--long"
	}
	out := `<h1 class="` + cls + `" dir="auto">` + esc(title) + `</h1>`
	if line != "" {
		out += `<p class="fovea__line">` + line + `</p>`
	}
	return out
}

func orDash(s string) string {
	if s == "" {
		return "—"
	}
	return s
}

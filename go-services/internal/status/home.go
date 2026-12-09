package status

import (
	"fmt"
	"net/http"
	"sort"
	"strconv"
	"strings"
	"time"
)

// The bulletin: `/`. A statement of conditions, issued at a stated time, set in
// a fixed grammar so it reads in one pass: the verdict (H1), one sentence of
// what is wrong and since when, and the sky row (one symbol per service, the
// ones that are not up dropping below the line like a falling barograph
// trace). Everything under that is detail, in the order a reader needs it.
//
// Each [data-live] region is re-fetched and swapped by the script every 30 s;
// without the script the page is the same page, refreshed by a meta tag.

// dur is a duration in the bulletin's spelling: "22 min", "4 h 12 m", "3 d 2 h".
func dur(d time.Duration) string {
	if d < 0 {
		d = 0
	}
	switch {
	case d < time.Minute:
		return fmt.Sprintf("%d s", int(d.Seconds()))
	case d < time.Hour:
		return fmt.Sprintf("%d min", int(d.Minutes()))
	case d < 24*time.Hour:
		h, m := int(d.Hours()), int(d.Minutes())%60
		if m == 0 {
			return fmt.Sprintf("%d h", h)
		}
		return fmt.Sprintf("%d h %d m", h, m)
	}
	days, h := int(d.Hours())/24, int(d.Hours())%24
	if h == 0 {
		return fmt.Sprintf("%d d", days)
	}
	return fmt.Sprintf("%d d %d h", days, h)
}

// sinceMs is when a service's current non-up state began.
func sinceMs(s *ServiceView) int64 {
	c := s.Counters
	if c.ConsecFail > 0 && c.FailStreakStart > 0 {
		return c.FailStreakStart
	}
	return c.LastChangeAt
}

// sinceTag renders a start time as a clock (today) or a day (older).
func sinceTag(ms, now int64) string {
	if ms == 0 {
		return ""
	}
	if now-ms < 24*3600*1000 {
		return timeTag(ms, layoutClock)
	}
	return timeTag(ms, layoutDay)
}

// affected lists the services with a warning in force (degraded or down).
func affected(v *View) []*ServiceView {
	var out []*ServiceView
	for i := range v.Services {
		if d := v.Services[i].Display; d == StatusDegraded || d == StatusDown {
			out = append(out, &v.Services[i])
		}
	}
	// Down before degraded, then longest-standing first.
	sort.SliceStable(out, func(i, j int) bool {
		if out[i].Display != out[j].Display {
			return out[i].Display == StatusDown
		}
		return sinceMs(out[i]) < sinceMs(out[j])
	})
	return out
}

func activeMaintenance(v *View) []Maintenance {
	var out []Maintenance
	for _, m := range v.Maintenance {
		if m.State(v.GeneratedAt) == MaintInProgress {
			out = append(out, m)
		}
	}
	return out
}

func maintComponents(m Maintenance) string {
	if len(m.Components) == 0 {
		return "All services"
	}
	return strings.Join(m.Components, ", ")
}

// verdictSentences returns the lede's sentences as HTML, in the forecast voice.
func verdictSentences(v *View) []string {
	total := len(v.Services)
	if total == 0 {
		return []string{esc(T("verdict.none"))}
	}
	checkedAt, hasChecked := prettyCheckedAt(v.CheckedAt)
	if !hasChecked {
		return []string{esc(T("verdict.pending", total))}
	}
	up, _, _, _, _ := tally(v.Services)
	out := []string{fmt.Sprintf(`%d of %d services responding · last checked <time datetime="%s">%s</time>.`, up, total, esc(v.CheckedAt), esc(checkedAt))}
	now := v.GeneratedAt.UnixMilli()
	if aff := affected(v); len(aff) > 0 {
		out = append(out, warnSentence(aff, now, v.GeneratedAt))
	} else if am := activeMaintenance(v); len(am) > 0 {
		m := am[0]
		out = append(out, strings.NewReplacer("\x00", esc(maintComponents(m)), "\x01", timeTag(m.EndsAt, layoutClock),
			"\x02", fmt.Sprintf(`<span data-countdown="%d" data-prefix="">%s</span>`, m.EndsAt, dur(time.Duration(m.EndsAt-now)*time.Millisecond))).Replace(esc(T("notice.maint", "\x00", "\x01", "\x02"))))
	} else if v.Display == StatusUnknown {
		// Nothing is wrong that anyone knows of, and nothing is known.
	} else {
		out = append(out, esc(T("warn.none")))
	}
	return out
}

// warnSentence is the lede's second sentence: what has a warning in force and
// since when. Up to two services are named with their state and start; past
// that it counts ("9 services down: Website, App readiness and 7 more") so the
// sentence stays one breath long. A clause with nothing to say is dropped,
// never printed as an empty slot.
func warnSentence(aff []*ServiceView, now int64, at time.Time) string {
	name := func(s *ServiceView) string { return `<span dir="auto">` + esc(s.Name) + `</span>` }
	if len(aff) > 2 {
		word := T("count.mixed")
		same := true
		for _, s := range aff {
			if s.Display != aff[0].Display {
				same = false
			}
		}
		if same {
			word = strings.ToLower(stateWord(aff[0].Display))
		}
		list := name(aff[0]) + ", " + name(aff[1]) + " " + esc(T("warn.more", len(aff)-2))
		return strings.Replace(esc(T("warn.count", len(aff), word, "\x00")), "\x00", list, 1)
	}
	var items []string
	for i, s := range aff {
		item := name(s) + ", " + strings.ToLower(esc(stateWord(s.Display)))
		if ms := sinceMs(s); ms > 0 {
			item += " since " + sinceTag(ms, now)
			if i == 0 {
				item += fmt.Sprintf(" (%s)", dur(at.Sub(time.UnixMilli(ms))))
			}
		}
		items = append(items, item)
	}
	key := "warn.one"
	if len(aff) > 1 {
		key = "warn.many"
	}
	return strings.Replace(esc(T(key, "\x00")), "\x00", strings.Join(items, "; "), 1)
}

// renderVerdict is the H1 and the lede (region "hero").
func renderVerdict(v *View) string {
	headline := v.Headline
	if headline == "" {
		headline = statusMetaMap[v.Display].headline
	}
	var sb strings.Builder
	sb.WriteString(`<div class="verdict"><h1 class="verdict__h1">` + stateSym(v.Display) + esc(headline) + `</h1><p class="lede">`)
	for _, s := range verdictSentences(v) {
		sb.WriteString(`<span dir="auto">` + s + `</span>`)
	}
	sb.WriteString(`</p></div>`)
	return sb.String()
}

// renderSky is the signature moment: one 48px symbol per service in tier order,
// each a 44px link to its station sheet. A symbol that is not up drops 14px
// toward the labels, a down one 28px, so state reads by position and fill in
// greyscale from across a room, like a falling barograph trace. The labels sit
// on one baseline: every item reserves the same height for its symbol (dip
// included) and for two lines of name and a line of state, so a dip never
// changes a row's height. Past 12 services only the ones that are not up are
// drawn, and the rest are counted on one line beneath the row.
func renderSky(v *View) string {
	if len(v.Services) == 0 {
		return ""
	}
	now := v.GeneratedAt.UnixMilli()
	var sb strings.Builder
	flat := true
	for i := range v.Services {
		if v.Services[i].Display != StatusUp {
			flat = false
		}
	}
	cls0 := "sky"
	if flat {
		cls0 += " sky--flat"
	}
	sb.WriteString(`<ol class="` + cls0 + `" aria-label="` + esc(T("sky.label")) + `">`)
	hidden := 0
	for i := range v.Services {
		s := &v.Services[i]
		if len(v.Services) > 12 && s.Display == StatusUp {
			hidden++
			continue
		}
		cls := "sky__item"
		switch s.Display {
		case StatusUp:
		case StatusDown:
			cls += " sky__item--dip sky__item--deep"
		default:
			cls += " sky__item--dip"
		}
		word := stateWord(s.Display)
		line := `<span class="sky__dur sr-only">` + esc(word) + `</span>`
		if s.Display != StatusUp {
			d := ""
			if ms := sinceMs(s); ms > 0 {
				// Non-breaking inside the figure and before the dot: the line may
				// only break after the dot, so "Down · 22 min" stays whole or
				// splits as "Degraded ·" over "4 h 12 m".
				d = "\u00a0· " + strings.ReplaceAll(dur(time.Duration(now-ms)*time.Millisecond), " ", "\u00a0")
			}
			line = `<span class="sky__dur">` + esc(word+d) + `</span>`
		}
		fmt.Fprintf(&sb, `<li class="%s" data-status="%s" data-svc="%s"><a class="sky__link" href="/services/%s">%s<span class="sky__name" dir="auto">%s</span>%s</a></li>`,
			cls, s.Display, esc(s.Slug), esc(s.Slug), stateSym(s.Display), esc(s.Name), line)
	}
	sb.WriteString(`</ol>`)
	if hidden > 0 {
		fmt.Fprintf(&sb, `<p class="sky__more"><a href="#services">%s</a></p>`, esc(T("sky.more", hidden)))
	}
	return sb.String()
}

// renderWarnings is the block of bulletins for what is wrong right now: one
// bulletin per affected service (and one notice per maintenance in progress),
// three at most and then "and N more". Each runs the width of the content
// column under a heading rule; the label is a plain word, not a stamp.
func renderWarnings(v *View) string {
	aff := affected(v)
	am := activeMaintenance(v)
	if len(aff)+len(am) == 0 {
		return ""
	}
	now := v.GeneratedAt.UnixMilli()
	var sb strings.Builder
	sb.WriteString(`<ul class="warns">`)
	n := 0
	for _, s := range aff {
		if n == 3 {
			break
		}
		n++
		latest := s.Detail
		link := fmt.Sprintf(`<a href="/services/%s">%s</a>`, esc(s.Slug), esc(T("warn.details")))
		if s.OpenIncident != "" {
			if inc, ok := incidentByID(v, s.OpenIncident); ok {
				if len(inc.Updates) > 0 {
					latest = inc.Updates[len(inc.Updates)-1].Body
				}
				link = fmt.Sprintf(`<a href="/incidents/%s">%s</a>`, esc(inc.ID), esc(T("warn.follow")))
			}
		}
		// Only the clauses that have something to say, joined by one separator.
		var parts []string
		if ms := sinceMs(s); ms > 0 {
			parts = append(parts, fmt.Sprintf(`since %s`, timeTag(ms, layoutClock)), dur(time.Duration(now-ms)*time.Millisecond))
		}
		if s.Counters.ConsecFail > 0 {
			parts = append(parts, fmt.Sprintf("failing for %d checks", s.Counters.ConsecFail))
		}
		fmt.Fprintf(&sb, `<li class="bull" data-status="%s"><p class="bull__label">%s</p><p class="bull__head" dir="auto">%s<b class="bull__name" dir="auto">%s</b> · %s</p>`,
			s.Display, esc(T("warn.label")), stateSym(s.Display), esc(s.Name), esc(stateWord(s.Display)))
		if len(parts) > 0 {
			fmt.Fprintf(&sb, `<p class="bull__line" dir="auto">%s</p>`, strings.Join(parts, " · "))
		}
		if latest != "" {
			fmt.Fprintf(&sb, `<p class="bull__line dim" dir="auto">%s</p>`, esc(truncate(latest, 160)))
		}
		fmt.Fprintf(&sb, `<p class="bull__line">%s</p></li>`, link)
	}
	for _, m := range am {
		if n == 3 {
			break
		}
		n++
		fmt.Fprintf(&sb, `<li class="bull" data-status="maintenance"><p class="bull__label">%s</p><p class="bull__head" dir="auto">%s<b class="bull__name" dir="auto">%s</b> · %s</p><p class="bull__line" dir="auto">%s until %s · ends in <span data-countdown="%d" data-prefix="">%s</span></p><p class="bull__line"><a href="#maintenance">%s</a></p></li>`,
			esc(T("notice.label")), stateSym(StatusMaintenance), esc(m.Title), esc(stateWord(StatusMaintenance)), esc(maintComponents(m)),
			timeTag(m.EndsAt, layoutClock), m.EndsAt, dur(time.Duration(m.EndsAt-now)*time.Millisecond), esc(T("warn.details")))
	}
	if more := len(aff) + len(am) - n; more > 0 {
		fmt.Fprintf(&sb, `<li class="bull__more">%s</li>`, esc(T("warn.more", more)))
	}
	sb.WriteString(`</ul>`)
	return sb.String()
}

func incidentByID(v *View, id string) (Incident, bool) {
	for _, i := range v.Ongoing {
		if i.ID == id {
			return i, true
		}
	}
	for _, i := range v.Incidents {
		if i.ID == id {
			return i, true
		}
	}
	return Incident{}, false
}

// ── Services ─────────────────────────────────────────────────────────────────

// worstBar names the worst bar of a strip for its accessible label.
func worstBar(buckets []Bucket, unit, layout string) string {
	rank := map[string]int{"down": 4, "degraded": 3, "maint": 1, "blip": 2}
	var worst *Bucket
	best := 0
	for i := range buckets {
		sev := BarSeverity(buckets[i])
		if r := rank[sev]; r > best {
			best, worst = r, &buckets[i]
		}
	}
	if worst == nil {
		return "no bar worse than a blip"
	}
	return fmt.Sprintf("worst %s %s, %s", unit, time.UnixMilli(worst.T).UTC().Format(layout), strings.ToLower(severityLabel[BarSeverity(*worst)]))
}

func trendWord(p *float64) string {
	if p == nil {
		return ""
	}
	switch {
	case *p > 15:
		return fmt.Sprintf(", up %.0f%% on the 24 h mean", *p)
	case *p < -15:
		return fmt.Sprintf(", down %.0f%% on the 24 h mean", -*p)
	}
	return ", steady"
}

// runIn is the service's one-sentence state, in the forecast voice.
func runIn(s *ServiceView, now int64) string {
	lat := ""
	if s.LatencyMs != nil {
		lat = fmt.Sprintf("%d ms", *s.LatencyMs)
	}
	word := `<b class="svc__word">` + esc(stateWord(s.Display)) + `</b>`
	c := s.Counters
	var out string
	switch s.Display {
	case StatusUp:
		out = word
		if lat != "" {
			out += ", " + lat + trendWord(s.LatencyTrendPct)
		}
		out += "."
		if c.ConsecUp > 0 && c.UpStreakStart > 0 {
			out += " Since " + sinceTag(c.UpStreakStart, now) + "."
		}
	case StatusDegraded:
		out = word
		if c.ConsecFail > 0 {
			out += fmt.Sprintf(" for %d checks", c.ConsecFail)
		}
		if lat != "" {
			out += ", " + lat
			if s.Latency1h.P95 != nil {
				out += " (p95 " + strings.ToLower(fmtMs(s.Latency1h.P95)) + ")"
			}
		}
		out += "."
		if ms := sinceMs(s); ms > 0 {
			out += " Since " + sinceTag(ms, now) + "."
		}
	case StatusDown:
		out = word
		if ms := sinceMs(s); ms > 0 {
			out += " since " + sinceTag(ms, now)
		}
		if c.ConsecFail > 0 {
			out += fmt.Sprintf(", failing for %d checks", c.ConsecFail)
		}
		out += "."
	case StatusMaintenance:
		out = word + "."
		if lat != "" {
			out += " " + lat + "."
		}
	default:
		out = word + ". " + esc(T("nodata"))
	}
	if (s.Display == StatusDegraded || s.Display == StatusDown) && s.Detail != "" {
		out += ` <span dir="auto">` + esc(truncate(s.Detail, 120)) + `.</span>`
	}
	var flags []string
	if s.OpenIncident != "" {
		flags = append(flags, fmt.Sprintf(`<a class="svc__flag" href="/incidents/%s">Active incident</a>`, esc(s.OpenIncident)))
	}
	if s.Flapping {
		flags = append(flags, fmt.Sprintf(`<span class="svc__flag">Flapping (%d changes in 1 h)</span>`, s.Changes1h))
	}
	if s.TLSDaysLeft != nil && *s.TLSDaysLeft < 14 {
		flags = append(flags, fmt.Sprintf(`<span class="svc__flag">TLS expires in %d d</span>`, *s.TLSDaysLeft))
	}
	if s.InMaintenance && s.Display != StatusMaintenance {
		flags = append(flags, `<span class="svc__flag">In maintenance</span>`)
	}
	return out + strings.Join(flags, "")
}

func renderServiceRow(v *View, s *ServiceView) string {
	now := v.GeneratedAt.UnixMilli()
	pctLabel := "no data"
	if s.UptimePct != nil {
		pctLabel = fmtPct(s.UptimePct) + " up"
	}
	dayLabel := "no data"
	fig := "—"
	if len(s.Windows) >= 5 {
		if s.Windows[4].UptimePct != nil {
			dayLabel = fmtPct(s.Windows[4].UptimePct) + " up"
		}
		if s.Windows[3].UptimePct != nil {
			fig = fmtPct(s.Windows[3].UptimePct)
		}
	}
	desc := ""
	if s.Description != "" {
		desc = fmt.Sprintf(`<p class="svc__desc" dir="auto">%s</p>`, esc(s.Description))
	}
	uptimeNum, latNum := -1.0, -1.0
	if len(s.Windows) > 1 && s.Windows[1].UptimePct != nil {
		uptimeNum = *s.Windows[1].UptimePct
	}
	if s.Latency1h.Avg != nil {
		latNum = *s.Latency1h.Avg
	}
	var sb strings.Builder
	fmt.Fprintf(&sb, `<li class="svc" data-status="%s" id="svc-%s" data-svc="%s" data-name="%s" data-group="%s" data-uptime="%.4f" data-latency="%.1f" data-issue="%t">`,
		s.Display, esc(s.Slug), esc(s.Slug), esc(strings.ToLower(s.Name)), esc(s.Group), uptimeNum, latNum, s.Display != StatusUp)
	fmt.Fprintf(&sb, `<span class="svc__sym">%s</span><div class="svc__main"><h3 class="svc__name"><a href="/services/%s" dir="auto">%s</a></h3><p class="svc__run" dir="auto">%s</p>%s</div>`,
		stateSym(s.Display), esc(s.Slug), esc(s.Name), runIn(s, now), desc)
	fmt.Fprintf(&sb, `<div class="svc__trace"><div class="strip" data-range="hours" role="img" aria-label="Last %s. %s. %s.">%s</div><div class="strip" data-range="days" role="img" aria-label="Last %d days. %s. %s.">%s</div>`,
		v.Span, esc(pctLabel), esc(worstBar(s.Hourly, "hour", "Mon 2 Jan 15:04 UTC")), renderStrip(s.Hourly, v.MaxBuckets, v.BucketDur, v.GeneratedAt, "bar", "Mon 2 Jan 15:04 UTC"),
		v.MaxDays, esc(dayLabel), esc(worstBar(s.Daily, "day", "Mon 2 Jan")), renderStrip(s.Daily, v.MaxDays, 24*time.Hour, v.GeneratedAt, "bar", "Mon 2 Jan 2006"))
	fmt.Fprintf(&sb, `<div class="svc__legend" data-range="hours"><span>%s ago</span><span class="svc__uptime">%s</span><span>now</span></div><div class="svc__legend" data-range="days"><span>%d d ago</span><span class="svc__uptime">%s</span><span>today</span></div></div>`,
		v.Span, esc(pctLabel), v.MaxDays, esc(dayLabel))
	fmt.Fprintf(&sb, `<div class="svc__fig"><span class="svc__pct">%s</span><span class="svc__unit">30 d</span></div></li>`, fig)
	return sb.String()
}

// renderTiers emits the grouped service list. Within a tier the services that
// are not up come first ("affected first").
func renderTiers(v *View) string {
	var sb strings.Builder
	i := 0
	for i < len(v.Services) {
		j := i
		for j < len(v.Services) && v.Services[j].Group == v.Services[i].Group {
			j++
		}
		group := v.Services[i].Group
		rows := make([]*ServiceView, 0, j-i)
		healthy, bad := 0, 0
		for k := i; k < j; k++ {
			rows = append(rows, &v.Services[k])
			if v.Services[k].Display == StatusUp {
				healthy++
			} else {
				bad++
			}
		}
		sort.SliceStable(rows, func(a, b int) bool {
			return (rows[a].Display != StatusUp) && (rows[b].Display == StatusUp)
		})
		slug := Slugify(group)
		fmt.Fprintf(&sb, `<section class="tier" id="tier-%s" data-tier="%s">`, esc(slug), esc(slug))
		if group != "" {
			sum := fmt.Sprintf("%d of %d operational", healthy, len(rows))
			if bad > 0 {
				sum += " · affected first"
			}
			fmt.Fprintf(&sb, `<div class="tier__head"><h2 class="tier__label">%s</h2><span class="tier__sum">%s</span><button type="button" class="tier__toggle" data-js data-collapse="%s" aria-expanded="true">Fold</button></div>`,
				esc(group), esc(sum), esc(slug))
		}
		sb.WriteString(`<ul class="tier__list">`)
		for _, r := range rows {
			sb.WriteString(renderServiceRow(v, r))
		}
		sb.WriteString(`</ul></section>`)
		i = j
	}
	if len(v.Services) == 0 {
		sb.WriteString(`<p class="empty">` + esc(T("verdict.none")) + `</p>`)
	}
	return sb.String()
}

func renderToolbar(v *View) string {
	return `<div class="toolbar" role="group" aria-label="Filter and arrange services">` +
		`<div class="seg" role="radiogroup" aria-label="History range"><input type="radio" name="range" id="r-hours" value="hours" checked><label for="r-hours">` + esc(v.Span) + `</label><input type="radio" name="range" id="r-days" value="days"><label for="r-days">` + strconv.Itoa(v.MaxDays) + ` days</label></div>` +
		`<label class="tick"><input type="checkbox" id="only-issues" data-filter-issues>Only services with issues</label>` +
		`<label class="field" data-js><span class="sr-only">Search services</span><input type="search" placeholder="Search services" data-search autocomplete="off"></label>` +
		`<label class="field" data-js><span class="sr-only">Sort services</span><select data-sort><option value="default">Tier order</option><option value="name">Name</option><option value="uptime">Lowest uptime</option><option value="latency">Slowest</option><option value="status">Worst first</option></select></label>` +
		`</div>` +
		`<div class="keyrow" aria-label="How to read the strips"><span><i class="keybar" data-k="up"></i>No failed checks</span><span><i class="keybar" data-k="blip"></i>Blip, under 2% failed</span><span><i class="keybar" data-k="degraded"></i>Partial</span><span><i class="keybar" data-k="down"></i>Down, 10% or more</span><span><i class="keybar" data-k="maint"></i>Maintenance</span><span><i class="keybar" data-k="empty"></i>No data</span></div>`
}

// ── Notices ──────────────────────────────────────────────────────────────────

func announcementWord(level string) string {
	switch level {
	case "critical":
		return T("urgent.label")
	case "warning":
		return T("caution.label")
	}
	return T("notice.label")
}

func announcementLink(a Announcement) string {
	if a.Link == "" {
		return ""
	}
	return fmt.Sprintf(` <a href="%s">Learn more</a>`, esc(a.Link))
}

// renderUrgent is the one exception to "banners never push the verdict down":
// a single 44px line above the headline for an urgent announcement.
func renderUrgent(v *View) string {
	var sb strings.Builder
	for _, a := range v.Announcements {
		if a.Level != "critical" {
			continue
		}
		fmt.Fprintf(&sb, `<div class="urgent" role="status" data-announcement="%s"><b>%s</b><span dir="auto">%s%s</span><button type="button" class="btn" data-dismiss="%s">Dismiss</button></div>`,
			esc(a.ID), esc(T("urgent.label")), esc(a.Message), announcementLink(a), esc(a.ID))
	}
	return sb.String()
}

func hasNotices(v *View) bool {
	for _, a := range v.Announcements {
		if a.Level != "critical" {
			return true
		}
	}
	return len(v.Ongoing) > 0 || len(activeMaintenance(v)) > 0
}

func renderNotices(v *View) string {
	if !hasNotices(v) {
		return ""
	}
	now := v.GeneratedAt.UnixMilli()
	var sb strings.Builder
	sb.WriteString(`<section class="sec" id="notices" aria-labelledby="notices-h"><h2 id="notices-h">` + esc(T("section.notices")) + `</h2>`)
	for _, a := range v.Announcements {
		if a.Level == "critical" {
			continue
		}
		fmt.Fprintf(&sb, `<div class="note" data-level="%s" role="status" data-announcement="%s"><span class="note__w">%s</span><p dir="auto">%s%s</p><button type="button" data-js data-dismiss="%s">Dismiss</button></div>`,
			esc(a.Level), esc(a.ID), esc(announcementWord(a.Level)), esc(a.Message), announcementLink(a), esc(a.ID))
	}
	for _, inc := range v.Ongoing {
		level := impactLevel(inc.Impact)
		fmt.Fprintf(&sb, `<div class="note" data-level="%s" role="alert"><span class="note__w">%s</span><p><b dir="auto">%s</b>, started %s. <a href="/incidents/%s">%s</a></p></div>`,
			level, esc(announcementWord(level)), esc(inc.Title), relAgo(inc.StartedAt, now), esc(inc.ID), esc(T("warn.follow")))
	}
	for _, m := range activeMaintenance(v) {
		fmt.Fprintf(&sb, `<div class="note" data-level="info" role="status"><span class="note__w">%s</span><p>Maintenance in progress: <b dir="auto">%s</b>, until %s. <a href="#maintenance">Details</a></p></div>`,
			esc(T("notice.label")), esc(m.Title), timeTag(m.EndsAt, layoutClock))
	}
	sb.WriteString(`</section>`)
	return sb.String()
}

// ── Statistics ───────────────────────────────────────────────────────────────

func renderStats(v *View) string {
	k := v.KPIs
	var sb strings.Builder
	sb.WriteString(`<dl class="stats">`)
	stat := func(label, value, sub, state, word, tip string) {
		w := ""
		if state != "" {
			w = `<span class="stat__w" data-status="` + state + `">` + stateSym(Status(state)) + esc(word) + `</span>`
		}
		fmt.Fprintf(&sb, `<div class="stat"><div class="stat__row"><dt>%s</dt><dd>%s%s</dd></div><small>%s</small></div>`, esc(label), value, w, esc(tip+sub))
	}
	target := fmt.Sprintf("Target %.2f%%. ", v.SLO.Target*100)
	for _, w := range k.Windows[min(1, len(k.Windows)):] {
		st := pctState(w.UptimePct, v.SLO.Target)
		word := map[string]string{"up": "On target", "degraded": "Below target", "down": "Well below target", "unknown": "No data"}[st]
		stat("Uptime, "+w.Label, fmtPct(w.UptimePct), fmt.Sprintf("%s checks.", fmtCount(w.Checks)), st, word, target)
	}
	stat("Healthy services", fmt.Sprintf("%d of %d", k.Healthy, k.Total), fmt.Sprintf("%d flapping.", k.Flapping), boolState(k.Healthy == k.Total), map[bool]string{true: "All up", false: "Some affected"}[k.Healthy == k.Total], "Services currently operational. ")
	stat("Response time, 1 h", fmtMs(k.AvgLatency1h), "p95 "+fmtMs(k.P95Latency1h)+".", "", "", "Mean of every measured check. ")
	stat("Incidents, 30 d", strconv.Itoa(k.Incidents30d), fmt.Sprintf("%d open, %d in 7 d.", k.OpenIncidents, k.Incidents7d), boolState(k.OpenIncidents == 0), map[bool]string{true: "None open", false: "Open"}[k.OpenIncidents == 0], "Automatic and declared. ")
	stat("Mean time to recovery, 30 d", fmtSecs(k.MTTRSec), "", "", "", "Mean duration of resolved incidents. ")
	stat("Downtime, 30 d", dur(time.Duration(k.Downtime30dSec)*time.Second), "", "", "", "Failed checks times the interval, summed across services. ")
	bs := pctBudgetState(v.SLO)
	stat("Error budget", fmtPct(fptr(v.SLO.WorstRemaining*100)), "Lowest remaining, "+v.SLO.BudgetWindow+" window.", bs, map[string]string{"up": "Within budget", "degraded": "Running low", "down": "Exhausted"}[bs], "")
	stat("Checks recorded, 24 h", fmtCount(k.Checks24h), fmt.Sprintf("%s in all.", fmtCount(k.ChecksTotal)), "", "", "")
	stat("Blips", fmtCount(k.Blips), "", "", "", "Failure streaks too short to open an incident. ")
	if k.CertsExpiring > 0 {
		stat("Certificates", strconv.Itoa(k.CertsExpiring), "Expiring within 14 days.", "down", "Renew", "")
	}
	sb.WriteString(`</dl>`)
	return sb.String()
}

// ── The rail ─────────────────────────────────────────────────────────────────

func renderRail(v *View) string {
	var sb strings.Builder
	sb.WriteString(`<p class="rail__h">Contents</p><ul>`)
	sb.WriteString(`<li><a href="#sec-services">` + esc(T("section.services")) + `</a>`)
	named := 0
	for _, g := range v.Groups {
		if g.Name != "" {
			named++
		}
	}
	if named > 0 {
		sb.WriteString(`<ul aria-label="Tiers">`)
		for _, g := range v.Groups {
			if g.Name == "" {
				continue
			}
			fmt.Fprintf(&sb, `<li><a href="#tier-%s" data-status="%s">%s<span>%s <span class="rail__n">%d/%d · %s</span><span class="sr-only"> %s</span></span></a></li>`,
				esc(g.Slug), g.Display, stateSym(g.Display), esc(g.Name), g.Healthy, g.Services, fmtPct(g.Uptime24h), esc(stateWord(g.Display)))
		}
		sb.WriteString(`</ul>`)
	}
	sb.WriteString(`</li>`)
	items := []struct{ id, label string }{}
	if hasNotices(v) {
		items = append(items, struct{ id, label string }{"notices", T("section.notices")})
	}
	items = append(items,
		struct{ id, label string }{"stats", T("section.stats")},
		struct{ id, label string }{"incidents", T("section.incidents")},
		struct{ id, label string }{"maintenance", T("section.maint")},
		struct{ id, label string }{"calendar", T("section.record")},
		struct{ id, label string }{"heatmap", T("section.latency")},
		struct{ id, label string }{"budget", T("section.budget")},
		struct{ id, label string }{"prober", T("section.monitor")},
		struct{ id, label string }{"developers", T("section.feeds")},
	)
	for _, it := range items {
		fmt.Fprintf(&sb, `<li><a href="#%s">%s</a></li>`, it.id, esc(it.label))
	}
	sb.WriteString(`</ul>`)
	return sb.String()
}

// ── Incidents and maintenance ────────────────────────────────────────────────

// renderLogRow is one dated paragraph of the warnings log.
func renderLogRow(inc Incident, now time.Time) string {
	state := "open"
	lasted := "Lasting " + dur(inc.Duration(now)) + " so far"
	end := ""
	if inc.Resolved() {
		state = "resolved"
		lasted = "Lasted " + dur(inc.Duration(now))
		end = ". Cleared " + timeTag(inc.ResolvedAt, layoutClock)
	}
	latest := ""
	if len(inc.Updates) > 0 {
		latest = inc.Updates[len(inc.Updates)-1].Body
	}
	comps := ""
	if len(inc.Components) > 0 {
		comps = " · " + esc(strings.Join(inc.Components, ", "))
	}
	kind := map[string]string{"auto": "Detected automatically", "manual": "Declared by the team"}[inc.Kind]
	return fmt.Sprintf(`<li class="log" id="e-%s" data-impact="%s" data-state="%s" data-kind="%s"><p class="log__when">%s</p><p class="log__hl"><span class="log__imp">%s%s</span> <a class="log__title" href="/incidents/%s" dir="auto">%s</a></p><p class="log__meta">%s%s%s · %s</p><p class="log__body" dir="auto">%s</p></li>`,
		esc(inc.ID), esc(inc.Impact), state, esc(inc.Kind), timeTag(inc.StartedAt, layoutDateTime), impactSym(inc.Impact), esc(impactWord(inc.Impact)),
		esc(inc.ID), esc(inc.Title), lasted, end, comps, esc(kind), esc(truncate(latest, 300)))
}

func renderIncidentLog(v *View) string {
	if len(v.Incidents) == 0 {
		return `<p class="empty">` + esc(T("empty.incidents")) + `</p><div class="rule0" aria-hidden="true"></div>`
	}
	var sb strings.Builder
	sb.WriteString(`<ol class="incidents">`)
	for i, inc := range v.Incidents {
		if i >= 15 {
			break
		}
		sb.WriteString(renderLogRow(inc, v.GeneratedAt))
	}
	sb.WriteString(`</ol>`)
	return sb.String()
}

func renderMaintenanceList(v *View) string {
	if len(v.Maintenance) == 0 {
		return `<p class="empty">` + esc(T("empty.maint")) + `</p>`
	}
	var sb strings.Builder
	sb.WriteString(`<ol class="incidents">`)
	for _, m := range v.Maintenance {
		sb.WriteString(maintRow(m, v.GeneratedAt))
	}
	sb.WriteString(`</ol>`)
	return sb.String()
}

// ── Budget, monitoring, feeds ────────────────────────────────────────────────

func renderBudget(slo SLOReport, interval time.Duration) string {
	if len(slo.Services) == 0 {
		return ""
	}
	var sb strings.Builder
	fmt.Fprintf(&sb, `<p class="sec__note">%.1f%% target over a %s window. A service is paged when its %s and %s burn rates both pass %.1f and %.1f times the budget.</p><ul class="budg">`,
		slo.Target*100, esc(slo.BudgetWindow), esc(slo.FastWindow), esc(slo.SlowWindow), FastBurnThreshold, SlowBurnThreshold)
	for _, s := range slo.Services {
		st := budgetStatus(s)
		word, symbol := "Within budget", sym("up")
		switch st {
		case StatusDown:
			word, symbol = "Exhausted", sym("down")
			if s.Page {
				word, symbol = "Paging", sym("critical")
			}
		case StatusDegraded:
			word, symbol = "Running low", sym("degraded")
		}
		burn := "no burn data yet"
		if s.SlowSamples > 0 {
			burn = fmt.Sprintf("burn %.1f times over %s, %.1f times over %s", s.BurnFast, slo.FastWindow, s.BurnSlow, slo.SlowWindow)
		}
		allow := ""
		if s.BudgetSamples > 0 {
			allowed := float64(s.BudgetSamples) * slo.ErrorBudget * s.BudgetRemaining * interval.Seconds()
			allow = ", about " + dur(time.Duration(allowed)*time.Second) + " of failure left"
		}
		fmt.Fprintf(&sb, `<li data-status="%s">%s<div><div class="budg__top"><span class="budg__name" dir="auto">%s</span><span class="budg__word">%s</span><span class="budg__fig">%.1f%%</span></div><div class="meter" role="img" aria-label="%.1f%% of the error budget remaining"><span style="inline-size:%.1f%%"></span></div><small>%s%s</small></div></li>`,
			st, symbol, esc(s.Name), esc(word), s.BudgetRemaining*100, s.BudgetRemaining*100, s.BudgetRemaining*100, esc(burn), esc(allow))
	}
	sb.WriteString(`</ul>`)
	return sb.String()
}

func renderProber(v *View) string {
	s := v.Self
	var sb strings.Builder
	sb.WriteString(`<dl class="kv">`)
	kv := func(k, val string) { fmt.Fprintf(&sb, `<div><dt>%s</dt><dd>%s</dd></div>`, k, val) }
	kv("Prober uptime", dur(time.Duration(s.UptimeSec)*time.Second))
	kv("Probe cycles", fmtCount(int(s.Cycles)))
	kv("Interval, timeout", fmt.Sprintf("%g s, %g s", s.IntervalSec, s.TimeoutSec))
	kv("Last cycle", fmt.Sprintf("%.1f ms", s.LastCycleMs))
	kv("Mean cycle", fmt.Sprintf("%.1f ms", s.AvgCycleMs))
	kv("Targets", strconv.Itoa(s.Targets))
	kv("Retention", fmt.Sprintf("%d × %g h, %d d, %d raw checks", s.MaxBuckets, s.BucketSec/3600, s.MaxDays, s.RecentCap))
	persist := "off"
	if s.Persistence {
		persist = "on"
		if s.LastSaveAt != "" {
			if t, err := time.Parse(isoMillis, s.LastSaveAt); err == nil {
				persist += ", saved " + relAgo(t.UnixMilli(), v.GeneratedAt.UnixMilli())
			}
		}
	}
	if s.LastSaveErr != "" {
		persist += `, <span class="warn">` + esc(s.LastSaveErr) + `</span>`
	}
	kv("Persistence", persist)
	kv("Webhooks", strconv.Itoa(s.Notifiers))
	kv("Heap, goroutines", fmt.Sprintf("%.1f MB, %d", s.HeapMB, s.Goroutines))
	kv("Runtime", esc(s.GoVersion))
	sb.WriteString(`</dl>`)
	return sb.String()
}

func renderFeeds(v *View) string {
	base := "https://status.rmhstudios.com"
	var sb strings.Builder
	sb.WriteString(`<table class="feeds"><caption>Every feed, endpoint and embed</caption><thead><tr><th scope="col">Format</th><th scope="col">Where</th><th scope="col">Use</th></tr></thead><tbody>`)
	row := func(format, where, use string) {
		fmt.Fprintf(&sb, `<tr><th scope="row">%s</th><td>%s</td><td>%s</td></tr>`, format, where, use)
	}
	link := func(p string) string {
		return fmt.Sprintf(`<a href="%s"><code>%s</code></a>`, esc(strings.SplitN(p, "?", 2)[0]), esc(p))
	}
	row("RSS, Atom", link("/feed.rss")+" "+link("/feed.atom"), "Incident and maintenance feed")
	row("iCal", link("/maintenance.ics"), "Maintenance calendar")
	row("JSON", link("/api/status"), "Current status, compatible with the original")
	row("JSON", link("/api/v2/status.json")+" "+link("/api/v2/summary.json"), "Statuspage-compatible summary, also components, incidents, scheduled maintenances")
	row("JSON", link("/api/dashboard"), "Everything on this page")
	row("JSON", `<code>/api/services/{slug}</code>`, "One service: windows, latency, probe detail, history")
	row("JSON", link("/api/uptime")+" "+link("/api/slo"), "Uptime by window, error budgets and burn rates")
	row("JSON", link("/api/history?range=daily")+" "+link("/api/incidents")+" "+link("/api/maintenance")+" "+link("/api/announcements"), "History (add <code>&amp;service=slug</code>), incidents, maintenance, announcements")
	row("CSV", link("/api/history.csv?range=daily"), "History as a table")
	row("Prometheus", link("/metrics"), "Metrics exposition")
	row("Badge", `<img src="/badge.svg" alt="Overall status badge" height="20"> <img src="/badge.svg?style=uptime&amp;window=30d" alt="30-day uptime badge" height="20">`, "For a README; add <code>/badge/{slug}.svg</code> for one service")
	row("Embed", `<code>/embed</code> <code>/embed.js</code>`, "A one-line widget in a frame, or a script that fills <code>data-rmh-status</code>")
	sb.WriteString(`</tbody></table>`)
	snippets := []struct{ label, code string }{
		{"Markdown badge", fmt.Sprintf("[![Status](%s/badge.svg)](%s)", base, base)},
		{"Per-service badge", fmt.Sprintf("%s/badge/website.svg?style=uptime&window=7d", base)},
		{"Embed widget", fmt.Sprintf(`<iframe src="%s/embed" width="320" height="48" style="border:0" title="RMH Studios status"></iframe>`, base)},
		{"Script embed", fmt.Sprintf(`<script src="%s/embed.js" async></script>`, base)},
	}
	for i, s := range snippets {
		fmt.Fprintf(&sb, `<div class="snip"><small>%s</small><code id="snip-%d">%s</code><button type="button" class="btn" data-js data-copy="snip-%d">Copy</button></div>`, esc(s.label), i, esc(s.code), i)
	}
	sb.WriteString(`<p class="more"><label class="tick" data-js><input type="checkbox" data-notify>Notify me of changes</label></p>`)
	return sb.String()
}

// ── Document ─────────────────────────────────────────────────────────────────

func themeColorMeta() string {
	return `<meta name="theme-color" content="#E3ECF6" media="(prefers-color-scheme: light)" />` +
		`<meta name="theme-color" content="#0C171E" media="(prefers-color-scheme: dark)" />`
}

// cssFor is the stylesheet a surface inlines: the core plus its own part.
func cssFor(surface string) string {
	switch surface {
	case "home":
		return dashboardCSS
	case "station":
		return stationCSS
	}
	return pagesCSS
}

// docHead opens a document: head, body, symbol sprite, skip link and topbar.
func docHead(title, desc string, display Status, surface string, generated int64, skipTo string, toolset string) string {
	tools := ""
	if toolset != "" {
		live, compact := "", ""
		if toolset == "full" {
			compact = `<button type="button" class="tbtn" data-density aria-pressed="false">` + esc(T("disp.compact")) + `</button>`
			live = `<button type="button" class="tbtn" data-js data-refresh>Refresh</button>` +
				`<button type="button" class="tbtn" data-js data-pause aria-pressed="false">Pause</button>`
		}
		tools = `<nav class="tools" aria-label="Page controls">` + live +
			`<button type="button" class="tbtn" data-js data-tz>UTC</button>` +
			`<button type="button" class="tbtn" data-js data-theme-btn>Auto</button>` +
			`<details class="disp" data-js><summary>` + esc(T("disp.label")) + `</summary><div class="pop">` + compact +
			`<button type="button" class="tbtn" data-still aria-pressed="false">` + esc(T("disp.still")) + `</button></div></details>` +
			`<button type="button" class="tbtn" data-js data-help>Help</button></nav>`
	}
	return `<!doctype html>
<html lang="en" data-status="` + string(display) + `">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />
<meta name="robots" content="noindex" />
<meta name="description" content="` + esc(desc) + `" />
<meta name="color-scheme" content="light dark" />
` + themeColorMeta() + `
<link rel="icon" href="` + faviconFor(display) + `" data-favicon />
<link rel="manifest" href="/manifest.webmanifest" />
<link rel="alternate" type="application/rss+xml" title="RMH Studios incident history (RSS)" href="/feed.rss" />
<link rel="alternate" type="application/atom+xml" title="RMH Studios incident history (Atom)" href="/feed.atom" />
<title>` + esc(title) + ` — RMH Studios status</title>
<noscript><meta http-equiv="refresh" content="30" /></noscript>
<script>` + themeBootJS + `</script>
<style>` + cssFor(surface) + `</style>
</head>
<body data-surface="` + surface + `" data-generated="` + strconv.FormatInt(generated, 10) + `">
` + symbolSprite + `
<a class="skip" href="#` + skipTo + `">Skip to content</a>
<header class="topbar"><div class="wrap"><a class="brand" href="/"><b>RMH Studios</b><span>Status</span></a>` + tools + `</div></header>
`
}

func issueLine(v *View, live bool) string {
	t := timeTag(v.GeneratedAt.UnixMilli(), layoutIssue)
	if !live {
		return fmt.Sprintf(`<p class="issue">%s <span><b>%s</b> ·</span> %s</p>`, esc(T("issue.issued")), t, esc(T("issue.static")))
	}
	// Each separator ends the item before it, so a wrapped line never starts with one.
	return fmt.Sprintf(`<p class="issue">%s <span><b>%s</b><span class="issue__sep" data-js> ·</span></span><span class="issue__js" data-js><span class="issue__cd"><span data-countdown-refresh></span> · </span><span data-live-indicator></span></span></p>`, esc(T("issue.issued")), t)
}

func footerHTML(v *View) string {
	timeHTML := ""
	if t, ok := prettyCheckedAt(v.CheckedAt); ok {
		timeHTML = fmt.Sprintf(`<time datetime="%s">%s</time>`, esc(v.CheckedAt), esc(t))
	}
	line := T("foot.never")
	if timeHTML != "" {
		line = strings.Replace(esc(T("foot.checked", "\x00")), "\x00", timeHTML, 1)
	}
	return `<footer class="foot"><div class="wrap"><p data-live="foot">` + line + `</p><p><a href="/history">History</a><a href="/report">Uptime report</a><a href="/api/status">status.json</a><a href="/api/slo">slo.json</a><a href="/api/v2/summary.json">summary.json</a><a href="/feed.rss">RSS</a><a href="https://rmhstudios.com/">rmhstudios.com</a></p></div></footer>`
}

// helpDialog lists only the shortcuts that do something on this surface:
// search, issues, refresh and pause live on `/`; the strip range on `/` and
// the station sheet; time, theme, motion and help everywhere.
func helpDialog(surface string) string {
	var sb strings.Builder
	sb.WriteString(`<div class="toast" role="status" aria-live="polite" data-toast hidden></div>
<dialog class="help" data-help-dialog aria-labelledby="help-h">
<h2 id="help-h">` + esc(T("help.h")) + `</h2>
<dl>`)
	row := func(k, key string) { sb.WriteString(`<dt><kbd>` + k + `</kbd></dt><dd>` + esc(T(key)) + `</dd>`) }
	if surface == "home" {
		row("/", "help.search")
		row("i", "help.issues")
	}
	if surface == "home" || surface == "station" {
		row("g", "help.range")
	}
	if surface == "home" {
		row("r", "help.refresh")
		row("p", "help.pause")
	}
	row("z", "help.tz")
	row("t", "help.theme")
	if surface == "home" {
		row("c", "disp.compact")
	}
	row("m", "help.still")
	row("?", "help.help")
	sb.WriteString(`</dl>
<form method="dialog"><button class="btn" type="submit">` + esc(T("help.close")) + `</button></form>
</dialog>
`)
	return sb.String()
}

// renderHTML renders the bulletin.
func renderHTML(v *View) string {
	headline := v.Headline
	if headline == "" {
		headline = statusMetaMap[v.Display].headline
	}
	var b strings.Builder
	b.WriteString(docHead(headline, "Live health, uptime history, incidents and maintenance for every RMH Studios service.", v.Display, "home", v.GeneratedAt.UnixMilli(), "services", "full"))
	b.WriteString(`<div data-live="banners">` + renderUrgent(v) + `</div>
<div class="wrap" data-live="issue">` + issueLine(v, true) + `</div>
<main id="main-content">
<div class="first"><div class="wrap first__grid" data-live="hero">` + renderVerdict(v) + `</div></div>
<div class="wrap first__grid" data-live="sky">` + renderSky(v) + renderWarnings(v) + `</div>
<div class="wrap page"><div class="cols">
<nav class="rail" aria-label="Contents" data-live="groups">` + renderRail(v) + `</nav>
<div class="main">
<section class="sec" id="sec-services" aria-labelledby="svc-h"><h2 id="svc-h">` + esc(T("section.services")) + `</h2>` + renderToolbar(v) + `
<div id="services" data-live="services">` + renderTiers(v) + `</div>
<p class="empty" data-no-results hidden>` + esc(T("empty.services")) + ` <button type="button" class="linkish" data-clear-filters>Clear filters</button></p>
</section>
<div data-live="notices">` + renderNotices(v) + `</div>
<section class="sec" id="stats" aria-labelledby="stats-h"><h2 id="stats-h">` + esc(T("section.stats")) + `</h2><div data-live="kpis">` + renderStats(v) + `</div></section>
<section class="sec" id="incidents" aria-labelledby="inc-h"><h2 id="inc-h">` + esc(T("section.incidents")) + `</h2>
<div class="seg incfilter" role="radiogroup" aria-label="Filter warnings"><input type="radio" name="incf" id="f-all" checked><label for="f-all">All</label><input type="radio" name="incf" id="f-open"><label for="f-open">Ongoing</label><input type="radio" name="incf" id="f-res"><label for="f-res">Resolved</label><input type="radio" name="incf" id="f-auto"><label for="f-auto">Automatic</label><input type="radio" name="incf" id="f-man"><label for="f-man">Declared</label></div>
<div data-live="incidents">` + renderIncidentLog(v) + `</div>
<p class="more"><a href="/history">Every incident on record</a> · <a href="/report">Monthly uptime report</a></p></section>
<section class="sec" id="maintenance" aria-labelledby="mt-h"><h2 id="mt-h">` + esc(T("section.maint")) + `</h2><div data-live="maintenance">` + renderMaintenanceList(v) + `</div>
<p class="more"><a href="/maintenance.ics">Add maintenance to your calendar (iCal)</a></p></section>
<section class="sec" id="calendar" aria-labelledby="cal-h"><h2 id="cal-h">` + esc(T("section.record")) + `</h2><div data-live="calendar">` + renderCalendar(v) + `</div></section>
<section class="sec" id="heatmap" aria-labelledby="hm-h"><h2 id="hm-h">` + esc(T("section.latency")) + `</h2><div data-live="heatmap">` + renderHeatmap(v) + `</div>
<div id="leaderboard" data-live="leaderboard">` + renderLeaderboard(v) + `</div></section>
<section class="sec" id="budget" aria-labelledby="bg-h"><h2 id="bg-h">` + esc(T("section.budget")) + `</h2><div data-live="budget">` + renderBudget(v.SLO, v.Interval) + `</div></section>
<section class="sec" id="prober" aria-labelledby="pr-h"><h2 id="pr-h">` + esc(T("section.monitor")) + `</h2><p class="sec__note">Observed by this monitor, so a quiet page can be told apart from a stalled one.</p><div data-live="prober">` + renderProber(v) + `</div></section>
<section class="sec" id="developers" aria-labelledby="dev-h"><h2 id="dev-h">` + esc(T("section.feeds")) + `</h2>` + renderFeeds(v) + `</section>
</div></div></div>
</main>
` + footerHTML(v) + helpDialog("home") + `<script>` + enhanceJS + `</script>
</body>
</html>`)
	return b.String()
}

// prettyCheckedAt turns the ISO checkedAt into the compact UTC stamp shown in
// the lede, and reports whether anything has been checked at all. The epoch
// sentinel means "not probed yet", which reads as a bogus 1970 date otherwise.
func prettyCheckedAt(iso string) (string, bool) {
	if iso == "" || iso == epochSentinel {
		return "", false
	}
	t, err := time.Parse(isoMillis, iso)
	if err != nil {
		return iso, true
	}
	return t.UTC().Format("2 Jan 2006, 15:04 UTC"), true
}

// handleRoot serves the bulletin at /.
func (d *dashboard) handleRoot(w http.ResponseWriter, r *http.Request) {
	if r.URL.Path != "/" && r.URL.Path != "/index.html" {
		// A person who mistyped an address gets the sheet; a script that asked
		// the API for something that is not there gets the plain 404.
		if strings.HasPrefix(r.URL.Path, "/api/") {
			http.NotFound(w, r)
			return
		}
		writeHTML(w, http.StatusNotFound, withDir(renderMissing(d.view(), T("page.404"), T("page.404"), T("page.404.d"), ""), r))
		return
	}
	writeHTML(w, http.StatusOK, withDir(renderHTML(d.view()), r))
}

// withDir applies ?dir=rtl|ltr to a rendered document, for testing mirroring
// (the response cache is keyed by URL, so this must not read headers).
func withDir(doc string, r *http.Request) string {
	if dir := r.URL.Query().Get("dir"); dir == "rtl" || dir == "ltr" {
		return strings.Replace(doc, `<html lang="en" data-status=`, `<html lang="en" dir="`+dir+`" data-status=`, 1)
	}
	return doc
}

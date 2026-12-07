package status

import (
	"fmt"
	"math"
	"net/http"
	"sort"
	"strings"
	"time"
)

// The archive: `/history`. Every incident and maintenance window, filed by
// month, under one drawing: the record rail, a year of marks on one axis, a tick
// per record whose height is the log of how long it lasted and whose symbol is
// its impact. The page is not live (its issue line says so).

// railMark is one record on the rail.
type railMark struct {
	id    string
	at    int64
	lasts time.Duration
	// impact is "none", "minor", "major" or "critical" for an incident; "" for maintenance.
	impact string
	maint  bool
	label  string
}

const (
	railW     = 1152
	railAxis  = 106
	railH     = 168
	railTopY  = 6
	railSymSz = 20
)

// railWindow is the rail's span: twelve calendar months ending with this one,
// or further back when a record is older, so every record has its tick.
func railWindow(marks []railMark, now time.Time) (from, to time.Time) {
	now = now.UTC()
	from = time.Date(now.Year(), now.Month()-11, 1, 0, 0, 0, 0, time.UTC)
	for _, m := range marks {
		if t := time.UnixMilli(m.at).UTC(); t.Before(from) {
			from = time.Date(t.Year(), t.Month(), 1, 0, 0, 0, 0, time.UTC)
		}
	}
	to = time.Date(now.Year(), now.Month()+1, 1, 0, 0, 0, 0, time.UTC)
	return from, to
}

// renderRecordRail draws the rail as one SVG. Time runs left to right whatever
// the page direction, like the numerals on any axis; the region is a keyboard
// focusable scroller below 900px, where it keeps its natural width.
func renderRecordRail(marks []railMark, now time.Time) string {
	from, to := railWindow(marks, now)
	span := float64(to.Sub(from))
	// Wider than twelve months only when a record needs it.
	months := (to.Year()-from.Year())*12 + int(to.Month()) - int(from.Month())
	w := railW * months / 12
	x := func(ms int64) float64 {
		return float64(time.UnixMilli(ms).UTC().Sub(from)) / span * float64(w)
	}
	var sb strings.Builder
	fmt.Fprintf(&sb, `<div class="rail-scroll" dir="ltr" role="region" aria-label="%s" tabindex="0"><svg class="rl" viewBox="0 0 %d %d" width="%d" height="%d" role="group" aria-label="%s">`,
		esc(T("rail.region")), w, railH, w, railH, esc(T("rail.label")))
	// Axis and month ticks.
	fmt.Fprintf(&sb, `<line class="rl__ax" x1="0" y1="%d" x2="%d" y2="%d"/>`, railAxis, w, railAxis)
	for m := from; m.Before(to); m = m.AddDate(0, 1, 0) {
		mx := x(m.UnixMilli())
		fmt.Fprintf(&sb, `<line class="rl__mo" x1="%.1f" y1="%d" x2="%.1f" y2="%d"/>`, mx, railAxis-5, mx, railAxis+5)
		lab := m.Format("Jan")
		if m.Month() == time.January || m.Equal(from) {
			lab += " " + m.Format("2006")
		}
		fmt.Fprintf(&sb, `<text x="%.1f" y="%d">%s</text>`, mx+5, railAxis+17, lab)
	}
	nx := x(now.UnixMilli())
	fmt.Fprintf(&sb, `<line class="rl__now" x1="%.1f" y1="14" x2="%.1f" y2="%d"/><text class="rl__nl" x="%.1f" y="10" text-anchor="end">%s</text>`,
		nx, nx, railAxis+5, nx-4, esc(T("rail.now")))
	for _, m := range marks {
		cx := math.Round(x(m.at)*10) / 10
		if m.maint {
			sym := "maintenance"
			top := railAxis + 30
			fmt.Fprintf(&sb, `<a class="rl__a" href="#%s" aria-label="%s"><title>%s</title><rect class="rl__hit" x="%.1f" y="%d" width="44" height="56"/><line class="rl__t" x1="%.1f" y1="%d" x2="%.1f" y2="%d"/><use href="#s-%s" x="%.1f" y="%d" width="%d" height="%d"/></a>`,
				esc(m.id), esc(m.label), esc(m.label), cx-22, railAxis, cx, railAxis, cx, top, sym, cx-railSymSz/2, top, railSymSz, railSymSz)
			continue
		}
		mins := m.lasts.Minutes()
		h := math.Min(18+26*math.Log10(1+mins), 74)
		top := float64(railAxis) - h
		sym := "up"
		switch m.impact {
		case ImpactMinor:
			sym = "minor"
		case ImpactMajor:
			sym = "major"
		case ImpactCritical:
			sym = "critical"
		}
		fmt.Fprintf(&sb, `<a class="rl__a" href="#%s" aria-label="%s"><title>%s</title><rect class="rl__hit" x="%.1f" y="%.1f" width="44" height="%.1f"/><line class="rl__t" x1="%.1f" y1="%d" x2="%.1f" y2="%.1f"/><use href="#s-%s" x="%.1f" y="%.1f" width="%d" height="%d"/></a>`,
			esc(m.id), esc(m.label), esc(m.label), cx-22, top-railSymSz-4, h+railSymSz+4, cx, railAxis, cx, top, sym, cx-railSymSz/2, top-railSymSz, railSymSz, railSymSz)
	}
	sb.WriteString(`</svg></div>`)
	return sb.String()
}

// maintRow is one maintenance window as a dated paragraph.
func maintRow(m Maintenance, now time.Time) string {
	st := m.State(now)
	nowMs := now.UnixMilli()
	countdown := ""
	switch st {
	case MaintScheduled:
		countdown = fmt.Sprintf(` · <span data-countdown="%d" data-prefix="starts in">starts in %s</span>`, m.StartsAt, dur(time.Duration(m.StartsAt-nowMs)*time.Millisecond))
	case MaintInProgress:
		countdown = fmt.Sprintf(` · <span data-countdown="%d" data-prefix="ends in">ends in %s</span>`, m.EndsAt, dur(time.Duration(m.EndsAt-nowMs)*time.Millisecond))
	}
	desc := ""
	if m.Description != "" {
		desc = `<p class="log__body" dir="auto">` + esc(m.Description) + `</p>`
	}
	return fmt.Sprintf(`<li class="log" id="e-%s" data-status="maintenance"><p class="log__when">%s</p><p><span class="log__imp">%s%s</span> <span class="log__title" dir="auto">%s</span></p><p class="log__meta">%s to %s (%s)%s · %s</p>%s</li>`,
		esc(m.ID), timeTag(m.StartsAt, layoutDateTime), stateSym(StatusMaintenance), esc(titleCase(strings.ReplaceAll(st, "_", " "))), esc(m.Title),
		timeTag(m.StartsAt, layoutDateTime), timeTag(m.EndsAt, layoutDateTime), dur(time.Duration(m.EndsAt-m.StartsAt)*time.Millisecond), countdown, esc(maintComponents(m)), desc)
}

func plural(n int, one, many string) string {
	if n == 1 {
		return fmt.Sprintf("%d %s", n, one)
	}
	return fmt.Sprintf("%d %s", n, many)
}

// worstOf is the worst service state any incident recorded for a service.
func worstOf(incidents []Incident, name string) Status {
	rank := map[Status]int{StatusUp: 0, StatusMaintenance: 1, StatusDegraded: 2, StatusDown: 3}
	worst := StatusUp
	for _, inc := range incidents {
		if !containsStr(inc.Components, name) {
			continue
		}
		w := inc.Worst
		if w == "" {
			// A declared incident carries an impact, not a probe state.
			switch inc.Impact {
			case ImpactMajor, ImpactCritical:
				w = StatusDown
			case ImpactMinor:
				w = StatusDegraded
			}
		}
		if rank[w] > rank[worst] {
			worst = w
		}
	}
	return worst
}

func (d *dashboard) handleHistoryPage(w http.ResponseWriter, r *http.Request) {
	v := d.view()
	component := r.URL.Query().Get("component")
	notice := ""
	var svc *ServiceView
	if component != "" {
		if svc = v.Service(component); svc == nil || svc.Slug != component {
			notice = T("hist.badfilter", component)
			component, svc = "", nil
		}
	}
	incidents := d.svc.store.Incidents()
	maint := d.svc.store.Maintenances()

	type entry struct {
		at   int64
		html string
	}
	type month struct {
		entries           []entry
		incidents, maints int
		down              time.Duration
	}
	months := map[string]*month{}
	at := func(ms int64) *month {
		k := time.UnixMilli(ms).UTC().Format("2006-01")
		if months[k] == nil {
			months[k] = &month{}
		}
		return months[k]
	}
	var marks []railMark
	shown := 0
	for _, inc := range incidents {
		if svc != nil && !containsStr(inc.Components, svc.Name) {
			continue
		}
		shown++
		mo := at(inc.StartedAt)
		mo.incidents++
		if inc.Impact == ImpactMajor || inc.Impact == ImpactCritical || inc.Worst == StatusDown {
			mo.down += inc.Duration(v.GeneratedAt)
		}
		mo.entries = append(mo.entries, entry{inc.StartedAt, renderLogRow(inc, v.GeneratedAt)})
		marks = append(marks, railMark{id: "e-" + inc.ID, at: inc.StartedAt, lasts: inc.Duration(v.GeneratedAt), impact: inc.Impact,
			label: fmt.Sprintf("%s, %s, %s, %s", time.UnixMilli(inc.StartedAt).UTC().Format("2 Jan"), dur(inc.Duration(v.GeneratedAt)), impactWord(inc.Impact), inc.Title)})
	}
	for _, m := range maint {
		if svc != nil && len(m.Components) > 0 && !containsStr(m.Components, svc.Name) {
			continue
		}
		shown++
		mo := at(m.StartsAt)
		mo.maints++
		mo.entries = append(mo.entries, entry{m.StartsAt, maintRow(m, v.GeneratedAt)})
		marks = append(marks, railMark{id: "e-" + m.ID, at: m.StartsAt, maint: true, lasts: time.Duration(m.EndsAt-m.StartsAt) * time.Millisecond,
			label: fmt.Sprintf("%s, maintenance, %s, %s", time.UnixMilli(m.StartsAt).UTC().Format("2 Jan"), dur(time.Duration(m.EndsAt-m.StartsAt)*time.Millisecond), m.Title)})
	}
	keys := make([]string, 0, len(months))
	for k := range months {
		keys = append(keys, k)
	}
	sort.Sort(sort.Reverse(sort.StringSlice(keys)))

	var sb strings.Builder
	sb.WriteString(`<header class="hx__head"><p class="kicker">` + esc(T("hist.kicker")) + `</p><h1 class="pg__h1">` + esc(T("hist.h1")) + `</h1>`)
	fmt.Fprintf(&sb, `<p class="pg__lede">%s · <a href="/feed.rss">RSS</a> · <a href="/feed.atom">Atom</a> · <a href="/api/incidents">JSON</a></p>`, esc(T("hist.count", len(incidents))))
	if notice != "" {
		sb.WriteString(`<p class="pg__notice" role="status" dir="auto">` + esc(notice) + `</p>`)
	}
	sb.WriteString(`</header>`)
	sb.WriteString(renderRecordRail(marks, v.GeneratedAt))

	// The services as a run-in index: each with the worst state it was ever in.
	sb.WriteString(`<nav class="filters" aria-label="` + esc(T("hist.filter")) + `"><a href="/history"`)
	if svc == nil {
		sb.WriteString(` aria-current="page"`)
	}
	sb.WriteString(`>` + esc(T("hist.all")) + `</a>`)
	for _, s := range v.Services {
		cur := ""
		if svc != nil && s.Slug == svc.Slug {
			cur = ` aria-current="page"`
		}
		wst := worstOf(incidents, s.Name)
		fmt.Fprintf(&sb, `<a href="/history?component=%s"%s data-status="%s">%s<span dir="auto">%s</span><span class="sr-only">, worst state %s</span></a>`,
			esc(s.Slug), cur, wst, stateSym(wst), esc(s.Name), esc(strings.ToLower(stateWord(wst))))
	}
	sb.WriteString(`</nav>`)

	switch {
	case shown == 0 && svc != nil:
		sb.WriteString(`<div class="blank">` + sym("unknown") + `<p>` + esc(T("hist.nonefor", svc.Name)) + `</p></div>`)
	case shown == 0:
		sb.WriteString(`<div class="blank">` + sym("unknown") + `<p>` + esc(T("hist.none")) + `</p></div>`)
	}
	for _, k := range keys {
		t, _ := time.Parse("2006-01", k)
		mo := months[k]
		sort.SliceStable(mo.entries, func(i, j int) bool { return mo.entries[i].at > mo.entries[j].at })
		var sum []string
		if mo.incidents > 0 {
			sum = append(sum, plural(mo.incidents, "incident", "incidents"))
		}
		if mo.maints > 0 {
			sum = append(sum, plural(mo.maints, "maintenance window", "maintenance windows"))
		}
		if mo.down > 0 {
			sum = append(sum, dur(mo.down)+" total down")
		}
		fmt.Fprintf(&sb, `<section class="mo" aria-labelledby="mo-%s"><h2 class="mo__h" id="mo-%s"><span class="mo__n" aria-hidden="true">%s</span><span class="mo__t">%s</span></h2><div class="mo__b"><p class="mo__sum">%s</p><ol class="incidents">`,
			k, k, t.Format("01"), t.Format("January 2006"), esc(strings.Join(sum, ", ")))
		for _, e := range mo.entries {
			sb.WriteString(e.html)
		}
		sb.WriteString(`</ol></div></section>`)
	}
	writeHTML(w, http.StatusOK, withDir(renderPage(v, T("hist.title"), T("hist.desc"), "history", v.Display, "", sb.String()), r))
}

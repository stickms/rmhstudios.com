package status

import (
	"fmt"
	"net/http"
	"strings"
	"time"
)

// One incident: `/incidents/{id}`. A warning, as a forecast office would issue
// and re-issue it: a header of labelled fields, the duration ruler, then the
// message as numbered re-issues, newest first. The page's own colour is the
// impact: a thin rule across the top whose thickness (2, 4, 6 or 8px) as well
// as its colour says how bad it was.

// incStateSym is the symbol for an incident's lifecycle state: dashed while it
// is being looked at, half once it is understood, a quarter while it is watched,
// a clear ring once it is over.
func incStateSym(state string) string {
	switch state {
	case StateIdentified:
		return sym("degraded")
	case StateMonitoring:
		return sym("minor")
	case StateResolved:
		return sym("up")
	}
	return sym("unknown")
}

// shortID is the first eight characters of an ID: enough to quote, short enough to set.
func shortID(id string) string {
	if len(id) > 8 {
		return id[:8]
	}
	return id
}

// bigDur sets a duration as figures with small units: 4 h 12 m.
func bigDur(d time.Duration) string {
	if d < 0 {
		d = 0
	}
	fig := func(n int, unit string) string {
		return fmt.Sprintf(`<span class="dur__n">%d</span><small>%s</small>`, n, unit)
	}
	switch {
	case d < time.Minute:
		return fig(int(d.Seconds()), "s")
	case d < time.Hour:
		return fig(int(d.Minutes()), "min")
	case d < 24*time.Hour:
		return fig(int(d.Hours()), "h") + fig(int(d.Minutes())%60, "m")
	}
	return fig(int(d.Hours())/24, "d") + fig(int(d.Hours())%24, "h")
}

// rulerTick is one labelled instant on the duration ruler.
type rulerTick struct {
	pct   float64
	label string
	kind  string // start | update | end | now
}

// renderRuler draws the duration ruler: a bar from the start to the end (or to
// now, with a hatched run-out beyond it for an incident still open), and a tick
// per update labelled with its time. Labels take the row above the bar or the
// row below it, whichever is free, and a label that would touch another is
// left off (the tick stays, and the updates list has the time). Positioned in
// percentages with logical insets, so it runs in the reading direction.
func renderRuler(inc Incident, now time.Time) string {
	start := inc.StartedAt
	end := inc.ResolvedAt
	open := !inc.Resolved()
	if open || end == 0 {
		end = now.UnixMilli()
	}
	if end <= start {
		end = start + 60000
	}
	length := float64(end - start)
	total := length
	runout := 0.0
	if open {
		runout = length * 0.16
		if min := float64(10 * 60 * 1000); runout < min {
			runout = min
		}
		total += runout
	}
	pct := func(ms int64) float64 {
		p := float64(ms-start) / total * 100
		if p < 0 {
			return 0
		}
		if p > 100 {
			return 100
		}
		return p
	}
	sameDay := time.UnixMilli(start).UTC().YearDay() == time.UnixMilli(end).UTC().YearDay() && length < 24*3600*1000
	lab := func(ms int64) string {
		t := time.UnixMilli(ms).UTC()
		if sameDay {
			return t.Format("15:04")
		}
		return t.Format("2 Jan 15:04")
	}
	ticks := []rulerTick{{0, lab(start), "start"}}
	for _, u := range inc.Updates {
		if u.At > start && u.At < end {
			ticks = append(ticks, rulerTick{pct(u.At), lab(u.At), "update"})
		}
	}
	if open {
		ticks = append(ticks, rulerTick{pct(end), T("ruler.now"), "now"})
	} else {
		ticks = append(ticks, rulerTick{100, lab(end), "end"})
	}
	const gap = 15.0
	lastAbove, lastBelow := -100.0, -100.0
	var sb strings.Builder
	aria := fmt.Sprintf("%s: started %s", T("ruler.label"), lab(start)+" UTC")
	if open {
		aria += ", still open"
	} else {
		aria += fmt.Sprintf(", resolved %s UTC", lab(end))
	}
	aria += fmt.Sprintf(", %s", plural(len(inc.Updates), "update", "updates"))
	fmt.Fprintf(&sb, `<div class="rl2" data-impact="%s" role="img" aria-label="%s"><div class="rl2__bar"><span class="rl2__span" style="inline-size:%.2f%%"></span>`, esc(inc.Impact), esc(aria), length/total*100)
	if open {
		fmt.Fprintf(&sb, `<span class="rl2__run" style="inline-size:%.2f%%"></span>`, runout/total*100)
	}
	sb.WriteString(`</div><ol class="rl2__ticks" aria-hidden="true">`)
	for _, t := range ticks {
		row, shown := "a", true
		switch {
		case t.pct-lastAbove >= gap:
			lastAbove = t.pct
		case t.pct-lastBelow >= gap:
			row, lastBelow = "b", t.pct
		default:
			shown = false
		}
		edge := ""
		switch {
		case t.pct < 6:
			edge = " rl2__l--s"
		case t.pct > 94 && t.kind != "now":
			edge = " rl2__l--e"
		}
		fmt.Fprintf(&sb, `<li class="rl2__t" data-k="%s" style="inset-inline-start:%.2f%%">`, t.kind, t.pct)
		if shown {
			fmt.Fprintf(&sb, `<span class="rl2__l rl2__l--%s%s">%s</span>`, row, edge, esc(t.label))
		}
		sb.WriteString(`</li>`)
	}
	sb.WriteString(`</ol>`)
	if open {
		fmt.Fprintf(&sb, `<p class="rl2__run-l">%s</p>`, esc(T("ruler.ongoing")))
	}
	sb.WriteString(`</div>`)
	if inc.FailedChecks > 0 {
		fmt.Fprintf(&sb, `<p class="rl2__cap">%s</p>`, esc(plural(inc.FailedChecks, "failed check", "failed checks")+" over "+dur(inc.Duration(now))))
	}
	return sb.String()
}

// renderMissing is the shell's page for a thing that is not there: the same
// chrome, a dashed ring, one sentence, the ways out. Status 404.
// renderMissing is the one not-found surface (page, service, incident): the
// same ground, symbol and link row; only the sentence and the list differ.
func renderMissing(v *View, title, h1, lede string, extra string) string {
	var sb strings.Builder
	sb.WriteString(`<div class="errpage">` + sym("unknown") + `<h1>` + esc(h1) + `</h1><p class="lede" dir="auto">` + esc(lede) + `</p>` + extra +
		`<p class="more"><a href="/">` + esc(T("link.current")) + `</a> · <a href="/history">` + esc(T("link.history")) + `</a> · <a href="/report">` + esc(T("link.report")) + `</a></p></div>`)
	return renderPage(v, title, lede, "error", v.Display, "", sb.String())
}

func (d *dashboard) handleIncidentPage(w http.ResponseWriter, r *http.Request) {
	v := d.view()
	inc, ok := d.svc.store.Incident(r.PathValue("id"))
	if !ok {
		writeHTML(w, http.StatusNotFound, withDir(renderMissing(v, T("inc.missing.title"), T("inc.missing"), T("inc.missing.d"), ""), r))
		return
	}
	writeHTML(w, http.StatusOK, withDir(renderIncident(v, inc), r))
}

func renderIncident(v *View, inc Incident) string {
	now := v.GeneratedAt
	state := "open"
	if inc.Resolved() {
		state = "resolved"
	}
	kind := map[string]string{"auto": T("inc.auto"), "manual": T("inc.manual")}[inc.Kind]
	var sb strings.Builder
	titleCls := "pg__h1"
	if len([]rune(inc.Title)) > 38 {
		titleCls += " pg__h1--long"
	}
	fmt.Fprintf(&sb, `<article class="inc" data-impact="%s" data-state="%s"><header class="inc__head"><p class="kicker">%s · %s · %s</p><h1 class="%s" dir="auto">%s</h1>`,
		esc(inc.Impact), state, esc(T("inc.kicker")), esc(shortID(inc.ID)), esc(kind), titleCls, esc(inc.Title))
	fmt.Fprintf(&sb, `<p class="pg__lede" dir="auto">%s · started %s`, esc(titleCase(inc.State)), timeTag(inc.StartedAt, layoutDateTime))
	if inc.Resolved() {
		fmt.Fprintf(&sb, ` · resolved %s · lasted %s`, timeTag(inc.ResolvedAt, layoutDateTime), dur(inc.Duration(now)))
	} else {
		fmt.Fprintf(&sb, ` · ongoing for %s`, dur(inc.Duration(now)))
	}
	sb.WriteString(`</p></header>`)

	// The fields, in the order a forecast office files them.
	sb.WriteString(`<dl class="fields">`)
	field := func(k, val string) { fmt.Fprintf(&sb, `<div><dt>%s</dt><dd>%s</dd></div>`, esc(k), val) }
	comps := "—"
	if len(inc.Components) > 0 {
		var links []string
		for _, c := range inc.Components {
			slug := Slugify(c)
			links = append(links, fmt.Sprintf(`<a href="/services/%s" dir="auto">%s</a>`, esc(slug), esc(c)))
		}
		comps = strings.Join(links, ", ")
	}
	field("Affected", comps)
	field("Impact", impactSym(inc.Impact)+esc(impactWord(inc.Impact)))
	field("Status", incStateSym(inc.State)+esc(titleCase(inc.State)))
	if inc.FailedChecks > 0 {
		field("Failed checks", fmt.Sprintf("%d", inc.FailedChecks))
	}
	if inc.Worst != "" {
		field("Worst state", stateSym(inc.Worst)+esc(stateWord(inc.Worst)))
	}
	if inc.Category != "" {
		field("Cause", esc(CategoryLabel(inc.Category)))
	}
	field("Last updated", timeTag(inc.UpdatedAt, layoutDateTime))
	sb.WriteString(`</dl>`)

	// The duration and its ruler.
	fmt.Fprintf(&sb, `<section class="inc__time" aria-label="%s"><p class="dur" aria-label="%s">%s</p>%s</section>`,
		esc(T("inc.duration")), esc(dur(inc.Duration(now))), bigDur(inc.Duration(now)), renderRuler(inc, now))

	// Re-issues, newest first.
	sb.WriteString(`<section class="upd" aria-labelledby="upd-h"><h2 id="upd-h">` + esc(T("inc.updates")) + `</h2>`)
	if len(inc.Updates) == 0 {
		sb.WriteString(`<p class="empty">` + esc(T("inc.noupdates")) + `</p>`)
	} else {
		sb.WriteString(`<ol class="timeline">`)
		for i := len(inc.Updates) - 1; i >= 0; i-- {
			u := inc.Updates[i]
			fmt.Fprintf(&sb, `<li class="ti" data-state="%s"><p class="ti__h"><span class="ti__w">%s%s</span><span class="ti__t">Reissued %s</span></p><p class="ti__b" dir="auto">%s</p></li>`,
				esc(u.State), incStateSym(u.State), esc(titleCase(u.State)), timeTag(u.At, layoutClock), esc(u.Body))
		}
		sb.WriteString(`</ol>`)
	}
	sb.WriteString(`</section>`)
	if inc.Postmortem != "" {
		fmt.Fprintf(&sb, `<section class="rep" aria-labelledby="rep-h"><h2 id="rep-h">%s</h2><div class="rep__b" dir="auto">%s</div></section>`, esc(T("inc.report")), esc(inc.Postmortem))
	}
	fmt.Fprintf(&sb, `<p class="links"><a href="/api/incidents/%s">JSON</a><button type="button" class="linkish" data-js data-copy-url>%s</button><a href="/history">%s</a></p></article>`,
		esc(inc.ID), esc(T("link.copy")), esc(T("link.history")))

	pre := fmt.Sprintf(`<div class="ib" data-impact="%s" aria-hidden="true"></div>`, esc(inc.Impact))
	return renderPage(v, inc.Title, "One incident on the RMH Studios status page, with every update.", "incident", v.Display, pre, sb.String())
}

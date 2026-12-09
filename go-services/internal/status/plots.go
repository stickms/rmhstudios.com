package status

import (
	"fmt"
	"math"
	"sort"
	"strings"
	"time"
)

// Information graphics, drawn as inline SVG or CSS on the server. Nothing here
// needs a script; every figure has its numbers in a table or a label beside it.

// renderLatencyPlot draws the 48-hour pressure trace: hourly mean (solid) and
// p95 (dotted) latency, a hairline grid with the axis in ms, the latency budget
// as a dashed line labelled with its value, and failed hours as 6px ticks on
// the baseline. It is emitted twice, a wide plot (800 x 260) and a narrow one
// (342 x 200 with the axis labels inside the plot), and CSS shows one.
func renderLatencyPlot(hourly []Bucket, step time.Duration, now time.Time, slots int, budgetMs int64) string {
	stepMs := step.Milliseconds()
	if stepMs <= 0 {
		return ""
	}
	by := map[int64]Bucket{}
	for _, b := range hourly {
		k := floorTo(b.T, stepMs)
		cur := by[k]
		cur.T = k
		cur.merge(b)
		by[k] = cur
	}
	current := floorTo(now.UnixMilli(), stepMs)
	type pt struct {
		avg, p95 float64
		failed   bool
	}
	pts := make([]*pt, slots)
	maxV := 1.0
	any := false
	for i := 0; i < slots; i++ {
		t := current - int64(slots-1-i)*stepMs
		b, ok := by[t]
		if !ok {
			continue
		}
		p := &pt{failed: b.Down+b.Degraded > 0}
		if b.LatN > 0 {
			p.avg, p.p95 = float64(b.LatSum)/float64(b.LatN), histQuantile(b, 0.95)
			maxV = math.Max(maxV, math.Max(p.avg, p.p95))
			any = true
		}
		pts[i] = p
	}
	if !any {
		return `<p class="dim">Not enough latency history for a plot yet.</p>`
	}
	if budgetMs > 0 && float64(budgetMs) < maxV*1.6 {
		maxV = math.Max(maxV, float64(budgetMs))
	}
	maxV = niceCeil(maxV * 1.1)

	draw := func(cls string, w, h, padL, padB, padT float64, inside bool, xEvery int) string {
		plotW, plotH := w-padL-6, h-padB-padT
		x := func(i int) float64 { return padL + float64(i)/float64(slots-1)*plotW }
		y := func(v float64) float64 { return padT + plotH - v/maxV*plotH }
		var sb strings.Builder
		fmt.Fprintf(&sb, `<svg class="plot %s" viewBox="0 0 %.0f %.0f" role="img" aria-label="Hourly mean and p95 latency over the last %d hours, with the latency budget and failed hours marked. The same figures are in the tables.">`, cls, w, h, slots)
		// The plot frame: the grid is drawn inside it and nowhere else.
		fmt.Fprintf(&sb, `<rect class="pl-area" x="%.1f" y="%.1f" width="%.1f" height="%.1f"/>`, padL, padT, plotW, plotH)
		for i := 0; i < slots; i++ {
			fmt.Fprintf(&sb, `<line class="pl-minor" x1="%.1f" x2="%.1f" y1="%.1f" y2="%.1f"/>`, x(i), x(i), padT, padT+plotH)
		}
		for _, f := range []float64{0, 0.25, 0.5, 0.75, 1} {
			v := maxV * f
			fmt.Fprintf(&sb, `<line class="pl-grid" x1="%.1f" x2="%.1f" y1="%.1f" y2="%.1f"/>`, padL, w-6, y(v), y(v))
			if inside {
				if f > 0 {
					fmt.Fprintf(&sb, `<text x="%.1f" y="%.1f">%s</text>`, padL+3, y(v)-3, shortMs(v))
				}
			} else {
				fmt.Fprintf(&sb, `<text x="%.1f" y="%.1f" text-anchor="end">%s</text>`, padL-6, y(v)+4, shortMs(v))
			}
		}
		for i := 0; i < slots; i++ {
			t := time.UnixMilli(current - int64(slots-1-i)*stepMs).UTC()
			if t.Hour()%xEvery != 0 {
				continue
			}
			// A label at either end of the axis is anchored inside the frame.
			anchor := "middle"
			if x(i) > w-26 {
				anchor = "end"
			} else if x(i) < padL+16 {
				anchor = "start"
			}
			fmt.Fprintf(&sb, `<line class="pl-grid" x1="%.1f" x2="%.1f" y1="%.1f" y2="%.1f"/><text x="%.1f" y="%.1f" text-anchor="%s">%02d:00</text>`,
				x(i), x(i), padT, padT+plotH+4, x(i), h-4, anchor, t.Hour())
		}
		if budgetMs > 0 && float64(budgetMs) <= maxV {
			fmt.Fprintf(&sb, `<line class="pl-budget" x1="%.1f" x2="%.1f" y1="%.1f" y2="%.1f"/><text class="pl-blabel" x="%.1f" y="%.1f" text-anchor="end">budget %d ms</text>`,
				padL, w-6, y(float64(budgetMs)), y(float64(budgetMs)), w-8, y(float64(budgetMs))-5, budgetMs)
		}
		line := func(get func(*pt) float64, class string) {
			var cur strings.Builder
			flush := func() {
				if cur.Len() > 0 {
					fmt.Fprintf(&sb, `<polyline class="%s" points="%s"/>`, class, strings.TrimSpace(cur.String()))
					cur.Reset()
				}
			}
			for i, p := range pts {
				if p == nil || p.avg == 0 {
					flush()
					continue
				}
				fmt.Fprintf(&cur, "%.1f,%.1f ", x(i), y(get(p)))
			}
			flush()
		}
		line(func(p *pt) float64 { return p.p95 }, "pl-p95")
		line(func(p *pt) float64 { return p.avg }, "pl-avg")
		for i, p := range pts {
			if p != nil && p.failed {
				fmt.Fprintf(&sb, `<line class="pl-fail" x1="%.1f" x2="%.1f" y1="%.1f" y2="%.1f"/>`, x(i), x(i), padT+plotH-6, padT+plotH)
			}
		}
		sb.WriteString(`</svg>`)
		return sb.String()
	}
	return `<figure class="plotwrap">` + draw("plot--wide", 800, 260, 52, 22, 10, false, 6) + draw("plot--narrow", 342, 200, 6, 20, 8, true, 12) +
		`<figcaption class="plotkey"><span><svg viewBox="0 0 26 8" aria-hidden="true"><line x1="0" x2="26" y1="4" y2="4" class="pl-avg"/></svg>mean</span><span><svg viewBox="0 0 26 8" aria-hidden="true"><line x1="0" x2="26" y1="4" y2="4" class="pl-p95"/></svg>p95, estimated</span><span><svg viewBox="0 0 26 8" aria-hidden="true"><line x1="0" x2="26" y1="4" y2="4" class="pl-budget"/></svg>latency budget</span><span><svg viewBox="0 0 8 8" aria-hidden="true"><line x1="4" x2="4" y1="0" y2="8" class="pl-fail"/></svg>hour with failed checks</span></figcaption></figure>`
}

// renderCalendar draws the platform's 90-day record: one column per UTC day in
// the barograph's own alphabet (height and pattern carry the state), Monday
// first, a week to a column.
func renderCalendar(v *View) string {
	days := v.KPIs.Daily
	if len(days) == 0 {
		return ""
	}
	var sb strings.Builder
	fmt.Fprintf(&sb, `<p class="sec__note">Every service, every check, one column per UTC day for the last %d days.</p><ol class="cal__grid" role="img" aria-label="Platform record for the last %d days. Each column is a day; height falls with availability.">`, len(days), len(days))
	first := time.UnixMilli(days[0].T).UTC()
	pad := (int(first.Weekday()) + 6) % 7
	for i := 0; i < pad; i++ {
		sb.WriteString(`<li class="cal__day" aria-hidden="true"></li>`)
	}
	for _, d := range days {
		b := Bucket{Up: d.Checks - d.Failed, Down: d.Down, Degraded: d.Failed - d.Down}
		sev := BarSeverity(b)
		inc := ""
		if d.Incidents > 0 {
			inc = ` data-inc="1"`
		}
		title := ""
		if sev != "up" {
			tip := time.UnixMilli(d.T).UTC().Format("Mon 2 Jan 2006")
			if d.Checks > 0 {
				tip += fmt.Sprintf(" — %s up · %d of %d checks failed", fmtPct(d.UptimePct), d.Failed, d.Checks)
			} else {
				tip += " — no data"
			}
			if d.Incidents > 0 {
				tip += fmt.Sprintf(" · %d incident(s)", d.Incidents)
			}
			title = ` title="` + esc(tip) + `"`
		}
		fmt.Fprintf(&sb, `<li class="cal__day"%s><i class="bar" data-b="%s"%s></i></li>`, inc, sev, title)
	}
	sb.WriteString(`</ol><ul class="legend"><li><i class="keybar" data-k="up"></i>Normal</li><li><i class="keybar" data-k="blip"></i>Brief blip, under 2% failed</li><li><i class="keybar" data-k="degraded"></i>Partial</li><li><i class="keybar" data-k="down"></i>Major, 10% or more down</li><li><i class="keybar" data-k="empty"></i>No data</li></ul>`)
	return sb.String()
}

// renderHeatmap draws every service's hourly mean latency over the last 24
// hours as a table of pips: 1 to 4 ticks stacked in each cell, shaded against
// that service's own budget, so it reads without colour.
func renderHeatmap(v *View) string {
	const slots = 24
	stepMs := v.BucketDur.Milliseconds()
	if stepMs <= 0 || len(v.Services) == 0 {
		return ""
	}
	current := floorTo(v.GeneratedAt.UnixMilli(), stepMs)
	var sb strings.Builder
	sb.WriteString(`<p class="sec__note">Hourly mean response time, one to four pips against each service's own latency budget: one pip under 30%, four pips at or over the budget. Hours in UTC.</p><div class="scroll" tabindex="0" role="region" aria-label="Latency by service and hour, scrolls sideways"><table class="hm__table"><thead><tr><th scope="col"><span class="sr-only">Service</span></th>`)
	for i := slots - 1; i >= 0; i-- {
		t := time.UnixMilli(current - int64(i)*stepMs).UTC()
		label := fmt.Sprintf(`<span class="sr-only">%02d:00</span>`, t.Hour())
		if i%6 == 0 {
			label = fmt.Sprintf("%02d", t.Hour())
		}
		fmt.Fprintf(&sb, `<th scope="col">%s</th>`, label)
	}
	sb.WriteString(`</tr></thead><tbody>`)
	for _, s := range v.Services {
		by := map[int64]Bucket{}
		for _, b := range s.Hourly {
			k := floorTo(b.T, stepMs)
			cur := by[k]
			cur.merge(b)
			by[k] = cur
		}
		ref := float64(s.BudgetMs)
		if ref <= 0 {
			ref = float64(s.ApdexTMs * 4)
		}
		fmt.Fprintf(&sb, `<tr><th scope="row"><a href="/services/%s" dir="auto">%s</a></th>`, esc(s.Slug), esc(s.Name))
		for i := slots - 1; i >= 0; i-- {
			t := current - int64(i)*stepMs
			b, ok := by[t]
			if !ok || b.LatN == 0 {
				sb.WriteString(`<td data-l="none"><span class="sr-only">no data</span></td>`)
				continue
			}
			avg := float64(b.LatSum) / float64(b.LatN)
			lvl := 0
			switch r := avg / ref; {
			case r >= 1:
				lvl = 4
			case r >= 0.6:
				lvl = 3
			case r >= 0.3:
				lvl = 2
			case r >= 0.1:
				lvl = 1
			}
			fmt.Fprintf(&sb, `<td data-l="%d" title="%s, %s"><span class="sr-only">%d of 4</span></td>`, lvl, time.UnixMilli(t).UTC().Format("15:04 UTC"), fmtMs(&avg), lvl)
		}
		sb.WriteString(`</tr>`)
	}
	sb.WriteString(`</tbody></table></div>`)
	return sb.String()
}

// renderLeaderboard ranks services by their last hour's mean latency: two
// stacked 6px bars per row, the mean solid and the p95 outlined.
func renderLeaderboard(v *View) string {
	type row struct {
		name, slug string
		avg, p95   float64
	}
	var rows []row
	top := 1.0
	for _, s := range v.Services {
		if s.Latency1h.Avg == nil {
			continue
		}
		r := row{name: s.Name, slug: s.Slug, avg: *s.Latency1h.Avg}
		if s.Latency1h.P95 != nil {
			r.p95 = *s.Latency1h.P95
		}
		rows = append(rows, r)
		top = math.Max(top, math.Max(r.avg, r.p95))
	}
	if len(rows) == 0 {
		return ""
	}
	sort.SliceStable(rows, func(i, j int) bool { return rows[i].avg < rows[j].avg })
	var sb strings.Builder
	sb.WriteString(`<h3 class="sec__h" style="font-size:1.353rem;margin-block-start:2rem">Response time, last hour</h3><p class="sec__note">Mean as a solid bar, p95 as an outlined one, fastest first.</p><ol class="lb">`)
	for i, r := range rows {
		fmt.Fprintf(&sb, `<li><span class="lb__rank">%d</span><a class="lb__name" href="/services/%s" dir="auto">%s</a><span class="lb__track" aria-hidden="true"><span class="lb__avg" style="inline-size:%.1f%%"></span><span class="lb__p95" style="inline-size:%.1f%%"></span></span><span class="lb__v">%s <span class="dim">p95 %s</span></span></li>`,
			i+1, esc(r.slug), esc(r.name), r.avg/top*100, r.p95/top*100, fmtMs(&r.avg), fmtMs(&r.p95))
	}
	sb.WriteString(`</ol>`)
	return sb.String()
}

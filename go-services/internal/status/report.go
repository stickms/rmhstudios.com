package status

import (
	"fmt"
	"net/http"
	"strings"
	"time"
)

// The monthly summary: `/report`. A ruled statistical table, one row per
// service, a mark for every day of the month. It is the only dense table on the
// site and the only page meant for paper: below 720px each row becomes its own
// sheet (a 2x2 of figures and a Monday-first calendar of the days), and the
// print stylesheet sets it as an A4 form with every strip visible.

func (d *dashboard) handleReportPage(w http.ResponseWriter, r *http.Request) {
	v := d.view()
	now := v.GeneratedAt.UTC()
	month := time.Date(now.Year(), now.Month(), 1, 0, 0, 0, 0, time.UTC)
	notice := ""
	if q := r.URL.Query().Get("month"); q != "" {
		if t, err := time.Parse("2006-01", q); err == nil {
			month = t
		} else {
			notice = T("rep.badmonth", q, month.Format("January 2006"))
		}
	}
	incidents := d.svc.store.Incidents()
	writeHTML(w, http.StatusOK, withDir(renderReport(v, month, notice, incidents), r))
}

func renderReport(v *View, month time.Time, notice string, incidents []Incident) string {
	now := v.GeneratedAt.UTC()
	start := month.UnixMilli()
	end := month.AddDate(0, 1, 0).UnixMilli()
	target := v.SLO.Target * 100
	daysInMonth := int((end - start) / dayMs)

	var sb strings.Builder
	fmt.Fprintf(&sb, `<header class="rp__head"><p class="kicker">%s</p><p class="pg__lede">%s</p>`,
		esc(T("rep.kicker")), esc(T("rep.lede", target)))
	if notice != "" {
		sb.WriteString(`<p class="pg__notice" role="status">` + esc(notice) + `</p>`)
	}
	fmt.Fprintf(&sb, `<p class="print-only">%s · %s</p></header>`, esc(T("rep.form")), timeTag(v.GeneratedAt.UnixMilli(), layoutIssue))

	prev := month.AddDate(0, -1, 0)
	next := month.AddDate(0, 1, 0)
	sb.WriteString(`<nav class="filters rp__nav" aria-label="` + esc(T("rep.nav")) + `">`)
	if prev.UnixMilli() >= floorTo(now.UnixMilli(), dayMs)-int64(v.MaxDays)*dayMs-31*dayMs {
		fmt.Fprintf(&sb, `<a href="/report?month=%s" rel="prev">%s</a>`, prev.Format("2006-01"), esc(T("rep.prev", prev.Format("January"))))
	}
	if next.UnixMilli() <= now.UnixMilli() {
		fmt.Fprintf(&sb, `<a href="/report?month=%s" rel="next">%s</a>`, next.Format("2006-01"), esc(T("rep.next", next.Format("January"))))
	}
	fmt.Fprintf(&sb, `<a href="/api/history.csv?range=daily">%s</a><button type="button" class="linkish" data-js data-print>%s</button></nav>`, esc(T("rep.csv")), esc(T("rep.print")))

	first := eye{f: monthField(v, month), centre: centreHTML(month.Format("January 2006"), "", esc(T("rep.line")))}

	var platform Bucket
	met, measured := 0, 0
	var rows strings.Builder
	for _, s := range v.Services {
		agg := sumRange(s.Daily, start, end)
		platform.merge(agg)
		incN := 0
		for _, inc := range incidents {
			if inc.StartedAt >= start && inc.StartedAt < end && containsStr(inc.Components, s.Name) {
				incN++
			}
		}
		up, avail, state := "—", "—", "unknown"
		word, tsym := T("rep.nodata"), "unknown"
		if agg.Total() > 0 {
			measured++
			u := float64(agg.Up) / float64(agg.Total()) * 100
			a := float64(agg.Up+agg.Degraded) / float64(agg.Total()) * 100
			up, avail = fmtPct(&u), fmtPct(&a)
			if u >= target {
				word, state, tsym = T("rep.met"), "up", "met"
				met++
			} else {
				word, state, tsym = T("rep.missed"), "down", "down"
			}
		}
		downtime := HumanDuration(time.Duration(float64(agg.Degraded+agg.Down)*v.Interval.Seconds()) * time.Second)
		var strip strings.Builder
		for i := 0; i < daysInMonth; i++ {
			ds := start + int64(i)*dayMs
			db := sumRange(s.Daily, ds, ds+dayMs)
			sev := BarSeverity(db)
			if ds > now.UnixMilli() {
				strip.WriteString(`<span class="bar" data-b="empty" data-f></span>`)
				continue
			}
			if sev == "up" {
				strip.WriteString(`<span class="bar" data-b="up"></span>`)
				continue
			}
			tip := time.UnixMilli(ds).UTC().Format("2 Jan")
			if sev == "empty" {
				// A day that has passed with nothing recorded: a missed day.
				fmt.Fprintf(&strip, `<span class="bar" data-b="missed" title="%s"></span>`, esc(tip+" — no checks recorded"))
				continue
			}
			if db.Total() > 0 {
				tip += " — " + fmtPct(fptr(float64(db.Up)/float64(db.Total())*100))
			}
			fmt.Fprintf(&strip, `<span class="bar" data-b="%s" title="%s"></span>`, sev, esc(tip))
		}
		label := fmt.Sprintf("%s, %s", month.Format("January"), up)
		fmt.Fprintf(&rows, `<tr data-status="%s"><th scope="row"><a href="/services/%s" dir="auto">%s</a></th><td data-l="Uptime">%s</td><td data-l="Availability">%s</td><td data-l="Downtime">%s</td><td data-l="Incidents">%d</td><td class="tgt" data-l="Target">%s%s</td><td class="rp__days"><div class="strip strip--m" style="--n:%d" role="img" aria-label="%s">%s</div>%s</td></tr>`,
			state, esc(s.Slug), esc(s.Name), up, avail, downtime, incN, sym(tsym), esc(word), daysInMonth, esc(label+", every day of the month"), strip.String(), dayAxis(daysInMonth, "dayax--row"))
	}
	if measured == 0 {
		sb.WriteString(`<div class="blank">` + sym("unknown") + `<p>` + esc(T("rep.empty", month.Format("January 2006"))) + `</p></div>`)
		return renderPage(v, T("rep.title", month.Format("Jan 2006")), T("rep.desc"), "report", v.Display, first, sb.String())
	}
	pu := "—"
	if platform.Total() > 0 {
		pu = fmtPct(fptr(float64(platform.Up) / float64(platform.Total()) * 100))
	}
	sb.WriteString(`<div class="rp"><table class="dt dt--report"><caption class="sr-only">` + esc(T("rep.caption", month.Format("January 2006"))) + `</caption><thead><tr><th scope="col">Service</th><th scope="col">Uptime</th><th scope="col">Availability</th><th scope="col">Downtime</th><th scope="col">Incidents</th><th scope="col">Target</th><th scope="col" class="rp__dh"><span>Days</span>` + dayAxis(daysInMonth, "") + `</th></tr></thead><tbody>`)
	sb.WriteString(rows.String())
	fmt.Fprintf(&sb, `</tbody><tfoot><tr><td colspan="7" class="rp__sum">%s</td></tr></tfoot></table>%s</div>`,
		esc(T("rep.sum", pu, fmtCount(platform.Total()), met, measured)), reportKey)
	return renderPage(v, T("rep.title", month.Format("Jan 2006")), T("rep.desc"), "report", v.Display, first, sb.String())
}

// dayAxis is the strip's ruler: a tick and the day number under days 1, 8, 15,
// 22 and 29, in the same columns as the bars. Shown in the table head on wide
// screens and under each strip in the stacked layout.
func dayAxis(days int, extra string) string {
	cls := "dayax"
	if extra != "" {
		cls += " " + extra
	}
	var sb strings.Builder
	fmt.Fprintf(&sb, `<div class="%s" style="--n:%d" aria-hidden="true">`, cls, days)
	for d := 1; d <= days; d += 7 {
		fmt.Fprintf(&sb, `<span style="grid-column:%d">%d</span>`, d, d)
	}
	sb.WriteString(`</div>`)
	return sb.String()
}

// reportKey says how to read a day: the same bars as everywhere, plus the two
// marks only a month has, a missed day (nothing was recorded) and a day yet to
// come.
const reportKey = `<ul class="legend legend--rp" aria-label="How to read the days"><li><i class="keybar" data-k="up"></i>No failed checks</li><li><i class="keybar" data-k="blip"></i>Blip, under 2% failed</li><li><i class="keybar" data-k="degraded"></i>Partial</li><li><i class="keybar" data-k="down"></i>Down, 10% or more</li><li><i class="keybar" data-k="maint"></i>Maintenance</li><li><i class="keybar" data-k="missed"></i>Missed day, nothing recorded</li><li><i class="keybar" data-k="empty"></i>Day to come</li></ul>`

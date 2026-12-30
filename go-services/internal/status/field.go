package status

import (
	"encoding/json"
	"fmt"
	"math"
	"strings"
	"time"
)

// The field: the one figure every page of this service opens on. It is a
// lattice in the log-polar plane, which is the map the visual cortex draws of
// the eye: the centre is now, sharp and the only place with words, and each
// ring outward is further back and coarser, the last fifteen minutes check by
// check, then the hours, then the days. While all is well the lattice is
// unbroken; a break in it stands out before anything is read. Sources:
// REFERENCES.md. The browser's twin of the geometry is assets/field.js.

// A mark's code, one digit each in the page's data.
const (
	markNone  = '0' // nothing drawn: the gap between two services
	markEmpty = '1' // nothing recorded: a speck
	markUp    = '2' // well: a dot
	markBlip  = '3' // well but for a stray failure: a dot with a pinhole
	markBad   = '4' // trouble: an open ring
	markDown  = '5' // down: a slit
	markMaint = '6' // planned work: a bar
)

var severityMark = map[string]byte{"empty": markEmpty, "maint": markMaint, "up": markUp, "blip": markBlip, "degraded": markBad, "down": markDown}

func stateMark(s Status) byte {
	switch s {
	case StatusUp:
		return markUp
	case StatusDegraded:
		return markBad
	case StatusDown:
		return markDown
	case StatusMaintenance:
		return markMaint
	}
	return markEmpty
}

// fieldBand is a run of rings at one scale of time.
type fieldBand struct {
	First int    `json:"i"`
	Rings int    `json:"m"`
	Step  int64  `json:"step"`
	At    int64  `json:"at"` // the start of the newest slot, Unix ms
	Kind  string `json:"k"`  // check, hour, day
}

// fieldArm is one service: its place in the ring and its figures, for the
// words at the centre. V holds, per band, the newest first: a check is its
// milliseconds (-1: none), an hour or a day is checks, failures, milliseconds.
type fieldArm struct {
	Name  string  `json:"n"`
	Slug  string  `json:"s"`
	State Status  `json:"st"`
	Word  string  `json:"w"`
	Mid   float64 `json:"ms"` // its usual answer, which a dot's size is measured against
	V     [][]int `json:"v"`
}

type field struct {
	N     int         `json:"n"`
	Arms  int         `json:"arms"`
	Per   int         `json:"per"` // marks to an arm; one empty place comes before each arm
	Rows  []string    `json:"rows"`
	Bands []fieldBand `json:"bands,omitempty"`
	Svc   []fieldArm  `json:"svc,omitempty"`
	Say   []string    `json:"say,omitempty"` // for a small field: "place|figure|line" for each mark
}

func (f *field) stride() int { return f.N / f.Arms }

const recentMarks = 60

// timeField is the field of a set of services through every scale of time.
func timeField(svcs []*ServiceView, v *View, per, recent int) *field {
	now := v.GeneratedAt.UnixMilli()
	f := &field{Arms: len(svcs), Per: per, N: len(svcs) * (per + 1)}
	if len(svcs) == 1 {
		f.N = per // one service closes its own ring
	}
	hour := v.BucketDur.Milliseconds()
	if hour <= 0 {
		hour = time.Hour.Milliseconds()
	}
	step := v.Interval.Milliseconds()
	if step <= 0 {
		step = 15000
	}
	last := int64(0)
	for _, s := range svcs {
		if n := len(s.Recent); n > 0 {
			last = max(last, s.Recent[n-1].T)
		}
	}
	bands := []fieldBand{
		{Rings: recent / per, Step: step, At: last, Kind: "check"},
		{Rings: (v.MaxBuckets + per - 1) / per, Step: hour, At: floorTo(now, hour), Kind: "hour"},
		{Rings: (v.MaxDays + per - 1) / per, Step: dayMs, At: floorTo(now, dayMs), Kind: "day"},
	}
	marks := make([][3][]byte, len(svcs))
	for a, s := range svcs {
		arm := fieldArm{Name: s.Name, Slug: s.Slug, State: s.Display, Word: stateWord(s.Display), Mid: 1}
		if s.Latency24h.P50 != nil {
			arm.Mid = math.Max(1, math.Round(*s.Latency24h.P50))
		}
		m, vals := checkMarks(s.Recent, bands[0].Rings*per)
		marks[a][0], arm.V = m, append(arm.V, vals)
		m, vals = bucketMarks(s.Hourly, bands[1], per)
		marks[a][1], arm.V = m, append(arm.V, vals)
		m, vals = bucketMarks(s.Daily, bands[2], per)
		marks[a][2], arm.V = m, append(arm.V, vals)
		f.Svc = append(f.Svc, arm)
	}
	gap := f.N - len(svcs)*per
	for b := range bands {
		if b > 0 {
			f.Rows = append(f.Rows, strings.Repeat(string(markNone), f.N)) // a breath between two scales
		}
		bands[b].First = len(f.Rows)
		for r := 0; r < bands[b].Rings; r++ {
			row := make([]byte, 0, f.N)
			for a := range svcs {
				if gap > 0 {
					row = append(row, markNone)
				}
				row = append(row, marks[a][b][r*per:(r+1)*per]...)
			}
			f.Rows = append(f.Rows, string(row))
		}
	}
	f.Bands = bands
	return f
}

func checkMarks(recent []Sample, n int) ([]byte, []int) {
	m, vals := make([]byte, n), make([]int, n)
	for k := range m {
		m[k], vals[k] = markEmpty, -1
		if i := len(recent) - 1 - k; i >= 0 {
			m[k] = stateMark(recent[i].S)
			if recent[i].M {
				m[k] = markMaint
			}
			if recent[i].L != nil {
				vals[k] = int(*recent[i].L)
			}
		}
	}
	return m, vals
}

func bucketMarks(buckets []Bucket, b fieldBand, per int) ([]byte, []int) {
	n := b.Rings * per
	m, vals := make([]byte, n), make([]int, 0, n*3)
	slots := make([]Bucket, n)
	for _, bk := range buckets {
		if k := (b.At - floorTo(bk.T, b.Step)) / b.Step; k >= 0 && k < int64(n) {
			slots[k].merge(bk)
		}
	}
	for k, bk := range slots {
		m[k] = severityMark[BarSeverity(bk)]
		ms := -1
		if bk.LatN > 0 {
			ms = int(math.Round(float64(bk.LatSum) / float64(bk.LatN)))
		}
		vals = append(vals, bk.Total(), bk.Degraded+bk.Down, ms)
	}
	return m, vals
}

// homeField is every service, each an arm of the field.
func homeField(v *View) *field {
	if len(v.Services) == 0 {
		return emptyField()
	}
	svcs := make([]*ServiceView, len(v.Services))
	for i := range v.Services {
		svcs[i] = &v.Services[i]
	}
	per := 10
	if len(svcs) < 4 {
		per = 30
	}
	return timeField(svcs, v, per, recentMarks)
}

// serviceField is one service all the way round, an hour of checks and on.
func serviceField(v *View, s *ServiceView) *field {
	return timeField([]*ServiceView{s}, v, 30, 240)
}

// emptyField is the lattice with nothing recorded on it.
func emptyField() *field {
	f := &field{N: 60, Arms: 1, Per: 60}
	for i := 0; i < 18; i++ {
		f.Rows = append(f.Rows, strings.Repeat(string(markEmpty), f.N))
	}
	return f
}

// daysField is the last days of the platform or of one service, today at the centre.
func daysField(v *View, svc *ServiceView, incidents []Incident) *field {
	const per = 30
	f := &field{N: per, Arms: 1, Per: per}
	today := floorTo(v.GeneratedAt.UnixMilli(), dayMs)
	days := map[int64]Bucket{}
	if svc != nil {
		for _, b := range svc.Daily {
			d := days[floorTo(b.T, dayMs)]
			d.merge(b)
			days[floorTo(b.T, dayMs)] = d
		}
	} else {
		for _, d := range v.KPIs.Daily {
			days[floorTo(d.T, dayMs)] = Bucket{Up: d.Checks - d.Failed, Degraded: d.Failed - d.Down, Down: d.Down}
		}
	}
	count := map[int64]int{}
	for _, inc := range incidents {
		if svc == nil || containsStr(inc.Components, svc.Name) {
			count[floorTo(inc.StartedAt, dayMs)]++
		}
	}
	for r := 0; r*per < v.MaxDays; r++ {
		row := make([]byte, per)
		for k := range row {
			t := today - int64(r*per+k)*dayMs
			b := days[t]
			row[k] = severityMark[BarSeverity(b)]
			figure := "No data"
			if b.Total() > 0 {
				figure = fmtPct(fptr(float64(b.Up) / float64(b.Total()) * 100))
			}
			line := "no incidents"
			if n := count[t]; n > 0 {
				line = plural(n, "incident", "incidents")
			}
			f.Say = append(f.Say, time.UnixMilli(t).UTC().Format("2 January")+"|"+figure+"|"+line)
		}
		f.Rows = append(f.Rows, string(row))
	}
	return f
}

// monthField is a month: the days are the round, each service a ring.
func monthField(v *View, month time.Time) *field {
	days := month.AddDate(0, 1, -1).Day()
	f := &field{N: days + 1, Arms: 1, Per: days}
	now := v.GeneratedAt.UnixMilli()
	for i := range v.Services {
		s := &v.Services[i]
		row := []byte{markNone}
		f.Say = append(f.Say, "")
		for d := 0; d < days; d++ {
			from := month.UnixMilli() + int64(d)*dayMs
			b := sumRange(s.Daily, from, from+dayMs)
			figure := "No data"
			if b.Total() > 0 {
				figure = fmtPct(fptr(float64(b.Up) / float64(b.Total()) * 100))
			} else if from > now {
				figure = "To come"
			}
			row = append(row, severityMark[BarSeverity(b)])
			f.Say = append(f.Say, s.Name+"|"+figure+"|"+month.AddDate(0, 0, d).Format("2 January"))
		}
		f.Rows = append(f.Rows, string(row))
	}
	return f
}

// incidentField is how long an incident lasted, a mark for each stretch of it,
// from its first moment at the centre outward. It returns the stretch's name.
func incidentField(inc Incident, now time.Time) (*field, string) {
	const per = 40
	units := []struct {
		d    time.Duration
		name string
	}{{15 * time.Second, "15 seconds"}, {time.Minute, "a minute"}, {5 * time.Minute, "five minutes"}, {30 * time.Minute, "half an hour"},
		{2 * time.Hour, "two hours"}, {12 * time.Hour, "half a day"}, {48 * time.Hour, "two days"}}
	d := inc.Duration(now)
	u := units[len(units)-1]
	for _, c := range units {
		if d <= c.d*(per*9) {
			u = c
			break
		}
	}
	n := min(per*12, max(1, int((d+u.d-1)/u.d)))
	mark := byte(markBad)
	if inc.Worst == StatusDown || inc.Impact == ImpactMajor || inc.Impact == ImpactCritical {
		mark = markDown
	}
	if inc.Impact == ImpactNone && inc.Worst == "" {
		mark = markMaint
	}
	f := &field{N: per, Arms: 1, Per: per}
	for i := 0; i*per < n || i < 12; i++ {
		row := make([]byte, per)
		for k := range row {
			row[k] = markEmpty
			if i*per+k < n {
				row[k] = mark
			}
		}
		f.Rows = append(f.Rows, string(row))
	}
	return f, u.name
}

// ── Drawing it still ─────────────────────────────────────────────────────────

// ringRadius is the radius of ring i's marks, where the centre's is 100.
func (f *field) ringRadius(i int) float64 {
	return 100 * math.Exp((float64(i)+0.5)*math.Sqrt(3)/2*2*math.Pi/float64(f.N))
}

// at is the middle of mark (i, j).
func (f *field) at(i, j int) (r, a float64) {
	return f.ringRadius(i), (float64(j) + 0.5 + float64(i)/2) * 2 * math.Pi / float64(f.N)
}

func polar(r, a float64) (x, y float64) { return math.Sin(a) * r, -math.Cos(a) * r }

// place is a coordinate in the drawing, to a whole unit (a hundredth of the
// centre's radius): finer than an eye can see, and a third of the bytes.
func place(x float64) string { return fmt.Sprintf("%.0f", x) }

func coord(x float64) string {
	s := fmt.Sprintf("%.1f", x)
	return strings.TrimSuffix(s, ".0")
}

// svg draws the field without a script. A ring of dots is one circle whose
// stroke is dashed with dashes of no length and round ends, so an unbroken
// field is a few hundred bytes; only what differs is drawn mark by mark.
func (f *field) svg() string {
	const reach = 1400.0
	var sb strings.Builder
	fmt.Fprintf(&sb, `<svg class="field__svg" viewBox="%.0f %.0f %.0f %.0f" aria-hidden="true" focusable="false">`, -reach, -reach, 2*reach, 2*reach)
	stride := f.stride()
	dots := strings.TrimSpace(strings.Repeat("0 1 ", f.Per))
	if stride > f.Per {
		dots = strings.TrimSpace(strings.Repeat("0 1 ", f.Per-1) + "0 2")
	}
	fmt.Fprintf(&sb, `<g class="f-up" stroke-dasharray="%s">`, dots)
	var odd strings.Builder
	for i, row := range f.Rows {
		r := f.ringRadius(i)
		if r > reach {
			break
		}
		if strings.Count(row, string(markNone)) == len(row) {
			continue
		}
		pitch := 2 * math.Pi * r / float64(f.N)
		first := 0.5
		if stride > f.Per {
			first = 1.5
		}
		// How far out: 0 at the centre, 100 at the edge (field.js: depth).
		depth := math.Min(100, math.Max(0, math.Log(r/100)/1.75*100))
		fmt.Fprintf(&sb, `<circle r="%s" pathLength="%d" stroke-width="%s" transform="rotate(%s)" style="--d:%.0f%%"/>`,
			coord(r), f.N, coord(pitch*0.7), coord((first+float64(i)/2)*360/float64(f.N)-90), depth)
		paths := map[byte]*strings.Builder{}
		for j := 0; j < len(row); j++ {
			c := row[j]
			if c == markUp || c == markNone {
				continue
			}
			if paths[c] == nil {
				paths[c] = &strings.Builder{}
			}
			_, a := f.at(i, j)
			x, y := polar(r, a)
			fmt.Fprintf(paths[c], "M%s %sh.01", place(x), place(y))
			if c == markDown || c == markMaint {
				dr, da := pitch*0.34, 0.0
				if c == markMaint {
					dr, da = 0, 0.24*2*math.Pi/float64(f.N)
				}
				x0, y0 := polar(r-dr, a-da)
				x1, y1 := polar(r+dr, a+da)
				if paths[c+16] == nil {
					paths[c+16] = &strings.Builder{}
				}
				fmt.Fprintf(paths[c+16], "M%s %sL%s %s", place(x0), place(y0), place(x1), place(y1))
			}
		}
		for _, c := range []byte{markEmpty, markBlip, markBad, markDown, markMaint} {
			p := paths[c]
			if p == nil {
				continue
			}
			if c == markBlip {
				fmt.Fprintf(&odd, `<path class="f-bg" stroke-width="%s" d="%s"/>`, coord(pitch*0.2), p.String())
				continue
			}
			// The dot is painted out, then the mark is laid over the same places. The
			// path has no width or ink of its own, so that each use can bring them.
			id := fmt.Sprintf("m%d-%c", i, c)
			use := func(cls string, w float64) {
				fmt.Fprintf(&odd, `<use href="#%s" class="%s" stroke-width="%s"/>`, id, cls, coord(pitch*w))
			}
			fmt.Fprintf(&odd, `<g class="f-bg" stroke-width="%s"><path id="%s" d="%s"/></g>`, coord(pitch*0.8), id, p.String())
			switch c {
			case markEmpty:
				use("f-speck", 0.11)
			case markBad:
				use("f-warn", 0.86)
				use("f-bg", 0.55)
			case markDown:
				fmt.Fprintf(&odd, `<path class="f-down" stroke-width="%s" d="%s"/>`, coord(pitch*0.3), paths[c+16].String())
			case markMaint:
				fmt.Fprintf(&odd, `<path class="f-far" stroke-width="%s" d="%s"/>`, coord(pitch*0.22), paths[c+16].String())
			}
		}
	}
	sb.WriteString(`</g><g class="f-odd">` + odd.String() + `</g></svg>`)
	return sb.String()
}

// names writes each service on the rim of the centre, under its own arm. Past
// twelve, only the ones that are not well are named, and the words below name all.
func (f *field) names(v *View) string {
	if len(f.Svc) == 0 || f.Arms != len(v.Services) {
		return ""
	}
	var sb strings.Builder
	fmt.Fprintf(&sb, `<svg class="names" viewBox="-100 -100 200 200" role="list" aria-label="%s">`, esc(T("names.label")))
	now := v.GeneratedAt.UnixMilli()
	room := 2 * math.Pi * 90 / float64(f.Arms) * 0.97
	for a := range v.Services {
		s := &v.Services[a]
		if f.Arms > 12 && s.Display == StatusUp {
			continue
		}
		mid := (float64(a*f.stride()) + float64(f.stride()-f.Per) + float64(f.Per)/2) * 2 * math.Pi / float64(f.N)
		half := math.Min(math.Pi*0.45, math.Pi/float64(max(3, min(f.Arms, 12))))
		r, from, to, sweep := 87.5, mid-half, mid+half, 1
		if c := math.Cos(mid); c < -0.02 {
			// The lower half reads from its far side, so no name stands on its head.
			r, from, to, sweep = 93, mid+half, mid-half, 0
		}
		x0, y0 := polar(r, from)
		x1, y1 := polar(r, to)
		size, fit := 7.8, ""
		if w := float64(len([]rune(s.Name))) * size * 0.55; w > room {
			fit = fmt.Sprintf(` textLength="%.1f" lengthAdjust="spacingAndGlyphs"`, room)
		}
		label := s.Name + ", " + stateWord(s.Display)
		if ms := sinceMs(s); s.Display != StatusUp && ms > 0 {
			label += ", " + dur(time.Duration(now-ms)*time.Millisecond)
		}
		fmt.Fprintf(&sb, `<g role="listitem"><a class="name" href="/services/%s" data-svc="%s" data-status="%s" data-arm="%d" aria-label="%s"><path id="n%d" class="name__hit" d="M%.1f %.1fA%.1f %.1f 0 0 %d %.1f %.1f"/><text font-size="%.1f"%s><textPath href="#n%d" startOffset="50%%">%s</textPath></text></a></g>`,
			esc(s.Slug), esc(s.Slug), s.Display, a, esc(label), a, x0, y0, r, r, sweep, x1, y1, size, fit, a, esc(s.Name))
	}
	sb.WriteString(`</svg>`)
	return sb.String()
}

// data is the field for the script, safe inside a <script> element.
func (f *field) data() string {
	b, _ := json.Marshal(f) // escapes <, > and &
	return string(b)
}

// ── The opening of a page ────────────────────────────────────────────────────

type eye struct {
	f      *field
	live   bool   // the front page: its regions refresh, and it can be listened to
	centre string // the words at the centre: the H1 and a line
	names  string
	foot   string // beside the way down to the words
}

// render is the first screen: the field, the words at its centre, and the way
// down to the same things in words.
func (e eye) render() string {
	var sb strings.Builder
	kind := "page"
	if e.live {
		kind = "home"
	}
	if len(e.f.Bands) > 0 {
		kind += " eye--time"
	}
	fmt.Fprintf(&sb, `<section class="eye eye--%s" style="--rings:%d"><div class="eye__in"><div class="field" data-field role="group" aria-label="%s">`, kind, len(e.f.Rows), esc(T("field.label")))
	sb.WriteString(`<div data-live="field">` + e.f.svg() + `</div></div>`)
	sb.WriteString(`<div class="fovea"><div class="fovea__say" data-live="hero">` + e.centre + `</div><div class="read" data-read hidden><p class="read__who"></p><p class="read__big"></p><p class="read__line"></p></div></div>`)
	sb.WriteString(`<div class="eye__names" data-live="names">` + e.names + `</div>`)
	sb.WriteString(`<div class="eye__foot">` + e.foot + `<a class="tbtn eye__down" href="#words">` + esc(T("field.words")) + `</a></div>`)
	sb.WriteString(`</div></section><script type="application/json" data-field-data>` + e.f.data() + `</script>`)
	return sb.String()
}

// markKey says what each mark means, beside the marks themselves.
func markKey() string {
	var sb strings.Builder
	sb.WriteString(`<ul class="key" aria-label="` + esc(T("key.label")) + `">`)
	for _, k := range []struct{ id, key string }{{"up", "key.up"}, {"blip", "key.blip"}, {"degraded", "key.bad"}, {"down", "key.down"}, {"maintenance", "key.maint"}, {"unknown", "key.none"}} {
		sb.WriteString(`<li>` + sym(k.id) + `<span>` + esc(T(k.key)) + `</span></li>`)
	}
	sb.WriteString(`</ul>`)
	return sb.String()
}

// foveaLine is the one line under the verdict: what is wrong, or that nothing is.
func foveaLine(v *View) string {
	total := len(v.Services)
	if total == 0 {
		return esc(T("verdict.none"))
	}
	if _, ok := prettyCheckedAt(v.CheckedAt); !ok {
		return esc(T("fovea.pending"))
	}
	now := v.GeneratedAt.UnixMilli()
	aff := affected(v)
	if len(aff) == 0 {
		if v.Display == StatusUnknown {
			return esc(T("fovea.pending"))
		}
		if am := activeMaintenance(v); len(am) > 0 {
			return strings.NewReplacer("\x00", `<b dir="auto">`+esc(maintComponents(am[0]))+`</b>`, "\x01", timeTag(am[0].EndsAt, layoutClock)).Replace(esc(T("fovea.maint", "\x00", "\x01")))
		}
		return esc(T("fovea.well", total))
	}
	s := aff[0]
	key := "fovea.bad"
	if s.Display == StatusDown {
		key = "fovea.down"
	}
	out := strings.Replace(esc(T(key, "\x00")), "\x00", `<b dir="auto">`+esc(s.Name)+`</b>`, 1)
	if ms := sinceMs(s); ms > 0 {
		out += " " + esc(T("fovea.for", dur(time.Duration(now-ms)*time.Millisecond)))
	}
	if n := len(aff) - 1; n > 0 {
		out += ", " + esc(T("fovea.more", n))
	}
	return out + "."
}

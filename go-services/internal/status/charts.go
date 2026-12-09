package status

import (
	"fmt"
	"math"
	"strings"
	"time"
)

// Charts, as inline SVG computed on the server. No charting library, no
// canvas, no script: the page must render whole when nothing but this process
// is reachable, and an SVG is also what a screen reader, a print stylesheet and
// a text-mode browser can all do something sensible with. Every colour comes
// from a CSS class keyed to the page's tokens.

func niceCeil(v float64) float64 {
	if v <= 0 {
		return 1
	}
	mag := math.Pow(10, math.Floor(math.Log10(v)))
	for _, m := range []float64{1, 2, 2.5, 5, 10} {
		if m*mag >= v {
			return m * mag
		}
	}
	return 10 * mag
}

func shortMs(v float64) string {
	if v >= 1000 {
		return fmt.Sprintf("%.1fs", v/1000)
	}
	return fmt.Sprintf("%.0fms", v)
}

// renderHistogram draws the 24h latency distribution across histogram bins.
func renderHistogram(hourly []Bucket, step time.Duration, now time.Time) string {
	b, _ := sumWindow(hourly, step, now, 24*time.Hour)
	if b.LatN == 0 {
		return ""
	}
	top := 0
	last := 0
	for i, n := range b.LatHist {
		if n > top {
			top = n
		}
		if n > 0 {
			last = i
		}
	}
	used, only := 0, 0
	for i, n := range b.LatHist {
		if n > 0 {
			used, only = used+1, i
		}
	}
	var sb strings.Builder
	if used == 1 && only < len(latencyBounds) {
		// One bin is not a distribution: say it as a sentence.
		return `<p class="dist__title">Latency distribution · 24h</p><p>` + esc(T("histo.one", fmtCount(b.LatN), shortMs(float64(latencyBounds[only])))) + `</p>`
	}
	sb.WriteString(`<p class="dist__title">Latency distribution · 24h</p><ol class="histo" role="img" aria-label="Latency distribution over 24 hours">`)
	for i := 0; i <= last && i < len(b.LatHist); i++ {
		label := "> " + shortMs(float64(latencyBounds[len(latencyBounds)-1]))
		if i < len(latencyBounds) {
			label = "≤ " + shortMs(float64(latencyBounds[i]))
		}
		n := b.LatHist[i]
		pct := float64(n) / float64(b.LatN) * 100
		fmt.Fprintf(&sb, `<li title="%s: %d checks (%.1f%%)"><span class="histo__bar" style="height:%.1f%%"></span><span class="histo__label">%s</span></li>`,
			esc(label), n, pct, float64(n)/float64(top)*100, esc(label))
	}
	sb.WriteString(`</ol>`)
	return sb.String()
}

// renderPhases draws the last request's timing as a stacked bar: DNS,
// connect, TLS, server wait (TTFB minus the setup before it) and transfer.
func renderPhases(p *Phases) string {
	if p == nil || p.Total <= 0 {
		return ""
	}
	pos := func(v float64) float64 { return math.Max(0, v) }
	setup := pos(p.DNS) + pos(p.Connect) + pos(p.TLS)
	wait := pos(p.TTFB - setup)
	transfer := pos(p.Total - p.TTFB)
	if p.TTFB < 0 {
		wait, transfer = 0, 0
	}
	segs := []struct {
		k, label string
		v        float64
	}{
		{"dns", "DNS", pos(p.DNS)}, {"connect", "Connect", pos(p.Connect)}, {"tls", "TLS", pos(p.TLS)},
		{"wait", "Server", wait}, {"transfer", "Transfer", transfer},
	}
	sum := 0.0
	for _, s := range segs {
		sum += s.v
	}
	if sum <= 0 {
		return ""
	}
	var bar, legend strings.Builder
	for _, s := range segs {
		if s.v <= 0 {
			continue
		}
		pct := s.v / sum * 100
		fmt.Fprintf(&bar, `<span class="phase" data-k="%s" style="width:%.2f%%" title="%s: %.1f ms"></span>`, s.k, pct, s.label, s.v)
		fmt.Fprintf(&legend, `<li><span class="phase__key" data-k="%s"></span>%s <b>%.1f ms</b></li>`, s.k, s.label, s.v)
	}
	note := ""
	if p.Reused {
		note = `<p class="dim">Connection reused — no DNS, connect or TLS on this request.</p>`
	}
	return fmt.Sprintf(`<p class="dist__title">Timing · %.1f ms total</p><div class="phases" role="img" aria-label="Request timing breakdown">%s</div><ul class="dist__legend">%s</ul>%s`,
		p.Total, bar.String(), legend.String(), note)
}

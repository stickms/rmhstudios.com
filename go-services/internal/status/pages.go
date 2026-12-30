package status

import (
	"encoding/json"
	"fmt"
	"io"
	"net/http"
)

// Shared output helpers and the embeddable widget. The archive (history.go),
// one incident (incident_page.go) and the monthly report (report.go) share the
// shell in station.go, so the theme and time-zone a visitor chose carry across.

func writeHTML(w http.ResponseWriter, code int, doc string) {
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	w.Header().Set("Cache-Control", "no-store")
	w.WriteHeader(code)
	_, _ = io.WriteString(w, doc)
}

// ── /embed, /embed.js ───────────────────────────────────────────────────────

// symInner is a symbol's geometry for use outside the sprite (the widget, the
// badge): the same shapes, in currentColor.
func symInner(st Status) string {
	switch st {
	case StatusUp:
		return `<circle cx="12" cy="12" r="8" fill="currentColor"/>`
	case StatusDegraded:
		return `<circle cx="12" cy="12" r="8.2" fill="none" stroke="currentColor" stroke-width="3.6"/>`
	case StatusDown:
		return `<path d="M12 4v16" fill="none" stroke="currentColor" stroke-width="5" stroke-linecap="round"/>`
	case StatusMaintenance:
		return `<path d="M4.5 12h15" fill="none" stroke="currentColor" stroke-width="5" stroke-linecap="round"/>`
	}
	return `<circle cx="12" cy="12" r="2.4" fill="currentColor"/>`
}

// handleEmbed serves a compact iframe widget: the symbol, the verdict, one line,
// a link. System type only: a web font in an iframe on someone else's page is a
// cost the host did not choose; the symbol and the word carry the identity.
func (d *dashboard) handleEmbed(w http.ResponseWriter, r *http.Request) {
	v := d.view()
	page := d.svc.cfg.PageURL
	if page == "" {
		page = "/"
	}
	headline := v.Headline
	if headline == "" {
		headline = statusMetaMap[v.Display].headline
	}
	doc := `<!doctype html><html lang="en" data-status="` + string(v.Display) + `"><head><meta charset="utf-8" /><meta name="viewport" content="width=device-width, initial-scale=1" /><meta name="color-scheme" content="light dark" /><meta http-equiv="refresh" content="60" /><title>Status</title><style>` + embedCSS + `</style></head><body>` +
		fmt.Sprintf(`<a class="w" href="%s" target="_blank" rel="noopener"><svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">%s</svg><span class="t"><b>%s</b><small>%s · RMH Studios status</small></span></a>`,
			esc(page), symInner(v.Display), esc(headline), esc(fmt.Sprintf("%d/%d operational", v.KPIs.Healthy, v.KPIs.Total))) +
		`</body></html>`
	// Embeddable by design: this is the one page meant to live in someone
	// else's frame.
	w.Header().Set("Content-Security-Policy", "frame-ancestors *")
	writeHTML(w, http.StatusOK, doc)
}

func (d *dashboard) handleEmbedJS(w http.ResponseWriter, r *http.Request) {
	cors(w)
	w.Header().Set("Content-Type", "text/javascript; charset=utf-8")
	w.Header().Set("Cache-Control", "public, max-age=300")
	_, _ = io.WriteString(w, embedJS)
}

// ── /manifest.webmanifest, /robots.txt ──────────────────────────────────────

func (d *dashboard) handleManifest(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Content-Type", "application/manifest+json")
	w.Header().Set("Cache-Control", "public, max-age=86400")
	_ = json.NewEncoder(w).Encode(map[string]any{
		"name":             d.svc.cfg.PageName + " Status",
		"short_name":       "RMH Status",
		"description":      "Live health of every RMH Studios service.",
		"start_url":        "/",
		"scope":            "/",
		"display":          "standalone",
		"background_color": "#16161D",
		"theme_color":      "#16161D",
		"icons":            []map[string]string{{"src": faviconDataURI, "sizes": "any", "type": "image/svg+xml"}},
	})
}

func (d *dashboard) handleRobots(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Content-Type", "text/plain; charset=utf-8")
	_, _ = io.WriteString(w, "User-agent: *\nDisallow: /api/admin/\nAllow: /\n")
}

// embedCSS is the widget's own tiny stylesheet: two grounds, one ink, system type.
const embedCSS = `:root{color-scheme:light dark;--bg:#ECEEF4;--ink:#14141C;--mut:#4C4E60;--edge:#71748A;--ring:#1B2FB0}
@media (prefers-color-scheme:dark){:root{--bg:#16161D;--ink:#F2F3F8;--mut:#A9ABC0;--edge:#77798F;--ring:#A9BBFF}}
body{margin:0;font:14px/1.3 system-ui,"Segoe UI",Roboto,"Helvetica Neue",Arial,sans-serif;background:transparent}
.w{display:flex;align-items:center;gap:.7rem;box-sizing:border-box;min-height:44px;padding:.35rem .9rem;color:var(--ink);text-decoration:none;background:var(--bg);border:1px solid var(--edge);border-radius:22px}
.w:focus-visible{outline:3px solid var(--ring);outline-offset:-3px}
svg{flex:none}.t{display:flex;flex-direction:column;min-width:0}b{font-weight:700;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}small{color:var(--mut);font-size:12px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}
@media (max-width:219px){small{display:none}}`

// embedJS renders a neutral pill into any [data-rmh-status] element on the host
// page, or a fixed pill at the bottom inline end when there is none. The pill
// brings its own ground, so contrast holds on any host page; state is the
// symbol's shape and the headline's words, never a fill colour.
const embedJS = `(function () {
  'use strict';
  var me = document.currentScript;
  var origin = me ? new URL(me.src).origin : 'https://status.rmhstudios.com';
  var G = {
    up: '<circle cx="12" cy="12" r="8" fill="currentColor"/>',
    degraded: '<circle cx="12" cy="12" r="8.2" fill="none" stroke="currentColor" stroke-width="3.6"/>',
    down: '<path d="M12 4v16" fill="none" stroke="currentColor" stroke-width="5" stroke-linecap="round"/>',
    maintenance: '<path d="M4.5 12h15" fill="none" stroke="currentColor" stroke-width="5" stroke-linecap="round"/>',
    unknown: '<circle cx="12" cy="12" r="2.4" fill="currentColor"/>'
  };
  var STATE = { none: 'up', minor: 'degraded', major: 'down', critical: 'down', maintenance: 'maintenance' };
  var dark = window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches;
  var css = 'display:inline-flex;align-items:center;gap:8px;box-sizing:border-box;min-height:44px;padding:6px 14px;font:600 13px/1.3 system-ui,sans-serif;text-decoration:none;border-radius:22px;border:1px solid ' +
    (dark ? '#77798F;background:#16161D;color:#F2F3F8' : '#71748A;background:#ECEEF4;color:#14141C');
  function render(targets, data) {
    var st = STATE[data.status.indicator] || 'unknown';
    targets.forEach(function (el) {
      var a = el.firstChild;
      if (!a || a.tagName !== 'A') {
        el.textContent = '';
        a = document.createElement('a');
        a.href = origin + '/'; a.target = '_blank'; a.rel = 'noopener'; a.style.cssText = css;
        a.setAttribute('aria-live', 'polite');
        el.appendChild(a);
      }
      a.innerHTML = '<svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true">' + G[st] + '</svg>';
      a.appendChild(document.createTextNode(data.status.description));
    });
  }
  function run() {
    var targets = Array.prototype.slice.call(document.querySelectorAll('[data-rmh-status]'));
    if (!targets.length) {
      var holder = document.createElement('div');
      holder.style.cssText = 'position:fixed;inset-inline-end:16px;inset-block-end:16px;z-index:2147483000';
      document.body.appendChild(holder);
      targets = [holder];
    }
    function load() {
      if (document.hidden) return;
      fetch(origin + '/api/v2/status.json').then(function (r) { return r.json(); }).then(function (d) { render(targets, d); }).catch(function () {});
    }
    load();
    setInterval(load, 60000);
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', run); else run();
})();
`

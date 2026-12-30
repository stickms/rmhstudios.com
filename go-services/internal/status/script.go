package status

import (
	_ "embed"
	"regexp"
)

// themeBootJS runs in <head>, before first paint, so a pinned theme, density,
// history range or Still motion never flashes the default first, and so the controls that need
// a script are only shown when there is one (html.js). Storage can throw
// (private mode, blocked site data); a page that fails to render over a
// preference is worse than one that forgets it.
const themeBootJS = `(function () {
  try {
    var d = document.documentElement, s = window.localStorage;
    d.classList.add('js');
    var t = s.getItem('rmh-status:theme');
    if (t === 'light' || t === 'dark') d.setAttribute('data-theme', t);
    if (s.getItem('rmh-status:density') === 'compact') d.setAttribute('data-density', 'compact');
    if (s.getItem('rmh-status:range') === 'days') d.setAttribute('data-hist', 'days');
    var q = /[?&]motion=(still|moving)/.exec(location.search);
    if (q) s.setItem('rmh-status:motion', q[1]);
    var m = s.getItem('rmh-status:motion');
    if (m === 'still') d.setAttribute('data-motion', 'still');
  } catch (e) { document.documentElement.classList.add('js'); }
})();`

// fieldJS draws the field (field.go) in the browser; enhanceJS is everything
// else. Both only ENHANCE the server-rendered page: with scripting off the page
// is the whole page, its field drawn still, refreshed by a meta tag.
var (
	//go:embed assets/field.js
	fieldJS string
	//go:embed assets/page.js
	enhanceJS string
	pageJS    = minifyJS(fieldJS + enhanceJS)
)

var jsBlank = regexp.MustCompile(`(?m)^\s*(?:/\*(?s:.*?)\*/\s*)?`)

// minifyJS drops the comments that have a line to themselves, and indentation.
// Both files keep to block comments and never open a string across a line.
func minifyJS(src string) string { return jsBlank.ReplaceAllString(src, "") }

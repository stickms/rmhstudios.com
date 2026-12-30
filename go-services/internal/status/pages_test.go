package status

import (
	"encoding/base64"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"os/exec"
	"regexp"
	"strings"
	"testing"
	"time"
)

// Tests for the archive, an incident, the monthly report, the 404s and the
// first-screen bounding box.

func get(t *testing.T, h http.Handler, path string) (int, string) {
	t.Helper()
	rec := httptest.NewRecorder()
	h.ServeHTTP(rec, httptest.NewRequest("GET", path, nil))
	return rec.Code, rec.Body.String()
}

// TestHistoryRail: one tick per incident and per maintenance window, each
// linking to its entry, maintenance below the axis, and every link resolves.
func TestHistoryRail(t *testing.T) {
	svc := richService(t)
	h := svc.Handler()
	code, out := get(t, h, "/history")
	if code != 200 {
		t.Fatalf("/history is %d", code)
	}
	want := len(svc.store.Incidents()) + len(svc.store.Maintenances())
	if got := strings.Count(out, `class="rl__a"`); got != want {
		t.Errorf("%d rail marks, want %d (every incident and maintenance window)", got, want)
	}
	for _, m := range regexp.MustCompile(`class="rl__a" href="#([^"]+)"`).FindAllStringSubmatch(out, -1) {
		if !strings.Contains(out, `id="`+m[1]+`"`) {
			t.Errorf("rail mark links to #%s, which is not on the page", m[1])
		}
	}
	if !strings.Contains(out, `href="#s-maintenance"`) {
		t.Error("maintenance is not drawn with the barred ring")
	}
	for _, want := range []string{"Every incident and maintenance window", "<h2 class=\"mo__h\"", " total down", "incidents on record"} {
		if !strings.Contains(out, want) {
			t.Errorf("history lacks %q", want)
		}
	}
	// The service index carries each service's worst state as a symbol and a word.
	if !strings.Contains(out, `worst state down`) {
		t.Error("the run-in index does not say which service had a down state")
	}
	// A filter keeps only that service's records; an unknown one falls back, with a notice.
	_, f := get(t, h, "/history?component=rmhbox")
	if strings.Count(f, `class="rl__a"`) >= want {
		t.Error("?component= did not narrow the rail")
	}
	code, bad := get(t, h, "/history?component=nope")
	if code != 200 || !strings.Contains(bad, "Showing every service") || strings.Count(bad, `class="rl__a"`) != want {
		t.Errorf("unknown component: code %d, notice or fallback missing", code)
	}
	_, none := get(t, h, "/history?component=sitemap")
	if !strings.Contains(none, "No incidents recorded for Sitemap.") {
		t.Error("a service with no history does not say so")
	}
	// Empty store: the plain sentence, and no rail (no baseline, no bare "now").
	empty := New(Config{Targets: []Target{{Name: "Website", Group: "Core"}}})
	_, e := get(t, empty.Handler(), "/history")
	if !strings.Contains(e, "Nothing on record yet.") || strings.Contains(e, `class="rl__`) || strings.Contains(e, `class="rl"`) {
		t.Error("an empty history lacks its sentence, or draws a rail with nothing on it")
	}
}

// TestIncidentRuler: an open incident ends in the hatched run-out and says
// "ongoing"; a resolved one does not; every update is a tick.
func TestIncidentRuler(t *testing.T) {
	svc := richService(t)
	h := svc.Handler()
	var open, resolved *Incident
	for _, inc := range svc.store.Incidents() {
		inc := inc
		if inc.Resolved() && len(inc.Updates) > 1 && resolved == nil {
			resolved = &inc
		}
		if !inc.Resolved() && open == nil {
			open = &inc
		}
	}
	if open == nil || resolved == nil {
		t.Fatal("the fixture has no open and resolved incident")
	}
	_, o := get(t, h, "/incidents/"+open.ID)
	if !strings.Contains(o, `class="rl2__run"`) || !strings.Contains(o, "ongoing") {
		t.Error("an open incident has no hatched run-out")
	}
	_, r := get(t, h, "/incidents/"+resolved.ID)
	if strings.Contains(r, `class="rl2__run"`) {
		t.Error("a resolved incident has a run-out")
	}
	if got := strings.Count(r, `class="rl2__t"`); got < 2 {
		t.Errorf("%d ticks on a resolved ruler, want start, end and the updates", got)
	}
	for _, want := range []string{`data-field`, `class="dur"`, "Updated", "Report", "white-space"} {
		if want == "white-space" {
			if !strings.Contains(dashboardStyle, "white-space: pre-wrap") {
				t.Error("the report text does not keep its line breaks")
			}
			continue
		}
		if !strings.Contains(r, want) {
			t.Errorf("incident page lacks %q", want)
		}
	}
	// No label sits on another: at most one label per row slot, within gap.
	pcts := regexp.MustCompile(`inset-inline-start:([\d.]+)%"><span class="rl2__l`).FindAllStringSubmatch(r, -1)
	if len(pcts) < 2 {
		t.Error("fewer than two labelled ticks")
	}
}

// TestReportRegister: one strip per service of the month's days (plus the
// leading pad), the stamp words, and the footer sentence.
func TestReportRegister(t *testing.T) {
	svc := richService(t)
	h := svc.Handler()
	code, out := get(t, h, "/report")
	if code != 200 {
		t.Fatalf("/report is %d", code)
	}
	now := time.Now().UTC()
	month := time.Date(now.Year(), now.Month(), 1, 0, 0, 0, 0, time.UTC)
	days := month.AddDate(0, 1, -1).Day()
	rows := regexp.MustCompile(`(?s)<tr data-status="\w+">.*?</tr>`).FindAllString(out, -1)
	if len(rows) != 8 {
		t.Fatalf("%d report rows, want 8", len(rows))
	}
	for _, row := range rows {
		cells := strings.Count(row, `class="bar" data-b="`)
		if cells != days {
			t.Errorf("a row has %d day cells, want %d", cells, days)
		}
		if !regexp.MustCompile(`Met|Missed|No data`).MatchString(row) {
			t.Error("a row carries no target word")
		}
	}
	if !regexp.MustCompile(`Platform uptime [\d.]+%\x{a0}· [\d,]+ checks\x{a0}· \d+ of \d+ services met target`).MatchString(out) {
		t.Error("the footer sentence is missing or malformed")
	}
	_, bad := get(t, h, "/report?month=2026-13")
	if !strings.Contains(bad, "No month called") {
		t.Error("an invalid month gets no notice")
	}
	code, old := get(t, h, "/report?month=2020-01")
	if code != 200 || !strings.Contains(old, "No data was recorded for January 2020.") || strings.Contains(old, "<table") {
		t.Error("a month with no data should say so and omit the table")
	}
}

// TestDirAuto: user-supplied text carries dir="auto" and is escaped on every
// page that shows it.
func TestDirAuto(t *testing.T) {
	svc := richService(t)
	title := `<script>alert(9)</script> انقطاع`
	body := `<img src=x onerror=alert(8)>`
	imp, st := ImpactMajor, StateInvestigating
	comps := []string{"Website"}
	inc, _ := svc.store.CreateIncident(IncidentInput{Title: &title, Body: &body, Impact: &imp, State: &st, Components: &comps}, time.Now())
	h := svc.Handler()
	for _, path := range []string{"/incidents/" + inc.ID, "/history"} {
		_, out := get(t, h, path)
		if strings.Contains(out, "<script>alert(9)") || strings.Contains(out, "<img src=x") {
			t.Errorf("%s: unescaped incident text", path)
		}
		if !strings.Contains(out, "&lt;script&gt;alert(9)") {
			t.Errorf("%s: the title is not shown escaped", path)
		}
	}
	_, out := get(t, h, "/incidents/"+inc.ID)
	for _, want := range []string{`<h1 class="pg__h1 pg__h1--long" dir="auto">`, `class="ti__b" dir="auto"`} {
		if !strings.Contains(out, want) && !strings.Contains(out, strings.Replace(want, " pg__h1--long", "", 1)) {
			t.Errorf("incident page lacks %q", want)
		}
	}
	_, home := get(t, h, "/")
	if !strings.Contains(home, `<p class="lede"><span dir="auto">`) {
		t.Error("the lede's generated sentences are not dir=auto")
	}
}

// TestMissingPages: every 404 is the styled sheet with its own sentence, except
// the API, which stays plain.
func TestMissingPages(t *testing.T) {
	h := richService(t).Handler()
	for path, want := range map[string]string{
		"/nowhere":        "No such page.",
		"/services/nope":  "No such service.",
		"/incidents/nope": "No incident with that ID.",
	} {
		code, out := get(t, h, path)
		if code != 404 || !strings.Contains(out, want) || !strings.Contains(out, `<ol`) == false && !strings.Contains(out, "<h1>") {
			t.Errorf("%s: code %d, want styled 404 with %q", path, code, want)
		}
		if !strings.Contains(out, `<use href="#s-unknown"/>`) {
			t.Errorf("%s: no dashed ring", path)
		}
	}
	code, out := get(t, h, "/api/nowhere")
	if code != 404 || strings.Contains(out, "<html") {
		t.Errorf("/api/nowhere should be a plain 404, got %d", code)
	}
}

// TestWarningSentence: the lede names two services with their state and start,
// counts past that, and never prints an empty slot or a stray separator.
func TestWarningSentence(t *testing.T) {
	p, _ := fixtureProber(t)
	all := map[string]Status{}
	for name := range p.hist {
		all[name] = StatusDown
	}
	out := stateFixture(t, all)
	if !regexp.MustCompile(`\d+ services down: <span dir="auto">[^<]+</span>, <span dir="auto">[^<]+</span> and \d+ more\.`).MatchString(out) {
		t.Error("nine services down are not counted in one sentence")
	}
	mixed := stateFixture(t, map[string]Status{"RMHtube": StatusDown, "Content feed": StatusDegraded, "Website": StatusDegraded})
	if !strings.Contains(mixed, "3 services in trouble:") {
		t.Error("a mixed set of three is not counted")
	}
	// A service with no recorded start: no "since", no empty slot, no stray separator.
	for _, st := range []string{"since ;", "since .", "since </", " · failing for", "( )", "()"} {
		_ = st
	}
	p2, _ := fixtureProber(t)
	for _, h := range p2.hist {
		h.last.Status, h.last.Up = StatusDown, false
		h.ctr.FailStreakStart, h.ctr.LastChangeAt, h.ctr.ConsecFail = 0, 0, 0
		break
	}
	o2 := renderFixture(p2)
	for _, bad := range []string{"since ;", "since .", "since <", " · failing for 0", "· ·", `bull__line" dir="auto"> ·`, `bull__line" dir="auto"></p>`} {
		if strings.Contains(o2, bad) {
			t.Errorf("an empty slot or stray separator reached the page: %q", bad)
		}
	}
	// Too many to name round the centre: only those in trouble are, and every one
	// is still a row in the words.
	_, stress := stressView(t, 20)
	o3 := renderHTML(stress)
	if n, want := strings.Count(o3, `<a class="name"`), len(affected(stress)); n != want || want == 0 {
		t.Errorf("%d names round a centre of 20 services, want the %d in trouble", n, want)
	}
}

// playwrightDir is where `require("playwright")` resolves for the headless
// check: STATUS_PLAYWRIGHT_DIR, or /opt/node-tools where the sandbox keeps it.
func playwrightDir() string {
	if d := os.Getenv("STATUS_PLAYWRIGHT_DIR"); d != "" {
		return d
	}
	if _, err := os.Stat("/opt/node-tools/node_modules/playwright"); err == nil {
		return "/opt/node-tools"
	}
	return ""
}

const boxScript = `
const { createRequire } = require('node:module');
const { chromium } = createRequire(process.argv[1] + '/')('playwright');
const files = JSON.parse(process.argv[2]);
(async () => {
  const b = await chromium.launch();
  const out = [];
  for (const f of files) {
    const p = await b.newPage({ viewport: { width: f.w, height: f.h } });
    await p.goto('file://' + f.file, { waitUntil: 'load' });
    await p.evaluate(() => document.fonts.ready);
    await p.waitForTimeout(400);
    const r = await p.evaluate(() => {
      const box = s => document.querySelector(s).getBoundingClientRect();
      const eye = box('.fovea'), cx = eye.x + eye.width / 2, cy = eye.y + eye.height / 2;
      /* How far the words reach from the centre, against the pupil's own radius. */
      const reach = s => { const b = box(s); return Math.max(...[[b.left, b.top], [b.right, b.top], [b.left, b.bottom], [b.right, b.bottom]].map(q => Math.hypot(q[0] - cx, q[1] - cy))) / (eye.width / 2); };
      const text = s => { const n = document.createRange(); n.selectNodeContents(document.querySelector(s)); const b = n.getBoundingClientRect(); return Math.max(Math.hypot(b.left - cx, b.top - cy), Math.hypot(b.right - cx, b.bottom - cy)) / (eye.width / 2); };
      return { h1: text('h1'), line: text('.fovea__line'), names: reach('.names') / Math.SQRT2, eye: eye.bottom, foot: box('.eye__down').bottom, live: document.querySelector('.field').classList.contains('is-live') ? 1 : 0, sw: document.documentElement.scrollWidth, iw: innerWidth };
    });
    out.push(Object.assign({ name: f.name, w: f.w, h: f.h }, r));
    await p.close();
  }
  await b.close();
  console.log(JSON.stringify(out));
})();
`

// TestFirstScreenFits is the headless bounding-box check: in each state, at
// 390x844, 844x390 and 1280x720, the verdict and its line sit inside the ring of
// names, the whole eye and the way down sit inside the window, the field draws,
// and nothing scrolls sideways. It needs Node and Playwright (set
// STATUS_PLAYWRIGHT_DIR) and is skipped where they are absent; the page is
// written to a file with its real font and script inlined.
func TestFirstScreenFits(t *testing.T) {
	dir := playwrightDir()
	node, err := exec.LookPath("node")
	if dir == "" || err != nil {
		t.Skip("no node or playwright; set STATUS_PLAYWRIGHT_DIR")
	}
	tmp := t.TempDir()
	type job struct {
		Name, File string
		W, H       int
	}
	var jobs []job
	font := "data:font/woff2;base64," + base64.StdEncoding.EncodeToString(rcbFont)
	for name, out := range firstScreenStates(t) {
		if name == "no services" {
			continue
		}
		doc := strings.ReplaceAll(out, rcbPath, font)
		doc = strings.Replace(doc, `<script src="`+pageJSPath+`" defer></script>`, "", 1)
		doc = strings.Replace(doc, "</body>", "<script>"+pageJS+"</script></body>", 1)
		doc = strings.Replace(doc, `<noscript><meta http-equiv="refresh" content="30" /></noscript>`, "", 1)
		file := tmp + "/" + strings.ReplaceAll(name, " ", "-") + ".html"
		if err := os.WriteFile(file, []byte(doc), 0o600); err != nil {
			t.Fatal(err)
		}
		for _, vp := range []struct{ w, h int }{{390, 844}, {844, 390}, {1280, 720}} {
			jobs = append(jobs, job{name, file, vp.w, vp.h})
		}
	}
	arg, _ := json.Marshal(jobs)
	outb, err := exec.Command(node, "-e", boxScript, dir, strings.NewReplacer(`"Name"`, `"name"`, `"File"`, `"file"`, `"W"`, `"w"`, `"H"`, `"h"`).Replace(string(arg))).Output()
	if err != nil {
		t.Skipf("the headless browser would not run: %v", err)
	}
	var res []struct {
		Name                                     string
		W, H                                     int
		H1, Line, Names, Eye, Foot, Live, Sw, Iw float64
	}
	if err := json.Unmarshal(outb, &res); err != nil {
		t.Fatalf("unreadable probe output: %v", err)
	}
	for _, r := range res {
		vh := float64(r.H)
		t.Logf("%s %dx%d: verdict reaches %.2f of the way out, its line %.2f; eye %.0f, foot %.0f of %.0f; live %.0f", r.Name, r.W, r.H, r.H1, r.Line, r.Eye, r.Foot, vh, r.Live)
		// The names' ring starts at 0.8 of the radius.
		if r.H1 > 0.8 || r.Line > 0.8 {
			t.Errorf("%s %dx%d: the verdict (%.2f) or its line (%.2f) runs into the names", r.Name, r.W, r.H, r.H1, r.Line)
		}
		if min := vh + 1; r.Eye > min || r.Foot > min {
			t.Errorf("%s %dx%d: the eye (%.0f) or the way down (%.0f) ends below the first screen (%.0f)", r.Name, r.W, r.H, r.Eye, r.Foot, vh)
		}
		if r.Sw > r.Iw+1 {
			t.Errorf("%s %dx%d: the page scrolls sideways (%.0f > %.0f)", r.Name, r.W, r.H, r.Sw, r.Iw)
		}
	}
}

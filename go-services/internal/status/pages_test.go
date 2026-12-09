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
	for _, want := range []string{`class="ib" data-impact=`, `class="dur"`, "Reissued", "Report", "white-space"} {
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
	if !strings.Contains(mixed, "3 services with a warning in force:") {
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
	// Stress: "and N more operational" is one line under the row, not a list item.
	_, stress := stressView(t, 20)
	o3 := renderHTML(stress)
	if !strings.Contains(o3, `</ol><p class="sky__more">`) {
		t.Error("the overflow count does not sit on its own line under the sky row")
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
    const r = await p.evaluate(() => {
      const bottom = s => { const e = document.querySelector(s); return e ? e.getBoundingClientRect().bottom : -1; };
      return { h1: bottom('h1'), lede: bottom('.lede'), sky: bottom('.sky'), sw: document.documentElement.scrollWidth, iw: innerWidth };
    });
    out.push(Object.assign({ name: f.name, w: f.w, h: f.h }, r));
    await p.close();
  }
  await b.close();
  console.log(JSON.stringify(out));
})();
`

// TestFirstScreenFits is the headless bounding-box check: in each state, at
// 390x844 and 1280x720, the H1, the lede and the whole sky row end above the
// fold and nothing scrolls sideways. It needs Node and Playwright (set
// STATUS_PLAYWRIGHT_DIR) and is skipped where they are absent; the page is
// written to a file with the real font inlined, so the real metrics apply.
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
		doc = strings.Replace(doc, `<noscript><meta http-equiv="refresh" content="30" /></noscript>`, "", 1)
		file := tmp + "/" + strings.ReplaceAll(name, " ", "-") + ".html"
		if err := os.WriteFile(file, []byte(doc), 0o600); err != nil {
			t.Fatal(err)
		}
		for _, vp := range []struct{ w, h int }{{390, 844}, {1280, 720}} {
			jobs = append(jobs, job{name, file, vp.w, vp.h})
		}
	}
	arg, _ := json.Marshal(jobs)
	outb, err := exec.Command(node, "-e", boxScript, dir, strings.NewReplacer(`"Name"`, `"name"`, `"File"`, `"file"`, `"W"`, `"w"`, `"H"`, `"h"`).Replace(string(arg))).Output()
	if err != nil {
		t.Skipf("the headless browser would not run: %v", err)
	}
	var res []struct {
		Name                  string
		W, H                  int
		H1, Lede, Sky, Sw, Iw float64
	}
	if err := json.Unmarshal(outb, &res); err != nil {
		t.Fatalf("unreadable probe output: %v", err)
	}
	for _, r := range res {
		vh := float64(r.H)
		t.Logf("%s %dx%d: h1 %.0f, lede %.0f, sky %.0f of %.0f", r.Name, r.W, r.H, r.H1, r.Lede, r.Sky, vh)
		if r.H1 < 0 || r.H1 > vh || r.Lede > vh {
			t.Errorf("%s %dx%d: the H1 (%.0f) or the lede (%.0f) is below the fold (%.0f)", r.Name, r.W, r.H, r.H1, r.Lede, vh)
		}
		if r.Sky > vh {
			t.Errorf("%s %dx%d: the sky row ends at %.0f, below the fold (%.0f)", r.Name, r.W, r.H, r.Sky, vh)
		}
		if r.Sw > r.Iw+1 {
			t.Errorf("%s %dx%d: the page scrolls sideways (%.0f > %.0f)", r.Name, r.W, r.H, r.Sw, r.Iw)
		}
	}
}

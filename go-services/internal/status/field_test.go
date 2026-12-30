package status

import (
	"encoding/json"
	"math"
	"regexp"
	"strings"
	"testing"
	"time"
)

// TestFieldShape: every row is as wide as the field says, holds only known marks,
// and keeps one gap between two services, so the drawing and the script agree on
// which mark is whose.
func TestFieldShape(t *testing.T) {
	svc := richService(t)
	v := svc.View(time.Now())
	month := time.Date(v.GeneratedAt.Year(), v.GeneratedAt.Month(), 1, 0, 0, 0, 0, time.UTC)
	inc, _ := incidentField(svc.store.Incidents()[0], v.GeneratedAt)
	for name, f := range map[string]*field{
		"home": homeField(v), "station": serviceField(v, &v.Services[0]), "empty": emptyField(),
		"history": daysField(v, nil, svc.store.Incidents()), "report": monthField(v, month), "incident": inc,
	} {
		if len(f.Rows) == 0 || f.N%f.Arms != 0 || f.Per > f.stride() {
			t.Errorf("%s: %d rows, %d marks round for %d arms of %d", name, len(f.Rows), f.N, f.Arms, f.Per)
		}
		for i, row := range f.Rows {
			if len(row) != f.N || strings.Trim(row, "0123456") != "" {
				t.Fatalf("%s: row %d is %q, want %d marks of 0 to 6", name, i, row, f.N)
			}
			for a := 0; f.stride() > f.Per && a < f.Arms; a++ {
				if row[a*f.stride()] != markNone {
					t.Errorf("%s: no gap before arm %d in row %d", name, a, i)
				}
			}
		}
		if len(f.Say) != 0 && len(f.Say) != f.N*len(f.Rows) {
			t.Errorf("%s: %d sentences for %d marks", name, len(f.Say), f.N*len(f.Rows))
		}
	}
}

// TestFieldTellsTheTruth: the innermost mark of an arm is the newest check, and
// each kind of trouble has its own mark in all three bands.
func TestFieldTellsTheTruth(t *testing.T) {
	now := time.Now().UTC()
	b := func(up, deg, down, maint int) Bucket { return Bucket{Up: up, Degraded: deg, Down: down, Maint: maint} }
	for want, bk := range map[byte]Bucket{markUp: b(240, 0, 0, 0), markBlip: b(239, 0, 1, 0), markBad: b(200, 40, 0, 0), markDown: b(100, 0, 140, 0), markMaint: b(0, 0, 0, 30), markEmpty: {}} {
		bk.T = floorTo(now.UnixMilli(), time.Hour.Milliseconds())
		marks, _ := bucketMarks([]Bucket{bk}, fieldBand{Rings: 1, Step: time.Hour.Milliseconds(), At: bk.T}, 1)
		if marks[0] != want {
			t.Errorf("%+v is drawn as %c, want %c", bk, marks[0], want)
		}
	}
	for st, want := range map[Status]byte{StatusUp: markUp, StatusDegraded: markBad, StatusDown: markDown, StatusMaintenance: markMaint, StatusUnknown: markEmpty} {
		if got := stateMark(st); got != want {
			t.Errorf("a %s check is drawn as %c, want %c", st, got, want)
		}
	}
	marks, _ := checkMarks([]Sample{{T: 1, S: StatusUp}, {T: 2, S: StatusUp}, {T: 3, S: StatusDown}}, 5)
	if string(marks) != "52211" {
		t.Errorf("the newest check is not innermost: %s", marks)
	}
}

// TestFieldGeometry: the still drawing and assets/field.js put a mark in the same
// place. The script finds it by ring = log(r/R) / H and angle, half a mark on for
// every ring; the drawing's middle of each mark must fall in that cell.
func TestFieldGeometry(t *testing.T) {
	f := &field{N: 99, Arms: 9, Per: 10, Rows: make([]string, 24)}
	h := math.Sqrt(3) / 2 * 2 * math.Pi / float64(f.N)
	for i := range f.Rows {
		for j := 0; j < f.N; j++ {
			r, a := f.at(i, j)
			gi := int(math.Floor(math.Log(r/100) / h))
			gj := int(math.Floor(a*float64(f.N)/(2*math.Pi) - 0.5*float64(gi)))
			if gi != i || ((gj%f.N)+f.N)%f.N != j {
				t.Fatalf("mark (%d,%d) is drawn where the script finds (%d,%d)", i, j, gi, gj)
			}
		}
	}
	for _, want := range []string{"0.8660254 * T / g.N", "a * g.N / T - 0.5 * (i - g.s)"} {
		if !strings.Contains(fieldJS, want) {
			t.Errorf("field.js no longer finds a mark by %q: change field.go with it", want)
		}
	}
}

// TestFieldDataIsSafe: a service's name reaches the page's data and its curved
// name escaped, and the data parses.
func TestFieldDataIsSafe(t *testing.T) {
	p := NewProber([]Target{{Name: `</script><b>&"x`, Group: "Core"}})
	out := renderFixture(p)
	m := regexp.MustCompile(`(?s)data-field-data>(.*?)</script>`).FindStringSubmatch(out)
	if m == nil {
		t.Fatal("the page carries no data for its field")
	}
	var f field
	if err := json.Unmarshal([]byte(m[1]), &f); err != nil {
		t.Fatalf("the field's data does not parse: %v", err)
	}
	if len(f.Svc) != 1 || f.Svc[0].Name != `</script><b>&"x` {
		t.Errorf("the name did not survive: %+v", f.Svc)
	}
	if strings.Contains(out, "<b>&") {
		t.Error("an unescaped name reached the page")
	}
}

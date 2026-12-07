package status

import "fmt"

// Every sentence the redesigned pages say lives in this one table, keyed by
// what it is for, and is looked up through T. A Go service has no `t()` and no
// translation pipeline (design.md asks for one), so this is the stand-in: the
// interface stays English, but no sentence is scattered through the render
// code, and a catalogue can replace this map and nothing else. A key that is
// missing renders as itself, which shows in a test and in a screenshot rather
// than going silently blank.
var copyText = map[string]string{
	// State words: the word that always follows a state symbol.
	"state.up":          "Operational",
	"state.degraded":    "Degraded",
	"state.down":        "Down",
	"state.maintenance": "Maintenance",
	"state.unknown":     "Unknown",

	"impact.none":     "No impact",
	"impact.minor":    "Minor impact",
	"impact.major":    "Major impact",
	"impact.critical": "Critical impact",

	// The verdict's sentences, in the forecast voice.
	"warn.none":       "There are no warnings in force.",
	"warn.one":        "Warning in force: %s.",
	"warn.many":       "Warnings in force: %s.",
	"notice.maint":    "Notice: %s, until %s (ends in %s).",
	"verdict.pending": "%d services registered · first check pending. First observations are being collected.",
	"verdict.none":    "No services are configured. Add targets to the prober's configuration.",
	"verdict.counted": "%d of %d services responding · last checked %s.",
	"verdict.allbad":  "%d of %d down.",

	"warn.label":    "Warning",
	"notice.label":  "Notice",
	"caution.label": "Caution",
	"urgent.label":  "Urgent",
	"warn.follow":   "Follow this incident",
	"warn.more":     "and %d more",
	"sky.more":      "and %d more operational",
	"sky.label":     "Every service, in tier order",

	"issue.issued": "Issued",
	"issue.next":   "next issue in",
	"issue.static": "this page is not live",
	"foot.checked": "Last checked %s · refreshes every 30 s",
	"foot.never":   "Last checked never · refreshes every 30 s",

	"section.services":  "Services",
	"section.notices":   "Notices",
	"section.stats":     "Statistics",
	"section.incidents": "Warnings and incidents",
	"section.maint":     "Maintenance",
	"section.record":    "The 90-day record",
	"section.latency":   "Latency table",
	"section.budget":    "Error budget",
	"section.monitor":   "Monitoring",
	"section.feeds":     "Feeds and embeds",

	"empty.services":  "No services match.",
	"empty.incidents": "No warnings have been issued.",
	"empty.maint":     "No maintenance scheduled.",
	"nodata":          "No data yet.",

	// The station sheet.
	"station.nosvc":   "No such service.",
	"station.nosvc.d": "This service is not in the bulletin. These are:",
	"page.404":        "No such page.",
}

// T returns the sentence for key, with args applied.
func T(key string, args ...any) string {
	s, ok := copyText[key]
	if !ok {
		return key
	}
	if len(args) == 0 {
		return s
	}
	return fmt.Sprintf(s, args...)
}

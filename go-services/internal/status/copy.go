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
	"warn.none":       "Nothing is wrong.",
	"warn.one":        "In trouble: %s.",
	"warn.many":       "In trouble: %s.",
	"notice.maint":    "Notice: %s, until %s (ends in %s).",
	"verdict.pending": "%d services registered · first check pending. First observations are being collected.",
	"verdict.none":    "No services are configured. Add targets to the prober's configuration.",
	"verdict.counted": "%d of %d services are answering, as of %s.",
	"verdict.allbad":  "%d of %d down.",

	"warn.count":    "%d services %s: %s.",
	"count.mixed":   "in trouble",
	"warn.details":  "Service details",
	"warn.label":    "Warning",
	"notice.label":  "Notice",
	"caution.label": "Caution",
	"urgent.label":  "Urgent",
	"warn.follow":   "Follow this incident",
	"warn.more":     "and %d more",
	"names.label":   "Every service, in tier order",

	"issue.issued": "As of",
	"issue.next":   "next look in",
	"issue.static": "this page is not live",
	"foot.checked": "Last checked %s · refreshes every 30 s",
	"foot.never":   "Last checked never · refreshes every 30 s",

	"section.services":  "Services",
	"section.notices":   "Notices",
	"section.stats":     "Statistics",
	"section.incidents": "Warnings and incidents",
	"section.maint":     "Maintenance",
	"section.record":    "The last 90 days",
	"section.latency":   "Latency table",
	"section.budget":    "Error budget",
	"section.monitor":   "Monitoring",
	"section.feeds":     "Feeds and embeds",

	"empty.services":  "No services match.",
	"empty.incidents": "Nothing has gone wrong yet.",
	"empty.maint":     "No maintenance scheduled.",
	"nodata":          "No data yet.",

	// The archive.
	"hist.title":     "Incident history",
	"hist.desc":      "Every incident and maintenance window on record for RMH Studios services.",
	"hist.kicker":    "History",
	"hist.h1b":       "Incidents and maintenance",
	"hist.count":     "%d incidents on record",
	"hist.filter":    "Filter by service",
	"hist.all":       "All services",
	"hist.none":      "Nothing on record yet.",
	"hist.nonefor":   "No incidents recorded for %s.",
	"hist.badfilter": "No service is called %q. Showing every service.",
	"rail.region":    "Record rail, scrolls sideways",
	"rail.label":     "Every record of the last twelve months, one mark each, taller for longer",
	"rail.now":       "now",

	// The monthly report.
	"rep.title":    "Uptime report · %s",
	"rep.desc":     "Monthly uptime of every RMH Studios service against its target, day by day.",
	"rep.kicker":   "Uptime report",
	"rep.lede":     "Target %.2f%% per service · daily rollups (UTC) · maintenance excluded",
	"rep.form":     "Uptime report form",
	"rep.nav":      "Month",
	"rep.prev":     "Previous month: %s",
	"rep.next":     "Next month: %s",
	"rep.csv":      "Download CSV",
	"rep.print":    "Print or save as PDF",
	"rep.met":      "Met",
	"rep.missed":   "Missed",
	"rep.nodata":   "No data",
	"rep.empty":    "No data was recorded for %s.",
	"rep.badmonth": "No month called %q. Showing %s.",
	"rep.caption":  "Uptime of every service in %s",
	"rep.sum":      "Platform uptime %s · %s checks · %d of %d services met target",

	// An incident.
	"inc.missing":       "No incident with that ID.",
	"inc.missing.title": "No such incident",
	"inc.missing.d":     "It may have been removed. The history lists every incident on record.",
	"inc.kicker":        "Incident",
	"inc.auto":          "Detected automatically",
	"inc.manual":        "Declared by the team",
	"inc.duration":      "Duration",
	"inc.updates":       "Updates",
	"inc.noupdates":     "No updates have been written.",
	"inc.report":        "Report",
	"ruler.now":         "now",
	"ruler.ongoing":     "ongoing",
	"ruler.label":       "Timeline",
	"link.all":          "All services",
	"svc.kicker":        "Service",
	"link.current":      "Current status",
	"link.history":      "History",
	"link.report":       "Uptime report",
	"link.copy":         "Copy link",

	// The station sheet.
	"station.nosvc":   "No such service.",
	"station.nosvc.d": "No service has that name. These are the ones there are:",
	"page.404":        "No such page.",
	"page.404.d":      "Nothing was ever recorded at this address.",
	"station.nosvc.t": "No such service",
	"histo.one":       "All %s checks in the last 24 h answered in %s or less.",

	// Automatic incidents. The cause is a category word, never a raw Go error.
	"inc.auto.body": "Automated monitoring found a problem with %s, reported as %s. It has failed since %s.",

	// The field.
	"hist.line":     "The last %d days, today nearest the centre.",
	"hist.linefor":  "The last %d days of %s, today nearest the centre.",
	"rep.line":      "Each ring is a service, each mark one of its days.",
	"inc.lasted":    "It lasted %s. Each mark is %s of it.",
	"inc.lasting":   "It has lasted %s so far. Each mark is %s of it.",
	"field.label":   "Every check, hour and day of every service. The arrow keys move over it.",
	"field.words":   "Read it in words",
	"fovea.maint":   "Planned work on %s until %s.",
	"fovea.well":    "%d services, every one well.",
	"fovea.bad":     "%s answers, but not as it should",
	"fovea.down":    "%s does not answer",
	"fovea.for":     "for %s",
	"fovea.more":    "and %d more",
	"fovea.pending": "The first look is on its way.",
	"key.label":     "What the marks mean",
	"key.up":        "Well",
	"key.blip":      "Well, but for a stray failure",
	"key.bad":       "In trouble",
	"key.down":      "Down",
	"key.maint":     "Planned work",
	"key.none":      "Nothing recorded",
	"listen.on":     "Listen",
	"help.listen":   "Listen to the services",
	"help.field":    "Move over the field: newer, older, the next service",

	// The topbar's Display popover and the help dialog.
	"disp.label":   "Display",
	"disp.compact": "Compact rows",
	"disp.still":   "Still motion",
	"help.h":       "Keyboard shortcuts",
	"help.close":   "Close",
	"help.search":  "Search services",
	"help.issues":  "Only services with issues",
	"help.range":   "Hourly or daily strips",
	"help.refresh": "Refresh now",
	"help.pause":   "Pause or resume live updates",
	"help.tz":      "UTC or local time",
	"help.theme":   "Day, Night or Auto",
	"help.still":   "Still or moving",
	"help.help":    "This help",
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

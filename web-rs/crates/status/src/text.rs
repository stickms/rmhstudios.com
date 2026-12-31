//! Every sentence the pages say (copy.go), and the symbols that stand beside them (symbols.go).

use crate::model::Status;

/// The sentence for a key, or the key itself.
pub fn t(key: &'static str) -> &'static str {
    match key {
        "state.up" => "Operational",
        "state.degraded" => "Degraded",
        "state.down" => "Down",
        "state.maintenance" => "Maintenance",
        "state.unknown" => "Unknown",
        "impact.none" => "No impact",
        "impact.minor" => "Minor impact",
        "impact.major" => "Major impact",
        "impact.critical" => "Critical impact",
        "warn.none" => "Nothing is wrong.",
        "warn.one" => "In trouble: %s.",
        "warn.many" => "In trouble: %s.",
        "notice.maint" => "Notice: %s, until %s (ends in %s).",
        "verdict.pending" => "%d services registered · first check pending. First observations are being collected.",
        "verdict.none" => "No services are configured. Add targets to the prober's configuration.",
        "verdict.counted" => "%d of %d services are answering, as of %s.",
        "verdict.allbad" => "%d of %d down.",
        "warn.count" => "%d services %s: %s.",
        "count.mixed" => "in trouble",
        "warn.details" => "Service details",
        "warn.label" => "Warning",
        "notice.label" => "Notice",
        "caution.label" => "Caution",
        "urgent.label" => "Urgent",
        "warn.follow" => "Follow this incident",
        "warn.more" => "and %d more",
        "names.label" => "Every service, in tier order",
        "issue.issued" => "As of",
        "issue.next" => "next look in",
        "issue.static" => "this page is not live",
        "foot.checked" => "Last checked %s · refreshes every 30 s",
        "foot.never" => "Last checked never · refreshes every 30 s",
        "section.services" => "Services",
        "section.notices" => "Notices",
        "section.stats" => "Statistics",
        "section.incidents" => "Warnings and incidents",
        "section.maint" => "Maintenance",
        "section.record" => "The last 90 days",
        "section.latency" => "Latency table",
        "section.budget" => "Error budget",
        "section.monitor" => "Monitoring",
        "section.feeds" => "Feeds and embeds",
        "empty.services" => "No services match.",
        "empty.incidents" => "Nothing has gone wrong yet.",
        "empty.maint" => "No maintenance scheduled.",
        "nodata" => "No data yet.",
        "hist.title" => "Incident history",
        "hist.desc" => "Every incident and maintenance window on record for RMH Studios services.",
        "hist.kicker" => "History",
        "hist.h1b" => "Incidents and maintenance",
        "hist.count" => "%d incidents on record",
        "hist.filter" => "Filter by service",
        "hist.all" => "All services",
        "hist.none" => "Nothing on record yet.",
        "hist.nonefor" => "No incidents recorded for %s.",
        "hist.badfilter" => "No service is called %q. Showing every service.",
        "rail.region" => "Record rail, scrolls sideways",
        "rail.label" => "Every record of the last twelve months, one mark each, taller for longer",
        "rail.now" => "now",
        "rep.title" => "Uptime report · %s",
        "rep.desc" => "Monthly uptime of every RMH Studios service against its target, day by day.",
        "rep.kicker" => "Uptime report",
        "rep.lede" => "Target %.2f%% per service · daily rollups (UTC) · maintenance excluded",
        "rep.form" => "Uptime report form",
        "rep.nav" => "Month",
        "rep.prev" => "Previous month: %s",
        "rep.next" => "Next month: %s",
        "rep.csv" => "Download CSV",
        "rep.print" => "Print or save as PDF",
        "rep.met" => "Met",
        "rep.missed" => "Missed",
        "rep.nodata" => "No data",
        "rep.empty" => "No data was recorded for %s.",
        "rep.badmonth" => "No month called %q. Showing %s.",
        "rep.caption" => "Uptime of every service in %s",
        "rep.sum" => "Platform uptime %s · %s checks · %d of %d services met target",
        "inc.missing" => "No incident with that ID.",
        "inc.missing.title" => "No such incident",
        "inc.missing.d" => "It may have been removed. The history lists every incident on record.",
        "inc.kicker" => "Incident",
        "inc.auto" => "Detected automatically",
        "inc.manual" => "Declared by the team",
        "inc.duration" => "Duration",
        "inc.updates" => "Updates",
        "inc.noupdates" => "No updates have been written.",
        "inc.report" => "Report",
        "ruler.now" => "now",
        "ruler.ongoing" => "ongoing",
        "ruler.label" => "Timeline",
        "link.all" => "All services",
        "svc.kicker" => "Service",
        "link.current" => "Current status",
        "link.history" => "History",
        "link.report" => "Uptime report",
        "link.copy" => "Copy link",
        "station.nosvc" => "No such service.",
        "station.nosvc.d" => "No service has that name. These are the ones there are:",
        "page.404" => "No such page.",
        "page.404.d" => "Nothing was ever recorded at this address.",
        "station.nosvc.t" => "No such service",
        "histo.one" => "All %s checks in the last 24 h answered in %s or less.",
        "inc.auto.body" => "Automated monitoring found a problem with %s, reported as %s. It has failed since %s.",
        "hist.line" => "The last %d days, today nearest the centre.",
        "hist.linefor" => "The last %d days of %s, today nearest the centre.",
        "rep.line" => "Each ring is a service, each mark one of its days.",
        "inc.lasted" => "It lasted %s. Each mark is %s of it.",
        "inc.lasting" => "It has lasted %s so far. Each mark is %s of it.",
        "field.label" => "Every check, hour and day of every service. The arrow keys move over it.",
        "field.words" => "Read it in words",
        "fovea.maint" => "Planned work on %s until %s.",
        "fovea.well" => "%d services, every one well.",
        "fovea.bad" => "%s answers, but not as it should",
        "fovea.down" => "%s does not answer",
        "fovea.for" => "for %s",
        "fovea.more" => "and %d more",
        "fovea.pending" => "The first look is on its way.",
        "key.label" => "What the marks mean",
        "key.up" => "Well",
        "key.blip" => "Well, but for a stray failure",
        "key.bad" => "In trouble",
        "key.down" => "Down",
        "key.maint" => "Planned work",
        "key.none" => "Nothing recorded",
        "listen.on" => "Listen",
        "help.listen" => "Listen to the services",
        "help.field" => "Move over the field: newer, older, the next service",
        "disp.label" => "Display",
        "disp.compact" => "Compact rows",
        "disp.still" => "Still motion",
        "help.h" => "Keyboard shortcuts",
        "help.close" => "Close",
        "help.search" => "Search services",
        "help.issues" => "Only services with issues",
        "help.range" => "Hourly or daily strips",
        "help.refresh" => "Refresh now",
        "help.pause" => "Pause or resume live updates",
        "help.tz" => "UTC or local time",
        "help.theme" => "Day, Night or Auto",
        "help.still" => "Still or moving",
        "help.help" => "This help",
        other => other,
    }
}

/// The sentence with its `%s`, `%d`, `%q` and `%.2f` filled, in order. The arguments come already formatted.
pub fn tf(key: &'static str, args: &[&str]) -> String {
    let mut args = args.iter();
    let mut out = String::new();
    let mut rest = t(key);
    while let Some(i) = rest.find('%') {
        out.push_str(&rest[..i]);
        rest = &rest[i + 1..];
        if let Some(r) = rest.strip_prefix('%') {
            out.push('%');
            rest = r;
            continue;
        }
        let verb = rest.find(|c: char| c.is_ascii_alphabetic()).map_or(rest.len(), |v| v + 1);
        rest = &rest[verb..];
        out.push_str(args.next().copied().unwrap_or(""));
    }
    out.push_str(rest);
    out
}

pub const SYMBOL_SPRITE: &str = include_str!("../assets/sprite.svg");

pub fn state_symbol_id(st: Status) -> &'static str {
    match st {
        Status::Up | Status::Degraded | Status::Down | Status::Maintenance => st.as_str(),
        _ => "unknown",
    }
}

pub fn sym(id: &str) -> String {
    format!("<svg class=\"sym\" aria-hidden=\"true\" focusable=\"false\"><use href=\"#s-{id}\"/></svg>")
}

pub fn state_sym(st: Status) -> String {
    sym(state_symbol_id(st))
}

pub fn impact_sym(impact: &str) -> String {
    sym(match impact {
        "minor" => "minor",
        "major" => "major",
        "critical" => "critical",
        _ => "up",
    })
}

pub fn state_word(st: Status) -> &'static str {
    t(match st {
        Status::Up => "state.up",
        Status::Degraded => "state.degraded",
        Status::Down => "state.down",
        Status::Maintenance => "state.maintenance",
        _ => "state.unknown",
    })
}

pub fn impact_word(impact: &str) -> &'static str {
    t(match impact {
        "minor" => "impact.minor",
        "major" => "impact.major",
        "critical" => "impact.critical",
        _ => "impact.none",
    })
}

/// A symbol's geometry for use outside the sprite (the widget, the badge, the favicon).
pub fn sym_inner(st: Status) -> &'static str {
    match st {
        Status::Up => r#"<circle cx="12" cy="12" r="8" fill="currentColor"/>"#,
        Status::Degraded => r#"<circle cx="12" cy="12" r="8.2" fill="none" stroke="currentColor" stroke-width="3.6"/>"#,
        Status::Down => {
            r#"<path d="M12 4v16" fill="none" stroke="currentColor" stroke-width="5" stroke-linecap="round"/>"#
        }
        Status::Maintenance => {
            r#"<path d="M4.5 12h15" fill="none" stroke="currentColor" stroke-width="5" stroke-linecap="round"/>"#
        }
        _ => r#"<circle cx="12" cy="12" r="2.4" fill="currentColor"/>"#,
    }
}

/// The tab icon: the state's symbol as a data URI.
pub fn favicon_for(st: Status) -> String {
    let body = sym_inner(st).replace('"', "'").replace("currentColor", "%236B7BE0");
    let svg = format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'>{body}</svg>");
    format!("data:image/svg+xml,{}", svg.replace('<', "%3C").replace('>', "%3E"))
}

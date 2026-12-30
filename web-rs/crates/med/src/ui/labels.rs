//! The words for an event type, a program and a source (`ui/labels.ts`). Source names are proper nouns.

use site_ui::i18n::use_t;

use crate::engine::programs::pair;

pub fn event(kind: &str) -> &'static str {
    let t = use_t("medschools");
    match kind {
        "INTERVIEW" => t.s("event-interview", "Interview invite"),
        "SECONDARY" => t.s("event-secondary", "Secondary"),
        "WAITLIST" => t.s("event-waitlist", "Waitlist"),
        "REJECTION" => t.s("event-rejection", "Rejection"),
        "ACCEPTANCE" => t.s("event-acceptance", "Acceptance"),
        "WITHDRAWN" => t.s("event-withdrawn", "Withdrawn"),
        "HOLD" => t.s("event-hold", "Hold"),
        _ => "",
    }
}

/// A tracker milestone: the shareable types read as their event, and three never leave the tracker.
pub fn milestone(kind: &str) -> &'static str {
    let t = use_t("medschools");
    match kind {
        "SUBMITTED" => t.s("tracker-milestone-submitted", "Application submitted"),
        "COMPLETE" => t.s("tracker-milestone-complete", "Application complete"),
        "SECONDARY" => t.s("tracker-milestone-secondary-received", "Secondary received"),
        "SECONDARY_SUBMITTED" => t.s("tracker-milestone-secondary-submitted", "Secondary submitted"),
        "MATRICULATED" => t.s("tracker-milestone-matriculated", "Matriculating"),
        other => event(other),
    }
}

/// Where the full label does not fit.
pub fn event_short(kind: &str) -> &'static str {
    match kind {
        "INTERVIEW" => use_t("medschools").s("event-interview-short", "Interview"),
        other => event(other),
    }
}

/// A program filter value (`ALL`, `REG`, `PHD`, `NONE`); `degree` names the school's own when one is known.
pub fn program(value: &str, degree: Option<&str>) -> &'static str {
    let t = use_t("medschools");
    match (value, degree) {
        ("ALL", _) => t.s("program-all-programs", "All programs"),
        ("NONE", _) => t.s("program-not-reported", "Program not reported"),
        ("REG", Some("MD")) => t.s("program-md", "MD"),
        ("REG", Some("DO")) => t.s("program-do", "DO"),
        ("REG", _) => t.s("program-reg", "MD / DO"),
        ("PHD", Some("MD")) => t.s("program-md-phd", "MD-PhD"),
        ("PHD", Some("DO")) => t.s("program-do-phd", "DO-PhD"),
        ("PHD", _) => t.s("program-phd", "MD-PhD / DO-PhD"),
        _ => "",
    }
}

/// One of the four program toggles.
pub fn program_key(key: usize) -> &'static str {
    let (degree, p) = pair(key);
    program(p, Some(degree))
}

pub fn source(source: &str) -> &'static str {
    match source {
        "CYCLETRACK" => "CycleTrack",
        "ADMIT" => "Admit.org",
        "SDN" => "Student Doctor Network",
        "RMH" => "RMH tracker",
        "MDAPPLICANTS" => "MDApplicants",
        _ => "",
    }
}

/// Where the full name does not fit.
pub fn source_short(name: &str) -> &'static str {
    match name {
        "ADMIT" => "Admit",
        "SDN" => "SDN",
        "RMH" => "RMH",
        other => source(other),
    }
}

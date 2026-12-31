//! The colours and icons a decision is drawn in (`ui/status/`).

use leptos::prelude::*;

/// A status by its token stem, `--app-med-<stem>-{swatch,ink,text}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Acceptance,
    Rejection,
    Hold,
    Secondary,
    Waitlist,
    Matriculation,
    Interview,
    Withdrawn,
}

impl Status {
    /// Of a public event type, or of a tracker milestone. None for the two plain steps.
    pub fn of(kind: &str) -> Option<Self> {
        Some(match kind {
            "ACCEPTANCE" => Self::Acceptance,
            "REJECTION" => Self::Rejection,
            "HOLD" => Self::Hold,
            "SECONDARY" | "SECONDARY_SUBMITTED" => Self::Secondary,
            "WAITLIST" => Self::Waitlist,
            "MATRICULATED" => Self::Matriculation,
            "INTERVIEW" => Self::Interview,
            "WITHDRAWN" => Self::Withdrawn,
            _ => return None,
        })
    }

    pub fn stem(self) -> &'static str {
        ["accept", "reject", "hold", "secondary", "waitlist", "matric", "interview", "withdrawn"][self as usize]
    }

    fn path(self) -> &'static str {
        [
            "M5 12l5 5 9-10",
            "M6 6l12 12M18 6L6 18",
            "M9 6v12M15 6v12",
            "M4 6h16v12H4zM4 7l8 6 8-6",
            "M12 7v5l3 2M12 3a9 9 0 100 18 9 9 0 000-18z",
            "M3 10l9-5 9 5-9 5-9-5zM7 12v4c3 2 7 2 10 0v-4",
            "M4 5h16v10H8l-4 4z",
            "M12 3a9 9 0 100 18 9 9 0 000-18zM8 12h8",
        ][self as usize]
    }
}

/// The round swatch and its icon. `size` is "", "sm" or "xs". Decorative unless it has a `label`.
#[component]
pub fn StatusIcon(
    status: Status,
    #[prop(default = "")] size: &'static str,
    #[prop(optional, into)] label: Option<String>,
    #[prop(default = "")] class: &'static str,
) -> impl IntoView {
    let boxed = match size {
        "xs" => " medapp-status-icon--xs",
        "sm" => " medapp-status-icon--sm",
        _ => "",
    };
    let class = format!(
        "medapp-status-icon{boxed} medapp-status--{}{}{class}",
        status.stem(),
        if class.is_empty() { "" } else { " " }
    );
    view! {
        <span
            class=class
            role=label.is_some().then_some("img")
            aria-hidden=label.is_none().then_some("true")
            aria-label=label
        >
            <svg
                aria-hidden="true"
                viewBox="0 0 24 24"
                width="18"
                height="18"
                fill="none"
                stroke="currentColor"
                stroke-width="2.2"
                stroke-linecap="round"
                stroke-linejoin="round"
            >
                <path d=status.path()></path>
            </svg>
        </span>
    }
}

//! The membership plans, as the store and a title's shop tell of them.

use crate::i18n::use_t;

/// A plan's name, its billing period and what it holds (`planCopy`).
pub fn plan(at: usize) -> (&'static str, &'static str, Vec<&'static str>) {
    let t = use_t("site");
    match at {
        0 => (
            t.s("plan-free-name", "Free"),
            t.s("plan-free-period", "/forever"),
            vec![
                t.s("plan-free-feature-1", "Community feed & profiles"),
                t.s("plan-free-feature-2", "Public Pages, Builds & Library"),
                t.s("plan-free-feature-3", "Standard support"),
            ],
        ),
        1 => (
            t.s("plan-starter-name", "Pro"),
            t.s("plan-starter-period", "/mo"),
            vec![
                t.s("plan-starter-feature-1", "Everything in Free"),
                t.s("plan-starter-feature-2", "All premium features"),
                t.s("plan-starter-feature-3", "RMH API access"),
                t.s("plan-starter-feature-4", "Priority support"),
            ],
        ),
        2 => (
            t.s("plan-pro-name", "Max"),
            t.s("plan-pro-period", "/mo"),
            vec![
                t.s("plan-pro-feature-1", "Everything in Pro"),
                t.s("plan-pro-feature-2", "Verified profile badge"),
                t.s("plan-pro-feature-3", "Early access to new tools"),
                t.s("plan-pro-feature-4", "Dedicated support"),
            ],
        ),
        _ => (
            t.s("plan-enterprise-name", "Enterprise"),
            "",
            vec![
                t.s("plan-enterprise-feature-1", "Everything in Max"),
                t.s("plan-enterprise-feature-2", "Seats for your team"),
                t.s("plan-enterprise-feature-3", "Custom contract & invoicing"),
                t.s("plan-enterprise-feature-4", "SLA & onboarding"),
            ],
        ),
    }
}

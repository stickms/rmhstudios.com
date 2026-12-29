//! Which pages stake coins (`lib/economy/risk-surfaces.ts`): a self-excluded member is offered none of them.

pub fn is_risk_surface(href: &str) -> bool {
    ["/predictions", "/wager"]
        .iter()
        .any(|base| href.strip_prefix(base).is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#'])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_coin_pages() {
        assert!(is_risk_surface("/predictions") && is_risk_surface("/wager/1"));
        assert!(!is_risk_surface("/wagers") && !is_risk_surface("/progress"));
    }
}

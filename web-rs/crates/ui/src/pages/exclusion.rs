//! Whether a member shut themselves out of money games, asked of the limits themselves (`readExclusionNotice`). The
//! viewer's `riskHidden` hides menus and gives up after a moment; a page that stakes coins asks this as well, and is
//! React's when the answer does not come.

use serde::Deserialize;

use super::Answers;
use super::wallet::now_ms;
use crate::dates::Moment;

pub const ASK: &str = "/api/settings/play-limits";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Limits {
    self_excluded_until: Option<String>,
}

/// From the answer at `index`: the moment the exclusion ends, if one runs. None when the answer is not one.
pub fn until(answers: &Answers, index: usize) -> Option<Option<Moment>> {
    let limits: Limits = answers.found(index)?;
    let Some(text) = limits.self_excluded_until else { return Some(None) };
    let until = Moment::read(&text)?;
    Some((until.ms() > now_ms()).then_some(until))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::Answer;

    fn answered(status: u16, body: &str) -> Answers {
        Answers(vec![Answer { status, body: body.as_bytes().into() }])
    }

    #[test]
    fn only_a_running_exclusion_counts() {
        let runs = |body| until(&answered(200, body), 0).map(|until| until.is_some());
        assert_eq!(runs(r#"{"selfExcludedUntil":"2999-01-01T00:00:00.000Z"}"#), Some(true));
        assert_eq!(runs(r#"{"selfExcludedUntil":"2000-01-01T00:00:00.000Z"}"#), Some(false));
        assert_eq!(runs(r#"{"selfExcludedUntil":null}"#), Some(false));
        assert_eq!(runs(r#"{"selfExcludedUntil":"soon"}"#), None);
        assert_eq!(until(&answered(500, ""), 0).map(|_| ()), None);
    }
}

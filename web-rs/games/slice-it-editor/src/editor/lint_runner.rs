//! When the linter runs (`lint-runner.ts`), on the page's thread: the newest request, after a quiet 300 ms. The page
//! asks `Cx::later` for [`LintRunner::schedule`]'s wait and then [`LintRunner::poll`]s.

use super::lint::{LintRequest, LintResult, run_lint};

pub const LINT_DEBOUNCE_MS: f64 = 300.0;

#[derive(Debug)]
pub struct LintRunner {
    pending: Option<LintRequest>,
    due: f64,
    /// The highest revision given out.
    delivered: i64,
}

impl Default for LintRunner {
    fn default() -> Self {
        Self { pending: None, due: 0.0, delivered: -1 }
    }
}

impl LintRunner {
    /// Replaces what waits. Gives the milliseconds after which to `poll`.
    pub fn schedule(&mut self, request: LintRequest, now: f64) -> f64 {
        self.pending = Some(request);
        self.due = now + LINT_DEBOUNCE_MS;
        LINT_DEBOUNCE_MS
    }

    /// The result, once the debounce has passed with no newer request.
    pub fn poll(&mut self, now: f64) -> Option<LintResult> {
        // A timer can fire a fraction early.
        if now + 1.0 < self.due { None } else { self.flush() }
    }

    /// Now, without the wait: what Publish calls.
    pub fn flush(&mut self) -> Option<LintResult> {
        let result = run_lint(&self.pending.take()?);
        if result.revision < self.delivered {
            return None;
        }
        self.delivered = result.revision;
        Some(result)
    }

    /// For a new document, whose revisions start again.
    pub fn dispose(&mut self) {
        *self = Self::default();
    }
}

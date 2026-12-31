//! `srs/grade.ts`: how an attempt becomes an FSRS grade.

pub use super::schedule::Grade;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Attempt {
    pub right: bool,
    /// Milliseconds to that first answer; None when not timed.
    pub ms: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradeTimes {
    pub fast_ms: f64,
    pub slow_ms: f64,
}

pub const STAFF_TIMES: GradeTimes = GradeTimes { fast_ms: 2000.0, slow_ms: 7000.0 };
pub const EAR_TIMES: GradeTimes = GradeTimes { fast_ms: 3500.0, slow_ms: 12000.0 };
pub const SPRINT_TIMES: GradeTimes = GradeTimes { fast_ms: 1500.0, slow_ms: 5000.0 };
pub const INTERVAL_TIMES: GradeTimes = GradeTimes { fast_ms: 3000.0, slow_ms: 10000.0 };

pub fn grade_attempt(a: Attempt, times: GradeTimes) -> Grade {
    if !a.right {
        return Grade::Again;
    }
    match a.ms {
        Some(ms) if ms.is_finite() && ms >= 0.0 => {
            if ms <= times.fast_ms {
                Grade::Easy
            } else if ms >= times.slow_ms {
                Grade::Hard
            } else {
                Grade::Good
            }
        }
        _ => Grade::Good,
    }
}

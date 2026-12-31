//! `lib/rmhmusic/learn/input/event-time.ts`: when a note was played, from the event's own `timeStamp` where that is
//! on the `performance.now()` clock, so that two notes queued behind a long task keep their own times.

pub const EVENT_TIME_TOLERANCE_MS: f64 = 1000.0;

pub fn event_time(stamp: f64, now: f64) -> f64 {
    if !stamp.is_finite() || stamp <= 0.0 || stamp > now || now - stamp > EVENT_TIME_TOLERANCE_MS { now } else { stamp }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_stamp_only_when_it_is_plausible() {
        assert_eq!(event_time(1000.0, 1180.0), 1000.0);
        assert_eq!(event_time(1179.5, 1180.0), 1179.5);
        assert_eq!(event_time(0.0, 500.0), 500.0);
        assert_eq!(event_time(f64::NAN, 500.0), 500.0);
        assert_eq!(event_time(1_763_300_000_000.0, 2000.0), 2000.0);
        assert_eq!(event_time(2000.0 - EVENT_TIME_TOLERANCE_MS - 1.0, 2000.0), 2000.0);
        assert_eq!(event_time(2050.0, 2000.0), 2000.0);
    }
}

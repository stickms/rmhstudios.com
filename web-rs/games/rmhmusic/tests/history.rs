//! The practice log's sums are those of the TypeScript (`trace/history.ts` writes what it says).

use rmhmusic::engine::history::*;
use serde_json::Value;

#[test]
fn the_same_weeks_and_days_as_script() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("data/history.json")).unwrap();
    assert_eq!(cases.len(), 40);
    for case in cases {
        let today = case["today"].as_str().unwrap();
        let first = case["firstDay"].as_i64().unwrap();
        let goal = case["dailyGoal"].as_i64().unwrap();
        let days: Vec<Day> = serde_json::from_value(case["days"].clone()).unwrap();
        let week = week_bounds(today, first);
        assert_eq!(week.start, case["week"]["start"].as_str().unwrap(), "{today} {first}");
        assert_eq!(week.end, case["week"]["end"].as_str().unwrap());
        assert_eq!(serde_json::to_value(&week.days).unwrap(), case["week"]["days"]);
        assert_eq!(week_minutes(&days, &week), case["minutes"].as_i64().unwrap(), "{today}");
        let (met, elapsed) = goal_met_days(&days, &week, goal, today);
        assert_eq!((Some(met), Some(elapsed)), (case["goal"]["met"].as_i64(), case["goal"]["elapsed"].as_i64()));
        assert_eq!(serde_json::to_value(week_days(&days, &week)).unwrap(), case["weekDays"]);
        assert_eq!(serde_json::to_value(heat_days(&days, today, 14)).unwrap(), case["heat"]);
    }
}

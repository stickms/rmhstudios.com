//! Plans that `planExam` itself made, over random topics and hours (`tests/plans.json`): the engine makes the same.

use rmhstudy::engine::exam::{Topic, plan_exam};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Case {
    today: String,
    exam_day: String,
    topics: Vec<(String, f64, f64)>,
    hours: Vec<f64>,
    days: Vec<(String, Vec<(String, f64)>)>,
    shortfall: f64,
}

#[test]
fn plans_are_the_typescripts() {
    let cases: Vec<Case> = serde_json::from_str(include_str!("plans.json")).unwrap();
    assert!(cases.len() > 100);
    for (at, case) in cases.into_iter().enumerate() {
        let topics: Vec<Topic> = case
            .topics
            .into_iter()
            .map(|(id, hours, confidence)| Topic { id, hours, confidence })
            .collect();
        let plan = plan_exam(&case.today, &case.exam_day, &topics, &case.hours);
        let days: Vec<_> = plan
            .days
            .into_iter()
            .map(|day| (day.date, day.blocks.into_iter().map(|b| (b.topic_id, b.minutes)).collect::<Vec<_>>()))
            .collect();
        assert_eq!(days, case.days, "case {at}");
        assert_eq!(plan.shortfall_hours, case.shortfall, "case {at}");
    }
}

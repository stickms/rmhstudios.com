//! The exam planner (`lib/rmhstudy/exam-planner.ts`), function for function: the same order of floating-point sums.

use serde::{Deserialize, Serialize};

use super::date;

const BLOCK_MIN: f64 = 30.0;
/// The `topicId` of the day before the exam.
pub const REVIEW: &str = "review";

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Topic {
    pub id: String,
    pub hours: f64,
    /// 0 (lost) to 1 (solid).
    pub confidence: f64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Block {
    pub topic_id: String,
    pub minutes: f64,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
pub struct PlanDay {
    pub date: String,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub days: Vec<PlanDay>,
    /// Hours of need that did not fit.
    pub shortfall_hours: f64,
}

fn need_hours(topic: &Topic) -> f64 {
    let c = topic.confidence.clamp(0.0, 1.0);
    topic.hours.max(0.0) * (1.0 - 0.5 * c)
}

fn capacity(hours_by_weekday: &[f64], day: &str) -> f64 {
    let weekday = date::parse(day).map_or(0, date::weekday) as usize;
    (hours_by_weekday.get(weekday).copied().unwrap_or(0.0) * 60.0 / BLOCK_MIN).floor() * BLOCK_MIN
}

/// `today` is the first study day; nothing is planned on `exam_day`. `hours_by_weekday` begins with Sunday.
pub fn plan_exam(today: &str, exam_day: &str, topics: &[Topic], hours_by_weekday: &[f64]) -> Plan {
    let mut dates = Vec::new();
    let mut day = today.to_owned();
    while day.as_str() < exam_day && dates.len() < 366 {
        dates.push(day.clone());
        let next = date::add(&day, 1);
        if next == day {
            break;
        }
        day = next;
    }
    // Minutes left, in the order a `Map` keeps: a repeated id keeps its place and takes the later value.
    let mut left: Vec<(&str, f64)> = Vec::new();
    for topic in topics {
        let minutes = need_hours(topic) * 60.0;
        match left.iter_mut().find(|(id, _)| *id == topic.id) {
            Some(had) => had.1 = minutes,
            None => left.push((&topic.id, minutes)),
        }
    }
    let mut days: Vec<PlanDay> = dates.into_iter().map(|date| PlanDay { date, blocks: Vec::new() }).collect();
    let review = days.len() >= 2;
    let study = days.len() - usize::from(review);
    for day in &mut days[..study] {
        let mut room = capacity(hours_by_weekday, &day.date);
        let mut last: Option<&str> = None;
        while room >= BLOCK_MIN {
            // Most need left first; not twice the same while another still needs time.
            let mut ranked: Vec<(usize, &str, f64)> = left
                .iter()
                .enumerate()
                .filter(|(_, (_, minutes))| *minutes > 0.0)
                .map(|(i, (id, minutes))| (i, *id, *minutes))
                .collect();
            ranked.sort_by(|a, b| b.2.total_cmp(&a.2));
            let Some(&(at, id, minutes)) = ranked.iter().find(|(_, id, _)| Some(*id) != last).or(ranked.first()) else {
                break;
            };
            let take = BLOCK_MIN.min((minutes / 5.0).ceil() * 5.0);
            match day.blocks.last_mut() {
                Some(block) if block.topic_id == id => block.minutes += take,
                _ => day.blocks.push(Block { topic_id: id.to_owned(), minutes: take }),
            }
            left[at].1 = minutes - take;
            room -= BLOCK_MIN;
            last = Some(id);
        }
    }
    if review && let Some(day) = days.last_mut() {
        let room = capacity(hours_by_weekday, &day.date);
        if room > 0.0 {
            day.blocks.push(Block { topic_id: REVIEW.to_owned(), minutes: room });
        }
    }
    let remaining = left.iter().fold(0.0, |sum, (_, minutes)| sum + minutes.max(0.0));
    Plan { days, shortfall_hours: f64::from(kit::js::round(remaining / 60.0 * 10.0)) / 10.0 }
}

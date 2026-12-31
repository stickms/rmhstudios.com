//! What the model answers and what is saved (`lib/rmhcalculator/types.ts`, `graphs-schema.ts`). The server has
//! validated all of it.

use serde::{Deserialize, Serialize};

use super::js;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Answer {
    pub result: String,
    pub exact: Option<String>,
    pub steps: Option<Vec<String>>,
    pub error: Option<String>,
}

/// `[x, y]`; y is null where the function is undefined.
pub type Point = (f64, Option<f64>);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Series {
    pub expression: String,
    pub points: Vec<Point>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub x_min: f64,
    pub x_max: f64,
    pub y_min: f64,
    pub y_max: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Graph {
    pub view: View,
    #[serde(default)]
    pub x_ticks: Vec<f64>,
    #[serde(default)]
    pub y_ticks: Vec<f64>,
    pub series: Vec<Series>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
}

/// `graph-compact.ts`: six significant digits, so that the largest result is under the save's body limit.
pub fn compact(graph: &Graph) -> Graph {
    let round = |v: f64| js::precision(v, 6).parse().unwrap_or(v);
    let mut out = graph.clone();
    for series in &mut out.series {
        for (x, y) in &mut series.points {
            *x = round(*x);
            *y = y.map(round);
        }
    }
    out
}

//! `lib/rebar-rutabaga/producers.ts`: the eleven producers. What is said about them is the kitchen page's.

use std::f64::consts::PI;

use crate::organic::js_round;

#[derive(Clone, Copy)]
pub struct Producer {
    pub id: &'static str,
    /// By road from Verkstadsgatan.
    pub km: u32,
    pub since: u32,
    /// Degrees clockwise from north.
    pub bearing: f64,
}

const fn producer(id: &'static str, km: u32, since: u32, bearing: f64) -> Producer {
    Producer { id, km, since, bearing }
}

pub const PRODUCERS: [Producer; 11] = [
    producer("birch", 45, 2021, 53.0),
    producer("oyster", 150, 2021, 341.0),
    producer("swede", 75, 2019, 166.0),
    producer("cod", 2, 2021, 270.0),
    producer("marrow", 90, 2022, 155.0),
    producer("lingon", 160, 2021, 9.0),
    producer("reindeer", 1100, 2022, 13.0),
    producer("cloud", 1000, 2021, 20.0),
    producer("rye", 110, 2021, 47.0),
    producer("beer", 30, 2021, 100.0),
    producer("coffee", 4, 2021, 250.0),
];

/// Where a producer's dot sits on the map: SVG units from Verkstadsgatan, y down.
pub fn producer_point(p: &Producer, km_max: f64, units: f64) -> (f64, f64) {
    let r = f64::from(p.km) / km_max * units;
    let a = p.bearing * PI / 180.0;
    (js_round(r * a.sin() * 100.0) / 100.0, js_round(-r * a.cos() * 100.0) / 100.0)
}

/// Label angles at least `gap` degrees apart, in bearing order: degrees by producer id.
pub fn fan_angles(items: &[Producer], gap: f64) -> Vec<(&'static str, f64)> {
    let mut sorted = items.to_vec();
    sorted.sort_by(|a, b| a.bearing.total_cmp(&b.bearing));
    let n = sorted.len();
    let mut ang: Vec<f64> = sorted.iter().map(|p| p.bearing).collect();
    for _ in 0..60 {
        let mut moved = false;
        for i in 0..n {
            let j = (i + 1) % n;
            let mut d = ang[j] - ang[i];
            if j == 0 {
                d += 360.0;
            }
            if d < gap {
                let push = (gap - d) / 2.0;
                ang[i] -= push;
                ang[j] += push;
                moved = true;
            }
        }
        if !moved {
            break;
        }
    }
    sorted.iter().zip(ang).map(|(p, a)| (p.id, (a + 360.0) % 360.0)).collect()
}

//! `lib/homes/rent-split.ts`: each room pays an even part of the shared share and, of the rest, by its points.

pub const FEATURES: [(&str, f64, &str, &str); 5] = [
    ("private-bath", 1.2, "pb", "bath"),
    ("balcony", 1.08, "ba", "balcony"),
    ("walk-in-closet", 1.05, "wc", "closet"),
    ("no-window", 0.8, "nw", "nowindow"),
    ("shared-wall-noise", 0.95, "sn", "noise"),
];

#[derive(Clone)]
pub struct Room {
    pub name: String,
    pub area: f64,
    /// Indexes into [`FEATURES`], in the order they were chosen.
    pub features: Vec<usize>,
}

pub struct Share {
    pub points: f64,
    pub shared: i64,
    pub private: i64,
}

/// Splits `total` cents by `weights`, summing exactly (largest remainder).
pub fn apportion(total: i64, weights: &[f64]) -> Vec<i64> {
    let sum: f64 = weights.iter().sum();
    if weights.is_empty() {
        return Vec::new();
    }
    let raw: Vec<f64> = weights
        .iter()
        .map(|w| if sum > 0.0 { total as f64 * w / sum } else { total as f64 / weights.len() as f64 })
        .collect();
    let mut floors: Vec<i64> = raw.iter().map(|r| r.floor() as i64).collect();
    let mut left = total - floors.iter().sum::<i64>();
    let mut order: Vec<usize> = (0..raw.len()).collect();
    order.sort_by(|a, b| (raw[*b] - raw[*b].floor()).total_cmp(&(raw[*a] - raw[*a].floor())).then(a.cmp(b)));
    for i in order {
        if left <= 0 {
            break;
        }
        floors[i] += 1;
        left -= 1;
    }
    floors
}

pub fn explain(total: i64, rooms: &[Room], shared: f64) -> Vec<Share> {
    if rooms.is_empty() || total <= 0 {
        return Vec::new();
    }
    let points: Vec<f64> =
        rooms.iter().map(|r| r.features.iter().fold(r.area.max(0.0), |p, f| p * FEATURES[*f].1)).collect();
    // `Math.round`, on a number that is never negative.
    let even = (total as f64 * shared.clamp(0.0, 1.0) + 0.5).floor() as i64;
    let shares = apportion(even, &vec![1.0; rooms.len()]);
    let private = apportion(total - even, &points);
    points
        .into_iter()
        .zip(shares)
        .zip(private)
        .map(|((points, shared), private)| Share { points, shared, private })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cents_add_up_to_the_rent() {
        let room = |area: f64, features: &[usize]| Room { name: String::new(), area, features: features.to_vec() };
        let shares = explain(240_000, &[room(150.0, &[0]), room(120.0, &[])], 0.3);
        let cents: Vec<i64> = shares.iter().map(|s| s.shared + s.private).collect();
        // 72,000 even; 168,000 by 180 and 120 points.
        assert_eq!(cents, [136_800, 103_200]);
        assert_eq!(apportion(100, &[1.0, 1.0, 1.0]), [34, 33, 33]);
    }
}

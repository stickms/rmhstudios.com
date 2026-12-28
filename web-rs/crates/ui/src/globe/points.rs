//! Where the destinations sit on the sphere. Both the physics and the server's first frame read it.

use super::math::{asin, cos, sin};

/// A destination fixed on the sphere, as direction cosines.
#[derive(Clone, Copy, PartialEq)]
pub struct Point {
    pub bx: f64,
    pub by: f64,
    pub bz: f64,
}

/// Fibonacci-sphere placement. Deterministic from the count, so the same list always puts the same destination on the
/// same face: this is navigation, and muscle memory is the point.
pub fn place_points(n: usize) -> Vec<Point> {
    const DEG: f64 = std::f64::consts::PI / 180.0;
    let golden = 180.0 * (3.0 - 5.0_f64.sqrt());
    (0..n)
        .map(|i| {
            let sin_lat = if n <= 1 { 0.0 } else { 1.0 - 2.0 * (i as f64 + 0.5) / n as f64 };
            let lat = asin(sin_lat);
            let lon = ((i as f64 * golden) % 360.0 - 180.0) * DEG;
            let cl = cos(lat);
            Point { bx: cl * sin(lon), by: -sin(lat), bz: cl * cos(lon) }
        })
        .collect()
}

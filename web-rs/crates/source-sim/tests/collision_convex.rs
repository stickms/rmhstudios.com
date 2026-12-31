//! world/convex.test.ts.

use source_sim::collision::convex::{PlaneSet, box_points, convex_hull, hull_planes};
use source_sim::math::{js, vec3};

fn inside_all(ps: &PlaneSet, x: f64, y: f64, z: f64) -> bool {
    ps.planes.iter().all(|p| p[0] * x + p[1] * y + p[2] * z - p[3] <= 1e-6)
}

#[test]
fn a_cube_with_interior_points_becomes_six_face_planes() {
    let mut points = box_points(vec3(-1.0, -2.0, -3.0), vec3(1.0, 2.0, 3.0));
    points.extend([0.0, 0.0, 0.0, 0.5, 0.5, 0.5, 0.0, 0.0, 2.9]);
    let hull = convex_hull(&points).unwrap();
    assert_eq!(hull.points.len() / 3, 8);
    assert_eq!(hull.triangles.len() / 3, 12);
    let ps = hull_planes(&hull);
    assert_eq!(ps.bevel.iter().filter(|b| !**b).count(), 6);
    // Every edge is axial, so no bevels are needed.
    assert_eq!(ps.planes.len(), 6);
    assert!(inside_all(&ps, 0.99, 1.99, 2.99));
    assert!(!inside_all(&ps, 1.01, 0.0, 0.0));
}

#[test]
fn every_point_is_contained_and_a_rotated_shape_gets_axial_and_edge_bevels() {
    let mut s: u64 = 7;
    let mut rnd = move || {
        s = s * 16807 % 2_147_483_647;
        s as f64 / 2_147_483_647.0 * 2.0 - 1.0
    };
    let mut points = Vec::new();
    for _ in 0..200 {
        let (x, y, z) = (rnd(), rnd(), rnd());
        if x + y + z < 0.5 {
            points.extend([x * 30.0, y * 30.0, z * 30.0]);
        }
    }
    let ps = hull_planes(&convex_hull(&points).unwrap());
    for p in points.as_chunks::<3>().0 {
        assert!(inside_all(&ps, p[0], p[1], p[2]));
    }
    let axial = ps.planes.iter().filter(|p| p[..3].iter().filter(|c| c.abs() == 1.0).count() == 1).count();
    assert!(axial >= 6);
    assert!(ps.bevel.contains(&true));
    for p in &ps.planes {
        assert!((js::hypot(&p[..3]) - 1.0).abs() < 1e-9);
    }
}

#[test]
fn degenerate_input_has_no_hull() {
    // A line, a square, a point.
    assert!(convex_hull(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 2.0, 0.0, 0.0, 3.0, 0.0, 0.0]).is_none());
    assert!(convex_hull(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0]).is_none());
    assert!(convex_hull(&[0.0, 0.0, 0.0]).is_none());
}

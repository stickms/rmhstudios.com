//! Values worked out from the TypeScript (`lib/datacenter/`).

use super::*;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn the_wireframe_is_the_typescripts() {
    let wf = wireframe(&CAMPUSES[0].hall, HOME_YAW, HOME_PITCH, 4, 4);
    assert_eq!(wf.wires.len(), 15);
    assert!((wf.height - 429.3).abs() < 0.05);
    assert!(close(wf.scale, 0.09570241102250383));
    let first = &wf.wires[0];
    assert_eq!(format!("{:.1},{:.1}", first.points[0].0, first.points[0].1), "12.0,173.9");
    assert_eq!(format!("{:.4}", first.depth), "0.2083");
    let last = &wf.wires[14];
    assert_eq!(format!("{:.1},{:.1}", last.points[0].0, last.points[0].1), "91.8,113.6");
    let (x, y) = wf.project(10.0, 2.0, 3.0);
    assert!(close(x, 566.8288188007042) && close(y, 219.8165188683908));
}

#[test]
fn the_figures_are_the_typescripts() {
    let lit: Vec<u32> = CAMPUSES.iter().map(|c| racks(c).lit).collect();
    assert_eq!(lit, [592, 328, 262, 216, 106, 98]);
    let stretch: Vec<u32> = CAMPUSES.iter().map(|c| code_stretch(&c.hall)).collect();
    assert_eq!(stretch, [144, 113, 81, 127, 85, 62]);
    assert_eq!(total_mw(), 148);
    assert!(close(weighted(|c| c.pue), 1.1164864864864863));
    assert!(close(weighted(|c| c.wue), 0.3108108108108108));
    assert!(close(weighted(|c| c.renewable), 0.9094594594594594));
}

#[test]
fn routes_are_the_typescripts() {
    let relay = best_route(1, 2);
    assert_eq!((relay.ms, relay.path, relay.relayed), (183, vec![1, 3, 2], true));
    let relay = best_route(3, 5);
    assert_eq!((relay.ms, relay.path), (195, vec![3, 1, 5]));
    let direct = best_route(0, 1);
    assert_eq!((direct.ms, direct.relayed), (68, false));
}

#[test]
fn credits_and_temperatures_are_the_typescripts() {
    let month = availability(180.0, 30.0);
    assert!(close(month, 0.9999305555555555));
    assert!(close(credit_for(month), 0.1));
    assert!(close(hall_summary(0).0, 42.3) && close(hall_summary(0).1, 2.0 / 3.0));
    assert!(close(hall_summary(1).0, 25.6) && close(hall_summary(2).0, 25.9));
    assert_eq!(iron_rgb(24.9), [164, 43, 106]);
    assert_eq!(iron_rgb(42.3), [255, 230, 179]);
    assert_eq!(altitude_km(4.2), 20390);
    assert_eq!(distance_at(&[4.2, 1.95, 2.7], 0.0), 4.2);
    assert!(close(distance_at(&[4.2, 1.95, 2.7], 2.0), 2.7));
}

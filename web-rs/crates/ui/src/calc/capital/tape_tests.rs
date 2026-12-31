//! The values are what `tape-math.ts` and `track.ts` give for the same arguments.

use super::*;

const BLOCKS: [Block; 5] = [(100.0, 400.0), (900.0, 1300.0), (1310.0, 1500.0), (2000.0, 2100.0), (2600.0, 4200.0)];
const STOPS: [f64; 6] = [0.0, 700.0, 1000.0, 1400.0, 2600.0, 4000.0];
const PAGES: Pages = Pages { origin: 100.0, pitch: 420.0, end: 3000.0 };

fn items() -> Vec<Item> {
    vec![
        Item { top: 0.0, h: Some(220.0), tick: Some("A".into()), x: Some(2023.0) },
        Item { top: 250.0, h: Some(200.0), tick: Some("B".into()), x: Some(2024.0) },
        Item { top: 480.0, h: Some(180.0), tick: Some("C".into()), x: Some(2025.0) },
        Item { top: 690.0, h: Some(150.0), tick: Some("D".into()), x: Some(2026.0) },
        Item { top: 870.0, h: Some(90.0), tick: Some("E".into()), x: None },
    ]
}

fn stack() -> Stack {
    Stack {
        start: 1000.0,
        run: 1302.0,
        over: 662.0,
        win: 500.0,
        items: items(),
        shifts: Some(vec![0.0, 222.0, 452.0, 662.0, 662.0]),
        hold: 640.0,
        tail: 1,
        gap: 640.0,
        keep: Some(vec![true, false, true, false, true]),
        ..Stack::default()
    }
}

fn staged() -> Stack {
    Stack { keep: None, stage: true, hold: 1280.0, gap: 1280.0, ..stack() }
}

fn laid() -> Vec<Cell> {
    layout_cells(&cells_of_stops(&[0.0, 100.0, 120.0, 900.0, 2000.0], 2000.0), 120.0, 12.0)
}

fn close(got: impl AsRef<[f64]>, want: impl AsRef<[f64]>) {
    let (got, want) = (got.as_ref(), want.as_ref());
    assert!(got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6), "{got:?} != {want:?}");
}

#[test]
fn as_the_typescript_has_it() {
    close(shifts(&items(), 960.0, 500.0, 32.0), vec![0.0, 222.0, 452.0, 662.0, 662.0]);
    close([over(960.0, 500.0, 870.0, false)], [870.0]);
    close([tail(&[0.0, 222.0, 460.0, 460.0, 460.0]) as f64], [2.0]);
    close(item_stops(&stack()), vec![1452.0, 1662.0]);
    close(item_stops(&staged()), vec![1007.3776435045318, 1015.0211480362537, 1022.0, 2302.0]);
    close([stack_current(&stack(), 0.0) as f64], [0.0]);
    close([stack_at(&stack(), 0.0)], [0.0]);
    close([reveal_in_stack(480.0, 660.0, &stack(), 0.0, 72.0)], [1232.0]);
    close([stack_progress(0.0, &stack())], vec![0.0]);
    close([stack_current(&stack(), 1000.0) as f64], [0.0]);
    close([stack_at(&stack(), 1000.0)], [0.0]);
    close([reveal_in_stack(480.0, 660.0, &stack(), 1000.0, 72.0)], [1232.0]);
    close([stack_progress(1000.0, &stack())], vec![0.0]);
    close([stack_current(&stack(), 1100.0) as f64], [0.0]);
    close([stack_at(&stack(), 1100.0)], [0.45045045045045046]);
    close([reveal_in_stack(480.0, 660.0, &stack(), 1100.0, 72.0)], [1232.0]);
    close([stack_progress(1100.0, &stack())], vec![0.1510574018126888]);
    close([stack_current(&stack(), 1250.0) as f64], [1.0]);
    close([stack_at(&stack(), 1250.0)], [1.1217391304347826]);
    close([reveal_in_stack(480.0, 660.0, &stack(), 1250.0, 72.0)], [1250.0]);
    close([stack_progress(1250.0, &stack())], vec![0.3776435045317221]);
    close([stack_current(&stack(), 1400.0) as f64], [2.0]);
    close([stack_at(&stack(), 1400.0)], [1.7739130434782608]);
    close([reveal_in_stack(480.0, 660.0, &stack(), 1400.0, 72.0)], [1400.0]);
    close([stack_progress(1400.0, &stack())], vec![0.6042296072507553]);
    close([stack_current(&stack(), 1700.0) as f64], [3.0]);
    close([stack_at(&stack(), 1700.0)], [3.059375]);
    close([reveal_in_stack(480.0, 660.0, &stack(), 1700.0, 72.0)], [1408.0]);
    close([stack_progress(1700.0, &stack())], vec![1.0]);
    close([stack_current(&stack(), 2100.0) as f64], [4.0]);
    close([stack_at(&stack(), 2100.0)], [3.684375]);
    close([reveal_in_stack(480.0, 660.0, &stack(), 2100.0, 72.0)], [1408.0]);
    close([stack_progress(2100.0, &stack())], vec![1.0]);
    close([stack_current(&stack(), 3000.0) as f64], [4.0]);
    close([stack_at(&stack(), 3000.0)], [4.0]);
    close([reveal_in_stack(480.0, 660.0, &stack(), 3000.0, 72.0)], [1408.0]);
    close([stack_progress(3000.0, &stack())], vec![1.0]);
    close([f64::from(edge_cost(0.0, 800.0, &BLOCKS))], [0.0]);
    close([clean_stop(0.0, -200.0, 200.0, 800.0, &BLOCKS)], [0.0]);
    close([panel_stop(0.0, -100.0, 100.0, -300.0, 300.0, 800.0, &BLOCKS, 50.0)], [0.0]);
    close([next_stop(&STOPS, 0.0, 4000.0, 640.0, Some((800.0, &BLOCKS[..])))], [700.0]);
    close([previous_stop(&STOPS, 1500.0, 640.0, Some((800.0, &BLOCKS[..])))], [1400.0]);
    close([f64::from(edge_cost(90.0, 800.0, &BLOCKS))], [0.0]);
    close([clean_stop(90.0, -110.0, 290.0, 800.0, &BLOCKS)], [90.0]);
    close([panel_stop(90.0, -10.0, 190.0, -210.0, 390.0, 800.0, &BLOCKS, 140.0)], [90.0]);
    close([next_stop(&STOPS, 90.0, 4000.0, 640.0, Some((800.0, &BLOCKS[..])))], [700.0]);
    close([previous_stop(&STOPS, 1590.0, 640.0, Some((800.0, &BLOCKS[..])))], [1400.0]);
    close([f64::from(edge_cost(350.0, 800.0, &BLOCKS))], [3.0]);
    close([clean_stop(350.0, 150.0, 550.0, 800.0, &BLOCKS)], [502.0]);
    close([panel_stop(350.0, 250.0, 450.0, 50.0, 650.0, 800.0, &BLOCKS, 400.0)], [502.0]);
    close([next_stop(&STOPS, 350.0, 4000.0, 640.0, Some((800.0, &BLOCKS[..])))], [700.0]);
    close([previous_stop(&STOPS, 1850.0, 640.0, Some((800.0, &BLOCKS[..])))], [1400.0]);
    close([f64::from(edge_cost(700.0, 800.0, &BLOCKS))], [0.0]);
    close([clean_stop(700.0, 500.0, 900.0, 800.0, &BLOCKS)], [700.0]);
    close([panel_stop(700.0, 600.0, 800.0, 400.0, 1000.0, 800.0, &BLOCKS, 750.0)], [700.0]);
    close([next_stop(&STOPS, 700.0, 4000.0, 640.0, Some((800.0, &BLOCKS[..])))], [1000.0]);
    close([previous_stop(&STOPS, 2200.0, 640.0, Some((800.0, &BLOCKS[..])))], [1400.0]);
    close([f64::from(edge_cost(950.0, 800.0, &BLOCKS))], [2.0]);
    close([clean_stop(950.0, 750.0, 1150.0, 800.0, &BLOCKS)], [892.0]);
    close([panel_stop(950.0, 850.0, 1050.0, 650.0, 1250.0, 800.0, &BLOCKS, 1000.0)], [892.0]);
    close([next_stop(&STOPS, 950.0, 4000.0, 640.0, Some((800.0, &BLOCKS[..])))], [1000.0]);
    close([previous_stop(&STOPS, 2450.0, 640.0, Some((800.0, &BLOCKS[..])))], [1810.0]);
    close([f64::from(edge_cost(1305.0, 800.0, &BLOCKS))], [0.0]);
    close([clean_stop(1305.0, 1105.0, 1505.0, 800.0, &BLOCKS)], [1305.0]);
    close([panel_stop(1305.0, 1205.0, 1405.0, 1005.0, 1605.0, 800.0, &BLOCKS, 1355.0)], [1305.0]);
    close([next_stop(&STOPS, 1305.0, 4000.0, 640.0, Some((800.0, &BLOCKS[..])))], [1400.0]);
    close([previous_stop(&STOPS, 2805.0, 640.0, Some((800.0, &BLOCKS[..])))], [2600.0]);
    close([f64::from(edge_cost(1900.0, 800.0, &BLOCKS))], [0.0]);
    close([clean_stop(1900.0, 1700.0, 2100.0, 800.0, &BLOCKS)], [1900.0]);
    close([panel_stop(1900.0, 1800.0, 2000.0, 1600.0, 2200.0, 800.0, &BLOCKS, 1950.0)], [1900.0]);
    close([next_stop(&STOPS, 1900.0, 4000.0, 640.0, Some((800.0, &BLOCKS[..])))], [2600.0]);
    close([previous_stop(&STOPS, 3400.0, 640.0, Some((800.0, &BLOCKS[..])))], [2600.0]);
    close([f64::from(edge_cost(2050.0, 800.0, &BLOCKS))], [2.0]);
    close([clean_stop(2050.0, 1850.0, 2250.0, 800.0, &BLOCKS)], [1992.0]);
    close([panel_stop(2050.0, 1950.0, 2150.0, 1750.0, 2350.0, 800.0, &BLOCKS, 2100.0)], [2100.0]);
    close([next_stop(&STOPS, 2050.0, 4000.0, 640.0, Some((800.0, &BLOCKS[..])))], [2600.0]);
    close([previous_stop(&STOPS, 3550.0, 640.0, Some((800.0, &BLOCKS[..])))], [2910.0]);
    close(
        merge_stops(&[0.0, 100.0, 900.0, 1000.0, 2000.0], &[1000.0], 800.0, &BLOCKS, &BLOCKS),
        vec![0.0, 900.0, 1000.0, 2000.0],
    );
    close(
        rest_padding(&[0.0, 880.0, 2000.0], &[], 800.0, &BLOCKS, &BLOCKS, &[(900.0, 1300.0, 48.0)]),
        vec![0.0, 852.0, 2000.0],
    );
    close(ground_snaps(1000.0, 800.0, &[1100.0, 2400.0], 4000.0, 1.0), vec![1100.0, 300.0]);
    close(ground_snaps(1000.0, 800.0, &[1100.0, 2400.0], 4000.0, -1.0), vec![300.0, 1100.0]);
    close(ground_snaps(1700.0, 800.0, &[1100.0, 2400.0], 4000.0, 1.0), vec![2400.0, 1600.0]);
    close(ground_snaps(2300.0, 800.0, &[1100.0, 2400.0], 4000.0, -1.0), vec![1600.0, 2400.0]);
    assert_eq!(page_hop(1.0, 0.0, 960.0, 1200.0, &PAGES), Some(940.0));
    assert_eq!(page_hop(1.0, 100.0, 960.0, 1200.0, &PAGES), Some(940.0));
    assert_eq!(page_hop(1.0, 1360.0, 960.0, 1200.0, &PAGES), Some(1780.0));
    assert_eq!(page_hop(-1.0, 1360.0, 960.0, 1200.0, &PAGES), Some(520.0));
    assert_eq!(page_hop(-1.0, 100.0, 960.0, 1200.0, &PAGES), None);
    close([travel_duration(3840.0, 1280.0)], [0.9]);
    close([travel_duration(100.0, 1280.0)], [0.45]);
    close([reveal_by(1200.0, 1400.0, 1280.0, 32.0)], [152.0]);
    close(
        layout_cells(&cells_of_stops(&[0.0, 100.0, 120.0, 900.0, 2000.0], 2000.0), 120.0, 12.0)
            .iter()
            .flat_map(|c| [c.x, c.w])
            .collect::<Vec<_>>(),
        vec![
            0.0,
            12.0,
            15.0,
            12.0,
            30.0,
            17.77777777777778,
            50.77777777777778,
            41.77777777777778,
            95.55555555555556,
            24.444444444444446,
        ],
    );
    close([x_of_fraction(&laid(), 0.4)], [63.66666666666667]);
    close([fraction_of_x(&laid(), 77.0)], [0.55]);
    close([big_step(&STOPS, 710.0, 1.0)], [2600.0]);
    close([first_stop_of(&STOPS, 1500.0, 380.0)], [1400.0]);
}

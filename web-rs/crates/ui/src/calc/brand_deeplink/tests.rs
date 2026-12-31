//! The numbers on the right are the TypeScript's own (`components/deeplink/math/`), run on the same inputs.

use super::scene::{Module, Params, build};
use super::signal::{Rng, chance_threshold};
use super::{fixed, glossary, kalman, raster};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-7, "{a} is not {b}");
}

#[test]
fn the_seeded_generator_is_mulberry32() {
    let mut rand = Rng::new(7);
    near(rand.next(), 0.011704753153026104);
    near(rand.next(), 0.06195825757458806);
}

#[test]
fn the_decoder_is_the_one_the_page_was_drawn_with() {
    let demo = kalman::demo(7, 32);
    near(demo.r2, 0.7170203921803273);
    near(demo.truth[20], -0.03610000000000001);
    near(demo.decoded[20], 0.04704411156892347);
    near(demo.decoded[599], -0.6338378130800492);
    near(kalman::demo(3, 8).r2, 0.39737706107007803);
}

#[test]
fn the_strip_chart_has_the_same_spikes() {
    let field = raster::spike_field(7, 64, 30.0);
    assert_eq!(field.iter().map(Vec::len).sum::<usize>(), 19_192);
    assert_eq!(field[0].len(), 446);
    near(f64::from(field[0][0]), 0.005464209243655205);
    near(f64::from(field[63][field[63].len() - 1]), 29.97739028930664);
}

#[test]
fn the_screen_draws_what_the_typescript_computes() {
    near(chance_threshold(60, 2), 0.6166666666666667);
    near(chance_threshold(100, 4), 0.33);
    let p = Params::default();
    let at = |module, a: f32, b: f32| {
        let scene = build(module, &p);
        assert!((scene.main[50] - a).abs() < 1e-6 && (scene.main[200] - b).abs() < 1e-6);
        scene
    };
    assert_eq!(at(Module::Itr, 0.0, 0.549_751_5).cursors[0].1, "P 85%");
    at(Module::Nyq, 0.039_577_95, 0.038_313_683);
    assert_eq!(at(Module::Noise, 0.457_389_35, 0.914_778_7).cursors[0].1, "Δf 10 kHz");
    let chance = at(Module::Chance, 0.119_683_17, 0.001_265_031_2);
    assert_eq!(chance.cursors[1].1, "p<.05 61.7%");
    assert_eq!(chance.x_ticks.iter().map(|t| t.1.as_str()).collect::<Vec<_>>(), ["24", "39", "53", "68", "82"]);
    at(Module::Dec, 0.730_238_4, 0.255_467_06);
}

#[test]
fn a_fixed_number_is_written_as_to_fixed_writes_it() {
    assert_eq!(fixed(-0.001, 2), "0.00");
    assert_eq!(fixed(-0.25, 1), "-0.2");
}

#[test]
fn a_definition_points_to_the_headwords_it_uses() {
    let terms = [
        ("Brain–computer interface (BCI)", "A system."),
        ("Decoder", "What a BCI uses; see drift."),
        ("Drift (non-stationarity)", "Change that decoders meet."),
        ("Écart", "Nothing."),
    ];
    assert_eq!(glossary::see_also(&terms), [vec![], vec![0, 2], vec![1], vec![]]);
    assert_eq!(glossary::letter_of("Écart"), "E");
    assert!(glossary::sort_key("ECoG") < glossary::sort_key("EEG"));
    assert!(glossary::sort_key("R² (x)") < glossary::sort_key("ReFIT"));
    assert!(glossary::sort_key("Écart") < glossary::sort_key("ECoG"));
}

#[test]
fn the_walk_is_slower_as_it_comes_to_a_room() {
    let rests = [2.0, 12.0, 32.0];
    near(super::walk_to_s(0.0, &rests), 2.0);
    near(super::walk_to_s(0.5, &rests), 7.0);
    near(super::walk_to_s(0.25, &rests), 2.0 + 10.0 * (0.25 + (0.15625 - 0.25) * 0.4));
    near(super::walk_to_s(9.0, &rests), 32.0);
}

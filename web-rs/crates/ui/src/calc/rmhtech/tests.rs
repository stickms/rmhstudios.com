//! The values are what `lib/adaptive-intelligence/neuro.ts` and `neuro-sheet.ts` give.

use super::neuro::*;

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-7 * b.abs().max(1.0)
}

fn sum(values: &[f64]) -> f64 {
    values.iter().sum()
}

#[test]
fn integrate_and_fire() {
    let trace = lif_trace(1.2, 100.0, 0.1);
    assert!(near(lif_rate(0.8), 46.26077602977085));
    assert_eq!((trace.spikes.len(), trace.t.len()), (7, 201));
    assert!(near(sum(&trace.v), -12196.693207077456));
}

#[test]
fn hodgkin_huxley() {
    let g = hh_gates(10.0, 40.0, 0.025);
    assert_eq!((g.spikes.len(), g.v.len()), (3, 401));
    assert!(near(g.spikes[0], 1.900943886875783));
    assert!(near(sum(&g.v), -22038.23262862537) && near(sum(&g.m), 83.99416748494659));
}

#[test]
fn izhikevich_and_its_phase_plane() {
    let chattering = izhikevich(IZHIKEVICH_KINDS[2], 10.0, 200.0);
    assert!(near(sum(&chattering.trace.v), -22055.90931019173));
    let regular = izhikevich(IZHIKEVICH_KINDS[0], 10.0, 200.0);
    assert_eq!(regular.phase_v.len(), 406);
    assert!(near(sum(&regular.phase_v), -26352.59977666818) && near(sum(&regular.phase_u), -1828.883982806026));
}

#[test]
fn two_compartments() {
    let run = two_compartment_run(700.0, 100.0);
    assert_eq!(run.spikes.len(), 3);
    assert!(near(sum(&run.soma), -11790.645176396854) && near(sum(&run.dendrite), -8726.33807133333));
    assert!(near(two_compartment_rheobase(), 500.0));
}

#[test]
fn rates() {
    let points = rate_fixed_points(10.0);
    assert_eq!(points.len(), 1);
    assert!(near(points[0].0, 99.7477091376894) && points[0].1);
    assert!(near(sum(&rate_trace(10.0, 0.0, 100.0).1), 14959.740427750672));
}

#[test]
fn the_miniature_network_spikes_as_the_typescript_does() {
    let raster = brunel_raster(Brunel::MINI);
    assert_eq!(raster.spikes.len(), 3325);
    assert!(near(raster.rate, 11.586666666666668) && near(raster.cv, 0.4929946924666394));
    assert!(near(raster.spikes[100].0, 3.2) && raster.spikes[100].1 == 653);
    assert!(near(raster.spikes[3324].0, 299.8) && raster.spikes[3324].1 == 435);
}

#[test]
fn a_coordinate_is_written_as_javascript_writes_it() {
    assert_eq!(super::plot::tenth(12.0), "12");
    assert_eq!(super::plot::tenth(12.34), "12.3");
    assert_eq!(super::plot::tenth(-0.25), "-0.2");
}

#[test]
fn the_published_hashes_are_the_chain_of_the_published_lines() {
    let rows = [
        ["1", "hh-dt-0.025", "hh@1d6c…b30", "rk4 dt=0.025ms I=10uA/cm2 T=40ms", "spikes ee14…7a2"],
        ["2", "ce302-ens-014", "graph@2be5…91a", "rk4 dt=0.5ms w~U(0,2) tau~U(5,50)ms seed 14", "state 9ac2…f60"],
        ["3", "pd14-full", "pd14@77a9…e12", "exact dt=0.1ms 64 ranks seed 55", "spikes c93f…a01"],
        ["4", "b2000-g5-eta2", "lif@4e1a…0c7", "expEuler dt=0.1ms g=5 eta=2 seed 2000", "spikes 51d0…b9e"],
        ["5", "b2000-g5-eta2-half", "lif@4e1a…0c7", "expEuler dt=0.05ms g=5 eta=2 seed 2000", "spikes 0b7e…d42"],
        ["6", "b2000-g5-eta2-s2001", "lif@4e1a…0c7", "expEuler dt=0.1ms g=5 eta=2 seed 2001", "spikes a4c9…1fe"],
        ["7", "nm-port-8bit", "lif@4e1a…0c7", "chip dt=1ms weights 8 bit round-to-nearest", "spikes 3e88…c05"],
        ["8", "nm-port-4bit", "lif@4e1a…0c7", "chip dt=1ms weights 4 bit round-to-nearest", "spikes d150…8aa"],
    ]
    .map(|row| row.map(String::from));
    assert_eq!(super::ledger::chain(&rows), super::ledger::HASHES);
}

#[test]
fn two_runs_are_judged_as_the_typescript_judges_them() {
    let reference = brunel_raster(Brunel::MINI);
    let half = brunel_raster(Brunel { dt: 0.05, ..Brunel::MINI }).spikes;
    let shifted = super::agreement::jitter_spikes(&reference.spikes, 1.5, 300.0);
    for (candidate, share, matched, rate, cv) in [
        (half, 0.03759398496240601, 125, 8.32, 0.4121429849077633),
        (shifted, 0.677593984962406, 2253, 11.573333333333334, 0.4909226547744316),
    ] {
        let v = super::agreement::judge(&reference, 300.0, &candidate);
        assert!(!v.bit && v.stat_ok && near(v.share, share));
        assert_eq!(v.matched.iter().filter(|m| **m).count(), matched);
        assert!(near(v.rates.1, rate) && near(v.cvs.1, cv));
    }
}

#[test]
fn the_microcircuit_costs_what_the_page_says() {
    use super::compute::*;
    let e = estimate(&Input {
        neurons: 77_169.0,
        synapses_per_neuron: 3_900.0,
        rate_hz: 3.0,
        dt_ms: 0.1,
        flop_per_update: 10.0,
        flop_per_event: 10.0,
        bytes_per_synapse: 8.0,
        bytes_per_neuron: 64.0,
        bytes_per_spike: 8.0,
        ranks: 64.0,
    });
    let said = [si(e.flop, "FLOP/s"), si(e.memory_bytes, "B"), si(e.synapses, ""), si(e.comm_bytes, "B/s")];
    assert_eq!(said, ["16.7 GFLOP/s", "2.41 GB", "301 M", "119 MB/s"]);
}

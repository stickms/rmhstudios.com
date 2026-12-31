//! `lib/adaptive-intelligence/compute.ts`: what a network costs to run.

#[derive(Clone, Copy)]
pub struct Input {
    pub neurons: f64,
    pub synapses_per_neuron: f64,
    pub rate_hz: f64,
    pub dt_ms: f64,
    pub flop_per_update: f64,
    pub flop_per_event: f64,
    pub bytes_per_synapse: f64,
    pub bytes_per_neuron: f64,
    pub bytes_per_spike: f64,
    pub ranks: f64,
}

pub struct Estimate {
    pub synapses: f64,
    pub memory_bytes: f64,
    pub updates: f64,
    pub events: f64,
    pub flop: f64,
    pub spikes: f64,
    pub comm_bytes: f64,
}

pub fn estimate(i: &Input) -> Estimate {
    let synapses = i.neurons * i.synapses_per_neuron;
    let updates = i.neurons * (1000.0 / i.dt_ms);
    let events = synapses * i.rate_hz;
    let spikes = i.neurons * i.rate_hz;
    Estimate {
        synapses,
        memory_bytes: synapses * i.bytes_per_synapse + i.neurons * i.bytes_per_neuron,
        updates,
        events,
        flop: updates * i.flop_per_update + events * i.flop_per_event,
        spikes,
        comm_bytes: spikes * i.bytes_per_spike * i.ranks.min(i.synapses_per_neuron).max(0.0),
    }
}

/// Three significant figures with an SI prefix.
pub fn si(value: f64, unit: &str) -> String {
    const SI: [&str; 8] = ["", "k", "M", "G", "T", "P", "E", "Z"];
    if !value.is_finite() || value <= 0.0 {
        return format!("0 {unit}");
    }
    let at = (value.log10() / 3.0).floor().clamp(0.0, 7.0) as i32;
    let scaled = value / 10f64.powi(at * 3);
    let digits = if scaled >= 100.0 {
        0
    } else if scaled >= 10.0 {
        1
    } else {
        2
    };
    format!("{scaled:.digits$} {}{unit}", SI[at as usize])
}

//! The glossary's terms (`data/glossary.ts`), generated from it.

use crate::i18n::use_t;

/// `(id, headword, definition)`, in the page's language.
pub fn terms() -> Vec<(&'static str, &'static str, &'static str)> {
    let t = use_t("c-deeplink");
    vec![
        ("aliasing", t.s("gl.aliasing.term", "Aliasing"), t.s("gl.aliasing.def", "A component above half the sampling rate that reappears, after sampling, at a lower frequency it cannot be told apart from.")),
        ("bci", t.s("gl.bci.term", "Brain–computer interface (BCI)"), t.s("gl.bci.def", "A system that turns recorded brain activity into commands for a device, without the usual output pathways of nerves and muscles.")),
        ("binning", t.s("gl.binning.term", "Binning"), t.s("gl.binning.def", "Counting events in consecutive fixed windows (often 10–100 ms) to make a time series a decoder can read.")),
        ("car", t.s("gl.car.term", "Common average reference"), t.s("gl.car.def", "Subtracting the mean of all channels from each channel, which removes interference shared across them.")),
        ("chance", t.s("gl.chance.term", "Chance level"), t.s("gl.chance.def", "The accuracy a classifier could reach by guessing. For a finite test set the level to beat is higher than 1/classes.")),
        ("circularity", t.s("gl.circularity.term", "Circular analysis"), t.s("gl.circularity.def", "Using the same data to select features and to test them, which inflates the result. Also called double dipping.")),
        ("closed-loop", t.s("gl.closed-loop.term", "Closed loop"), t.s("gl.closed-loop.def", "Operation in which the user sees the decoded output and responds to it, so user and decoder adapt to each other.")),
        ("cosine-tuning", t.s("gl.cosine-tuning.term", "Cosine tuning"), t.s("gl.cosine-tuning.def", "A model in which a neuron’s firing rate varies with the cosine of the angle between movement direction and its preferred direction.")),
        ("decoder", t.s("gl.decoder.term", "Decoder"), t.s("gl.decoder.def", "The algorithm that maps neural features to an output variable such as cursor velocity or a selected character.")),
        ("drift", t.s("gl.drift.term", "Drift (non-stationarity)"), t.s("gl.drift.def", "Change over time in the relation between recorded activity and the decoded variable, from recording changes or neural adaptation.")),
        ("ecog", t.s("gl.ecog.term", "ECoG"), t.s("gl.ecog.def", "Electrocorticography: field potentials recorded by electrodes on the surface of the cortex, between scalp EEG and penetrating arrays in resolution.")),
        ("eeg", t.s("gl.eeg.term", "EEG"), t.s("gl.eeg.def", "Electroencephalography: potentials recorded from the scalp, non-invasive and spatially blurred.")),
        ("itr", t.s("gl.itr.term", "Information transfer rate (ITR)"), t.s("gl.itr.def", "Bits conveyed per unit time, usually by the Wolpaw formula, which assumes equiprobable targets and uniformly spread errors.")),
        ("kalman", t.s("gl.kalman.term", "Kalman filter"), t.s("gl.kalman.def", "The optimal estimator for a linear system with Gaussian noise: it predicts the state from its dynamics and corrects the prediction with each observation.")),
        ("latent", t.s("gl.latent.term", "Latent dynamics"), t.s("gl.latent.def", "A low-dimensional state, inferred from many neurons, whose evolution over time is modelled directly.")),
        ("leakage", t.s("gl.leakage.term", "Leakage"), t.s("gl.leakage.def", "Information from the test set reaching training, for example through random splits of correlated time bins.")),
        ("lfp", t.s("gl.lfp.term", "Local field potential (LFP)"), t.s("gl.lfp.def", "The low-frequency part of the extracellular signal, dominated by synaptic currents near the electrode.")),
        ("mad", t.s("gl.mad.term", "Median-based noise estimate"), t.s("gl.mad.def", "median(|x|)/0.6745: the standard deviation of Gaussian noise, estimated in a way large spikes barely affect.")),
        ("nyquist", t.s("gl.nyquist.term", "Nyquist rate"), t.s("gl.nyquist.def", "Twice the highest frequency in a band-limited signal; sampling faster than this preserves it.")),
        ("refit", t.s("gl.refit.term", "ReFIT"), t.s("gl.refit.def", "Recalibrated feedback intention-trained Kalman filter: a decoder refitted on closed-loop data whose velocity labels are rotated towards the target.")),
        ("r2", t.s("gl.r2.term", "R² (coefficient of determination)"), t.s("gl.r2.def", "One minus the ratio of residual to total variance; 1 is perfect, 0 is no better than the mean, and it can be negative.")),
        ("snr", t.s("gl.snr.term", "Signal-to-noise ratio (SNR)"), t.s("gl.snr.def", "The ratio of signal to noise power, in decibels 10 log₁₀ of the power ratio or 20 log₁₀ of the amplitude ratio.")),
        ("sorting", t.s("gl.sorting.term", "Spike sorting"), t.s("gl.sorting.def", "Assigning detected spikes to putative neurons by waveform shape and timing.")),
        ("threshold", t.s("gl.threshold.term", "Threshold crossing"), t.s("gl.threshold.def", "A detected event where the filtered signal passes a set multiple of the noise level; often decoded without sorting.")),
        ("wilson", t.s("gl.wilson.term", "Wilson interval"), t.s("gl.wilson.def", "A confidence interval for a proportion that behaves well near 0 and 1 and for small samples, unlike the normal approximation.")),
    ]
}

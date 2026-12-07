/** The glossary: the terms the site uses, each defined in a sentence or two, as specimens in a drawer. */
import { useTranslation } from 'react-i18next';
import { usePageMotion } from '../motion/usePageMotion';
import { NextPlates, PageHero, SectionHead } from '../shared';

interface Term {
  id: string;
  term: string;
  def: string;
}

function useTerms(): Term[] {
  const { t } = useTranslation('c-deeplink');
  return [
    { id: 'aliasing', term: t('gl.aliasing.term', { defaultValue: 'Aliasing' }), def: t('gl.aliasing.def', { defaultValue: 'A component above half the sampling rate that reappears, after sampling, at a lower frequency it cannot be told apart from.' }) },
    { id: 'bci', term: t('gl.bci.term', { defaultValue: 'Brain–computer interface (BCI)' }), def: t('gl.bci.def', { defaultValue: 'A system that turns recorded brain activity into commands for a device, without the usual output pathways of nerves and muscles.' }) },
    { id: 'binning', term: t('gl.binning.term', { defaultValue: 'Binning' }), def: t('gl.binning.def', { defaultValue: 'Counting events in consecutive fixed windows (often 10–100 ms) to make a time series a decoder can read.' }) },
    { id: 'car', term: t('gl.car.term', { defaultValue: 'Common average reference' }), def: t('gl.car.def', { defaultValue: 'Subtracting the mean of all channels from each channel, which removes interference shared across them.' }) },
    { id: 'chance', term: t('gl.chance.term', { defaultValue: 'Chance level' }), def: t('gl.chance.def', { defaultValue: 'The accuracy a classifier could reach by guessing. For a finite test set the level to beat is higher than 1/classes.' }) },
    { id: 'circularity', term: t('gl.circularity.term', { defaultValue: 'Circular analysis' }), def: t('gl.circularity.def', { defaultValue: 'Using the same data to select features and to test them, which inflates the result. Also called double dipping.' }) },
    { id: 'closed-loop', term: t('gl.closed-loop.term', { defaultValue: 'Closed loop' }), def: t('gl.closed-loop.def', { defaultValue: 'Operation in which the user sees the decoded output and responds to it, so user and decoder adapt to each other.' }) },
    { id: 'cosine-tuning', term: t('gl.cosine-tuning.term', { defaultValue: 'Cosine tuning' }), def: t('gl.cosine-tuning.def', { defaultValue: 'A model in which a neuron’s firing rate varies with the cosine of the angle between movement direction and its preferred direction.' }) },
    { id: 'decoder', term: t('gl.decoder.term', { defaultValue: 'Decoder' }), def: t('gl.decoder.def', { defaultValue: 'The algorithm that maps neural features to an output variable such as cursor velocity or a selected character.' }) },
    { id: 'drift', term: t('gl.drift.term', { defaultValue: 'Drift (non-stationarity)' }), def: t('gl.drift.def', { defaultValue: 'Change over time in the relation between recorded activity and the decoded variable, from recording changes or neural adaptation.' }) },
    { id: 'ecog', term: t('gl.ecog.term', { defaultValue: 'ECoG' }), def: t('gl.ecog.def', { defaultValue: 'Electrocorticography: field potentials recorded by electrodes on the surface of the cortex, between scalp EEG and penetrating arrays in resolution.' }) },
    { id: 'eeg', term: t('gl.eeg.term', { defaultValue: 'EEG' }), def: t('gl.eeg.def', { defaultValue: 'Electroencephalography: potentials recorded from the scalp, non-invasive and spatially blurred.' }) },
    { id: 'itr', term: t('gl.itr.term', { defaultValue: 'Information transfer rate (ITR)' }), def: t('gl.itr.def', { defaultValue: 'Bits conveyed per unit time, usually by the Wolpaw formula, which assumes equiprobable targets and uniformly spread errors.' }) },
    { id: 'kalman', term: t('gl.kalman.term', { defaultValue: 'Kalman filter' }), def: t('gl.kalman.def', { defaultValue: 'The optimal estimator for a linear system with Gaussian noise: it predicts the state from its dynamics and corrects the prediction with each observation.' }) },
    { id: 'latent', term: t('gl.latent.term', { defaultValue: 'Latent dynamics' }), def: t('gl.latent.def', { defaultValue: 'A low-dimensional state, inferred from many neurons, whose evolution over time is modelled directly.' }) },
    { id: 'leakage', term: t('gl.leakage.term', { defaultValue: 'Leakage' }), def: t('gl.leakage.def', { defaultValue: 'Information from the test set reaching training, for example through random splits of correlated time bins.' }) },
    { id: 'lfp', term: t('gl.lfp.term', { defaultValue: 'Local field potential (LFP)' }), def: t('gl.lfp.def', { defaultValue: 'The low-frequency part of the extracellular signal, dominated by synaptic currents near the electrode.' }) },
    { id: 'mad', term: t('gl.mad.term', { defaultValue: 'Median-based noise estimate' }), def: t('gl.mad.def', { defaultValue: 'median(|x|)/0.6745: the standard deviation of Gaussian noise, estimated in a way large spikes barely affect.' }) },
    { id: 'nyquist', term: t('gl.nyquist.term', { defaultValue: 'Nyquist rate' }), def: t('gl.nyquist.def', { defaultValue: 'Twice the highest frequency in a band-limited signal; sampling faster than this preserves it.' }) },
    { id: 'refit', term: t('gl.refit.term', { defaultValue: 'ReFIT' }), def: t('gl.refit.def', { defaultValue: 'Recalibrated feedback intention-trained Kalman filter: a decoder refitted on closed-loop data whose velocity labels are rotated towards the target.' }) },
    { id: 'r2', term: t('gl.r2.term', { defaultValue: 'R² (coefficient of determination)' }), def: t('gl.r2.def', { defaultValue: 'One minus the ratio of residual to total variance; 1 is perfect, 0 is no better than the mean, and it can be negative.' }) },
    { id: 'snr', term: t('gl.snr.term', { defaultValue: 'Signal-to-noise ratio (SNR)' }), def: t('gl.snr.def', { defaultValue: 'The ratio of signal to noise power, in decibels 10 log₁₀ of the power ratio or 20 log₁₀ of the amplitude ratio.' }) },
    { id: 'sorting', term: t('gl.sorting.term', { defaultValue: 'Spike sorting' }), def: t('gl.sorting.def', { defaultValue: 'Assigning detected spikes to putative neurons by waveform shape and timing.' }) },
    { id: 'threshold', term: t('gl.threshold.term', { defaultValue: 'Threshold crossing' }), def: t('gl.threshold.def', { defaultValue: 'A detected event where the filtered signal passes a set multiple of the noise level; often decoded without sorting.' }) },
    { id: 'wilson', term: t('gl.wilson.term', { defaultValue: 'Wilson interval' }), def: t('gl.wilson.def', { defaultValue: 'A confidence interval for a proportion that behaves well near 0 and 1 and for small samples, unlike the normal approximation.' }) },
  ];
}

export function GlossaryPage() {
  const { t } = useTranslation('c-deeplink');
  const terms = useTerms();
  const scope = usePageMotion<HTMLDivElement>();
  return (
    <div ref={scope} className="dl-page dl-glossary">
      <PageHero
        plate={t('gl.plate', { defaultValue: 'Plate VII' })}
        label={t('gl.label', { defaultValue: 'Specimens, labelled' })}
        title={t('gl.title', { defaultValue: 'Glossary' })}
        lede={t('gl.lede', { defaultValue: 'The words this site uses, defined as narrowly as the methods need them.' })}
      />
      <section className="dl-section dl-wrap" aria-labelledby="dl-gl-list">
        <SectionHead id="dl-gl-list" label={t('gl.list-label', { defaultValue: 'The drawer' })} title={t('gl.list-title', { defaultValue: 'Terms' })} />
        <dl className="dl-glossary-list">
          {terms.map((term) => (
            <div key={term.id} id={term.id} className="dl-specimen dl-rise">
              <dt className="dl-specimen-term">{term.term}</dt>
              <dd className="dl-specimen-def">{term.def}</dd>
            </div>
          ))}
        </dl>
      </section>
      <NextPlates
        links={[
          {
            to: '/deeplink/methods',
            label: t('gl.next-methods', { defaultValue: 'Methods' }),
            line: t('gl.next-methods-line', { defaultValue: 'The terms at work.' }),
          },
          {
            to: '/deeplink/bibliography',
            label: t('gl.next-bib', { defaultValue: 'Bibliography' }),
            line: t('gl.next-bib-line', { defaultValue: 'Where they come from.' }),
          },
        ]}
      />
    </div>
  );
}

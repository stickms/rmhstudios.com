/**
 * The six capabilities of the co-scientist, each written as a research programme: what it does, what it reads, the
 * method, how it is evaluated, and where it fails. Translated through literal `t()` calls in `c-deeplink`.
 */
import { useTranslation } from 'react-i18next';
import { CAPABILITY_IDS } from '@/lib/deeplink/site';
import type { CapabilityId } from '@/lib/deeplink/site';
import type { CitationId } from './citations';

export interface CapabilityCopy {
  id: CapabilityId;
  name: string;
  motto: string;
  summary: string;
  does: string;
  inputs: string;
  method: string;
  evaluation: string;
  limits: string[];
  cites: CitationId[];
}

export function useCapabilityCopy(): Record<CapabilityId, CapabilityCopy> {
  const { t } = useTranslation('c-deeplink');
  return {
    'decoder-design': {
      id: 'decoder-design',
      name: t('cap.decoder-design.name', { defaultValue: 'Decoder design' }),
      motto: t('cap.decoder-design.motto', { defaultValue: 'Write the assumptions down before the weights.' }),
      summary: t('cap.decoder-design.summary', {
        defaultValue:
          'Proposes decoder architectures for a recording and a task, states what each assumes, and ranks them by evidence rather than fashion.',
      }),
      does: t('cap.decoder-design.does', {
        defaultValue:
          'Given a description of the recording (channel count, bin width, signal type) and the control task, it drafts a shortlist: a linear baseline (Wiener filter), a Kalman filter, a Kalman filter trained the ReFIT way, a recurrent network, and a latent-dynamics model. For each it writes the state and observation model, the training data it needs and the failure it expects first.',
      }),
      inputs: t('cap.decoder-design.inputs', {
        defaultValue:
          'Binned features (threshold crossings, sorted units or band power), the behavioural or intended variable, session boundaries, and the latency budget of the control loop.',
      }),
      method: t('cap.decoder-design.method', {
        defaultValue:
          'Every candidate is fitted on the same training sessions and scored on held-out sessions, never held-out bins of a training session. The Kalman filter is the reference point because its assumptions are explicit: linear dynamics, linear Gaussian observations. ReFIT changes how the training labels are made (velocities rotated towards the target, on the assumption that the user always intended to go there) rather than the filter itself (Gilja et al. 2012). Recurrent and latent-dynamics models (Sussillo et al. 2012; Pandarinath et al. 2018) are proposed when there are enough sessions to train them and a reason to expect non-linear structure.',
      }),
      evaluation: t('cap.decoder-design.evaluation', {
        defaultValue:
          'Offline: R² or correlation on held-out sessions, with intervals over sessions. Before any user: closed-loop simulation (see the closed-loop capability). With users, only under a protocol a human team has approved: task throughput and information transfer rate with their assumptions stated.',
      }),
      limits: [
        t('cap.decoder-design.limit-1', {
          defaultValue: 'Offline accuracy is a weak predictor of closed-loop performance; a ranking made offline can reverse online.',
        }),
        t('cap.decoder-design.limit-2', {
          defaultValue: 'Large models need many sessions; with a handful, the co-scientist will recommend the simpler decoder and say why.',
        }),
        t('cap.decoder-design.limit-3', {
          defaultValue: 'Benchmarks such as the Neural Latents Benchmark measure what they measure; a leaderboard place is not a control result.',
        }),
      ],
      cites: ['wu2006', 'gilja2012', 'sussillo2012', 'pandarinath2018', 'glaser2020', 'pei2021'],
    },
    'calibration-drift': {
      id: 'calibration-drift',
      name: t('cap.calibration-drift.name', { defaultValue: 'Calibration and drift' }),
      motto: t('cap.calibration-drift.motto', { defaultValue: 'Recalibrate when the data say so, not when the calendar does.' }),
      summary: t('cap.calibration-drift.summary', {
        defaultValue:
          'Designs calibration protocols, watches for drift and decides when a decoder needs refitting, using as little of the user’s time as it can.',
      }),
      does: t('cap.calibration-drift.does', {
        defaultValue:
          'It drafts the calibration block (how long, which task, open-loop observation or closed-loop with assistance), monitors the statistics of incoming features against the calibration set, and proposes a recalibration or a stabilisation method when they diverge.',
      }),
      inputs: t('cap.calibration-drift.inputs', {
        defaultValue: 'Feature statistics per channel and session, decoder outputs, task outcomes, and the time each calibration cost the user.',
      }),
      method: t('cap.calibration-drift.method', {
        defaultValue:
          'Recorded signals change within a day and across days (Perge et al. 2013; Chestek et al. 2011). Three families of response are compared: refitting on a fresh calibration block; closed-loop decoder adaptation, which updates parameters in batches during use (Orsborn et al. 2012; Dangi et al. 2013); and stabilisation, which aligns today’s low-dimensional population activity to the day the decoder was trained on (Degenhart et al. 2020), resting on evidence that population dynamics stay stable while individual units change (Gallego et al. 2020). Self-calibration from task outcomes during use is a fourth option (Jarosiewicz et al. 2015).',
      }),
      evaluation: t('cap.calibration-drift.evaluation', {
        defaultValue:
          'Performance on later days against the minutes of user time spent calibrating, with intervals across days and users. A method that wins only on the day it was tuned does not win.',
      }),
      limits: [
        t('cap.calibration-drift.limit-1', {
          defaultValue: 'Drift models in simulation are assumptions; the co-scientist states which drift it simulated and does not extrapolate past it.',
        }),
        t('cap.calibration-drift.limit-2', {
          defaultValue: 'Adaptive decoders and adapting users can chase each other; stability of the joint system is an open problem.',
        }),
      ],
      cites: ['perge2013', 'chestek2011', 'orsborn2012', 'dangi2013', 'degenhart2020', 'gallego2020', 'jarosiewicz2015', 'sussillo2016'],
    },
    'closed-loop-simulation': {
      id: 'closed-loop-simulation',
      name: t('cap.closed-loop-simulation.name', { defaultValue: 'Closed-loop simulation' }),
      motto: t('cap.closed-loop-simulation.motto', { defaultValue: 'Put a simulated user in the loop before a real one.' }),
      summary: t('cap.closed-loop-simulation.summary', {
        defaultValue:
          'Runs decoders against simulated users who see the cursor and correct it, so that design choices are tested with feedback in the loop.',
      }),
      does: t('cap.closed-loop-simulation.does', {
        defaultValue:
          'It models the user as a feedback controller with sensory delay and motor noise whose intention drives a simulated neural population, then closes the loop through the candidate decoder and a task (centre-out reaching, a grid of keys). It reports task throughput, path efficiency and failure modes.',
      }),
      inputs: t('cap.closed-loop-simulation.inputs', {
        defaultValue: 'A decoder, an encoding model fitted to real data or chosen for the study, a user model, and the task geometry.',
      }),
      method: t('cap.closed-loop-simulation.method', {
        defaultValue:
          'Simulators with a human or model in the loop have shown that decoders ranked by offline accuracy can rank differently once feedback is present (Cunningham et al. 2011). Throughput is measured as in pointing studies, with Fitts’ index of difficulty (MacKenzie 1992), and discrete tasks with the information transfer rate (Wolpaw et al. 2002).',
      }),
      evaluation: t('cap.closed-loop-simulation.evaluation', {
        defaultValue:
          'A simulator earns trust by reproducing an ordering already observed in real closed-loop experiments before it is asked to predict a new one; that validation is reported with every result.',
      }),
      limits: [
        t('cap.closed-loop-simulation.limit-1', {
          defaultValue: 'A simulated user does not learn the way a person does; long-term co-adaptation is outside what it can predict.',
        }),
        t('cap.closed-loop-simulation.limit-2', {
          defaultValue: 'Encoding models fitted to one dataset carry that dataset’s quirks into every simulation built on them.',
        }),
      ],
      cites: ['cunningham2011', 'mackenzie1992', 'wolpaw2002', 'shenoy2014', 'orsborn2014'],
    },
    'signal-quality': {
      id: 'signal-quality',
      name: t('cap.signal-quality.name', { defaultValue: 'Signal-quality audit' }),
      motto: t('cap.signal-quality.motto-2', { defaultValue: 'Check the acquisition chain against the physics first.' }),
      summary: t('cap.signal-quality.summary', {
        defaultValue:
          'Checks an acquisition chain against the physics: sampling and filtering, noise floor, referencing, and the spike-detection threshold.',
      }),
      does: t('cap.signal-quality.does', {
        defaultValue:
          'From the hardware specification and a sample of raw data it checks that the sampling rate clears the Nyquist limit for the band of interest, compares the measured noise with the thermal floor, estimates noise robustly per channel, tests whether a common average reference helps, and flags channels whose statistics look like artefact rather than signal.',
      }),
      inputs: t('cap.signal-quality.inputs', {
        defaultValue: 'Sampling rate, filter settings and converter resolution; electrode impedances; a few minutes of raw data per channel.',
      }),
      method: t('cap.signal-quality.method', {
        defaultValue:
          'Extracellular spikes have most of their power between a few hundred hertz and a few kilohertz; local field potentials sit below a few hundred hertz (Buzsáki et al. 2012). High-density probes such as Neuropixels record 384 channels at once from 960 selectable sites (Jun et al. 2017). Noise is estimated as median(|x|)/0.6745, which is not inflated by the spikes themselves (Quiroga et al. 2004), and thresholds are set as a multiple of it. Re-referencing to the common average of the array often lowers shared noise (Ludwig et al. 2009).',
      }),
      evaluation: t('cap.signal-quality.evaluation', {
        defaultValue:
          'Against injected ground truth: synthetic spikes added to real noise, so detection rate and false positives can be counted exactly.',
      }),
      limits: [
        t('cap.signal-quality.limit-1', {
          defaultValue: 'Spike sorting has no ground truth in vivo; sorter agreement is not correctness (Buccino et al. 2020 compare sorters for this reason).',
        }),
        t('cap.signal-quality.limit-2', {
          defaultValue: 'An audit from a datasheet and a sample can miss intermittent faults; it says what it checked and for how long.',
        }),
      ],
      cites: ['buzsaki2012', 'jun2017', 'quiroga2004', 'ludwig2009', 'rey2015', 'pachitariu2016', 'buccino2020', 'shannon1949'],
    },
    'dataset-audit': {
      id: 'dataset-audit',
      name: t('cap.dataset-audit.name', { defaultValue: 'Dataset and metric audit' }),
      motto: t('cap.dataset-audit.motto-2', { defaultValue: 'Check the train–test split before trusting a number.' }),
      summary: t('cap.dataset-audit.summary', {
        defaultValue:
          'Reads an analysis before anyone trusts it: leakage between training and test data, circular selection, chance levels, and how the headline metric was computed.',
      }),
      does: t('cap.dataset-audit.does', {
        defaultValue:
          'It traces every number in a result back to the data it used and checks that the test data never influenced a choice: not feature selection, not hyperparameters, not the decision to report. It recomputes chance for the actual number of test trials, and recomputes information transfer rate with the timing that was really used, pauses included.',
      }),
      inputs: t('cap.dataset-audit.inputs', {
        defaultValue: 'The analysis code, the split definitions, the trial and session metadata, and the reported results.',
      }),
      method: t('cap.dataset-audit.method', {
        defaultValue:
          'Circular analysis, selecting data with the same statistic that is then tested, inflates results (Kriegeskorte et al. 2009). Splits that put adjacent time bins on both sides leak through autocorrelation, so splits follow sessions or blocks. Small test sets give wide error bars (Varoquaux 2018), and theoretical chance (50% for two classes) is too low a bar for a finite test set (Combrisson & Jerbi 2015). Information transfer rate is reported with its assumptions, because the Wolpaw formula is easy to misuse (Yuan et al. 2013; Thompson et al. 2014). Datasets ship with a datasheet (Gebru et al. 2021).',
      }),
      evaluation: t('cap.dataset-audit.evaluation', {
        defaultValue:
          'Seeded audits: analyses with known, planted errors, to measure how many the audit catches and how many false alarms it raises.',
      }),
      limits: [
        t('cap.dataset-audit.limit-1', {
          defaultValue: 'An audit can show that a result is fragile; it cannot show that a result is true.',
        }),
        t('cap.dataset-audit.limit-2', {
          defaultValue: 'Choices made before the data were collected, and never written down, are invisible to it.',
        }),
      ],
      cites: ['kriegeskorte2009', 'varoquaux2018', 'combrisson2015', 'yuan2013', 'thompson2014', 'gebru2021'],
    },
    'write-up': {
      id: 'write-up',
      name: t('cap.write-up.name', { defaultValue: 'Experiment write-up' }),
      motto: t('cap.write-up.motto-2', { defaultValue: 'Report every number with its interval.' }),
      summary: t('cap.write-up.summary', {
        defaultValue:
          'Drafts the report of an experiment with its uncertainty, its assumptions, the analyses that were planned and the ones that were not.',
      }),
      does: t('cap.write-up.does', {
        defaultValue:
          'It writes the methods from the protocol that was actually run, reports every planned comparison including the null ones, attaches intervals to every estimate, separates confirmatory from exploratory results, and produces a model card for each decoder it describes. A human author edits, signs and is responsible for it.',
      }),
      inputs: t('cap.write-up.inputs', {
        defaultValue: 'The registered protocol, the analysis outputs, the audit report and the deviations log.',
      }),
      method: t('cap.write-up.method', {
        defaultValue:
          'Accuracies get Wilson intervals; means over sessions or users get t or bootstrap intervals over the unit that was actually replicated (sessions, not bins). Decoders are described with model cards (Mitchell et al. 2019) and datasets with datasheets (Gebru et al. 2021). Performance metrics follow the reporting guidance of Thompson et al. 2014.',
      }),
      evaluation: t('cap.write-up.evaluation', {
        defaultValue:
          'Drafts are checked number by number against the analysis outputs; a draft with a single number that cannot be traced is rejected, not corrected by hand.',
      }),
      limits: [
        t('cap.write-up.limit-1', {
          defaultValue: 'A language model can write fluent text that is wrong. The co-scientist never cites a paper it cannot point to, and its drafts are never published without a human author.',
        }),
        t('cap.write-up.limit-2', {
          defaultValue: 'Uncertainty from choices the protocol did not record cannot be put in an interval.',
        }),
      ],
      cites: ['mitchell2019', 'gebru2021', 'thompson2014', 'varoquaux2018'],
    },
  };
}

export function useCapabilityList(): CapabilityCopy[] {
  const all = useCapabilityCopy();
  return CAPABILITY_IDS.map((id) => all[id]);
}

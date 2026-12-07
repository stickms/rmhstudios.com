/**
 * The eight atlas plates: what decoding work targets in each region, what the literature shows, and the caveats.
 * Written for engineers, about signals and models; nothing here is clinical advice or a claim about treatment.
 * Region boundaries on the engraved brain are approximate, for orientation only.
 */
import { useTranslation } from 'react-i18next';
import { REGION_IDS } from '@/lib/deeplink/site';
import type { RegionId } from '@/lib/deeplink/site';
import type { CitationId } from './citations';

export interface RegionCopy {
  id: RegionId;
  name: string;
  /** The tour's two-to-four-word heading. */
  theme: string;
  /** One or two sentences for the tour plate. */
  lede: string;
  signals: string;
  targets: string;
  shown: string;
  caveats: string;
  coScientist: string;
  cites: CitationId[];
}

/** Every plate's copy, translated. The `t()` calls are literal so the extractor files them under `c-deeplink`. */
export function useRegionCopy(): Record<RegionId, RegionCopy> {
  const { t } = useTranslation('c-deeplink');
  const all: Record<RegionId, RegionCopy> = {
    prefrontal: {
      id: 'prefrontal',
      name: t('region.prefrontal.name', { defaultValue: 'Prefrontal cortex' }),
      theme: t('region.prefrontal.theme', { defaultValue: 'Rules, goals and context' }),
      lede: t('region.prefrontal.lede', {
        defaultValue:
          'Decoders here read out the task a subject is doing, not the thought they are having. The signals are abstract, slow and change with context.',
      }),
      signals: t('region.prefrontal.signals', {
        defaultValue:
          'Single-unit and multi-unit spiking from microelectrode arrays in animal studies; local field potentials; in humans, mostly non-invasive recordings with far lower spatial resolution.',
      }),
      targets: t('region.prefrontal.targets', {
        defaultValue:
          'Which rule is in force, which item is held in working memory, which goal was chosen. These are classification problems over a small set of task variables the experimenter defined in advance.',
      }),
      shown: t('region.prefrontal.shown', {
        defaultValue:
          'Prefrontal neurons often respond to combinations of task variables rather than one (mixed selectivity; Rigotti et al. 2013), which makes linear readout of many variables from one population possible. Goal signals for a prosthetic cursor have been decoded from parietal reach areas (Musallam et al. 2004), a reminder that “intention” is not one place.',
      }),
      caveats: t('region.prefrontal.caveats', {
        defaultValue:
          'Decoding accuracy is measured inside the task the decoder was trained on. A classifier that tells rule A from rule B says nothing about thoughts outside that task, and representations shift between sessions and contexts.',
      }),
      coScientist: t('region.prefrontal.co', {
        defaultValue:
          'Flags any claim of decoding “intent” that was not tested outside its training task, and asks for cross-context generalisation tests and chance levels computed for the actual number of trials.',
      }),
      cites: ['miller2001', 'rigotti2013', 'musallam2004'],
    },
    motor: {
      id: 'motor',
      name: t('region.motor.name', { defaultValue: 'Motor cortex' }),
      theme: t('region.motor.theme', { defaultValue: 'Movement and control' }),
      lede: t('region.motor.lede', {
        defaultValue:
          'The best-studied source of control signals for intracortical interfaces: cursor velocity, reaching and handwriting have all been decoded from it.',
      }),
      signals: t('region.motor.signals', {
        defaultValue:
          'Threshold crossings and sorted units from arrays in primary motor and dorsal premotor cortex, binned at tens of milliseconds; increasingly, high-density probes.',
      }),
      targets: t('region.motor.targets', {
        defaultValue:
          'Continuous kinematics (cursor position and velocity), discrete choices (a click, a character) and, through latent-dynamics models, the population state that generates them.',
      }),
      shown: t('region.motor.shown', {
        defaultValue:
          'Population activity carries movement direction (Georgopoulos et al. 1986). Kalman-filter decoders give smooth closed-loop control (Wu et al. 2006), and redesigning how the decoder is trained improved performance substantially (ReFIT; Gilja et al. 2012). Population dynamics are structured (Churchland et al. 2012), and models of them improve single-trial decoding (Pandarinath et al. 2018). A participant attempting handwriting reached 90 characters per minute at 94.1% raw accuracy (Willett et al. 2021).',
      }),
      caveats: t('region.motor.caveats', {
        defaultValue:
          'Offline decoding accuracy predicts closed-loop performance poorly, because the user adapts to the decoder and vice versa. Signals drift within and across days. Headline results come from a few participants and labs.',
      }),
      coScientist: t('region.motor.co', {
        defaultValue:
          'Proposes decoder families with their assumptions written out, tests them in closed-loop simulation before any session, and plans recalibration around measured drift rather than a fixed schedule.',
      }),
      cites: ['georgopoulos1986', 'wu2006', 'gilja2012', 'churchland2012', 'pandarinath2018', 'willett2021'],
    },
    somatosensory: {
      id: 'somatosensory',
      name: t('region.somatosensory.name', { defaultValue: 'Somatosensory cortex' }),
      theme: t('region.somatosensory.theme', { defaultValue: 'Touch and feedback' }),
      lede: t('region.somatosensory.lede', {
        defaultValue:
          'Here the engineering question runs the other way: not what to read out, but how a computer could write information back as touch.',
      }),
      signals: t('region.somatosensory.signals', {
        defaultValue:
          'Recordings of responses to touch and limb position, used to build encoding models; in bidirectional interfaces, patterns of electrical stimulation.',
      }),
      targets: t('region.somatosensory.targets', {
        defaultValue:
          'Encoding models that map contact location, pressure and limb state to population activity, so that feedback can be designed and evaluated computationally.',
      }),
      shown: t('region.somatosensory.shown', {
        defaultValue:
          'Stimulation of human somatosensory cortex has evoked localised percepts that participants described as touch-like (Flesher et al. 2016). The design of stimulation patterns is now partly a modelling problem.',
      }),
      caveats: t('region.somatosensory.caveats', {
        defaultValue:
          'Evoked percepts are not natural touch, are reported subjectively and vary between people and electrodes. We work only on models and simulations of encoding; we do not design stimulation for anyone.',
      }),
      coScientist: t('region.somatosensory.co', {
        defaultValue:
          'Fits and compares encoding models on recorded data, reports where they fail, and keeps the distinction between a model’s prediction and a person’s report explicit.',
      }),
      cites: ['flesher2016', 'shenoy2014'],
    },
    visual: {
      id: 'visual',
      name: t('region.visual.name', { defaultValue: 'Visual cortex' }),
      theme: t('region.visual.theme', { defaultValue: 'Perception' }),
      lede: t('region.visual.lede', {
        defaultValue:
          'Images can be identified from visual-cortex activity when the candidates are known in advance. That is identification among options, not reading a picture out of the mind.',
      }),
      signals: t('region.visual.signals', {
        defaultValue:
          'Spiking and field potentials in animal studies; functional MRI in humans, which measures blood flow over seconds rather than spikes over milliseconds.',
      }),
      targets: t('region.visual.targets', {
        defaultValue:
          'Encoding models from image features to responses, inverted to identify which of a set of images was seen, or to reconstruct coarse features.',
      }),
      shown: t('region.visual.shown', {
        defaultValue:
          'Neurons in primary visual cortex respond to oriented edges in small receptive fields (Hubel & Wiesel 1959). Encoding models fitted to fMRI identified which of 120 novel natural images a subject saw, well above chance (Kay et al. 2008).',
      }),
      caveats: t('region.visual.caveats', {
        defaultValue:
          'Identification accuracy falls as the candidate set grows; reconstructions borrow heavily from the prior of the model that generates them. Neither supports claims of seeing what someone imagines.',
      }),
      coScientist: t('region.visual.co', {
        defaultValue:
          'Reports identification accuracy together with the size of the candidate set and the chance level, and separates what the data contributed from what a generative prior contributed.',
      }),
      cites: ['hubel1959', 'kay2008'],
    },
    temporal: {
      id: 'temporal',
      name: t('region.temporal.name', { defaultValue: 'Temporal lobe' }),
      theme: t('region.temporal.theme', { defaultValue: 'Language and meaning' }),
      lede: t('region.temporal.lede', {
        defaultValue:
          'Semantic content has been decoded from brain activity, but only with the person’s cooperation and a model trained on that person.',
      }),
      signals: t('region.temporal.signals', {
        defaultValue:
          'fMRI and other non-invasive recordings for semantic models; for speech interfaces, arrays and surface grids over speech-motor and language areas.',
      }),
      targets: t('region.temporal.targets', {
        defaultValue:
          'Semantic features of heard or imagined language, and, for speech interfaces, the phonemes or words a person is attempting to say.',
      }),
      shown: t('region.temporal.shown', {
        defaultValue:
          'Semantic categories are mapped across a large part of cortex (Huth et al. 2016). A decoder recovered the gist of continuous language from fMRI; it needed hours of training data from the same person and failed when that person resisted (Tang et al. 2023). Speech interfaces built on recordings from speech-motor cortex have decoded attempted speech into text (Willett et al. 2023; Metzger et al. 2023).',
      }),
      caveats: t('region.temporal.caveats', {
        defaultValue:
          'These decoders are subject-specific and depend on cooperation. That is a technical fact and an ethical one: it is why consent and mental privacy are design requirements, not extras.',
      }),
      coScientist: t('region.temporal.co', {
        defaultValue:
          'Treats language decoding as the most privacy-sensitive work in the atlas: it audits consent scope, keeps raw recordings out of its own context, and reports word error rates with their vocabulary size.',
      }),
      cites: ['huth2016', 'tang2023', 'willett2023', 'metzger2023'],
    },
    hippocampus: {
      id: 'hippocampus',
      name: t('region.hippocampus.name', { defaultValue: 'Hippocampal system' }),
      theme: t('region.hippocampus.theme', { defaultValue: 'Position and maps' }),
      lede: t('region.hippocampus.lede', {
        defaultValue:
          'Place cells let an animal’s position be decoded from a few dozen neurons. It is a clean demonstration of Bayesian population decoding, mostly in rodents.',
      }),
      signals: t('region.hippocampus.signals', {
        defaultValue: 'Tetrode and probe recordings of hippocampal units in freely moving animals, with tracked position.',
      }),
      targets: t('region.hippocampus.targets', {
        defaultValue: 'The animal’s position, and sequences of positions replayed during rest.',
      }),
      shown: t('region.hippocampus.shown', {
        defaultValue:
          'Hippocampal neurons fire in specific places (O’Keefe & Dostrovsky 1971). Bayesian reconstruction from their spikes tracks position (Zhang et al. 1998), and the same method is a standard teaching example for population decoding.',
      }),
      caveats: t('region.hippocampus.caveats', {
        defaultValue:
          'Decoding position is not decoding memories. The hippocampus is deep, so it is rarely a practical input for an interface, and most of the evidence is from animals.',
      }),
      coScientist: t('region.hippocampus.co', {
        defaultValue:
          'Uses place-cell decoding as a calibration benchmark for its own analysis code: a known answer to test a pipeline against before it touches new data.',
      }),
      cites: ['okeefe1971', 'zhang1998'],
    },
    thalamus: {
      id: 'thalamus',
      name: t('region.thalamus.name', { defaultValue: 'Thalamus' }),
      theme: t('region.thalamus.theme', { defaultValue: 'Relay and rhythm' }),
      lede: t('region.thalamus.lede', {
        defaultValue:
          'A relay between the senses and cortex, and a shaper of brain state. It is studied for its rhythms more than used as an input.',
      }),
      signals: t('region.thalamus.signals', {
        defaultValue: 'Mostly animal recordings of thalamic units and field potentials; oscillations visible in cortical recordings.',
      }),
      targets: t('region.thalamus.targets', {
        defaultValue: 'Brain state (sleep stage, arousal) and the timing of oscillations, more often than any behavioural variable.',
      }),
      shown: t('region.thalamus.shown', {
        defaultValue:
          'Thalamic nuclei relay and gate information to cortex (Sherman & Guillery 2001). For interface engineering, the practical lesson is that cortical signals carry state that changes slowly and confounds decoders.',
      }),
      caveats: t('region.thalamus.caveats', {
        defaultValue:
          'Deep, small and hard to record from; rarely a sensible input for an interface. We include it because brain state is a confound every decoder has to survive.',
      }),
      coScientist: t('region.thalamus.co', {
        defaultValue:
          'Checks decoders for sensitivity to slow state changes: it compares performance across times of day, session lengths and fatigue, and treats a decoder that only works when the user is fresh as a finding.',
      }),
      cites: ['sherman2001', 'buzsaki2012'],
    },
    cerebellum: {
      id: 'cerebellum',
      name: t('region.cerebellum.name', { defaultValue: 'Cerebellum' }),
      theme: t('region.cerebellum.theme', { defaultValue: 'Timing and prediction' }),
      lede: t('region.cerebellum.lede', {
        defaultValue:
          'The cerebellum is thought to learn internal models that predict the consequences of movement. For decoder design it is a source of ideas more than of signals.',
      }),
      signals: t('region.cerebellum.signals', {
        defaultValue: 'Animal recordings of Purkinje cells and their inputs during learned movements.',
      }),
      targets: t('region.cerebellum.targets', {
        defaultValue: 'Timing and error signals during motor learning, rarely an interface input.',
      }),
      shown: t('region.cerebellum.shown', {
        defaultValue:
          'Forward and inverse internal models are a leading account of cerebellar function (Wolpert et al. 1998). Decoders that model the user as a feedback controller, as closed-loop simulators do (Cunningham et al. 2011), borrow the same idea.',
      }),
      caveats: t('region.cerebellum.caveats', {
        defaultValue:
          'The internal-model account is a theory with strong support, not a settled fact, and its use here is as an analogy for algorithm design.',
      }),
      coScientist: t('region.cerebellum.co', {
        defaultValue:
          'Models the user as a controller with delay and noise when it simulates closed-loop use, so that a decoder is judged with a user in the loop, not on a recording.',
      }),
      cites: ['wolpert1998', 'cunningham2011'],
    },
  };
  return all;
}

/** The plates in tour order. */
export function useRegionList(): RegionCopy[] {
  const all = useRegionCopy();
  return REGION_IDS.map((id) => all[id]);
}

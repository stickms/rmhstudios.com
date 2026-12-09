/**
 * The neuron models, translated: the one list the models index and each model
 * page read. Every key is a literal `t()` call so the extractor finds it. The ids
 * (the route's allow-list) live in `lib/adaptive-intelligence/models.ts`.
 *
 * The equations themselves are MathML in `pages/ModelPage.tsx`; this holds the
 * words around them.
 */
import { useTranslation } from 'react-i18next';
import type { ModelId } from '@/lib/adaptive-intelligence/models';
import type { RefId } from './references';

export { MODEL_IDS, isModelId, type ModelId } from '@/lib/adaptive-intelligence/models';

export interface ModelInfo {
  id: ModelId;
  /** The catalogue's part number, one per model. */
  part: string;
  name: string;
  tagline: string;
  summary: string;
  /** What the equations say, in words, one line per equation. */
  reading: string[];
  assumptions: string[];
  cost: { label: string; value: string }[];
  limits: string[];
  /** Where the Emulator reaches for this model. */
  use: string;
  specimen: 'gear' | 'neuron' | 'card';
  refs: RefId[];
}

export function useModels(): ModelInfo[] {
  const { t } = useTranslation('c-rmhtech');
  return [
    {
      id: 'lif',
      part: 'LIF-01',
      name: t('model.lif.name', { defaultValue: 'Leaky integrate-and-fire' }),
      tagline: t('model.lif.tagline', { defaultValue: 'One linear equation and a reset rule.' }),
      summary: t('model.lif.summary', {
        defaultValue:
          'The membrane is a leaky capacitor. Input charges it, the leak pulls it back to rest, and when it reaches threshold the neuron emits a spike and is reset. It is the workhorse of large network simulations because the sub-threshold dynamics are linear and can be advanced exactly.',
      }),
      reading: [
        t('model.lif.read.1', {
          defaultValue:
            'The potential relaxes toward rest with time constant τm while the input current I, through the resistance R, pushes it up.',
        }),
        t('model.lif.read.2', {
          defaultValue:
            'At threshold the neuron spikes, the potential jumps to the reset value and stays there for the refractory period.',
        }),
        t('model.lif.read.3', {
          defaultValue:
            'For constant input the time from reset to threshold has a closed form, so the firing rate is known analytically: the f–I curve below is that formula, and the dots are the simulator agreeing with it.',
        }),
      ],
      assumptions: [
        t('model.lif.as.1', {
          defaultValue: 'The neuron is a single isopotential point: no dendrites, no spatial structure.',
        }),
        t('model.lif.as.2', {
          defaultValue:
            'The spike is an event, not a waveform: its shape and the currents that make it are not modelled.',
        }),
        t('model.lif.as.3', {
          defaultValue:
            'Synaptic input arrives as instantaneous jumps or simple exponentials, not as conductances that change the leak.',
        }),
      ],
      cost: [
        {
          label: t('model.cost.state', { defaultValue: 'State per neuron' }),
          value: t('model.lif.cost.state', { defaultValue: 'One variable (V) plus a refractory counter' }),
        },
        {
          label: t('model.cost.step', { defaultValue: 'Work per step' }),
          value: t('model.lif.cost.step', {
            defaultValue: 'A multiply-add and a compare; about 10 FLOP counting synaptic input',
          }),
        },
        {
          label: t('model.cost.integrator', { defaultValue: 'Integrator' }),
          value: t('model.lif.cost.int', {
            defaultValue:
              'Exponential Euler is exact between spikes; the step is set by the delay and the spike-time accuracy needed, commonly 0.1 ms',
          }),
        },
      ],
      limits: [
        t('model.lif.lim.1', { defaultValue: 'It cannot produce bursting, adaptation or resonance on its own.' }),
        t('model.lif.lim.2', {
          defaultValue:
            'Threshold crossings are detected once per step, so spike times carry an error of up to one step unless interpolated.',
        }),
      ],
      use: t('model.lif.use', {
        defaultValue:
          'Large networks where connectivity and rates matter more than single-cell detail: the Brunel and microcircuit studies.',
      }),
      specimen: 'gear',
      refs: ['brunel-2000', 'potjans-diesmann-2014'],
    },
    {
      id: 'izhikevich',
      part: 'IZH-02',
      name: t('model.izh.name', { defaultValue: 'Izhikevich' }),
      tagline: t('model.izh.tagline', { defaultValue: 'Two variables, many firing patterns.' }),
      summary: t('model.izh.summary', {
        defaultValue:
          'A quadratic membrane equation coupled to one recovery variable. Four parameters choose between regular spiking, bursting, chattering and fast spiking, so a heterogeneous network of different cell types costs the same per neuron as a uniform one.',
      }),
      reading: [
        t('model.izh.read.1', {
          defaultValue:
            'The potential v grows quadratically near threshold, which makes the upswing of a spike explosive.',
        }),
        t('model.izh.read.2', {
          defaultValue:
            'The recovery variable u slowly follows v and subtracts from it, which produces adaptation and bursts.',
        }),
        t('model.izh.read.3', {
          defaultValue:
            'At v = 30 mV the pair is reset: v jumps to c and u grows by d. The four traces below use the published parameter sets.',
        }),
      ],
      assumptions: [
        t('model.izh.as.1', {
          defaultValue:
            'The model is phenomenological: v and u are fitted to reproduce firing patterns, not measured conductances.',
        }),
        t('model.izh.as.2', {
          defaultValue:
            'The units are chosen so that time is in milliseconds and v in millivolts; the constants 0.04, 5 and 140 are fitted, not derived.',
        }),
      ],
      cost: [
        {
          label: t('model.cost.state', { defaultValue: 'State per neuron' }),
          value: t('model.izh.cost.state', { defaultValue: 'Two variables (v, u) and four parameters' }),
        },
        {
          label: t('model.cost.step', { defaultValue: 'Work per step' }),
          value: t('model.izh.cost.step', {
            defaultValue: 'Roughly 13 FLOP per millisecond in the published listing, which steps v twice per 1 ms',
          }),
        },
        {
          label: t('model.cost.integrator', { defaultValue: 'Integrator' }),
          value: t('model.izh.cost.int', {
            defaultValue: 'Forward Euler; the quadratic term makes large steps unstable near the spike upswing',
          }),
        },
      ],
      limits: [
        t('model.izh.lim.1', {
          defaultValue:
            'It has no physical units for its parameters, so it cannot be constrained by a measured channel property.',
        }),
        t('model.izh.lim.2', {
          defaultValue: 'Spike upswing speed depends on the step: results should be checked at two values of dt.',
        }),
      ],
      use: t('model.izh.use', {
        defaultValue:
          'Networks with several cell classes, where a rich repertoire per neuron is wanted at point-neuron cost.',
      }),
      specimen: 'card',
      refs: ['izhikevich-2003'],
    },
    {
      id: 'hodgkin-huxley',
      part: 'HH-03',
      name: t('model.hh.name', { defaultValue: 'Hodgkin–Huxley' }),
      tagline: t('model.hh.tagline', { defaultValue: 'Current balance across the membrane, with gates.' }),
      summary: t('model.hh.summary', {
        defaultValue:
          'The membrane is a capacitor in parallel with three conductances: a sodium current, a potassium current and a leak. The sodium and potassium conductances are products of gating variables m, h and n that each relax toward a voltage-dependent value. It is the template for every conductance-based model.',
      }),
      reading: [
        t('model.hh.read.1', {
          defaultValue:
            'Capacitive current plus the three ionic currents equals the injected current: Kirchhoff’s current law across the membrane.',
        }),
        t('model.hh.read.2', {
          defaultValue:
            'Each gate x obeys a first-order equation with rates α(V) and β(V); the sodium conductance uses m cubed and h, the potassium conductance n to the fourth.',
        }),
        t('model.hh.read.3', {
          defaultValue:
            'The spike is not coded in: it emerges from the feedback between V and the gates, which is why the numerics matter.',
        }),
      ],
      assumptions: [
        t('model.hh.as.1', {
          defaultValue:
            'Parameters here are the standard squid-axon set at 6.3 °C as used in textbooks; other preparations need other values.',
        }),
        t('model.hh.as.2', { defaultValue: 'One compartment: the membrane is uniform in space.' }),
        t('model.hh.as.3', {
          defaultValue: 'Channel gating is treated as a deterministic average, not as individual channels switching.',
        }),
      ],
      cost: [
        {
          label: t('model.cost.state', { defaultValue: 'State per neuron' }),
          value: t('model.hh.cost.state', { defaultValue: 'Four variables (V, m, h, n)' }),
        },
        {
          label: t('model.cost.step', { defaultValue: 'Work per step' }),
          value: t('model.hh.cost.step', {
            defaultValue:
              'On the order of 100 FLOP per step with exponentials; RK4 costs about four times a forward Euler step',
          }),
        },
        {
          label: t('model.cost.integrator', { defaultValue: 'Integrator' }),
          value: t('model.hh.cost.int', {
            defaultValue:
              'RK4 at 0.01 to 0.05 ms, or exponential integration of the gates; the dt study quantifies the choice',
          }),
        },
      ],
      limits: [
        t('model.hh.lim.1', {
          defaultValue:
            'The step must resolve the spike upstroke, about a millisecond wide, so it is 5 to 10 times finer than a LIF network needs.',
        }),
        t('model.hh.lim.2', {
          defaultValue:
            'It describes the squid giant axon; the equations are the template, the numbers are not general.',
        }),
      ],
      use: t('model.hh.use', {
        defaultValue:
          'Single cells and small circuits where channel dynamics are the question, and as the reference against which cheaper models are checked.',
      }),
      specimen: 'neuron',
      refs: ['hodgkin-huxley-1952'],
    },
    {
      id: 'multicompartment',
      part: 'MC-04',
      name: t('model.mc.name', { defaultValue: 'Multi-compartment' }),
      tagline: t('model.mc.tagline', { defaultValue: 'The cable equation, cut into cylinders.' }),
      summary: t('model.mc.summary', {
        defaultValue:
          'A neuron’s dendrites and axon are cables. The cable equation says how voltage spreads along them; discretised, each cable becomes a chain of coupled compartments, each with its own membrane equation. Position now matters: input far out on a branch arrives smaller and later than input near the cell body.',
      }),
      reading: [
        t('model.mc.read.1', {
          defaultValue:
            'Voltage in a cable obeys a diffusion-like equation: it leaks across the membrane and spreads along the axis with the axial resistance.',
        }),
        t('model.mc.read.2', {
          defaultValue:
            'Cut into compartments, each one exchanges current with its neighbours in proportion to the voltage difference.',
        }),
        t('model.mc.read.3', {
          defaultValue:
            'The coupling matrix of a tree is sparse and nearly tridiagonal, so an implicit step can be solved in time linear in the number of compartments.',
        }),
      ],
      assumptions: [
        t('model.mc.as.1', {
          defaultValue:
            'Geometry is a reconstruction: lengths and diameters come from a measured morphology, and errors there propagate into every result.',
        }),
        t('model.mc.as.2', { defaultValue: 'Voltage varies along each cable but not across its cross-section.' }),
        t('model.mc.as.3', {
          defaultValue: 'Channel densities per compartment are free parameters unless constrained by data.',
        }),
      ],
      cost: [
        {
          label: t('model.cost.state', { defaultValue: 'State per neuron' }),
          value: t('model.mc.cost.state', {
            defaultValue: 'Hundreds to thousands of compartments, each with its own gates',
          }),
        },
        {
          label: t('model.cost.step', { defaultValue: 'Work per step' }),
          value: t('model.mc.cost.step', {
            defaultValue:
              'Per compartment, the cost of the single-compartment model plus one linear solve over the tree',
          }),
        },
        {
          label: t('model.cost.integrator', { defaultValue: 'Integrator' }),
          value: t('model.mc.cost.int', {
            defaultValue:
              'Implicit (backward Euler or Crank–Nicolson) for the voltage, solved with the Hines algorithm; stable at steps far above the explicit limit',
          }),
        },
      ],
      limits: [
        t('model.mc.lim.1', {
          defaultValue:
            'A single detailed neuron costs as much as thousands of point neurons, which caps network size.',
        }),
        t('model.mc.lim.2', {
          defaultValue:
            'The Markram et al. reconstruction of a neocortical microcircuit is the standard example of how far this goes, and of how many parameters were still estimated.',
        }),
      ],
      use: t('model.mc.use', {
        defaultValue: 'Questions about dendritic integration, and as the detailed tier of a multi-scale model.',
      }),
      specimen: 'neuron',
      refs: ['markram-2015', 'hodgkin-huxley-1952'],
    },
    {
      id: 'rate',
      part: 'RM-05',
      name: t('model.rate.name', { defaultValue: 'Rate and mean-field' }),
      tagline: t('model.rate.tagline', { defaultValue: 'A population as one equation.' }),
      summary: t('model.rate.summary', {
        defaultValue:
          'Instead of tracking every spike, track the average firing rate of each population. A handful of differential equations stand in for thousands of neurons, so parameter sweeps that would take a cluster take a laptop. Mean-field theory gives the rate of a spiking network analytically when its assumptions hold.',
      }),
      reading: [
        t('model.rate.read.1', {
          defaultValue:
            'The rate r of a population relaxes toward a nonlinear function φ of its summed input, with a time constant τ.',
        }),
        t('model.rate.read.2', {
          defaultValue:
            'Input is the weighted sum of other populations’ rates plus external drive: a small matrix of couplings replaces millions of synapses.',
        }),
        t('model.rate.read.3', {
          defaultValue:
            'Fixed points of this equation predict the stationary rates of the spiking network, and their stability predicts when it oscillates.',
        }),
      ],
      assumptions: [
        t('model.rate.as.1', { defaultValue: 'Many weakly coupled neurons, so spike timing averages out.' }),
        t('model.rate.as.2', {
          defaultValue:
            'The transfer function φ is known: it is often taken from the f–I curve of the spiking neuron under noisy input.',
        }),
      ],
      cost: [
        {
          label: t('model.rate.cost.label', { defaultValue: 'State per population' }),
          value: t('model.rate.cost.state', { defaultValue: 'One variable per population' }),
        },
        {
          label: t('model.cost.step', { defaultValue: 'Work per step' }),
          value: t('model.rate.cost.step', {
            defaultValue: 'A matrix–vector product the size of the number of populations',
          }),
        },
        {
          label: t('model.cost.integrator', { defaultValue: 'Integrator' }),
          value: t('model.rate.cost.int', { defaultValue: 'Any standard ODE solver; steps of a millisecond or more' }),
        },
      ],
      limits: [
        t('model.rate.lim.1', {
          defaultValue: 'It cannot represent spike synchrony, which is exactly what some regimes are.',
        }),
        t('model.rate.lim.2', {
          defaultValue: 'Agreement with a spiking network has to be shown by running both, not assumed.',
        }),
      ],
      use: t('model.rate.use', {
        defaultValue: 'Fast sweeps to find where interesting regimes live, before spending a full spiking run on them.',
      }),
      specimen: 'gear',
      refs: ['brunel-2000'],
    },
  ];
}

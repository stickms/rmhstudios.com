/**
 * The simulation studies, translated: the one list the simulations index, each
 * study page and the home teaser read. Every key is a literal `t()` call so the
 * extractor finds it. The ids (the route's allow-list) live in
 * `lib/adaptive-intelligence/simulations.ts`.
 *
 * Model parameters and counts are those of the cited papers. The Ledger excerpts
 * are illustrative (hashes are shortened and invented) and say so on the page. No
 * result is claimed beyond what a figure on the page computes.
 */
import { useTranslation } from 'react-i18next';
import type { SimulationId } from '@/lib/adaptive-intelligence/simulations';
import type { RefId } from './references';

export { SIMULATION_IDS, isSimulationId, type SimulationId } from '@/lib/adaptive-intelligence/simulations';

export interface SimulationStudy {
  id: SimulationId;
  plate: string;
  field: string;
  title: string;
  summary: string;
  question: string;
  facts: { label: string; value: string }[];
  steps: { name: string; detail: string }[];
  /** An illustrative Ledger entry for one run: code, not prose, so it is not translated. */
  ledger: string;
  checks: string;
  limits: string[];
  refs: RefId[];
  specimen: 'gear' | 'neuron' | 'card';
}

export function useSimulations(): SimulationStudy[] {
  const { t } = useTranslation('c-rmhtech');
  const fact = {
    model: t('sim.fact.model', { defaultValue: 'Model' }),
    size: t('sim.fact.size', { defaultValue: 'Size' }),
    integrator: t('sim.fact.integrator', { defaultValue: 'Integrator' }),
    source: t('sim.fact.source', { defaultValue: 'Source' }),
  };
  return [
    {
      id: 'brunel-2000',
      plate: 'I',
      field: t('sim.brunel.field', { defaultValue: 'Spiking network · balanced excitation and inhibition' }),
      title: t('sim.brunel.title', { defaultValue: 'Which dynamical regime did the network land in?' }),
      summary: t('sim.brunel.summary', {
        defaultValue:
          'Brunel’s network of leaky integrate-and-fire neurons has four regimes, chosen by two numbers: how strong inhibition is and how hard the external input drives it. The Emulator runs a point in that plane and then checks, from the spikes alone, which regime the run is in.',
      }),
      question: t('sim.brunel.question', {
        defaultValue:
          'For a given inhibition strength g and external drive, is the activity asynchronous and irregular, or has it locked into synchrony?',
      }),
      facts: [
        {
          label: fact.model,
          value: t('sim.brunel.model', {
            defaultValue: 'Current-based leaky integrate-and-fire; 10,000 excitatory and 2,500 inhibitory neurons',
          }),
        },
        {
          label: fact.size,
          value: t('sim.brunel.size', {
            defaultValue: 'Each neuron receives 1,000 excitatory and 250 inhibitory connections, drawn at random',
          }),
        },
        {
          label: fact.integrator,
          value: t('sim.brunel.int', { defaultValue: 'Exponential Euler, dt 0.1 ms, delay 1.5 ms (15 steps)' }),
        },
        { label: fact.source, value: 'Brunel 2000, J Comput Neurosci' },
      ],
      steps: [
        {
          name: t('sim.brunel.s1', { defaultValue: 'Propose' }),
          detail: t('sim.brunel.s1d', {
            defaultValue:
              'Pick g and the external rate relative to the threshold rate, and the size of the first run: a twelfth-scale miniature before the full network.',
          }),
        },
        {
          name: t('sim.brunel.s2', { defaultValue: 'Budget' }),
          detail: t('sim.brunel.s2d', {
            defaultValue:
              'Count synaptic events per second and memory from the formula on the compute page; refuse a run that does not fit the stated hardware.',
          }),
        },
        {
          name: t('sim.brunel.s3', { defaultValue: 'Run' }),
          detail: t('sim.brunel.s3d', {
            defaultValue: 'Simulate with a fixed seed; record spikes only after the initial transient has passed.',
          }),
        },
        {
          name: t('sim.brunel.s4', { defaultValue: 'Classify' }),
          detail: t('sim.brunel.s4d', {
            defaultValue:
              'Measure the mean rate, the coefficient of variation of inter-spike intervals and the population-rate spectrum, and label the regime from those.',
          }),
        },
      ],
      ledger:
        'run     b2000-g5-eta2   seed 2000\nmodel   brunel@4e1a…0c7  lif tau=20ms\nint     expEuler dt=0.1ms\nhw      cpu x86_64 · 1 rank\nspikes  sha256:51d0…b9e\nrate    summary.json sha256:0aa7…3c4',
      checks: t('sim.brunel.checks', {
        defaultValue:
          'The regime label is not trusted from the parameters alone. The run must show a rate and an irregularity consistent with the label, and a second seed must give the same regime.',
      }),
      limits: [
        t('sim.brunel.lim.1', {
          defaultValue:
            'The raster on this page is a miniature: its measured rate and irregularity are printed, and they are not the full network’s.',
        }),
        t('sim.brunel.lim.2', {
          defaultValue:
            'Brunel’s boundaries between regimes come from a mean-field analysis valid for large, sparse networks.',
        }),
      ],
      refs: ['brunel-2000', 'stimberg-2019', 'gewaltig-2007'],
      specimen: 'gear',
    },
    {
      id: 'potjans-diesmann',
      plate: 'II',
      field: t('sim.pd.field', { defaultValue: 'Cortical microcircuit · layered, eight populations' }),
      title: t('sim.pd.title', { defaultValue: 'One square millimetre of cortex, wired from anatomy' }),
      summary: t('sim.pd.summary', {
        defaultValue:
          'Potjans and Diesmann assembled a model of a patch of cortex from anatomical and physiological data: four layers, each with an excitatory and an inhibitory population, wired by a table of connection probabilities. It is the standard benchmark for how fast a simulator can run a realistic cortical network.',
      }),
      question: t('sim.pd.question', {
        defaultValue:
          'Does the simulated network reproduce the layer-specific firing statistics that the model was built to explain, at full scale?',
      }),
      facts: [
        {
          label: fact.model,
          value: t('sim.pd.model', {
            defaultValue: 'Leaky integrate-and-fire neurons with exponential synaptic currents',
          }),
        },
        {
          label: fact.size,
          value: t('sim.pd.size', {
            defaultValue: '77,169 neurons in eight populations and about 0.3 billion synapses',
          }),
        },
        {
          label: fact.integrator,
          value: t('sim.pd.int', { defaultValue: 'Exact subthreshold integration, dt 0.1 ms' }),
        },
        { label: fact.source, value: 'Potjans & Diesmann 2014, Cereb Cortex' },
      ],
      steps: [
        {
          name: t('sim.pd.s1', { defaultValue: 'Build' }),
          detail: t('sim.pd.s1d', {
            defaultValue:
              'Construct the connectivity from the probability table with a seeded generator, so the same seed gives the same graph.',
          }),
        },
        {
          name: t('sim.pd.s2', { defaultValue: 'Size' }),
          detail: t('sim.pd.s2d', {
            defaultValue:
              'About 0.3 billion synapses at 8 bytes each is a few gigabytes of connectivity, which decides how many ranks the run needs.',
          }),
        },
        {
          name: t('sim.pd.s3', { defaultValue: 'Run' }),
          detail: t('sim.pd.s3d', { defaultValue: 'Discard the first second of transient; record the next ten.' }),
        },
        {
          name: t('sim.pd.s4', { defaultValue: 'Validate' }),
          detail: t('sim.pd.s4d', {
            defaultValue:
              'Compare per-population rate distributions with the published ones, and report the distance, not a pass.',
          }),
        },
      ],
      ledger:
        'run     pd14-full       seed 55\nmodel   pd14@77a9…e12   77169 neurons\nint     exact-subthreshold dt=0.1ms\nhw      64 ranks · 1.2 TB/s fabric\nspikes  sha256:c93f…a01\nstats   rates.json sha256:77be…d58',
      checks: t('sim.pd.checks', {
        defaultValue:
          'Rates per population are compared with the published model’s using a distance measure the run states in advance. Re-running with a new connectivity seed shows how much of any difference is just sampling.',
      }),
      limits: [
        t('sim.pd.lim.1', {
          defaultValue: 'It models one column in isolation: no long-range input, no thalamus beyond a fixed drive.',
        }),
        t('sim.pd.lim.2', {
          defaultValue:
            'Simulators agree on statistics, not on individual spike times, because spiking networks are chaotic.',
        }),
      ],
      refs: ['potjans-diesmann-2014', 'markram-2015', 'gewaltig-2007'],
      specimen: 'neuron',
    },
    {
      id: 'c-elegans',
      plate: 'III',
      field: t('sim.ce.field', { defaultValue: 'Connectome-constrained · 302 neurons' }),
      title: t('sim.ce.title', { defaultValue: 'A wiring diagram is not yet a model' }),
      summary: t('sim.ce.summary', {
        defaultValue:
          'The nematode’s nervous system was reconstructed neuron by neuron: 302 neurons and which ones connect. As a graph that is a few hundred nodes, small enough to simulate in real time on a laptop. The graph fixes who talks to whom and not how strongly, with what sign or on what timescale, so those become the unknowns of the model.',
      }),
      question: t('sim.ce.question', {
        defaultValue:
          'How much of the network’s behaviour is determined by the wiring alone, and how much depends on parameters the wiring does not give?',
      }),
      facts: [
        {
          label: fact.model,
          value: t('sim.ce.model', {
            defaultValue:
              'Graded-potential point neurons on the connectome graph, with chemical and gap-junction edges',
          }),
        },
        {
          label: fact.size,
          value: t('sim.ce.size', { defaultValue: '302 neurons; edges from the published reconstruction' }),
        },
        {
          label: fact.integrator,
          value: t('sim.ce.int', { defaultValue: 'RK4, dt 0.5 ms; a few hundred neurons run faster than real time' }),
        },
        { label: fact.source, value: 'White et al. 1986, Phil Trans R Soc B' },
      ],
      steps: [
        {
          name: t('sim.ce.s1', { defaultValue: 'Load the graph' }),
          detail: t('sim.ce.s1d', {
            defaultValue:
              'Read the edge list and check the node count and degree distribution against the published tables before anything runs.',
          }),
        },
        {
          name: t('sim.ce.s2', { defaultValue: 'Declare the unknowns' }),
          detail: t('sim.ce.s2d', {
            defaultValue:
              'Edge weights, signs and time constants are free parameters, listed in the plan with the prior range for each.',
          }),
        },
        {
          name: t('sim.ce.s3', { defaultValue: 'Sample' }),
          detail: t('sim.ce.s3d', {
            defaultValue: 'Run an ensemble over the parameter ranges, each run seeded and recorded.',
          }),
        },
        {
          name: t('sim.ce.s4', { defaultValue: 'Report the spread' }),
          detail: t('sim.ce.s4d', {
            defaultValue:
              'Publish the distribution of outcomes across the ensemble, which is the honest answer to how much the wiring alone fixes.',
          }),
        },
      ],
      ledger:
        'run     ce302-ens-014   seed 14\nmodel   graph@2be5…91a  302 nodes\nint     rk4 dt=0.5ms\nparams  w~U(0,2) tau~U(5,50)ms\nstate   sha256:9ac2…f60\nensemble 256 members · json sha256:03d1…2ee',
      checks: t('sim.ce.checks', {
        defaultValue:
          'Structural checks come first: node count, degree distribution and symmetry of gap junctions must match the source. Dynamical checks are reported as a spread, never as one fitted run.',
      }),
      limits: [
        t('sim.ce.lim.1', {
          defaultValue:
            'Many of its neurons are thought to signal with graded potentials rather than spikes, so a spiking model would be the wrong tool.',
        }),
        t('sim.ce.lim.2', { defaultValue: 'Neuromodulation is not in a wiring diagram, so it is not in this model.' }),
      ],
      refs: ['white-1986', 'dorkenwald-2024'],
      specimen: 'neuron',
    },
    {
      id: 'hh-dt-study',
      plate: 'IV',
      field: t('sim.dt.field', { defaultValue: 'Numerics · conductance-based neuron' }),
      title: t('sim.dt.title', { defaultValue: 'How small must the time step be?' }),
      summary: t('sim.dt.summary', {
        defaultValue:
          'A simulation is only as accurate as its integrator. This study steps the Hodgkin–Huxley neuron with forward Euler and with RK4 at five time steps and measures the error in the time of the first spike against a reference run at 0.001 ms. The figure on this page is computed when the page loads.',
      }),
      question: t('sim.dt.question', {
        defaultValue:
          'What step size, with which integrator, keeps the first-spike error below a tolerance you choose?',
      }),
      facts: [
        {
          label: fact.model,
          value: t('sim.dt.model', { defaultValue: 'Hodgkin–Huxley, one compartment, constant 10 µA/cm² input' }),
        },
        { label: fact.size, value: t('sim.dt.size', { defaultValue: 'One neuron, 40 ms of simulated time' }) },
        {
          label: fact.integrator,
          value: t('sim.dt.int', { defaultValue: 'Forward Euler and RK4 at dt 0.2, 0.1, 0.05, 0.025 and 0.01 ms' }),
        },
        { label: fact.source, value: 'Hodgkin & Huxley 1952, J Physiol' },
      ],
      steps: [
        {
          name: t('sim.dt.s1', { defaultValue: 'Reference' }),
          detail: t('sim.dt.s1d', {
            defaultValue:
              'Run RK4 at dt 0.001 ms and take its first upward crossing of 0 mV, interpolated, as the reference time.',
          }),
        },
        {
          name: t('sim.dt.s2', { defaultValue: 'Sweep' }),
          detail: t('sim.dt.s2d', {
            defaultValue: 'Repeat at each larger dt with each integrator and record the absolute difference.',
          }),
        },
        {
          name: t('sim.dt.s3', { defaultValue: 'Fit the order' }),
          detail: t('sim.dt.s3d', {
            defaultValue:
              'Halving dt should halve the error of Euler (first order) and cut RK4’s by far more; a method that does not is flagged.',
          }),
        },
        {
          name: t('sim.dt.s4', { defaultValue: 'Choose' }),
          detail: t('sim.dt.s4d', {
            defaultValue:
              'Pick the largest dt whose error is below tolerance and record it in the Ledger with the study that justified it.',
          }),
        },
      ],
      ledger:
        'run     hh-dt-0.025     seed -\nmodel   hh@1d6c…b30     squid axon\nint     rk4 dt=0.025ms\ninput   I=10 uA/cm2 T=40ms\nspikes  sha256:ee14…7a2\nerror   first-spike |dt| vs ref',
      checks: t('sim.dt.checks', {
        defaultValue:
          'The reference is itself checked: RK4 at 0.001 ms and at 0.002 ms must agree on the first spike time to well below the smallest error being measured.',
      }),
      limits: [
        t('sim.dt.lim.1', {
          defaultValue:
            'The first-spike time is one statistic; a different statistic, such as the spike count over a long run, can demand a different step.',
        }),
        t('sim.dt.lim.2', {
          defaultValue: 'Real-valued errors here depend on the input current; the order of convergence does not.',
        }),
      ],
      refs: ['hodgkin-huxley-1952'],
      specimen: 'gear',
    },
    {
      id: 'neuromorphic-port',
      plate: 'V',
      field: t('sim.nm.field', { defaultValue: 'Neuromorphic hardware · accuracy against energy' }),
      title: t('sim.nm.title', { defaultValue: 'What does a network lose when it moves onto a chip?' }),
      summary: t('sim.nm.summary', {
        defaultValue:
          'Neuromorphic chips run spiking networks with low-precision weights, fixed neuron models and limited connectivity per core. Porting means quantising and re-mapping a validated floating-point network, then measuring what changed. This is the plan the Emulator follows; no energy figure is claimed here.',
      }),
      question: t('sim.nm.question', {
        defaultValue:
          'At what weight precision and core mapping does the ported network still match the reference on the statistics that matter?',
      }),
      facts: [
        {
          label: fact.model,
          value: t('sim.nm.model', {
            defaultValue: 'A validated floating-point spiking network, quantised to the target’s weight bits',
          }),
        },
        {
          label: fact.size,
          value: t('sim.nm.size', {
            defaultValue: 'Bounded by neurons and synapses per core and by routing between cores',
          }),
        },
        {
          label: fact.integrator,
          value: t('sim.nm.int', {
            defaultValue: 'Fixed time step set by the chip; the reference is re-run at that step first',
          }),
        },
        { label: fact.source, value: 'Davies et al. 2018; Furber et al. 2014; Merolla et al. 2014' },
      ],
      steps: [
        {
          name: t('sim.nm.s1', { defaultValue: 'Match the clock' }),
          detail: t('sim.nm.s1d', {
            defaultValue:
              'Re-run the reference at the chip’s time step so that discretisation error is separated from quantisation error.',
          }),
        },
        {
          name: t('sim.nm.s2', { defaultValue: 'Quantise' }),
          detail: t('sim.nm.s2d', {
            defaultValue:
              'Round weights to the available bits with a stated rule and record the distribution of rounding errors.',
          }),
        },
        {
          name: t('sim.nm.s3', { defaultValue: 'Map' }),
          detail: t('sim.nm.s3d', {
            defaultValue:
              'Partition neurons across cores, check fan-in and fan-out limits, and count inter-core spike traffic.',
          }),
        },
        {
          name: t('sim.nm.s4', { defaultValue: 'Compare' }),
          detail: t('sim.nm.s4d', {
            defaultValue:
              'Report the same statistics as the reference run, and measured energy per synaptic event only if a power measurement exists.',
          }),
        },
      ],
      ledger:
        'run     port-q6-map2    seed 7\nmodel   ref@c803…4de    quant 6 bit\nhw      neuromorphic · 128 cores\nmap     partition sha256:3be7…10c\nspikes  sha256:6d52…aa1\ndelta   rate, CV vs ref → report.json',
      checks: t('sim.nm.checks', {
        defaultValue:
          'Two comparisons, not one: the float reference against its own re-run at the chip’s step, and the ported run against that. Only the second difference is the cost of quantisation.',
      }),
      limits: [
        t('sim.nm.lim.1', {
          defaultValue: 'Chips differ in neuron model, so a port may need to refit parameters, not only round them.',
        }),
        t('sim.nm.lim.2', {
          defaultValue:
            'Energy depends on activity: a figure without the firing rate and the spike traffic it was measured at means nothing.',
        }),
      ],
      refs: ['davies-2018', 'furber-2014', 'merolla-2014'],
      specimen: 'card',
    },
  ];
}

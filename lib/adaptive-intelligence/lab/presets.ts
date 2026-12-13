/**
 * Compositions along the evolutionary path, each built by hand from the published anatomy and physiology it names
 * (sources in `sources.ts`; what each preset leaves out is in its `limits`). They are body plans in miniature, not
 * reconstructions: cell counts are the real ones where the animal's are known and small (the worm), and scaled
 * otherwise; weights and drives were tuned on this kernel until each circuit does the one thing its source describes.
 *
 * The English names here are fallbacks; the page shows each through `t()` (components/rmhtech/lab/text.ts).
 */
import { DEFAULT_NOISE, DEFAULT_STDP } from './types';
import type { Composition, NeuronModel, PopKind, Population, Projection, Pulse } from './types';
import type { SourceId } from './sources';

export type PresetId =
  | 'nerve-net'
  | 'worm'
  | 'insect'
  | 'hindbrain'
  | 'tectum'
  | 'thalamocortical'
  | 'basal-ganglia'
  | 'cortex';

export interface Preset {
  id: PresetId;
  /** The step on the path, for grouping: cnidarian, bilaterian, insect, vertebrate. */
  stage: 'cnidarian' | 'bilaterian' | 'insect' | 'vertebrate';
  sources: readonly SourceId[];
  build: () => Composition;
}

type PopOpts = Partial<Omit<Population, 'id' | 'name' | 'kind' | 'model' | 'size' | 'x' | 'y'>>;

function pop(
  id: string,
  name: string,
  kind: PopKind,
  model: NeuronModel,
  size: number,
  x: number,
  y: number,
  o: PopOpts = {},
): Population {
  return {
    id,
    name,
    kind,
    model,
    izh: o.izh ?? (kind === 'inh' ? 'fs' : 'rs'),
    size,
    noise: o.noise ?? 0,
    drive: o.drive ?? 0,
    driveWeight: o.driveWeight ?? 1,
    pulse: o.pulse ?? null,
    x,
    y,
  };
}
function con(from: string, to: string, p: number, weight: number, delay = 1.5, plastic = false): Projection {
  return { id: `${from}-${to}`, from, to, p, weight, delay, plastic };
}
const pulse = (rate: number, start: number, period: number, duration: number): Pulse => ({ rate, start, period, duration });

function comp(name: string, seed: number, populations: Population[], projections: Projection[], o: Partial<Composition> = {}): Composition {
  return {
    version: 1,
    name,
    seed,
    populations,
    projections,
    noise: { ...DEFAULT_NOISE, ...o.noise },
    stdp: { ...DEFAULT_STDP, ...o.stdp },
  };
}

export const PRESETS: readonly Preset[] = [
  {
    // Hydra: a diffuse net with no centre. Dupre & Yuste (2017) imaged its whole nervous system and found separate,
    // non-overlapping networks, each firing together: contraction bursts in the ectoderm, and two rhythmic-potential
    // networks. Three uncoupled nets of densely, slowly coupled adapting cells; each ignites and burns out on its own.
    id: 'nerve-net',
    stage: 'cnidarian',
    sources: ['dupre-yuste-2017', 'bosch-2017', 'satterlie-2011'],
    build: () =>
      comp(
        'Nerve net',
        11,
        [
          pop('cb', 'Contraction burst net', 'exc', 'izh', 400, 0.22, 0.3, { izh: 'rs', noise: 2.2, drive: 380, driveWeight: 2 }),
          pop('rp1', 'Rhythmic potential net 1', 'exc', 'izh', 250, 0.72, 0.28, { izh: 'rs', noise: 2.2, drive: 390, driveWeight: 2 }),
          pop('rp2', 'Rhythmic potential net 2', 'exc', 'izh', 250, 0.5, 0.78, { izh: 'rs', noise: 2.2, drive: 380, driveWeight: 2 }),
        ],
        [con('cb', 'cb', 0.05, 7, 6), con('rp1', 'rp1', 0.04, 11, 4), con('rp2', 'rp2', 0.04, 10, 5)],
      ),
  },
  {
    // C. elegans: the touch circuit of Chalfie et al. (1985) on the ventral cord, cell counts from White et al. (1986).
    // Anterior touch (ALM, AVM) drives AVD and AVA and the A-type motor neurons: backward. Posterior touch (PLM)
    // drives PVC and AVB and the B-type motor neurons: forward. Most of the worm's neurons signal with graded
    // potentials (Goodman et al. 1998), so these are rate units.
    id: 'worm',
    stage: 'bilaterian',
    sources: ['chalfie-1985', 'white-1986', 'goodman-1998', 'wen-2012', 'arendt-2016'],
    build: () =>
      comp(
        'Worm touch circuit',
        302,
        [
          pop('alm', 'Anterior touch (ALM, AVM)', 'exc', 'rate', 3, 0.1, 0.22, { pulse: pulse(3000, 600, 4000, 400), noise: 0.5 }),
          pop('plm', 'Posterior touch (PLM)', 'exc', 'rate', 2, 0.1, 0.78, { pulse: pulse(3000, 2600, 4000, 400), noise: 0.5 }),
          pop('avd', 'AVD', 'exc', 'rate', 2, 0.36, 0.16, { noise: 0.5 }),
          pop('ava', 'AVA (backward)', 'exc', 'rate', 2, 0.52, 0.3, { noise: 0.5 }),
          pop('pvc', 'PVC', 'exc', 'rate', 2, 0.36, 0.84, { noise: 0.5 }),
          pop('avb', 'AVB (forward)', 'exc', 'rate', 2, 0.52, 0.7, { noise: 0.5, drive: 300, driveWeight: 1 }),
          pop('mna', 'A-type motor (VA, DA)', 'exc', 'rate', 21, 0.8, 0.26, { noise: 0.5 }),
          pop('mnb', 'B-type motor (VB, DB)', 'exc', 'rate', 18, 0.8, 0.74, { noise: 0.5 }),
          pop('mnd', 'D-type motor (DD, VD)', 'inh', 'rate', 19, 0.93, 0.5, { noise: 0.5 }),
        ],
        [
          con('alm', 'avd', 1, 6, 2),
          con('alm', 'ava', 1, 3, 2),
          con('avd', 'ava', 1, 6, 2),
          con('plm', 'pvc', 1, 6, 2),
          con('pvc', 'avb', 1, 6, 2),
          con('ava', 'mna', 1, 4, 3),
          con('avb', 'mnb', 1, 4, 3),
          con('mna', 'mnd', 0.3, 1, 3),
          con('mnb', 'mnd', 0.3, 1, 3),
        ],
      ),
  },
  {
    // The insect mushroom body: about 150 projection neurons, about 2,000 Kenyon cells per side, each Kenyon cell
    // sampling about seven projection neurons at random (Caron et al. 2013); one giant inhibitory neuron, APL, pools
    // the Kenyon cells and inhibits them all, which keeps the odour code sparse (Lin et al. 2014); 34 output neurons
    // read the Kenyon cells (Aso et al. 2014). Plasticity on the Kenyon cell outputs stands in for learning there.
    id: 'insect',
    stage: 'insect',
    sources: ['heisenberg-2003', 'caron-2013', 'lin-2014', 'aso-2014'],
    build: () =>
      comp(
        'Mushroom body',
        2013,
        [
          pop('pna', 'Projection neurons, odour A', 'exc', 'lif', 75, 0.1, 0.28, { drive: 400, driveWeight: 1, noise: 2, pulse: pulse(1500, 200, 1600, 400) }),
          pop('pnb', 'Projection neurons, odour B', 'exc', 'lif', 75, 0.1, 0.72, { drive: 400, driveWeight: 1, noise: 2, pulse: pulse(1500, 1000, 1600, 400) }),
          pop('kc', 'Kenyon cells', 'exc', 'lif', 2000, 0.46, 0.5, { noise: 0.5 }),
          pop('apl', 'APL', 'inh', 'rate', 1, 0.5, 0.12),
          pop('mbon', 'Output neurons (MBONs)', 'exc', 'lif', 34, 0.84, 0.5, { noise: 1 }),
        ],
        [
          con('pna', 'kc', 0.047, 1.6, 2),
          con('pnb', 'kc', 0.047, 1.6, 2),
          con('kc', 'apl', 1, 0.3, 1),
          con('apl', 'kc', 1, 6, 1),
          con('kc', 'mbon', 0.5, 1, 2, true),
        ],
      ),
  },
  {
    // The vertebrate hindbrain and spinal cord: the half-centre of Brown (1911) as Grillner (2003) describes it in the
    // lamprey. Each side's excitatory interneurons excite each other and their side's commissural inhibitory
    // interneurons, which cross and silence the other side; adaptation ends each burst, so the sides alternate.
    id: 'hindbrain',
    stage: 'vertebrate',
    sources: ['brown-1911', 'grillner-2003', 'marder-bucher-2001', 'kiehn-2016'],
    build: () =>
      comp(
        'Hindbrain rhythm',
        1911,
        [
          pop('drive', 'Brainstem drive', 'exc', 'lif', 100, 0.5, 0.1, { drive: 1800, driveWeight: 1.5, noise: 1 }),
          pop('el', 'Excitatory, left', 'exc', 'izh', 120, 0.22, 0.42, { izh: 'rs', noise: 1.5 }),
          pop('er', 'Excitatory, right', 'exc', 'izh', 120, 0.78, 0.42, { izh: 'rs', noise: 1.5 }),
          pop('il', 'Crossing inhibitory, left', 'inh', 'izh', 60, 0.36, 0.66, { izh: 'fs', noise: 1 }),
          pop('ir', 'Crossing inhibitory, right', 'inh', 'izh', 60, 0.64, 0.66, { izh: 'fs', noise: 1 }),
          pop('ml', 'Motor neurons, left', 'exc', 'lif', 60, 0.14, 0.88, { noise: 1 }),
          pop('mr', 'Motor neurons, right', 'exc', 'lif', 60, 0.86, 0.88, { noise: 1 }),
        ],
        [
          con('drive', 'el', 0.1, 2.2, 2),
          con('drive', 'er', 0.1, 2.2, 2),
          con('el', 'el', 0.2, 2.5, 2),
          con('er', 'er', 0.2, 2.5, 2),
          con('el', 'il', 0.2, 4, 2),
          con('er', 'ir', 0.2, 4, 2),
          con('il', 'er', 0.3, 6, 2),
          con('ir', 'el', 0.3, 6, 2),
          con('il', 'ir', 0.2, 3, 2),
          con('ir', 'il', 0.2, 3, 2),
          con('el', 'ml', 0.2, 3, 2),
          con('er', 'mr', 0.2, 3, 2),
        ],
      ),
  },
  {
    // The midbrain tectum (superior colliculus in mammals): each side maps the opposite half of the visual field and
    // drives orienting toward it (Isa et al. 2021). Two retinal fields flash in turn; each tectum's local inhibition
    // also reaches across, so one side wins and one turn command is given.
    id: 'tectum',
    stage: 'vertebrate',
    sources: ['isa-2021', 'striedter-2006'],
    build: () =>
      comp(
        'Midbrain tectum',
        2021,
        [
          pop('rl', 'Retina, left field', 'exc', 'lif', 150, 0.1, 0.25, { drive: 200, driveWeight: 3, pulse: pulse(1500, 300, 1400, 250) }),
          pop('rr', 'Retina, right field', 'exc', 'lif', 150, 0.1, 0.75, { drive: 200, driveWeight: 3, pulse: pulse(1500, 1000, 1400, 250) }),
          pop('tr', 'Right tectum', 'exc', 'izh', 200, 0.45, 0.25, { izh: 'rs', noise: 1.5 }),
          pop('tl', 'Left tectum', 'exc', 'izh', 200, 0.45, 0.75, { izh: 'rs', noise: 1.5 }),
          pop('itr', 'Inhibition, right', 'inh', 'izh', 50, 0.62, 0.42, { izh: 'fs', noise: 1 }),
          pop('itl', 'Inhibition, left', 'inh', 'izh', 50, 0.62, 0.58, { izh: 'fs', noise: 1 }),
          pop('turnl', 'Turn left', 'exc', 'lif', 40, 0.88, 0.25, { noise: 1 }),
          pop('turnr', 'Turn right', 'exc', 'lif', 40, 0.88, 0.75, { noise: 1 }),
        ],
        [
          con('rl', 'tr', 0.1, 3.5, 3),
          con('rr', 'tl', 0.1, 3.5, 3),
          con('tr', 'tr', 0.05, 1.5, 2),
          con('tl', 'tl', 0.05, 1.5, 2),
          con('tr', 'itr', 0.2, 2, 2),
          con('tl', 'itl', 0.2, 2, 2),
          con('itr', 'tl', 0.3, 5, 2),
          con('itl', 'tr', 0.3, 5, 2),
          con('itr', 'tr', 0.1, 2, 2),
          con('itl', 'tl', 0.1, 2, 2),
          con('tr', 'turnl', 0.2, 3, 3),
          con('tl', 'turnr', 0.2, 3, 3),
        ],
      ),
  },
  {
    // A thalamocortical loop in the spirit of Izhikevich & Edelman (2008): thalamic relay cells (Izhikevich's
    // thalamocortical type) drive a cortical layer of regular-spiking excitatory and fast-spiking inhibitory cells;
    // cortex projects back to the relay and to the reticular nucleus, whose inhibition of the relay closes the loop.
    id: 'thalamocortical',
    stage: 'vertebrate',
    sources: ['izhikevich-edelman-2008', 'izhikevich-2003', 'izhikevich-2004'],
    build: () =>
      comp(
        'Thalamocortical loop',
        2008,
        [
          pop('in', 'Sensory input', 'exc', 'lif', 100, 0.08, 0.5, { drive: 300, driveWeight: 2, pulse: pulse(1200, 400, 1500, 200) }),
          pop('tc', 'Thalamic relay', 'exc', 'izh', 150, 0.32, 0.5, { izh: 'tc', noise: 1.5, drive: 400, driveWeight: 1.5 }),
          pop('trn', 'Reticular nucleus', 'inh', 'izh', 60, 0.36, 0.14, { izh: 'lts', noise: 1.5 }),
          pop('ce', 'Cortex, excitatory', 'exc', 'izh', 800, 0.7, 0.4, { izh: 'rs', noise: 2, drive: 600, driveWeight: 1.5 }),
          pop('ci', 'Cortex, inhibitory', 'inh', 'izh', 200, 0.74, 0.82, { izh: 'fs', noise: 2, drive: 600, driveWeight: 1.5 }),
        ],
        [
          con('in', 'tc', 0.1, 3, 2),
          con('tc', 'ce', 0.05, 2.5, 3),
          con('tc', 'ci', 0.05, 2.5, 3),
          con('tc', 'trn', 0.1, 2, 2),
          con('ce', 'ce', 0.02, 1.2, 2),
          con('ce', 'ci', 0.05, 1.5, 2),
          con('ci', 'ce', 0.08, 4, 1),
          con('ci', 'ci', 0.05, 3, 1),
          con('ce', 'tc', 0.01, 1.5, 6),
          con('ce', 'trn', 0.02, 1.5, 6),
          con('trn', 'tc', 0.2, 3, 2),
        ],
      ),
  },
  {
    // Basal ganglia action selection after Gurney, Prescott & Redgrave (2001): two channels, A and B. Each output
    // nucleus (GPi/SNr) fires tonically and holds its thalamic channel shut. A cortical plan excites its striatal
    // channel, whose focused inhibition silences that channel's output and opens its thalamus; the subthalamic
    // nucleus excites every output diffusely, so the stronger plan wins and the weaker is held off.
    id: 'basal-ganglia',
    stage: 'vertebrate',
    sources: ['redgrave-1999', 'gurney-2001', 'grillner-robertson-2016'],
    build: () =>
      comp(
        'Basal ganglia selection',
        2001,
        [
          pop('ca', 'Cortex, plan A', 'exc', 'lif', 100, 0.06, 0.25, { drive: 400, driveWeight: 2, pulse: pulse(1800, 300, 2000, 900) }),
          pop('cb', 'Cortex, plan B', 'exc', 'lif', 100, 0.06, 0.75, { drive: 400, driveWeight: 2, pulse: pulse(700, 800, 2000, 900) }),
          pop('sa', 'Striatum A', 'inh', 'lif', 100, 0.3, 0.2, { noise: 1 }),
          pop('sb', 'Striatum B', 'inh', 'lif', 100, 0.3, 0.8, { noise: 1 }),
          pop('stn', 'Subthalamic nucleus', 'exc', 'lif', 50, 0.36, 0.5, { drive: 1500, driveWeight: 1.5, noise: 1 }),
          pop('gpe', 'GPe', 'inh', 'lif', 50, 0.56, 0.5, { drive: 2500, driveWeight: 1.5, noise: 1 }),
          pop('ga', 'GPi/SNr A', 'inh', 'lif', 50, 0.66, 0.2, { drive: 2500, driveWeight: 1.5, noise: 1 }),
          pop('gb', 'GPi/SNr B', 'inh', 'lif', 50, 0.66, 0.8, { drive: 2500, driveWeight: 1.5, noise: 1 }),
          pop('tha', 'Thalamus A', 'exc', 'lif', 50, 0.92, 0.2, { drive: 2000, driveWeight: 1.5, noise: 1 }),
          pop('thb', 'Thalamus B', 'exc', 'lif', 50, 0.92, 0.8, { drive: 2000, driveWeight: 1.5, noise: 1 }),
        ],
        [
          con('ca', 'sa', 0.2, 1.2, 2),
          con('cb', 'sb', 0.2, 1.2, 2),
          con('ca', 'stn', 0.1, 3, 2),
          con('cb', 'stn', 0.1, 3, 2),
          con('sa', 'ga', 0.3, 3, 2),
          con('sb', 'gb', 0.3, 3, 2),
          con('stn', 'ga', 0.3, 3.5, 2),
          con('stn', 'gb', 0.3, 3.5, 2),
          con('stn', 'gpe', 0.3, 1.5, 2),
          con('gpe', 'stn', 0.3, 1.5, 2),
          con('gpe', 'ga', 0.2, 1, 2),
          con('gpe', 'gb', 0.2, 1, 2),
          con('ga', 'tha', 0.4, 3, 2),
          con('gb', 'thb', 0.4, 3, 2),
        ],
      ),
  },
  {
    // A balanced cortex: Brunel's (2000) sparsely connected excitatory and inhibitory network, at 20,000 cells. Strong
    // recurrent inhibition balances excitation, and cells fire irregularly and asynchronously at low rates (van
    // Vreeswijk & Sompolinsky 1996). The largest preset; its speed is read off the counter.
    id: 'cortex',
    stage: 'vertebrate',
    sources: ['van-vreeswijk-1996', 'brunel-2000'],
    build: () =>
      comp(
        'Balanced cortex',
        2000,
        [
          pop('e', 'Excitatory', 'exc', 'lif', 16000, 0.3, 0.5, { drive: 5500, driveWeight: 0.2 }),
          pop('i', 'Inhibitory', 'inh', 'lif', 4000, 0.7, 0.5, { drive: 5500, driveWeight: 0.2 }),
        ],
        [con('e', 'e', 0.01, 0.2, 1.5), con('e', 'i', 0.01, 0.2, 1.5), con('i', 'e', 0.01, 1.4, 1.5), con('i', 'i', 0.01, 1.4, 1.5)],
      ),
  },
];

export const presetById = (id: string): Preset | undefined => PRESETS.find((p) => p.id === id);

/** The composition Compose opens on: a small balanced network, quick to build on any device. */
export function starterComposition(): Composition {
  return comp(
    'A first network',
    1,
    [
      pop('e', 'Excitatory', 'exc', 'lif', 800, 0.25, 0.5, { drive: 5500, driveWeight: 0.2 }),
      pop('i', 'Inhibitory', 'inh', 'lif', 200, 0.75, 0.5, { drive: 5500, driveWeight: 0.2 }),
    ],
    [con('e', 'e', 0.1, 0.2, 1.5), con('e', 'i', 0.1, 0.2, 1.5), con('i', 'e', 0.1, 1.4, 1.5), con('i', 'i', 0.1, 1.4, 1.5)],
  );
}

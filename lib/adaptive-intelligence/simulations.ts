/**
 * The simulation studies on the Adaptive Intelligence microsite: the allow-list
 * for `/adaptive-intelligence/simulations/$simulation`, the sitemap list and the
 * English head copy. Page copy is translated in `components/rmhtech/simulations.ts`.
 */
export type SimulationId = 'brunel-2000' | 'potjans-diesmann' | 'c-elegans' | 'hh-dt-study' | 'neuromorphic-port';

export const SIMULATION_IDS: readonly SimulationId[] = [
  'brunel-2000',
  'potjans-diesmann',
  'c-elegans',
  'hh-dt-study',
  'neuromorphic-port',
];

export function isSimulationId(value: string): value is SimulationId {
  return (SIMULATION_IDS as readonly string[]).includes(value);
}

export const SIMULATION_HEAD: Record<SimulationId, { title: string; description: string }> = {
  'brunel-2000': {
    title: 'Brunel 2000: asynchronous irregular regimes in a spiking network',
    description:
      'A run of the Brunel network family: model, parameters, the regimes it can sit in, how the Emulator checks which one it got, and a miniature raster computed on the page.',
  },
  'potjans-diesmann': {
    title: 'The Potjans–Diesmann cortical microcircuit: 77,169 neurons, one column',
    description:
      'Simulating the eight-population layered microcircuit: what the model fixes, what a run costs, and how a result is validated against published rates.',
  },
  'c-elegans': {
    title: 'A connectome-constrained network for C. elegans: 302 neurons as a graph',
    description:
      'Turning the 302-neuron wiring diagram into a simulated network: what the graph fixes, what it leaves free, and why parameters are the hard part.',
  },
  'hh-dt-study': {
    title: 'Hodgkin–Huxley numerics: a time-step study, Euler against RK4',
    description:
      'First-spike error against step size for forward Euler and fourth-order Runge–Kutta on the Hodgkin–Huxley model, computed live from the equations.',
  },
  'neuromorphic-port': {
    title: 'Porting a spiking network to neuromorphic hardware: accuracy against energy',
    description:
      'What changes when a floating-point network is quantised onto a neuromorphic chip, which errors to measure, and how the trade is reported.',
  },
};

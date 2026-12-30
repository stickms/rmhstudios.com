/**
 * The simulation studies on the Adaptive Intelligence microsite: the allow-list
 * for `/adaptive-intelligence/simulations/$simulation`, and the sitemap list. The
 * English head copy is in `./simulations.head.ts`. Page copy is translated in
 * `components/rmhtech/simulations.ts`.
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

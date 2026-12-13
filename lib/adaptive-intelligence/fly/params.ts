/**
 * The leaky integrate-and-fire model of Shiu et al. (Nature 634, 210-219, 2024, "A Drosophila computational brain
 * model reveals sensorimotor processing"), with every constant as the paper's Methods and the published code
 * (github.com/philshiu/Drosophila_brain_model, model.py `default_params`, MIT) state it:
 *
 *   dv/dt = (g - (v - V_rest)) / T_mbr        dg/dt = -g / tau        g_i <- g_i + w_ji on a spike of j
 *
 * w_ji = (synapses from j to i) x W_syn x (+1 if j is excitatory, -1 if inhibitory). A neuron is inhibitory when
 * most of its presynaptic sites are predicted GABA or glutamate; acetylcholine, dopamine, octopamine and serotonin
 * neurons are excitatory. On a spike v and g are reset and the neuron is refractory (v and g are frozen, input still
 * adds to g). Stimulated neurons get Poisson input straight onto v with weight W_syn x 250 (enough for one input to
 * cause a spike) and have no refractory period (model.py `poi`).
 *
 * The paper does not state the time step; the code uses Brian 2's default clock, 0.1 ms, and its exact ('linear')
 * integrator. This engine integrates the same two linear equations exactly over each step.
 */
export const SHIU_PARAMS = {
  /** resting potential, mV (Kakaria and de Bivort 2017) */
  vRest: -52,
  /** reset potential after a spike, mV */
  vReset: -52,
  /** spike threshold, mV */
  vThreshold: -45,
  /** membrane time constant, ms: C_mbr 2 uF/cm2 x R_mbr 10 kOhm cm2 */
  tauM: 20,
  /** synaptic decay time constant, ms (Juergensen et al. 2021) */
  tauSyn: 5,
  /** refractory period, ms (Lazar et al. 2021) */
  refractory: 2.2,
  /** delay from a spike to the change in the postsynaptic neuron, ms (Paul et al. 2015) */
  delay: 1.8,
  /** weight per synapse, mV: the model's one free parameter, set so 100 Hz sugar input gives ~80% of maximal MN9 */
  wSyn: 0.275,
  /** Poisson input weight as a multiple of wSyn (model.py f_poi) */
  poissonScale: 250,
  /** the code's default stimulation rate, Hz (model.py r_poi) */
  defaultRate: 150,
  /** Brian 2's default clock, ms */
  dt: 0.1,
} as const;

export type LifParams = { -readonly [K in keyof typeof SHIU_PARAMS]: number };

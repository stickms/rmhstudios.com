/**
 * The neuron models the Adaptive Intelligence microsite documents: the allow-list
 * for `/adaptive-intelligence/models/$model`, the sitemap list and the English
 * head copy each route uses (the route head runs before any translation loads).
 * The page copy itself is translated in `components/rmhtech/models.ts`.
 */
export type ModelId = 'lif' | 'izhikevich' | 'hodgkin-huxley' | 'multicompartment' | 'rate';

export const MODEL_IDS: readonly ModelId[] = ['lif', 'izhikevich', 'hodgkin-huxley', 'multicompartment', 'rate'];

export function isModelId(value: string): value is ModelId {
  return (MODEL_IDS as readonly string[]).includes(value);
}

export const MODEL_HEAD: Record<ModelId, { title: string; description: string }> = {
  lif: {
    title: 'Leaky integrate-and-fire: the equation, its f–I curve and its cost',
    description:
      'The leaky integrate-and-fire neuron: one linear ODE and a reset rule, its closed-form firing rate, what it assumes and what a step costs.',
  },
  izhikevich: {
    title: 'The Izhikevich model: two variables, many firing patterns',
    description:
      'The two-variable Izhikevich neuron: equations, the four parameter sets that give regular spiking, bursting, chattering and fast spiking, and its cost.',
  },
  'hodgkin-huxley': {
    title: 'Hodgkin–Huxley: conductance-based current balance, with numerics',
    description:
      'The Hodgkin–Huxley equations, the gating variables, why the system is stiff-ish and what a time step costs, with the dt study computed on the page.',
  },
  multicompartment: {
    title: 'Multi-compartment models: the cable equation, discretised',
    description:
      'The cable equation and its compartmental discretisation: what a tree of cylinders adds to a point neuron, the tridiagonal-like solve and its cost.',
  },
  rate: {
    title: 'Rate models: populations as one equation',
    description:
      'Rate and mean-field models: a population as a single differential equation, what that gives up, and where it agrees with spiking networks.',
  },
};

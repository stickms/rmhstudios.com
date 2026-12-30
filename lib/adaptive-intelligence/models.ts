/**
 * The neuron models the Adaptive Intelligence microsite documents: the allow-list
 * for `/adaptive-intelligence/models/$model`, and the sitemap list. The English
 * head copy is in `./models.head.ts`.
 * The page copy itself is translated in `components/rmhtech/models.ts`.
 */
export type ModelId = 'lif' | 'izhikevich' | 'hodgkin-huxley' | 'multicompartment' | 'rate';

export const MODEL_IDS: readonly ModelId[] = ['lif', 'izhikevich', 'hodgkin-huxley', 'multicompartment', 'rate'];

export function isModelId(value: string): value is ModelId {
  return (MODEL_IDS as readonly string[]).includes(value);
}

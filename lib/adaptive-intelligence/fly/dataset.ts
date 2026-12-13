/**
 * The fly brain data file, as the page announces it before the reader downloads it. Written by
 * scripts/adaptive-intelligence/build-fly-connectome.py; run it again rather than editing these numbers.
 */
export const FLY_DATASET = {
  url: '/adaptive-intelligence/fly/fly-brain-783.bin.gz',
  metaUrl: '/adaptive-intelligence/fly/fly-brain-783.json',
  bytes: 5145147,
  metaBytes: 5562,
  neurons: 138639,
  edges: 2700513,
  synapses: 34153566,
  allPairs: 15091983,
  allSynapses: 54492922,
  minSyn: 5,
  inhibitory: 44065,
} as const;

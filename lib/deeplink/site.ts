/**
 * RMH Deeplink's address book: every page slug, capability and atlas region the microsite serves, the old
 * `/deeplink/<slug>` addresses of the raw-HTML site it replaced and where they now go, and the English title and
 * description each route's `head()` writes.
 *
 * The route files read this, so it lands in the entry bundle every page loads: keep it to ids and one line each. The
 * pages themselves are translated (`components/deeplink/data/*`, namespace `c-deeplink`).
 */

/** The single pages under `/deeplink/<page>`, in menu order. */
export const DEEPLINK_PAGES = [
  'overview',
  'co-scientist',
  'capabilities',
  'instrument',
  'methods',
  'atlas',
  'glossary',
  'bibliography',
  'open-problems',
  'ethics',
  'charter',
] as const;
export type DeeplinkPage = (typeof DEEPLINK_PAGES)[number];

/**
 * The single pages that have their own route file (`app/routes/deeplink/<page>.tsx`) rather than going through
 * `/deeplink/$page`. They are declared in `lib/verticals.ts`, which puts them in the sitemap, so the `$page` list
 * below leaves them out.
 */
export const DEEPLINK_ROUTED_PAGES = [
  'overview',
  'glossary',
  'bibliography',
  'charter',
  'atlas',
  'capabilities',
  'co-scientist',
  'instrument',
  'methods',
  'ethics',
  'open-problems',
] as const satisfies readonly DeeplinkPage[];

/** The six capabilities, one page each at `/deeplink/capabilities/<id>`, in the order of the research loop. */
export const CAPABILITY_IDS = [
  'decoder-design',
  'calibration-drift',
  'closed-loop-simulation',
  'signal-quality',
  'dataset-audit',
  'write-up',
] as const;
export type CapabilityId = (typeof CAPABILITY_IDS)[number];

/** The eight atlas plates, at `/deeplink/atlas/<region>`, in the order of the brain tour. */
export const REGION_IDS = [
  'prefrontal',
  'motor',
  'somatosensory',
  'visual',
  'temporal',
  'hippocampus',
  'thalamus',
  'cerebellum',
] as const;
export type RegionId = (typeof REGION_IDS)[number];

export const isDeeplinkPage = (v: string): v is DeeplinkPage => (DEEPLINK_PAGES as readonly string[]).includes(v);
export const isCapabilityId = (v: string): v is CapabilityId => (CAPABILITY_IDS as readonly string[]).includes(v);
export const isRegionId = (v: string): v is RegionId => (REGION_IDS as readonly string[]).includes(v);

/**
 * The raw-HTML site (a general AI lab, retired 2026-12-06) had these nine pages, and the clinic walk had a preview address. None of their content was carried
 * over; each old address answers 301 with the closest page of the new site, or the front page where nothing is close.
 */
export const LEGACY_REDIRECTS: Readonly<Record<string, string>> = {
  'foundation-models': '/deeplink/co-scientist',
  'ai-for-science': '/deeplink/co-scientist',
  'agents-rl': '/deeplink/capabilities/closed-loop-simulation',
  mathematics: '/deeplink/methods',
  'safety-alignment': '/deeplink/ethics',
  'frontier-safety': '/deeplink/ethics',
  alignment: '/deeplink/ethics',
  'life-sciences': '/deeplink',
  'energy-climate': '/deeplink',
  // The clinic walk's preview address, before it became the front page.
  clinic: '/deeplink',
};

interface Head {
  title: string;
  description: string;
}

/** The front page, the clinic walk. */
export const HOME_HEAD: Head = {
  title: 'RMH Deeplink: a walk through the clinic',
  description:
    'RMH Deeplink designs and builds neural links, optical implants and replacement limbs. Walk through the clinic to see each one.',
};

export const PAGE_HEADS: Readonly<Record<DeeplinkPage, Head>> = {
  overview: {
    title: 'Overview',
    description:
      'An AI co-scientist for neural interfaces: it proposes decoders, runs closed-loop simulations, audits data and writes up results with their uncertainty.',
  },
  'co-scientist': {
    title: 'The co-scientist',
    description: 'Hypothesis, protocol, simulation, analysis, report: how the co-scientist works, with a worked example.',
  },
  capabilities: {
    title: 'Capabilities',
    description: 'Six things the co-scientist does for neural-interface engineers, each with its methods and limits.',
  },
  instrument: {
    title: 'The instrument',
    description: 'Compute the Wolpaw information transfer rate, sampling limits, thermal noise and a Kalman decoder.',
  },
  methods: {
    title: 'Methods and evaluation standards',
    description: 'How we evaluate decoders: held-out sessions, chance levels, honest ITR and confidence intervals.',
  },
  atlas: {
    title: 'The atlas',
    description: 'Eight brain regions as engraved plates: what decoding work targets there, and its caveats.',
  },
  glossary: {
    title: 'Glossary',
    description: 'The terms of neural-interface engineering, from aliasing to Wiener filter.',
  },
  bibliography: {
    title: 'Annotated bibliography',
    description: 'The papers the co-scientist is built on, with a note on what each one shows.',
  },
  'open-problems': {
    title: 'Open problems',
    description: 'What neither we nor the field can do yet, stated plainly.',
  },
  ethics: {
    title: 'Ethics, neuro-rights and data governance',
    description: 'Mental privacy, consent, agency and how the co-scientist handles neural data.',
  },
  charter: {
    title: 'Charter',
    description: 'What RMH Deeplink is, what it will and will not claim, and how it works.',
  },
};

export const CAPABILITY_HEADS: Readonly<Record<CapabilityId, Head>> = {
  'decoder-design': {
    title: 'Decoder design',
    description: 'Proposing and comparing decoders, from the Kalman filter to latent-dynamics networks.',
  },
  'calibration-drift': {
    title: 'Calibration and drift',
    description: 'Calibration protocols, recalibration schedules and drift detection for long-running interfaces.',
  },
  'closed-loop-simulation': {
    title: 'Closed-loop simulation',
    description: 'Simulated users and closed-loop control, to test a decoder before anyone uses it.',
  },
  'signal-quality': {
    title: 'Signal-quality audit',
    description: 'Sampling, noise, referencing and spike detection, checked against the physics.',
  },
  'dataset-audit': {
    title: 'Dataset and metric audit',
    description: 'Leakage, double dipping, chance levels and ITR reporting, checked before anyone trusts a number.',
  },
  'write-up': {
    title: 'Experiment write-up',
    description: 'Reports that carry their uncertainty, their assumptions and their failures.',
  },
};

export const REGION_HEADS: Readonly<Record<RegionId, Head>> = {
  prefrontal: { title: 'Prefrontal cortex', description: 'Decoding task rules and goals: what has been shown, and its limits.' },
  motor: { title: 'Motor cortex', description: 'The most studied source of control signals for intracortical interfaces.' },
  somatosensory: { title: 'Somatosensory cortex', description: 'Encoding models for touch and the problem of artificial feedback.' },
  visual: { title: 'Visual cortex', description: 'Identifying images from activity, and why that is not reading the mind.' },
  temporal: { title: 'Temporal lobe', description: 'Language and semantic decoding, and what consent has to do with it.' },
  hippocampus: { title: 'Hippocampal system', description: 'Decoding position from place cells, mostly in rodents.' },
  thalamus: { title: 'Thalamus', description: 'A relay deep in the brain: brain state, rhythms and why it is rarely an input.' },
  cerebellum: { title: 'Cerebellum', description: 'Timing, prediction and internal models as ideas for decoders.' },
};

/** `<Title> — RMH Deeplink` for every page but the front page. */
export const deeplinkTitle = (title: string) => `${title} — RMH Deeplink`;

/**
 * The fourteen page templates of Adaptive Intelligence, as data: where each lives, the ground and accent of its own
 * palette (the Index menu shows them as swatches and the bar's rule takes the accent), and the display face it is set
 * in. Plain data with no imports, so the layout can read it without pulling any page into the entry.
 *
 * A page's palette itself lives in that page's stylesheet as a variable group on `.ai-p-<id>`; the values here are the
 * same ones, written once more for the chrome. `shipped` marks the templates already redesigned.
 */
export type AiPageId =
  | 'index'
  | 'models'
  | 'model'
  | 'simulations'
  | 'simulation'
  | 'emulator'
  | 'method'
  | 'ledger'
  | 'compute'
  | 'neuromorphic'
  | 'ethics'
  | 'open-problems'
  | 'careers'
  | 'contact';

export interface AiPageInfo {
  id: AiPageId;
  /** A concrete address (a sample one for the two templates with a parameter). */
  to: string;
  ground: string;
  accent: string;
  face: string;
  shipped: boolean;
}

const BASE = '/adaptive-intelligence';

export const AI_PAGES: readonly AiPageInfo[] = [
  { id: 'index', to: BASE, ground: '#efe6d2', accent: '#8c2f1b', face: 'Piazzolla', shipped: true },
  { id: 'models', to: `${BASE}/models`, ground: '#060907', accent: '#7dff9a', face: 'Teko', shipped: true },
  { id: 'model', to: `${BASE}/models/lif`, ground: '#f2f2f0', accent: '#9a4a00', face: 'Funnel Display', shipped: true },
  { id: 'simulations', to: `${BASE}/simulations`, ground: '#bfe0dc', accent: '#a3290f', face: 'Sorts Mill Goudy', shipped: false },
  { id: 'simulation', to: `${BASE}/simulations/brunel-2000`, ground: '#fbf1c4', accent: '#b3261e', face: 'PT Mono', shipped: false },
  { id: 'emulator', to: `${BASE}/emulator`, ground: '#d6d6d2', accent: '#1740e0', face: 'Overpass Mono', shipped: false },
  { id: 'method', to: `${BASE}/method`, ground: '#ffffff', accent: '#d4231a', face: 'Hanken Grotesk', shipped: false },
  { id: 'ledger', to: `${BASE}/ledger`, ground: '#dde8dc', accent: '#a02a24', face: 'Radley', shipped: false },
  { id: 'compute', to: `${BASE}/compute`, ground: '#ff6a13', accent: '#111111', face: 'Syncopate', shipped: false },
  { id: 'neuromorphic', to: `${BASE}/neuromorphic`, ground: '#1b1034', accent: '#e09a63', face: 'Krona One', shipped: false },
  { id: 'ethics', to: `${BASE}/ethics`, ground: '#24211f', accent: '#e6b655', face: 'Faustina', shipped: false },
  { id: 'open-problems', to: `${BASE}/open-problems`, ground: '#15408f', accent: '#ffe38a', face: 'Chonburi', shipped: false },
  { id: 'careers', to: `${BASE}/careers`, ground: '#f2c4bb', accent: '#2b0d12', face: 'Red Hat Display', shipped: false },
  { id: 'contact', to: `${BASE}/contact`, ground: '#e6cf9f', accent: '#1d3f8f', face: 'Xanh Mono', shipped: false },
];

/** Accent of each neuron model: the datasheet's part-number colour (contrast on `#f2f2f0` 5.6 to 6.7). */
export const MODEL_ACCENT: Record<string, string> = {
  lif: '#9a4a00',
  izhikevich: '#00695f',
  'hodgkin-huxley': '#b3261e',
  multicompartment: '#5b3fb0',
  rate: '#2d6a1f',
};

/** The chrome ink: bar, footer and the 404. */
export const CHROME = { ink: '#0b0b0c', text: '#f2efe6', mute: '#a9a79f' } as const;

/** Which template an address belongs to, or `null` for an address with none (the 404). */
export function pageFor(pathname: string): { page: AiPageInfo; accent: string } | null {
  const clean = pathname.replace(/\/+$/, '') || '/';
  if (clean === BASE) return { page: AI_PAGES[0]!, accent: AI_PAGES[0]!.accent };
  const seg = clean.slice(BASE.length + 1).split('/');
  const head = seg[0];
  const sub = seg[1];
  const byId = (id: AiPageId) => AI_PAGES.find((p) => p.id === id)!;
  const table: Record<string, AiPageId> = {
    models: sub ? 'model' : 'models',
    simulations: sub ? 'simulation' : 'simulations',
    emulator: 'emulator',
    method: 'method',
    ledger: 'ledger',
    compute: 'compute',
    neuromorphic: 'neuromorphic',
    ethics: 'ethics',
    'open-problems': 'open-problems',
    careers: 'careers',
    contact: 'contact',
  };
  const id = head ? table[head] : undefined;
  if (!id) return null;
  const page = byId(id);
  return { page, accent: id === 'model' && sub ? (MODEL_ACCENT[sub] ?? page.accent) : page.accent };
}

/**
 * The seventeen page templates of Adaptive Intelligence, as data: where each lives, which of the three grounds it is
 * written on (chart paper, a sheet, the scope screen) and what kind of figure it is. The Index lists them. A page has
 * no palette or face of its own: the site has one scheme (`shell.css`). Plain data with no imports, so the layout can
 * read it without pulling any page into the entry.
 */
export type AiPageId =
  | 'index'
  | 'fly'
  | 'lab'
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
  | 'contact'
  | 'credits';

export type AiGround = 'paper' | 'sheet' | 'screen';

export type AiFigure =
  | 'plate'
  | 'rack'
  | 'datasheet'
  | 'listing'
  | 'recorder'
  | 'verdict'
  | 'register'
  | 'nomogram'
  | 'floorplan'
  | 'statements'
  | 'problems'
  | 'arbor'
  | 'slip'
  | 'arena'
  | 'bench';

export interface AiPageInfo {
  id: AiPageId;
  /** A concrete address (a sample one for the two templates with a parameter). */
  to: string;
  /** The ground the page's `AiPage` is written on. Layout stamps it on the root (`data-ai-ground`), so the bar, the root
   * and the document around it take the page's colour without a `:has()` rule; keep it equal to the page's own prop. */
  ground: AiGround;
  /** What the page is, in the instrument's vocabulary: the Index names it beside the page. */
  figure: AiFigure;
}

const BASE = '/adaptive-intelligence';

export const AI_PAGES: readonly AiPageInfo[] = [
  { id: 'index', to: BASE, ground: 'paper', figure: 'plate' },
  { id: 'fly', to: `${BASE}/fly`, ground: 'screen', figure: 'arena' },
  { id: 'lab', to: `${BASE}/lab`, ground: 'paper', figure: 'bench' },
  { id: 'models', to: `${BASE}/models`, ground: 'screen', figure: 'rack' },
  { id: 'model', to: `${BASE}/models/lif`, ground: 'paper', figure: 'datasheet' },
  { id: 'simulations', to: `${BASE}/simulations`, ground: 'paper', figure: 'plate' },
  { id: 'simulation', to: `${BASE}/simulations/brunel-2000`, ground: 'paper', figure: 'listing' },
  { id: 'emulator', to: `${BASE}/emulator`, ground: 'paper', figure: 'recorder' },
  { id: 'method', to: `${BASE}/method`, ground: 'paper', figure: 'verdict' },
  { id: 'ledger', to: `${BASE}/ledger`, ground: 'paper', figure: 'register' },
  { id: 'compute', to: `${BASE}/compute`, ground: 'paper', figure: 'nomogram' },
  { id: 'neuromorphic', to: `${BASE}/neuromorphic`, ground: 'paper', figure: 'floorplan' },
  { id: 'ethics', to: `${BASE}/ethics`, ground: 'paper', figure: 'statements' },
  { id: 'open-problems', to: `${BASE}/open-problems`, ground: 'paper', figure: 'problems' },
  { id: 'careers', to: `${BASE}/careers`, ground: 'paper', figure: 'arbor' },
  { id: 'contact', to: `${BASE}/contact`, ground: 'paper', figure: 'slip' },
  { id: 'credits', to: `${BASE}/credits`, ground: 'paper', figure: 'register' },
];

/** Which template an address belongs to, or `null` for an address with none (the 404). */
export function pageFor(pathname: string): { page: AiPageInfo } | null {
  const clean = pathname.replace(/\/+$/, '') || '/';
  if (clean === BASE) return { page: AI_PAGES[0]! };
  const seg = clean.slice(BASE.length + 1).split('/');
  const head = seg[0];
  const sub = seg[1];
  const byId = (id: AiPageId) => AI_PAGES.find((p) => p.id === id)!;
  const table: Record<string, AiPageId> = {
    fly: 'fly',
    lab: 'lab',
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
    credits: 'credits',
  };
  const id = head ? table[head] : undefined;
  if (!id) return null;
  return { page: byId(id) };
}

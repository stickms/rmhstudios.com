/**
 * The Ledger's sample register: eight chained lines for the run records the other pages describe, and the SHA-256
 * chain over them. Every line's hash is the hash of its own text and of the hash of the line above it (the first line
 * follows an all-zero genesis), so changing one old cell changes its hash and every hash after it.
 *
 * The strings below are illustrative run records, not output of real jobs (the page says so). The hashes are real:
 * they are the SHA-256 of `lineText(previousHash, row)`, written into `LEDGER_HASHES` so server HTML is complete before
 * a script runs. `lib/adaptive-intelligence/__tests__/ledger.test.ts` recomputes all eight and fails if a row and its
 * hash disagree, so editing a row means pasting the new digests from that test's failure message.
 */
export interface LedgerRow {
  no: number;
  run: string;
  model: string;
  params: string;
  outputs: string;
}

export const GENESIS = '0'.repeat(64);

export const LEDGER_ROWS: readonly LedgerRow[] = [
  {
    no: 1,
    run: 'hh-dt-0.025',
    model: 'hh@1d6c…b30',
    params: 'rk4 dt=0.025ms I=10uA/cm2 T=40ms',
    outputs: 'spikes ee14…7a2',
  },
  {
    no: 2,
    run: 'ce302-ens-014',
    model: 'graph@2be5…91a',
    params: 'rk4 dt=0.5ms w~U(0,2) tau~U(5,50)ms seed 14',
    outputs: 'state 9ac2…f60',
  },
  {
    no: 3,
    run: 'pd14-full',
    model: 'pd14@77a9…e12',
    params: 'exact dt=0.1ms 64 ranks seed 55',
    outputs: 'spikes c93f…a01',
  },
  {
    no: 4,
    run: 'b2000-g5-eta2',
    model: 'lif@4e1a…0c7',
    params: 'expEuler dt=0.1ms g=5 eta=2 seed 2000',
    outputs: 'spikes 51d0…b9e',
  },
  {
    no: 5,
    run: 'b2000-g5-eta2-half',
    model: 'lif@4e1a…0c7',
    params: 'expEuler dt=0.05ms g=5 eta=2 seed 2000',
    outputs: 'spikes 0b7e…d42',
  },
  {
    no: 6,
    run: 'b2000-g5-eta2-s2001',
    model: 'lif@4e1a…0c7',
    params: 'expEuler dt=0.1ms g=5 eta=2 seed 2001',
    outputs: 'spikes a4c9…1fe',
  },
  {
    no: 7,
    run: 'nm-port-8bit',
    model: 'lif@4e1a…0c7',
    params: 'chip dt=1ms weights 8 bit round-to-nearest',
    outputs: 'spikes 3e88…c05',
  },
  {
    no: 8,
    run: 'nm-port-4bit',
    model: 'lif@4e1a…0c7',
    params: 'chip dt=1ms weights 4 bit round-to-nearest',
    outputs: 'spikes d150…8aa',
  },
];

/** The text a line's hash covers: the hash above it, then its own cells, joined by a bar. */
export function lineText(previousHash: string, r: LedgerRow): string {
  return [previousHash, r.no, r.run, r.model, r.params, r.outputs].join('|');
}

export async function sha256Hex(text: string): Promise<string> {
  const bytes = new TextEncoder().encode(text);
  const digest = await crypto.subtle.digest('SHA-256', bytes);
  return Array.from(new Uint8Array(digest), (b) => b.toString(16).padStart(2, '0')).join('');
}

/** Hash every line of a register in order. */
export async function chainHashes(rows: readonly LedgerRow[]): Promise<string[]> {
  const out: string[] = [];
  let prev = GENESIS;
  for (const r of rows) {
    prev = await sha256Hex(lineText(prev, r));
    out.push(prev);
  }
  return out;
}

/** The recorded hashes of `LEDGER_ROWS`, computed once and pasted here (checked by the test beside this file). */
export const LEDGER_HASHES: readonly string[] = [
  '90847cc745afebeab945fbbe3668e802f6bd2d1fade825565e2d01d767d3d13d',
  '6fe041566be1571e09f6dc0283fc613b27cc22fe7c25588959f769b0a1c76150',
  '60e09d36b22175cb2abdc5745f955843cb79ba621683848c512af8b1c8b9bfdf',
  '9171c2f92c6a9e8dc8df48e481fcc232a51f40063c26666d61966485e053cde7',
  'ca188086f8c8b2403a53814a8f1ae4207373293b72f039dbd7fe625d0d89bab4',
  'd1bd913077d6ce3f701021142210be5573a0c17d680cfb27567e5cfc1116294d',
  '85ada73a030999e7f2920d1e03a4aca12e75ec6f069d91e0343d89331f49e9f0',
  'bae63faa358900336e934d71bd7d6547b07674c1415175e8d613813ba9d1788f',
];

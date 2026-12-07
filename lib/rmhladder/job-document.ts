/**
 * The job as a travel document (/rmhladder/jobs/$jobId): the pure half. Client-safe.
 *
 * - `entryChecks` reads the verification evidence sentence (lib/rmhladder/verification.ts writes it from a fixed list
 *   of clauses) back into the seven checks that earn stamps in the document.
 * - `machineZone` builds the two-line machine-readable zone at the foot of the page in the shape of an ICAO Doc 9303
 *   TD3 passport (two lines of 44 characters), with the real check digits (weights 7, 3, 1).
 * - `companyAccent`, `documentClass` and `guillocheCurves` make each posting's page read a little differently: a
 *   stable hash of the company picks the accent, the programme type the document class, the job id the ornament.
 */

export type CheckId = 'sourced' | 'title' | 'company' | 'location' | 'apply' | 'requisition' | 'open';

export interface EntryCheck {
  id: CheckId;
  /** Whether the evidence names the check. */
  present: boolean;
}

/** The clauses `computeVerification` writes, one per check, in the order they are stamped. */
const CLAUSES: Array<[CheckId, RegExp]> = [
  ['sourced', /official .{1,40} API returned the posting|page returned HTTP/i],
  ['title', /title matched/i],
  ['company', /page contained company name/i],
  ['location', /location confirmed US/i],
  ['apply', /apply mechanism present/i],
  ['requisition', /requisition ID present/i],
  ['open', /no expired\/closed language detected/i],
];

export function entryChecks(evidence: string | null | undefined): EntryCheck[] {
  const text = evidence ?? '';
  return CLAUSES.map(([id, re]) => ({ id, present: re.test(text) }));
}

/** Whether the first check was the company's own feed (an API) rather than a page read. */
export function isOfficialFeed(evidence: string | null | undefined): boolean {
  return /official .{1,40} API returned the posting/i.test(evidence ?? '');
}

/* ── the machine-readable zone ──────────────────────────────────────────────────────────────────────────────── */

const WEIGHTS = [7, 3, 1];

function charValue(ch: string): number {
  if (ch === '<') return 0;
  if (ch >= '0' && ch <= '9') return ch.charCodeAt(0) - 48;
  if (ch >= 'A' && ch <= 'Z') return ch.charCodeAt(0) - 55;
  return 0;
}

/** The ICAO 9303 check digit of a field: character values weighted 7, 3, 1 repeating, summed, mod 10. */
export function checkDigit(field: string): number {
  let sum = 0;
  for (let i = 0; i < field.length; i++) sum += charValue(field[i]!) * WEIGHTS[i % 3]!;
  return sum % 10;
}

/** Uppercase A-Z and 0-9 only; everything else becomes the filler `<`. Accents fold to their base letter. */
export function mrzText(input: string): string {
  return input
    .normalize('NFD')
    .replace(/[̀-ͯ]/g, '')
    .toUpperCase()
    .replace(/[^A-Z0-9]+/g, '<');
}

function pad(text: string, length: number): string {
  return (text + '<'.repeat(length)).slice(0, length);
}

/** YYMMDD in UTC, or six fillers when there is no date. */
function yymmdd(date: Date | null | undefined): string {
  if (!date || Number.isNaN(date.getTime())) return '<<<<<<';
  const y = String(date.getUTCFullYear() % 100).padStart(2, '0');
  const m = String(date.getUTCMonth() + 1).padStart(2, '0');
  const d = String(date.getUTCDate()).padStart(2, '0');
  return `${y}${m}${d}`;
}

export interface MachineZoneInput {
  jobId: string;
  company: string;
  title: string;
  documentClass: string;
  /** The posting date (the holder's "birth"). */
  posted: Date | null;
  /** The deadline if the posting states one, else the date of the last verification plus 30 days (the unseen limit). */
  expires: Date | null;
  /** 0 to 100. */
  confidence: number;
  /** The seven checks, in stamp order. */
  checks: EntryCheck[];
}

export interface MachineZone {
  line1: string;
  line2: string;
}

export function machineZone(input: MachineZoneInput): MachineZone {
  const names = pad(`${mrzText(input.company).replace(/^<+|<+$/g, '')}<<${mrzText(input.title).replace(/^<+|<+$/g, '')}`, 39);
  const line1 = `${input.documentClass.slice(0, 1)}<USA${names}`;

  const docNo = pad(mrzText(input.jobId).replace(/<+/g, ''), 9);
  const born = yymmdd(input.posted);
  const expiry = yymmdd(input.expires);
  const flags = input.checks.map((c) => (c.present ? '1' : '0')).join('');
  const optional = pad(`${String(Math.min(99, Math.max(0, Math.round(input.confidence)))).padStart(2, '0')}${flags}`, 14);

  const docCheck = checkDigit(docNo);
  const bornCheck = checkDigit(born);
  const expiryCheck = checkDigit(expiry);
  const optionalCheck = checkDigit(optional);
  // The composite covers positions 1-10, 14-20 and 22-43 of the second line.
  const composite = checkDigit(`${docNo}${docCheck}${born}${bornCheck}${expiry}${expiryCheck}${optional}${optionalCheck}`);
  const line2 = `${docNo}${docCheck}USA${born}${bornCheck}<${expiry}${expiryCheck}${optional}${optionalCheck}${composite}`;
  return { line1, line2 };
}

/* ── per-instance variation ─────────────────────────────────────────────────────────────────────────────────── */

/** A small stable string hash (FNV-1a, 32 bit). */
export function hash32(text: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return h >>> 0;
}

/**
 * Eight accents for the company, each at least 4.5:1 on the page paper (#e6eee9). They are set as custom properties by
 * name in the page's sheet (`--accent-0` … `--accent-7` under `.lxp-doc`); this returns the index.
 */
export const ACCENT_COUNT = 8;
export function companyAccent(company: string): number {
  return hash32(company.trim().toLowerCase()) % ACCENT_COUNT;
}

/** The class letter printed in the corner and at the start of the zone, from the programme type. */
const CLASS_LETTER: Record<string, string> = {
  internship: 'I',
  summer_analyst: 'S',
  summer_associate: 'A',
  analyst_program: 'P',
  rotational_program: 'R',
  new_grad: 'G',
  leadership_development: 'L',
  entry_level: 'E',
  mba: 'M',
  other: 'X',
};
export function documentClass(programType: string | null | undefined): string {
  return CLASS_LETTER[programType ?? ''] ?? 'X';
}

/** A short deterministic generator (mulberry32) for the ornament and the stamp tilts. */
export function seeded(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * Guilloché for the page's background: one closed rosette curve (a circle modulated by two sine terms, seeded by the
 * job) in a 600 by 600 box around (300, 300), drawn once and laid in rotated copies with `<use>`, the way a guilloché
 * engine turns one pattern. Three hundred segments are smooth at the page's size; the whole ornament is about 4 KB.
 */
export interface Rosette {
  d: string;
  /** How many copies, evenly turned. */
  copies: number;
}
export function guilloche(seed: number): Rosette {
  const rand = seeded(seed);
  const n1 = 5 + Math.floor(rand() * 5);
  const n2 = 3 + Math.floor(rand() * 4);
  const a1 = 0.1 + rand() * 0.07;
  const a2 = 0.05 + rand() * 0.06;
  const phase = rand() * Math.PI * 2;
  const steps = 300;
  let d = '';
  for (let i = 0; i <= steps; i++) {
    const t = (i / steps) * Math.PI * 2;
    const r = 250 * (0.62 + a1 * Math.sin(n1 * t) + a2 * Math.sin(n2 * t + phase));
    d += `${i === 0 ? 'M' : 'L'}${(300 + r * Math.cos(t)).toFixed(1)} ${(300 + r * Math.sin(t)).toFixed(1)}`;
  }
  return { d: `${d}Z`, copies: 12 + Math.floor(rand() * 8) };
}

/** A tilt in degrees for stamp `index`, between -5 and +5, stable for the job. */
export function stampTilt(seed: number, index: number): number {
  const rand = seeded(seed ^ (index * 2654435761));
  return Math.round((rand() * 10 - 5) * 10) / 10;
}

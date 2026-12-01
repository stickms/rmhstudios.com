/**
 * Which extra profile fields the Admit query asks for, and how a reply is cleaned before it is stored.
 *
 * The profile query selects `md_phd` and the dated history. The owner can widen it with `MEDSCHOOLS_ADMIT_PROFILE_FIELDS`
 * (plain scalar field names confirmed from the schema job, see `run-admit-profile-schema.ts`); an unset or empty list
 * leaves the query exactly as it was, because a field Admit does not have makes the whole query an error. Whatever
 * comes back is passed through `stripIdentifiers` before it can be stored: the keys and values that identify a person
 * (ids, names, images, links, emails, handles) are removed here, in one place, and an unexpected shape stores nothing.
 */
import { PROFILE_FLAG, type AdmitOperation } from './queries';

/** A key containing any of these is an identifier or a link back to a person: never asked for, never stored. */
const IDENTIFYING = [
  'user',
  'name',
  'avatar',
  'image',
  'photo',
  'picture',
  'url',
  'link',
  'email',
  'phone',
  'address',
  'handle',
  'admit_score',
  'token',
  'password',
] as const;

/**
 * Whole words of a field name that mark a sensitive personal category (race or ethnicity, gender, disability,
 * citizenship, religion, income and their proxies). Such a field can be listed by hand, but the automatic pick never takes
 * it. Matched by word (split on `_`), so `language` and `percentage` are not caught.
 */
const SENSITIVE_WORDS = new Set([
  'race',
  'racial',
  'ethnic',
  'ethnicity',
  'gender',
  'sex',
  'orientation',
  'lgbt',
  'lgbtq',
  'pronoun',
  'pronouns',
  'disability',
  'disabled',
  'citizen',
  'citizenship',
  'immigration',
  'nationality',
  'religion',
  'religious',
  'income',
  'urm',
  'underrepresented',
  'disadvantaged',
  'firstgen',
  'marital',
  'veteran',
  'ssn',
  'dob',
  'birthdate',
]);
const SENSITIVE_PAIRS = [
  ['first', 'gen'],
  ['fee', 'assistance'],
  ['fee', 'waiver'],
] as const;

export function isSensitiveField(name: string): boolean {
  const words = name.toLowerCase().split('_');
  if (words.some((w) => SENSITIVE_WORDS.has(w))) return true;
  return SENSITIVE_PAIRS.some(([a, b]) => words.some((w, i) => w === a && words[i + 1] === b));
}

const FIELD = /^[a-z][a-z0-9_]{0,39}$/;
const MAX_FIELDS = 40;
const MAX_DEPTH = 4;
const MAX_STRING = 2000;
const MAX_JSON = 16 * 1024;

const identifyingKey = (key: string): boolean => {
  const k = key.toLowerCase();
  return k === 'id' || k.endsWith('_id') || k === 'uuid' || IDENTIFYING.some((w) => k.includes(w));
};

/** The configured field names: valid, not identifying, deduped and sorted, at most 40. */
export function parseProfileFields(raw: string | undefined): string[] {
  const out = new Set<string>();
  for (const part of (raw ?? '').split(',')) {
    const f = part.trim();
    if (FIELD.test(f) && !identifyingKey(f)) out.add(f);
  }
  return [...out].sort().slice(0, MAX_FIELDS);
}

/** The profile operation with the configured fields added after `md_phd`; unchanged for none. */
export function buildProfileQuery(fields: readonly string[]): AdmitOperation {
  if (fields.length === 0) return PROFILE_FLAG;
  const safe = fields.filter((f) => FIELD.test(f) && !identifyingKey(f));
  return {
    ...PROFILE_FLAG,
    query: PROFILE_FLAG.query.replace('    md_phd\n', `    md_phd\n${safe.map((f) => `    ${f}\n`).join('')}`),
  };
}

const looksIdentifying = (s: string): boolean =>
  /\bhttps?:\/\//i.test(s) || /\bwww\./i.test(s) || /[^\s@]+@[^\s@]+\.[^\s@]+/.test(s) || /(^|\s)@\w{2,}/.test(s);

/** The matching stats read from the stripped extras, each range-checked; anything out of range is null. */
export function statsOf(extras: Record<string, unknown> | null): { gpa: number | null; mcat: number | null } {
  const gpa = extras?.gpa;
  const mcat = extras?.mcat;
  return {
    gpa: typeof gpa === 'number' && gpa >= 0 && gpa <= 4 ? gpa : null,
    mcat: typeof mcat === 'number' && Number.isInteger(mcat) && mcat >= 472 && mcat <= 528 ? mcat : null,
  };
}

class Reject extends Error {}

function clean(v: unknown, depth: number): unknown {
  if (v === null || typeof v === 'boolean') return v;
  if (typeof v === 'number') {
    if (!Number.isFinite(v)) throw new Reject();
    return v;
  }
  if (typeof v === 'string') {
    if (v.length > MAX_STRING) throw new Reject();
    return looksIdentifying(v) ? undefined : v;
  }
  if (Array.isArray(v)) {
    if (depth > MAX_DEPTH) throw new Reject();
    return v.map((x) => clean(x, depth + 1)).filter((x) => x !== undefined);
  }
  if (typeof v === 'object') {
    if (depth > MAX_DEPTH || Object.getPrototypeOf(v) !== Object.prototype) throw new Reject();
    const out: Record<string, unknown> = {};
    for (const [k, x] of Object.entries(v)) {
      if (identifyingKey(k)) continue;
      const c = clean(x, depth + 1);
      if (c !== undefined) out[k] = c;
    }
    return out;
  }
  throw new Reject();
}

/** The reply with identifying keys and values removed, or null when it is not a plain object or exceeds the caps. */
export function stripIdentifiers(value: unknown): Record<string, unknown> | null {
  if (value === null || typeof value !== 'object' || Array.isArray(value)) return null;
  try {
    const out = clean(value, 1) as Record<string, unknown>;
    return JSON.stringify(out).length > MAX_JSON ? null : out;
  } catch (e) {
    if (e instanceof Reject) return null;
    throw e;
  }
}

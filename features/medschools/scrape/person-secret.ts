/**
 * The key for the member pseudonym (`admitPersonKey`). An explicit `MEDSCHOOLS_PERSON_SECRET` (16 or more characters)
 * wins; otherwise it is derived from `MEDSCHOOLS_DEDUPE_SECRET`, which every deployment that scrapes Admit already has, so
 * nothing extra has to be set (owner 2026-12-01). The derivation is a keyed hash of a fixed label, so the person key is
 * a different value from the dedupe secret and from every event key; the secret itself is never stored. Rotating the
 * dedupe secret therefore also changes every pseudonym (clear `med_admit_person_event`, `med_admit_person_profile` and the
 * `personAt` / `personProfileAt` stamps together). With neither secret there is no person key and nothing is written.
 */
import { dedupeHash } from '../engine/dedupe';

export function personSecretOf(env: Record<string, string | undefined>): string | undefined {
  const own = env.MEDSCHOOLS_PERSON_SECRET ?? '';
  if (own.length >= 16) return own;
  const dedupe = env.MEDSCHOOLS_DEDUPE_SECRET ?? '';
  return dedupe.length >= 16 ? dedupeHash(dedupe, 'ADMIT', 'person-secret-v1') : undefined;
}

/**
 * The licence gate for `pnpm shelf:fetch`.
 *
 * Takes the licence string a source's API states (Wikimedia's `LicenseShortName`, Cleveland's
 * `share_license_status`, a NASA record, the rights line of a Library of Congress item) and returns what the shelf
 * does with it: `ship` (no credit owed), `credit` (the CREDITS row carries the author) or `refuse`. Anything the
 * function does not recognise is refused: an unknown licence is `ask` in docs/design-sources.md until a person has
 * read it.
 */

export type LicenceVerdict = {
  ok: boolean;
  /** `ship` needs no credit, `credit` owes one, `refuse` is never fetched. */
  use: 'ship' | 'credit' | 'refuse';
  /** The licence in the short form the CREDITS row carries. */
  name: string;
  /** Why it was refused, or what makes it acceptable. */
  reason: string;
};

const refuse = (raw: string, reason: string): LicenceVerdict => ({
  ok: false,
  use: 'refuse',
  name: raw.trim() || 'unknown',
  reason,
});

/** Lower case, markup stripped, punctuation folded to single spaces (dots kept for "4.0"). */
const squash = (raw: string): string =>
  raw
    .toLowerCase()
    .replace(/<[^>]*>/g, ' ')
    .replace(/[^a-z0-9.]+/g, ' ')
    .replace(/\s+/g, ' ')
    .trim();

/**
 * Classify a licence string as stated by `source`.
 *
 * Accepted: public domain, CC0, CC BY (any version), NASA media, Library of Congress "no known restrictions".
 * Refused: share-alike (SA, unless the owner approved it: `opts.ownerApprovedShareAlike`), non-commercial (NC), no-derivatives (ND), GFDL and other copyleft, fair use, anything
 * unknown or empty.
 */
export function classifyLicence(
  raw: string | null | undefined,
  source: string = 'wikimedia',
  opts: { ownerApprovedShareAlike?: boolean } = {},
): LicenceVerdict {
  const text = (raw ?? '').trim();
  if (!text) return refuse('', 'no licence stated');
  const s = squash(text);

  // Refusals first, so "CC BY-SA 4.0" never reaches the CC BY rule below.
  if (/\bfair use\b/.test(s)) return refuse(text, 'fair use is not a licence the shelf can ship under');
  if (/\b(nc|noncommercial|non commercial)\b/.test(s)) return refuse(text, 'non-commercial');
  if (/\b(nd|noderivs|no derivatives|no derivative works)\b/.test(s)) return refuse(text, 'no derivatives: the tool derives');
  if (/\b(sa|sharealike|share alike)\b/.test(s)) {
    // SR5: share-alike is `ask`, so the owner decides. With the owner's recorded approval (`shelf:fetch
    // --owner-approved "<who, when>"`) a plain CC BY-SA is taken as a credit: the treated file is shared under the same
    // licence and its row says so. Non-commercial and no-derivatives were refused above and stay refused.
    const sa = /^(?:cc by sa|creative commons attribution share ?alike)(?: (\d\.\d))?(?: international| unported| generic)?$/.exec(s);
    if (opts.ownerApprovedShareAlike && sa) {
      const name = sa[1] ? `CC BY-SA ${sa[1]}` : 'CC BY-SA';
      return { ok: true, use: 'credit', name, reason: `${name}: owner-approved share-alike; credit the author and share the treated file alike` };
    }
    return refuse(text, 'share-alike');
  }
  if (/\b(gfdl|gnu free documentation|gpl|lgpl|copyleft)\b/.test(s)) return refuse(text, 'copyleft');
  if (/\b(all rights reserved|copyrighted|copyright)\b/.test(s) && !/public domain/.test(s)) {
    return refuse(text, 'in copyright');
  }

  if (/\bcc0\b|\bcc zero\b|creative commons zero/.test(s)) {
    return { ok: true, use: 'ship', name: 'CC0 1.0', reason: 'CC0' };
  }
  if (/\bpublic domain\b|^pd\b|^no restrictions$|^open access$/.test(s)) {
    return { ok: true, use: 'ship', name: 'Public domain', reason: 'public domain' };
  }
  // "CC BY 2.0", "CC BY 4.0", "cc-by-3.0", "Attribution", "Creative Commons Attribution 4.0".
  const by = /^(?:cc by|creative commons attribution|attribution)(?: (\d\.\d))?(?: international| unported| generic)?$/.exec(s);
  if (by) {
    return { ok: true, use: 'credit', name: by[1] ? `CC BY ${by[1]}` : 'CC BY', reason: 'CC BY: credit the author' };
  }
  if (source === 'nasa' && /^nasa\b/.test(s)) {
    return {
      ok: true,
      use: 'credit',
      name: 'NASA media (not copyrighted in the US)',
      reason: 'NASA: credit NASA; no insignia, no identifiable people',
    };
  }
  if (source === 'loc' && /^no known (copyright )?restrictions?\b/.test(s)) {
    return {
      ok: true,
      use: 'ship',
      name: 'No known restrictions (Library of Congress)',
      reason: 'Library of Congress: no known restrictions',
    };
  }
  return refuse(text, 'not on the shelf: read the item page and ask');
}

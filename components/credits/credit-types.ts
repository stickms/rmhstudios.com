/**
 * The shape of a row in `credits.gen.ts` (written by `scripts/gen-credits.ts`) and the pages of the licences the rows
 * name. Client-safe: the /credits page and the generator both read it. Keys are short to keep the generated file small.
 */
export const CREDIT_KINDS = ['pictures', 'fonts', 'models', 'sounds', 'code', 'data'] as const;
export type CreditKind = (typeof CREDIT_KINDS)[number];

export interface CreditRow {
  /** The kind the page groups the row under. */
  k: CreditKind;
  /** The work or file. */
  n: string;
  /** The author, or the source where the record names no author. */
  a: string;
  /** The licence, in its short name. */
  l: string;
  /** The licence's own page, when the record gives one and `LICENCE_PAGES` does not know the licence. */
  lu?: string;
  /** The work's source page. */
  u?: string;
  /** Index into `CREDIT_RECORDS`: the record the row came from. */
  r: number;
}

/** Short licence name → its page. The generator writes these names; anything else carries its own `lu`. */
export const LICENCE_PAGES: Record<string, string> = {
  'CC0 1.0': 'https://creativecommons.org/publicdomain/zero/1.0/',
  'CC BY 1.0': 'https://creativecommons.org/licenses/by/1.0/',
  'CC BY 2.0': 'https://creativecommons.org/licenses/by/2.0/',
  'CC BY 2.5': 'https://creativecommons.org/licenses/by/2.5/',
  'CC BY 3.0': 'https://creativecommons.org/licenses/by/3.0/',
  'CC BY 4.0': 'https://creativecommons.org/licenses/by/4.0/',
  'CC BY-SA 2.0': 'https://creativecommons.org/licenses/by-sa/2.0/',
  'CC BY-SA 2.5': 'https://creativecommons.org/licenses/by-sa/2.5/',
  'CC BY-SA 3.0': 'https://creativecommons.org/licenses/by-sa/3.0/',
  'CC BY-SA 4.0': 'https://creativecommons.org/licenses/by-sa/4.0/',
  'OFL 1.1': 'https://openfontlicense.org/',
  MIT: 'https://opensource.org/license/mit',
  'Apache 2.0': 'https://www.apache.org/licenses/LICENSE-2.0',
  'BSD 3-Clause': 'https://opensource.org/license/bsd-3-clause',
  'BSD 2-Clause': 'https://opensource.org/license/bsd-2-clause',
  ISC: 'https://opensource.org/license/isc-license-txt',
  Zlib: 'https://opensource.org/license/zlib',
  Unlicense: 'https://unlicense.org/',
  'UFL 1.0': 'https://ubuntu.com/legal/font-licence',
  ODbL: 'https://opendatacommons.org/licenses/odbl/',
  'Pexels License': 'https://www.pexels.com/license/',
  'Unsplash License': 'https://unsplash.com/license',
  'NASA media, public domain': 'https://www.nasa.gov/nasa-brand-center/images-and-media/',
  'No known restrictions (Library of Congress)': 'https://www.loc.gov/free-to-use/',
  'Public domain': 'https://creativecommons.org/publicdomain/mark/1.0/',
};

export function licencePage(row: Pick<CreditRow, 'l' | 'lu'>): string | undefined {
  return row.lu ?? LICENCE_PAGES[row.l];
}

/**
 * Everything RMH Research shows that someone else made and the Sources sheet credits by name: the three faces and the
 * code it ports or runs. The sheet at `/rmh-research/sources#credits` renders them, so every attribution lives in one
 * place and the pages carry no credit lines. The indexes the numbers come from are credited on the same sheet, from
 * `lib/rmh-research/scholar/sources.ts`.
 *
 * Plain data, safe on the client: no imports. Strings are the English source.
 */

export type FaceCredit = {
  family: string;
  /** What it sets on the site. */
  role: string;
  authors: string;
  version: string;
  licence: { name: 'OFL-1.1'; url: string };
  /** Reserved Font Names, where the licence names any. */
  reservedNames: string[];
  source: { name: string; url: string };
};

const OFL = { name: 'OFL-1.1', url: 'https://openfontlicense.org/open-font-license-official-text/' } as const;

/** From `app/fonts/CREDITS.md` and the licence files beside the vendored fonts. */
export const FACES: readonly FaceCredit[] = [
  {
    family: 'Literata',
    role: 'Every word',
    authors: 'The Literata Project Authors',
    version: '@fontsource-variable/literata 5.3.0',
    licence: OFL,
    reservedNames: [],
    source: { name: 'Literata on GitHub', url: 'https://github.com/googlefonts/literata' },
  },
  {
    family: 'IBM Plex Mono',
    role: 'Identifiers, counts, dates and labels',
    authors: 'IBM Corp.',
    version: '@fontsource/ibm-plex-mono 5.3.0',
    licence: OFL,
    reservedNames: [],
    source: { name: 'IBM Plex on GitHub', url: 'https://github.com/IBM/plex' },
  },
  {
    family: 'Noto Naskh Arabic',
    role: 'Arabic text',
    authors: 'The Noto Project Authors',
    version: '@fontsource-variable/noto-naskh-arabic 5.3.1, Arabic subset',
    licence: OFL,
    reservedNames: [],
    source: { name: 'Noto Arabic on GitHub', url: 'https://github.com/notofonts/arabic' },
  },
];

export type CodeCredit = {
  name: string;
  /** What it does on the site. */
  role: string;
  authors: string;
  licence: { name: 'Apache-2.0' | 'MIT'; url: string };
  source: { name: string; url: string };
};

/** Code the sheets draw with. From the packages' own licence files and `components/rmh-research/CREDITS.md`. */
export const CODE: readonly CodeCredit[] = [
  {
    name: 'pdf.js',
    role: 'Draws the pages in the reader; the reader’s text layer follows its rules',
    authors: 'Mozilla',
    licence: { name: 'Apache-2.0', url: 'https://www.apache.org/licenses/LICENSE-2.0' },
    source: { name: 'pdf.js on GitHub', url: 'https://github.com/mozilla/pdf.js' },
  },
  {
    name: 'three.js',
    role: 'Draws the room',
    authors: 'The three.js authors',
    licence: { name: 'MIT', url: 'https://github.com/mrdoob/three.js/blob/dev/LICENSE' },
    source: { name: 'three.js on GitHub', url: 'https://github.com/mrdoob/three.js' },
  },
];

/**
 * Everything RMH Research shows that someone else made: the three faces, the code it ports or runs, and the plates
 * (old printed and drawn records of reasoning that the pages not yet converted still show without captions; they leave
 * with those pages). The Sources sheet at `/rmh-research/sources#credits` renders the faces and the code, so every
 * attribution lives in one place and the pages carry no credit lines. The indexes the numbers come from are credited
 * on the same sheet, from `lib/rmh-research/scholar/sources.ts`.
 *
 * Plain data, safe on the client: no imports beyond types. The plates' own provenance record is
 * `public/rmh-research/plates/CREDITS.md`, written by `pnpm shelf:build` from `images.recipes.json` beside it; this file
 * must agree with it (`__tests__/credits-data.test.ts` checks the files on disk and the licences).
 *
 * Strings are the English source. Titles of works stay in their own language and are set in `<bdi>`; `alt` and
 * `changed` are rendered through `usePlateWords()` in `Plate.tsx`, which holds the same English as i18n defaults
 * (`__tests__/credits-data.test.ts` checks the two agree).
 */

/** Where a plate is shown. One plate per place. */
export type PlatePlacement =
  | 'home'
  | 'search'
  | 'paper'
  | 'r-index'
  | 'register'
  | 'fields'
  | 'reader'
  | 'library'
  | 'error'
  | 'credits';

/** Licences a plate may carry: the shelf takes these without asking (docs/design-sources.md, "Pictures from the web"). */
export type PlateLicence = 'Public domain' | 'CC0 1.0' | 'No known restrictions (Library of Congress)';

export const PLATE_LICENCES: readonly PlateLicence[] = ['Public domain', 'CC0 1.0', 'No known restrictions (Library of Congress)'];

export type PlateFile = {
  /** Served path. */
  src: string;
  width: number;
  height: number;
  bytes: number;
};

export type Plate = {
  id: string;
  placement: PlatePlacement;
  /**
   * The ink plate at each width: WebP whose alpha channel is the ink (ink opaque, paper clear, printed solid black).
   * Draw it with CSS `mask-image` over a box filled with the theme's ink, so one file serves Day and Night.
   */
  ink: PlateFile[];
  /**
   * `tonal`: an engraving or photograph whose meaning is in its shading. Printed light on the Night slate it would read
   * as a negative, so Night sets it on a paper leaf. `line`: a diagram or type, which takes either ink.
   */
  tone: 'line' | 'tonal';
  title: string;
  creator: string;
  date: string;
  /** Who holds the object the scan was made from. */
  holder: string;
  /** Where the file was taken from, and where its licence was read. */
  source: { name: string; url: string };
  licence: { name: PlateLicence; url: string };
  /** Read on the source page on this day. */
  taken: string;
  /** What we changed, in words. */
  changed: string;
  /** What is shown, for a screen reader (English source). */
  alt: string;
};

const PD = { name: 'Public domain', url: 'https://creativecommons.org/publicdomain/mark/1.0/' } as const;
const CC0 = { name: 'CC0 1.0', url: 'https://creativecommons.org/publicdomain/zero/1.0/' } as const;
const LOC = { name: 'No known restrictions (Library of Congress)', url: 'https://www.loc.gov/rr/print/res/rights.html' } as const;

const DIR = '/rmh-research/plates';
const INK_CHANGE =
  'Cropped, turned to grey, levels set, and the ink moved into the alpha channel so the page prints it in its own ink.';

export const PLATES: readonly Plate[] = [
  {
    id: 'frege-oppositions',
    placement: 'home',
    tone: 'line',
    ink: [
      { src: `${DIR}/frege-oppositions-640.webp`, width: 640, height: 456, bytes: 5490 },
      { src: `${DIR}/frege-oppositions-1280.webp`, width: 1280, height: 911, bytes: 15348 },
    ],
    title: 'Begriffsschrift, eine der arithmetischen nachgebildete Formelsprache des reinen Denkens, page 24, "Tafel der logischen Gegensätze"',
    creator: 'Gottlob Frege',
    date: '1879',
    holder: 'Bibliothèque nationale de France (scan on Gallica), repaired and uploaded to Wikimedia Commons',
    source: { name: 'Wikimedia Commons', url: 'https://commons.wikimedia.org/wiki/File:Frege-gegens%C3%A4tze.png' },
    licence: PD,
    taken: '2026-12-14',
    changed: `${INK_CHANGE} The printed heading above the table was cropped away.`,
    alt: "Frege's square of opposition, drawn in his concept-script. Four judgements, each a content stroke with a hollow for its variable and branches for its conditions, two with small ticks for not. Words between them name the relations: contrary across the top and bottom, subaltern down the sides, contradictory along the diagonals.",
  },
  {
    id: 'arbor-porphyriana',
    placement: 'search',
    tone: 'line',
    ink: [
      { src: `${DIR}/arbor-porphyriana-640.webp`, width: 640, height: 832, bytes: 26040 },
      { src: `${DIR}/arbor-porphyriana-1280.webp`, width: 1280, height: 1665, bytes: 69792 },
    ],
    title: 'Arbor Porphyrii, plate I of Institutiones philosophicae, volume I',
    creator: 'Edmond Pourchot (Purchotius)',
    date: '1730',
    holder: 'Unnamed library (its stamp is on the page); scan on Wikimedia Commons',
    source: {
      name: 'Wikimedia Commons',
      url: 'https://commons.wikimedia.org/wiki/File:Arbor_porphyrii_(from_Purchotius%27_Institutiones_philosophicae_I,_1730).png',
    },
    licence: PD,
    taken: '2026-12-14',
    changed: `${INK_CHANGE} A library stamp, two stains at the foot of the page and a stain by the title were cleared from the ink plate.`,
    alt: 'The tree of Porphyry. A trunk of circles runs from Ens at the top through Substance, Body, Living, Animal and Man down to Peter and Paul. At each level a ribbon divides the genus to a circle on either side, such as corporeal and incorporeal or rational and irrational.',
  },
  {
    id: 'port-royal-logic',
    placement: 'paper',
    tone: 'line',
    ink: [
      { src: `${DIR}/port-royal-logic-640.webp`, width: 640, height: 1118, bytes: 23096 },
      { src: `${DIR}/port-royal-logic-1280.webp`, width: 1280, height: 2235, bytes: 68856 },
    ],
    title: "La Logique ou l'art de penser (the Port-Royal Logic), seventh edition, title page",
    creator: 'Antoine Arnauld and Pierre Nicole (published anonymously); Guillaume Desprez, printer',
    date: '1738 (first edition 1662)',
    holder: 'A copy photographed for Wikimedia Commons; the record names no holder',
    source: { name: 'Wikimedia Commons', url: 'https://commons.wikimedia.org/wiki/File:17380000-Port_Royal-Logic-Title.jpg' },
    licence: PD,
    taken: '2026-12-14',
    changed: `${INK_CHANGE} An owner's handwritten name and date, a stain at the foot and specks in the left margin were cleared from the ink plate.`,
    alt: "The title page of La Logique ou l'art de penser, seventh edition, set in capitals and italics above a printer's ornament of flowers, with the imprint A Paris, chez Guillaume Desprez, M.DCC.XXXVIII.",
  },
  {
    id: 'euclid-1482',
    placement: 'r-index',
    tone: 'line',
    ink: [
      { src: `${DIR}/euclid-1482-640.webp`, width: 640, height: 792, bytes: 37926 },
      { src: `${DIR}/euclid-1482-1280.webp`, width: 1280, height: 1584, bytes: 123238 },
    ],
    title: "Page II of the first printed edition of Euclid's Elements, with the diagrams for propositions 12 and 13 in the margin",
    creator: 'Euclid; printed by Erhard Ratdolt, Venice',
    date: '1482',
    holder: 'Library of Congress, Prints and Photographs Division (LCCN 2005683646)',
    source: {
      name: 'Wikimedia Commons, from the Library of Congress',
      url: 'https://commons.wikimedia.org/wiki/File:Geometric_diagrams_in_margins_of_text_of_first_printed_edition_of_Euclid%27s_%22Elements,%22_which_they_illus.-_2_diagrams_of_text_(page_headed_%22II%22)_LCCN2005683646.jpg',
    },
    licence: PD,
    taken: '2026-12-14',
    changed: `${INK_CHANGE} The dark edge of the scan was cropped away.`,
    alt: 'A page of black-letter Latin with two woodcut initials. In the right margin two triangles are drawn with lettered corners, one obtuse and one with a perpendicular dropped to its base.',
  },
  {
    id: 'card-catalogue',
    placement: 'register',
    tone: 'tonal',
    ink: [
      { src: `${DIR}/card-catalogue-640.webp`, width: 640, height: 514, bytes: 50802 },
      { src: `${DIR}/card-catalogue-960.webp`, width: 960, height: 771, bytes: 103546 },
    ],
    title:
      'La fiche prend place au catalogue-dictionnaire sous les rubriques "Napoléon," "Marie Louise," et "La Roncière, Charles de" (lantern slide)',
    creator: 'Unknown photographer; lantern slide made for the Library of Congress',
    date: '[1937]',
    holder: 'Library of Congress, Prints and Photographs Division (LOT 7022, no. 42)',
    source: { name: 'Library of Congress', url: 'https://www.loc.gov/pictures/item/2014645591/' },
    licence: LOC,
    taken: '2026-12-14',
    changed:
      'Cropped inside the slide (its printed caption left out), turned to grey, sharpened, levels set and cut close to two tones, with the ink moved into the alpha channel.',
    alt: 'Drawers of a library card catalogue, each with a brass handle, a label holder and a numbered tab. The middle drawer is pulled open on its cards, the front card headed Marie.',
  },
  {
    id: 'systeme-figure',
    placement: 'fields',
    tone: 'line',
    ink: [
      { src: `${DIR}/systeme-figure-640.webp`, width: 640, height: 539, bytes: 14352 },
      { src: `${DIR}/systeme-figure-1280.webp`, width: 1280, height: 1077, bytes: 39342 },
    ],
    title: 'Système figuré des connoissances humaines, from the Encyclopédie, volume I',
    creator: "Denis Diderot and Jean le Rond d'Alembert (editors)",
    date: '1751 (the Commons record dates this copy 1752)',
    holder: 'ARTFL Encyclopédie Project, University of Chicago (scan), on Wikimedia Commons',
    source: { name: 'Wikimedia Commons', url: 'https://commons.wikimedia.org/wiki/File:ENC_SYSTEME_FIGURE.jpeg' },
    licence: PD,
    taken: '2026-12-14',
    changed: `${INK_CHANGE} The upper part of the chart is shown, and a fold line through the title was cleared from the ink plate.`,
    alt: 'The upper part of the Encyclopédie tree of knowledge. Under the heading Entendement, three columns, Mémoire, Raison and Imagination, open into History, Philosophy and Poetry, each splitting by braces into smaller and smaller branches of named subjects.',
  },
  {
    id: 'ramelli-bookwheel',
    placement: 'reader',
    tone: 'tonal',
    ink: [
      { src: `${DIR}/ramelli-bookwheel-480.webp`, width: 480, height: 627, bytes: 48434 },
      { src: `${DIR}/ramelli-bookwheel-720.webp`, width: 720, height: 941, bytes: 105110 },
      { src: `${DIR}/ramelli-bookwheel-960.webp`, width: 960, height: 1255, bytes: 178352 },
    ],
    title: 'Le diverse et artificiose machine, figure CLXXXVIII, the book wheel',
    creator: 'Agostino Ramelli',
    date: '1588',
    holder: 'Scan on Wikimedia Commons; the record names no holder',
    source: {
      name: 'Wikimedia Commons',
      url: 'https://commons.wikimedia.org/wiki/File:Le_diverse_et_artificiose_machine_del_Capitano_Agostino_Ramelli_Figure_CLXXXVIII.jpg',
    },
    licence: PD,
    taken: '2026-12-14',
    changed: `${INK_CHANGE} The engraver's own lines are kept; the ceiling at the top is cropped away.`,
    alt: 'A reader sits in a chair before a tall wooden wheel that carries open books on its shelves, turning it by hand to bring one book after another to the desk. Its gearing is drawn beside it, and shelves of books line the room behind.',
  },
  {
    id: 'snead-stack',
    placement: 'library',
    tone: 'line',
    ink: [
      { src: `${DIR}/snead-stack-640.webp`, width: 640, height: 482, bytes: 28402 },
      { src: `${DIR}/snead-stack-1280.webp`, width: 1280, height: 963, bytes: 90486 },
    ],
    title:
      'Longitudinal section of north stack, Library of Congress, Washington, D.C. (fig. 4), from Library planning, bookstacks and shelving',
    creator: 'The Snead & Company Iron Works',
    date: '1915',
    holder: 'Library of Congress, General Collections (Z685 .G81 1915)',
    source: { name: 'Library of Congress', url: 'https://www.loc.gov/pictures/item/2007682525/' },
    licence: LOC,
    taken: '2026-12-14',
    changed: `${INK_CHANGE} Only the section (fig. 4) is shown; the company's heading and the captions are cropped away.`,
    alt: 'A section drawing through a many-tiered iron bookstack. Row upon row of shelves stand in bays, with a book conveyor running up the middle and air ducts along the floor.',
  },
  {
    id: 'melencolia',
    placement: 'error',
    tone: 'tonal',
    ink: [
      { src: `${DIR}/melencolia-480.webp`, width: 480, height: 597, bytes: 42166 },
      { src: `${DIR}/melencolia-720.webp`, width: 720, height: 895, bytes: 93358 },
      { src: `${DIR}/melencolia-960.webp`, width: 960, height: 1193, bytes: 165208 },
    ],
    title: 'Melencolia I',
    creator: 'Albrecht Dürer',
    date: '1514',
    holder: 'The Cleveland Museum of Art, 1926.211, gift of Leonard C. Hanna Jr., in memory of Ralph King',
    source: { name: 'The Cleveland Museum of Art Open Access', url: 'https://clevelandart.org/art/1926.211' },
    licence: CC0,
    taken: '2026-12-14',
    changed: `${INK_CHANGE} The engraver's own lines are kept.`,
    alt: 'A winged figure sits with her head on her hand and a compass idle in her lap, among tools nobody is using. A many-sided stone, a sphere, a sleeping dog, a ladder, an hourglass, a bell and a square of numbers surround her, under a comet and a rainbow.',
  },
  {
    id: 'ramelli-title',
    placement: 'credits',
    tone: 'tonal',
    ink: [
      { src: `${DIR}/ramelli-title-480.webp`, width: 480, height: 619, bytes: 26692 },
      { src: `${DIR}/ramelli-title-960.webp`, width: 960, height: 1238, bytes: 84128 },
    ],
    title: 'Le diverse et artificiose machine del Capitano Agostino Ramelli, engraved title page',
    creator: 'Agostino Ramelli',
    date: '1588',
    holder: 'BEIC digital library (Biblioteca Europea di Informazione e Cultura), on Wikimedia Commons',
    source: {
      name: 'Wikimedia Commons',
      url: 'https://commons.wikimedia.org/wiki/File:Ramelli,_Agostino_%E2%80%93_Diverse_e_artificiose_machine,_1588_%E2%80%93_BEIC_13206501.jpg',
    },
    licence: PD,
    taken: '2026-12-14',
    changed: `${INK_CHANGE} The library's stamp below the frame is cropped away.`,
    alt: 'An engraved architectural frame with a pediment of reclining figures and a standing statue on either side. The panel at its centre names the book, its author Captain Agostino Ramelli, and the machines it describes, in Italian capitals and italics.',
  },
];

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

/** The plate for a place. Every place has exactly one. */
export function plateFor(placement: PlatePlacement): Plate {
  const plate = PLATES.find((p) => p.placement === placement);
  if (!plate) throw new Error(`no plate for ${placement}`);
  return plate;
}

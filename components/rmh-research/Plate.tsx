/**
 * A plate: an old printed or drawn record of reasoning, shown without a caption. The file is an alpha mask (the ink
 * opaque, the paper clear), so the plate is a box filled with the theme's ink through it, and one file serves Day and
 * Night. A tonal plate (an engraving, a photograph) is set on a paper leaf in Night, where light ink would read as a
 * negative (`--rr-plate-*` in rmh-research.css).
 *
 * Each plate carries only its number, which links to its row on `/rmh-research/credits`: the pages carry no credit
 * lines. `data-plate` marks it for the loupe (`effects.ts`).
 */
import { Link } from '@tanstack/react-router';
import type { CSSProperties } from 'react';
import { useTranslation } from 'react-i18next';
import { plateFor, type Plate as PlateData, type PlatePlacement } from './credits-data';

/** Plates are numbered by where they stand, in the order a reader meets the places. */
export const PLATE_NUMERAL: Readonly<Record<PlatePlacement, string>> = {
  home: 'I',
  search: 'II',
  paper: 'III',
  'r-index': 'IV',
  register: 'V',
  fields: 'VI',
  reader: 'VII',
  library: 'VIII',
  error: 'IX',
  credits: 'X',
};

export interface PlateWords {
  /** What is shown, for a screen reader. */
  alt: string;
  /** What we changed. */
  changed: string;
}

/** The words for every plate, by id. The English agrees with `credits-data.ts` (its test checks). */
export function usePlateWords(): Readonly<Record<string, PlateWords>> {
  const { t } = useTranslation('c-rmh-research');
  return {
    'frege-oppositions': {
      alt: t('rr-plate-frege-oppositions-alt', {
        defaultValue:
          'Frege\'s square of opposition, drawn in his concept-script. Four judgements, each a content stroke with a hollow for its variable and branches for its conditions, two with small ticks for not. Words between them name the relations: contrary across the top and bottom, subaltern down the sides, contradictory along the diagonals.',
      }),
      changed: t('rr-plate-frege-oppositions-changed', {
        defaultValue:
          'Cropped, turned to grey, levels set, and the ink moved into the alpha channel so the page prints it in its own ink. The printed heading above the table was cropped away.',
      }),
    },
    'arbor-porphyriana': {
      alt: t('rr-plate-arbor-porphyriana-alt', {
        defaultValue:
          'The tree of Porphyry. A trunk of circles runs from Ens at the top through Substance, Body, Living, Animal and Man down to Peter and Paul. At each level a ribbon divides the genus to a circle on either side, such as corporeal and incorporeal or rational and irrational.',
      }),
      changed: t('rr-plate-arbor-porphyriana-changed', {
        defaultValue:
          'Cropped, turned to grey, levels set, and the ink moved into the alpha channel so the page prints it in its own ink. A library stamp, two stains at the foot of the page and a stain by the title were cleared from the ink plate.',
      }),
    },
    'port-royal-logic': {
      alt: t('rr-plate-port-royal-logic-alt', {
        defaultValue:
          'The title page of La Logique ou l\'art de penser, seventh edition, set in capitals and italics above a printer\'s ornament of flowers, with the imprint A Paris, chez Guillaume Desprez, M.DCC.XXXVIII.',
      }),
      changed: t('rr-plate-port-royal-logic-changed', {
        defaultValue:
          'Cropped, turned to grey, levels set, and the ink moved into the alpha channel so the page prints it in its own ink. An owner\'s handwritten name and date, a stain at the foot and specks in the left margin were cleared from the ink plate.',
      }),
    },
    'euclid-1482': {
      alt: t('rr-plate-euclid-1482-alt', {
        defaultValue:
          'A page of black-letter Latin with two woodcut initials. In the right margin two triangles are drawn with lettered corners, one obtuse and one with a perpendicular dropped to its base.',
      }),
      changed: t('rr-plate-euclid-1482-changed', {
        defaultValue:
          'Cropped, turned to grey, levels set, and the ink moved into the alpha channel so the page prints it in its own ink. The dark edge of the scan was cropped away.',
      }),
    },
    'card-catalogue': {
      alt: t('rr-plate-card-catalogue-alt', {
        defaultValue:
          'Drawers of a library card catalogue, each with a brass handle, a label holder and a numbered tab. The middle drawer is pulled open on its cards, the front card headed Marie.',
      }),
      changed: t('rr-plate-card-catalogue-changed', {
        defaultValue:
          'Cropped inside the slide (its printed caption left out), turned to grey, sharpened, levels set and cut close to two tones, with the ink moved into the alpha channel.',
      }),
    },
    'systeme-figure': {
      alt: t('rr-plate-systeme-figure-alt', {
        defaultValue:
          'The upper part of the Encyclopédie tree of knowledge. Under the heading Entendement, three columns, Mémoire, Raison and Imagination, open into History, Philosophy and Poetry, each splitting by braces into smaller and smaller branches of named subjects.',
      }),
      changed: t('rr-plate-systeme-figure-changed', {
        defaultValue:
          'Cropped, turned to grey, levels set, and the ink moved into the alpha channel so the page prints it in its own ink. The upper part of the chart is shown, and a fold line through the title was cleared from the ink plate.',
      }),
    },
    'ramelli-bookwheel': {
      alt: t('rr-plate-ramelli-bookwheel-alt', {
        defaultValue:
          'A reader sits in a chair before a tall wooden wheel that carries open books on its shelves, turning it by hand to bring one book after another to the desk. Its gearing is drawn beside it, and shelves of books line the room behind.',
      }),
      changed: t('rr-plate-ramelli-bookwheel-changed', {
        defaultValue:
          'Cropped, turned to grey, levels set, and the ink moved into the alpha channel so the page prints it in its own ink. The engraver\'s own lines are kept; the ceiling at the top is cropped away.',
      }),
    },
    'snead-stack': {
      alt: t('rr-plate-snead-stack-alt', {
        defaultValue:
          'A section drawing through a many-tiered iron bookstack. Row upon row of shelves stand in bays, with a book conveyor running up the middle and air ducts along the floor.',
      }),
      changed: t('rr-plate-snead-stack-changed', {
        defaultValue:
          'Cropped, turned to grey, levels set, and the ink moved into the alpha channel so the page prints it in its own ink. Only the section (fig. 4) is shown; the company\'s heading and the captions are cropped away.',
      }),
    },
    'melencolia': {
      alt: t('rr-plate-melencolia-alt', {
        defaultValue:
          'A winged figure sits with her head on her hand and a compass idle in her lap, among tools nobody is using. A many-sided stone, a sphere, a sleeping dog, a ladder, an hourglass, a bell and a square of numbers surround her, under a comet and a rainbow.',
      }),
      changed: t('rr-plate-melencolia-changed', {
        defaultValue:
          'Cropped, turned to grey, levels set, and the ink moved into the alpha channel so the page prints it in its own ink. The engraver\'s own lines are kept.',
      }),
    },
    'ramelli-title': {
      alt: t('rr-plate-ramelli-title-alt', {
        defaultValue:
          'An engraved architectural frame with a pediment of reclining figures and a standing statue on either side. The panel at its centre names the book, its author Captain Agostino Ramelli, and the machines it describes, in Italian capitals and italics.',
      }),
      changed: t('rr-plate-ramelli-title-changed', {
        defaultValue:
          'Cropped, turned to grey, levels set, and the ink moved into the alpha channel so the page prints it in its own ink. The library\'s stamp below the frame is cropped away.',
      }),
    },
  };
}

/** The mask: the plate's widths as resolutions of its narrowest, so a dense screen takes the wider file. */
function maskOf(plate: PlateData): string {
  const base = plate.ink[0].width;
  return `image-set(${plate.ink.map((f) => `url("${f.src}") ${Number((f.width / base).toFixed(2))}x`).join(', ')})`;
}

/** The drawn plate alone: a box of ink through the mask, named for a screen reader. */
export function PlateImage({ plate, alt }: { plate: PlateData; alt: string }) {
  const first = plate.ink[0];
  const style = { '--rr-plate-ar': `${first.width} / ${first.height}`, '--rr-plate-m': maskOf(plate) } as CSSProperties;
  return (
    <span className="rr-plate-img" role="img" aria-label={alt} style={style}>
      <span className="rr-plate-ink" />
    </span>
  );
}

/** The plate for a place, with its number linking to its credit. */
export function Plate({ placement, className }: { placement: PlatePlacement; className?: string }) {
  const { t } = useTranslation('c-rmh-research');
  const plate = plateFor(placement);
  const words = usePlateWords()[plate.id];
  return (
    <figure className={className ? `rr-plate ${className}` : 'rr-plate'} data-plate={plate.id} data-tone={plate.tone}>
      <Link className="rr-plate-open" to="/rmh-research/credits" hash={plate.id}>
        <PlateImage plate={plate} alt={words?.alt ?? plate.alt} />
        <span className="rr-plate-n">{t('rr-plate-n', { defaultValue: 'Plate {{n}}', n: PLATE_NUMERAL[placement] })}</span>
      </Link>
    </figure>
  );
}

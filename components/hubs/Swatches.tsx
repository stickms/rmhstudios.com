import { CHIP_FACE, type ChipId } from './identities';
import { WORDMARK_BOX, WORDMARK_OUTLINES } from './wordmarks/outlines.gen';

/**
 * The swatch strip, the hubs' one ornament: the destination's ground, ink and accent as three squares, then the family
 * its wordmark is drawn in. The squares are decoration; the family name is a brand fact and stays in Latin. No script.
 */
export function Swatches({ chip }: { chip: ChipId }) {
  return (
    <span className="hub-swatches">
      <span className="hub-swatch hub-swatch--bg" aria-hidden="true" />
      <span className="hub-swatch hub-swatch--ink" aria-hidden="true" />
      <span className="hub-swatch hub-swatch--accent" aria-hidden="true" />
      <span className="hub-swatch-name" dir="ltr">
        {CHIP_FACE[chip]}
      </span>
    </span>
  );
}

// The symbol's box starts at the wordmark's top (above the baseline); the <svg> that shows it starts at 0, where its
// <use> places the symbol, so the two boxes map one to one.
const box = (chip: ChipId) => `0 ${WORDMARK_BOX.top} ${WORDMARK_OUTLINES[chip].w} ${WORDMARK_BOX.height}`;
const frame = (chip: ChipId) => `0 0 ${WORDMARK_OUTLINES[chip].w} ${WORDMARK_BOX.height}`;

/**
 * The outlines of every wordmark a page shows, once, as symbols its wordmarks point to. Drawn from each destination's
 * own face by `scripts/outline-wordmarks.mjs`, so the hubs load no font of their own (design.md section 3).
 */
export function WordmarkSprite({ chips }: { chips: readonly ChipId[] }) {
  return (
    <svg className="hub-wm-sprite" aria-hidden="true" focusable="false" width="0" height="0">
      {[...new Set(chips)].map((chip) => (
        <symbol key={chip} id={`hub-wm-${chip}`} viewBox={box(chip)}>
          <path d={WORDMARK_OUTLINES[chip].d} fill="currentColor" />
        </symbol>
      ))}
    </svg>
  );
}

/**
 * A destination's name as its wordmark: the drawing (from the page's WordmarkSprite) sized in em like the text it
 * replaces and sitting on the same baseline, with the plain name beside it for a screen reader, a search and a copy.
 */
export function Wordmark({ chip, name }: { chip: ChipId; name: string }) {
  return (
    <span className="hub-wm" style={{ '--wm-w': WORDMARK_OUTLINES[chip].w / 1000 } as React.CSSProperties}>
      <svg className="hub-wm__art" viewBox={frame(chip)} aria-hidden="true" focusable="false">
        <use href={`#hub-wm-${chip}`} />
      </svg>
      <span className="hub-wm__text">{name}</span>
    </span>
  );
}

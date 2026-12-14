/**
 * A shelf volume's cover picture, at the cover's own proportions.
 *
 * The 3D shelf (library/orbit-books.css) draws a book at `aspect-ratio: var(--cover-aspect)`. A cover is the PDF's first
 * page rendered (A4 is about 0.71, US letter about 0.77) or an uploaded picture of any shape, so a fixed 3:4 cropped
 * the sides off covers whose title runs to the edge (owner, 2026-12-14: "ensure the book covers aren't cut off by their
 * container"). This reads the picture's natural size once it is in, cached or not (BlurImage's `onNaturalSize`), and
 * gives it to the volume the picture sits in. Until then the volume is A4, so the change on load is a sliver at most.
 */
import { useCallback, useRef, type ComponentProps } from 'react';
import { BlurImage } from '@/components/ui/BlurImage';

/**
 * The narrowest and widest a volume may be, so a stray banner or strip image still reads as a book. Landscape books
 * (picture books, slide decks, comics in oblong) are real, so a volume may be half again as wide as it is tall
 * (owner, 2026-12-14: "the book models dont handle different aspect ratios"); the volume's width leads and it stands
 * shorter on the plinth (orbit-books.css), so nothing is cropped inside these bounds.
 */
const MIN_ASPECT = 0.4;
const MAX_ASPECT = 1.6;

export function ShelfCover(props: ComponentProps<typeof BlurImage>) {
  const anchor = useRef<HTMLSpanElement>(null);
  const { onNaturalSize } = props;
  const adopt = useCallback(
    (w: number, h: number) => {
      onNaturalSize?.(w, h);
      const host = anchor.current?.parentElement;
      if (!host || w <= 0 || h <= 0) return;
      host.style.setProperty('--cover-aspect', Math.min(MAX_ASPECT, Math.max(MIN_ASPECT, w / h)).toFixed(4));
    },
    [onNaturalSize],
  );
  return (
    <span ref={anchor} className="contents">
      <BlurImage {...props} onNaturalSize={adopt} />
    </span>
  );
}

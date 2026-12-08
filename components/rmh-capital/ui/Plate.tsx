/**
 * A picture from `public/rmh-capital/plates/`. It carries no caption and no credit line on the page (the owner's
 * rule): the alt text is all it says, and the credits live in the folder's CREDITS.md. Size the box in the page's CSS
 * (`aspect-ratio`, `block-size`): the image covers it. `sizes` should describe the box's width so the browser picks
 * the right file.
 */
import { PLATES, plateSrc } from './plates';
import type { PlateName } from './plates';

export interface PlateProps {
  name: PlateName;
  /** What the picture shows, through `t()`. Pass an empty string only when the text beside it says the same. */
  alt: string;
  sizes?: string;
  /** `eager` only for a picture on a page's first screen. */
  loading?: 'lazy' | 'eager';
  className?: string;
}

export function Plate({ name, alt, sizes = '(min-width: 820px) 40vw, 92vw', loading = 'lazy', className }: PlateProps) {
  const { widths, w, h } = PLATES[name];
  const [small, large] = widths;
  return (
    <img
      className={className ? `rc-plate ${className}` : 'rc-plate'}
      src={plateSrc(name, large)}
      srcSet={`${plateSrc(name, small)} ${small}w, ${plateSrc(name, large)} ${large}w`}
      sizes={sizes}
      width={w}
      height={h}
      alt={alt}
      loading={loading}
      decoding="async"
      draggable={false}
      // The site's media-reveal script stamps `data-loaded` on an <img> as it loads, which can happen before
      // hydration for a picture on the first screen. Expected.
      suppressHydrationWarning
    />
  );
}

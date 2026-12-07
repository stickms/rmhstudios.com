import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { MEDIA } from '../media';
import { mediaAlt } from '../media-alt';
import type { PmcMediaId } from '../media';
import { Aperture } from './Aperture';
import { stillTravelPercent } from './hero-scroll-math';
import { useGsapScope } from './useGsapScope';

/**
 * A framed still from the manifest, opened by an `Aperture` shutter. Radius 0, gunmetal block behind it (shown if
 * the file 404s), and a scrubbed parallax while in view (the image is 12% taller than the frame and travels top to bottom of that spare height) (none under
 * reduced motion or on the server).
 *
 * Props: `media` (any PmcMediaId; uses its poster), `shape` ('band' 21:9, 'media' 4:3 or
 * 'card' 4:5, default 'band'; ignored when `fill`), `fill` (fill the parent instead),
 * `priority` (eager load), `caption` (optional visible caption), `className`.
 */
export function Still({
  media,
  shape = 'band',
  fill = false,
  priority = false,
  caption,
  className = '',
}: {
  media: PmcMediaId;
  shape?: 'band' | 'media' | 'card';
  fill?: boolean;
  priority?: boolean;
  caption?: string;
  className?: string;
}) {
  const { t } = useTranslation('c-rmh-pmc');
  const m = MEDIA[media];
  const alt = mediaAlt(t, media);
  const [failed, setFailed] = useState(false);
  const ref = useGsapScope<HTMLElement>(({ gsap, reduced }) => {
    const img = ref.current?.querySelector('img');
    if (!img || reduced) return;
    const travel = stillTravelPercent();
    gsap.fromTo(
      img,
      { yPercent: -travel },
      { yPercent: travel, ease: 'none', scrollTrigger: { trigger: ref.current, start: 'top bottom', end: 'bottom top', scrub: true } },
    );
  });
  return (
    <Aperture fill={fill} className={fill ? 'ap-still' : 'ap-still ap-still-flow'}>
      <figure ref={ref} className={`still ${fill ? 'still-fill' : `still-${shape}`} ${className}`.trim()}>
        {failed ? (
          <span className="still-fallback" role="img" aria-label={alt} />
        ) : (
          <img src={m.poster} alt={alt} style={m.focus ? { objectPosition: m.focus } : undefined} loading={priority ? 'eager' : 'lazy'} decoding="async" onError={() => setFailed(true)} suppressHydrationWarning />
        )}
        {caption ? <figcaption className="t-small">{caption}</figcaption> : null}
      </figure>
    </Aperture>
  );
}

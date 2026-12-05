import { useEffect, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { MEDIA } from '../media';
import type { PmcMediaId } from '../media';
import { prefersReducedMotion } from './prefers';

/**
 * Looping, muted, darkened footage for a frame.
 *
 * Layers, bottom to top: a gunmetal block (always there, so a missing file
 * never leaves a blank or broken element), the poster `<img>` (hidden if it
 * 404s), the `<video>` (dropped if it errors, or under reduced motion, which
 * shows the poster only), and the dim overlay. The video pauses while off
 * screen. `dim` is the overlay's alpha (default .45).
 */
export function BackgroundVideo({
  media,
  priority = false,
  dim = 0.45,
  className = '',
}: {
  media: PmcMediaId;
  priority?: boolean;
  dim?: number;
  className?: string;
}) {
  const { t } = useTranslation('c-rmh-pmc');
  const m = MEDIA[media];
  const alt = t(m.alt.key, { defaultValue: m.alt.default });
  const root = useRef<HTMLDivElement>(null);
  const video = useRef<HTMLVideoElement>(null);
  const [videoFailed, setVideoFailed] = useState(false);
  const [posterFailed, setPosterFailed] = useState(false);
  const [reduced, setReduced] = useState(false);

  useEffect(() => {
    setReduced(prefersReducedMotion());
  }, []);

  useEffect(() => {
    const el = video.current;
    const host = root.current;
    if (!el || !host || reduced || typeof IntersectionObserver === 'undefined') return;
    const io = new IntersectionObserver(([entry]) => {
      if (!entry) return;
      if (entry.isIntersecting) void el.play().catch(() => {});
      else el.pause();
    });
    io.observe(host);
    return () => io.disconnect();
  }, [reduced, videoFailed]);

  const showVideo = Boolean(m.video) && !videoFailed && !reduced;
  return (
    <div ref={root} className={`bgv ${className}`.trim()} role="img" aria-label={alt}>
      {posterFailed ? null : (
        <img
          className="bgv-poster"
          src={m.poster}
          alt=""
          loading={priority ? 'eager' : 'lazy'}
          decoding="async"
          onError={() => setPosterFailed(true)}
        />
      )}
      {showVideo ? (
        <video
          ref={video}
          className="bgv-video"
          src={m.video}
          poster={m.poster}
          muted
          loop
          playsInline
          autoPlay
          preload="metadata"
          aria-hidden="true"
          onError={() => setVideoFailed(true)}
        />
      ) : null}
      <span className="bgv-dim" style={{ background: `rgba(0,0,0,${dim})` }} aria-hidden="true" />
    </div>
  );
}

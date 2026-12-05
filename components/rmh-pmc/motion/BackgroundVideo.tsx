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
 *
 * `paused` holds the video stopped regardless of visibility (a pinned step that
 * is not the current one); it loads nothing (`preload="none"`) until first
 * un-paused. The frame is labelled for what is on screen: the video's alt while
 * the video shows, the poster's own alt when only the poster does.
 */
export function BackgroundVideo({
  media,
  priority = false,
  dim = 0.45,
  paused = false,
  className = '',
}: {
  media: PmcMediaId;
  priority?: boolean;
  dim?: number;
  paused?: boolean;
  className?: string;
}) {
  const { t } = useTranslation('c-rmh-pmc');
  const m = MEDIA[media];
  const videoAlt = t(m.alt.key, { defaultValue: m.alt.default });
  const posterAlt = m.posterAlt ? t(m.posterAlt.key, { defaultValue: m.posterAlt.default }) : videoAlt;
  const root = useRef<HTMLDivElement>(null);
  const video = useRef<HTMLVideoElement>(null);
  const [videoFailed, setVideoFailed] = useState(false);
  const [posterFailed, setPosterFailed] = useState(false);
  const [reduced, setReduced] = useState(false);
  const [activated, setActivated] = useState(!paused);

  useEffect(() => {
    setReduced(prefersReducedMotion());
  }, []);

  useEffect(() => {
    if (!paused) setActivated(true);
  }, [paused]);

  useEffect(() => {
    const el = video.current;
    const host = root.current;
    if (!el || !host || reduced) return;
    if (paused) {
      el.pause();
      return;
    }
    if (typeof IntersectionObserver === 'undefined') return;
    const io = new IntersectionObserver(([entry]) => {
      if (!entry) return;
      if (entry.isIntersecting) void el.play().catch(() => {});
      else el.pause();
    });
    io.observe(host);
    return () => io.disconnect();
  }, [reduced, videoFailed, paused]);

  const showVideo = Boolean(m.video) && !videoFailed && !reduced;
  const label = showVideo ? videoAlt : posterAlt;
  return (
    <div ref={root} className={`bgv ${className}`.trim()} role="img" aria-label={label}>
      {posterFailed ? null : (
        <img
          className="bgv-poster"
          src={m.poster}
          alt=""
          loading={priority ? 'eager' : 'lazy'}
          decoding="async"
          onError={() => setPosterFailed(true)}
          // The site's media-reveal script stamps `data-loaded` on an <img> as it
          // finishes; one above the fold can finish before hydration. Expected.
          suppressHydrationWarning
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
          autoPlay={!paused}
          preload={activated ? 'metadata' : 'none'}
          aria-hidden="true"
          onError={() => setVideoFailed(true)}
        />
      ) : null}
      <span className="bgv-dim" style={{ background: `rgba(0,0,0,${dim})` }} aria-hidden="true" />
    </div>
  );
}

import { useEffect, useMemo, useState } from 'react';
import type { RefObject } from 'react';
import { hasFinePointer } from './prefers';
import { useWebglEffect } from './useWebglEffect';
import type { ThermalParams } from './webgl/thermal';

/** The hero's dark overlay (HomePage passes the same number to `BackgroundVideo`), reproduced in the shader. */
export const THERMAL_DIM = 0.5;

/**
 * Liquid thermal cursor reveal for a hero whose `<BackgroundVideo>` is inside `heroRef`.
 *
 * The video stays in the DOM as the fallback and as the texture source. Once it is playing, a canvas is added inside
 * its frame, over it (and under the hero text, which has its own z-index). Pointer (or, on touch, a slow drifting
 * point) leaves a decaying trail that shows a thermal false-colour version of the same footage. Reduced motion,
 * no WebGL, a lost context or a failed video: the plain footage stays and nothing else happens.
 */
export function useThermalReveal(heroRef: RefObject<HTMLElement | null>): void {
  const [video, setVideo] = useState<HTMLVideoElement | null>(null);

  // Wait for the footage to actually play: until then the poster shows and there is nothing to sample.
  useEffect(() => {
    const el = heroRef.current?.querySelector<HTMLVideoElement>('video.bgv-video') ?? null;
    if (!el) return;
    // Once it has played the effect stays (the footage pauses off screen and the frame loop pauses with it);
    // only a failed or emptied video takes it down.
    const started = () => setVideo(el.readyState >= 2 && el.videoWidth > 0 ? el : null);
    const lost = () => setVideo(null);
    if (!el.paused) started();
    el.addEventListener('playing', started);
    el.addEventListener('error', lost);
    el.addEventListener('emptied', lost);
    return () => {
      el.removeEventListener('playing', started);
      el.removeEventListener('error', lost);
      el.removeEventListener('emptied', lost);
    };
  }, [heroRef]);

  const params = useMemo<ThermalParams>(
    () => ({
      video: video as HTMLVideoElement,
      pointerTarget: heroRef.current as HTMLElement,
      dim: THERMAL_DIM,
      finePointer: hasFinePointer(),
    }),
    [video, heroRef],
  );

  useWebglEffect<ThermalParams>({
    host: heroRef,
    container: () => video?.parentElement ?? null,
    load: () => import('./webgl/thermal'),
    params,
    enabled: video !== null,
    rootMargin: '100px 0px',
    className: 'fx-thermal',
  });
}

import { useEffect, useMemo, useState } from 'react';
import type { RefObject } from 'react';
import { hasFinePointer } from './prefers';
import { useWebglEffect } from './useWebglEffect';
import type { ThermalParams } from './webgl/thermal';

/** The hero's dark overlay (HomePage passes the same number to `BackgroundVideo`), reproduced in the shader. */
export const THERMAL_DIM = 0.55;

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
    const hero = heroRef.current;
    if (!hero) return;
    // BackgroundVideo adds its <video> after hydration, so there may be none yet. Media events do not bubble,
    // but they do pass through ancestors in the capture phase, so the hero hears whichever footage plays,
    // whenever it is added. Once it has played the effect stays (the footage pauses off screen and the frame
    // loop pauses with it); only a failed or emptied video takes it down.
    const footage = (target: EventTarget | null) =>
      target instanceof HTMLVideoElement && target.classList.contains('bgv-video') ? target : null;
    const started = (e: Event) => {
      const el = footage(e.target);
      if (el && el.readyState >= 2 && el.videoWidth > 0) setVideo(el);
    };
    const lost = (e: Event) => {
      if (footage(e.target)) setVideo(null);
    };
    const playing = hero.querySelector<HTMLVideoElement>('video.bgv-video');
    if (playing && !playing.paused && playing.readyState >= 2 && playing.videoWidth > 0) setVideo(playing);
    hero.addEventListener('playing', started, true);
    // `playing` can fire in the gap before this effect runs; `timeupdate` keeps firing while the footage plays,
    // so the first one after mount catches it. Setting the same element again is a no-op.
    hero.addEventListener('timeupdate', started, true);
    hero.addEventListener('error', lost, true);
    hero.addEventListener('emptied', lost, true);
    return () => {
      hero.removeEventListener('playing', started, true);
      hero.removeEventListener('timeupdate', started, true);
      hero.removeEventListener('error', lost, true);
      hero.removeEventListener('emptied', lost, true);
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

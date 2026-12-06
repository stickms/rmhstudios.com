import { useEffect, useRef, useState } from 'react';
import type { RefObject } from 'react';
import { mountWebglEffect } from './webgl/mount';
import type { EffectModule, FallbackReason, MountHandle } from './webgl/mount';

/** `idle` until the effect is running; `live` while its canvas is in the page; `fallback` when it cannot run. */
export type WebglStatus = 'idle' | 'live' | 'fallback';

export interface UseWebglEffectOptions<P> {
  /** The element whose size and visibility drive the effect. */
  host: RefObject<HTMLElement | null>;
  /** What decides "near the viewport" when the host is hidden until ready. */
  watch?: RefObject<HTMLElement | null>;
  /** Where the canvas goes; defaults to the host. Read once, when the effect mounts. */
  container?: () => HTMLElement | null;
  /** `() => import('./webgl/thing')`: the only way three.js is reached. */
  load: () => Promise<EffectModule<P>>;
  /** Shared, mutable state the page writes and the effect reads each frame. Keep the object stable. */
  params: P;
  /** Hold the effect until a precondition is true. Turning it false tears the effect down. */
  enabled?: boolean;
  rootMargin?: string;
  className?: string;
  onFallback?: (reason: FallbackReason) => void;
  /** Remount the effect (disposing the old one) when this changes, e.g. a list of picture URLs joined. */
  resetKey?: string;
  /** Receives the mount handle (for `wake()`), or null when it goes. */
  handle?: RefObject<MountHandle | null>;
}

/**
 * Mounts a lazily loaded WebGL effect on the client (see `webgl/mount.ts` for what that guarantees) and unmounts it,
 * disposing everything, when the component goes or `enabled` turns false. Server render and the first client render
 * return `idle`, so markup always matches.
 */
export function useWebglEffect<P>(options: UseWebglEffectOptions<P>): WebglStatus {
  const [status, setStatus] = useState<WebglStatus>('idle');
  const latest = useRef(options);
  latest.current = options;
  const enabled = options.enabled ?? true;

  useEffect(() => {
    if (!enabled) return;
    const o = latest.current;
    const host = o.host.current;
    if (!host) return;
    const handle = mountWebglEffect<P>({
      host,
      watch: o.watch?.current ?? undefined,
      container: o.container?.() ?? undefined,
      load: o.load,
      params: o.params,
      rootMargin: o.rootMargin,
      className: o.className,
      onReady: () => setStatus('live'),
      onFallback: (reason) => {
        setStatus('fallback');
        latest.current.onFallback?.(reason);
      },
    });
    const slot = o.handle;
    if (slot) slot.current = handle;
    return () => {
      handle.destroy();
      if (slot) slot.current = null;
      setStatus('idle');
    };
  }, [enabled, options.resetKey]);

  return status;
}

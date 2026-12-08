/**
 * `useGlass(ref, preset)`: let one `.rc-glass` control refract. It measures the element (a ResizeObserver, so a
 * label or a viewport change rebuilds only when the size leaves its bucket), creates or reuses the shared filter for
 * its size and shape, and writes `--rc-glass-filter: url(#rc-glass-…)` on it. Off screen, past the live-filter
 * budget, outside Chromium or under reduced transparency and forced colours it writes nothing and the control stays
 * frosted. Cleans up on unmount. No frame loop.
 *
 * `preset` null (or a field: typed text must never be displaced) leaves the element alone.
 */
import { useEffect } from 'react';
import type { RefObject } from 'react';
import type { GlassPreset } from './displacement';
import { registerGlass } from './runtime';

export type { GlassPreset } from './displacement';

export function useGlass(ref: RefObject<HTMLElement | null>, preset: GlassPreset | null = 'control'): void {
  useEffect(() => {
    const el = ref.current;
    if (!el || !preset) return;
    return registerGlass(el, preset);
  }, [ref, preset]);
}

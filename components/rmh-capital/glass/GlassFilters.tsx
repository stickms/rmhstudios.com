/**
 * Mounted once in the layout: the shared SVG the glass controls refract through, and the switch between the two
 * looks. The server renders an empty, zero-size `<svg>` and no attribute, so every control starts as frosted glass
 * (styles/glass.css), which is a finished look on its own. After hydration this decides:
 *
 * - `data-rc-glass="refract"` on `.rmhc-root` in Chromium only (`navigator.userAgentData` exists there and nowhere
 *   else; `@supports` cannot tell, because Chromium answers true for `backdrop-filter: url()` and the others accept
 *   the syntax too), when neither reduced transparency nor forced colours is asked for and the device is not low-end
 *   (`lib/low-end.ts`). Controls then get their filters through `useGlass`.
 * - `data-rc-glass="frost"` otherwise. Either setting changing while the page is open switches the look live.
 */
import { useEffect, useRef } from 'react';
import { isLowEndCapability } from '@/lib/low-end';
import { setGlassHost } from './runtime';
import type { GlassMode } from './runtime';

const QUIET = ['(prefers-reduced-transparency: reduce)', '(forced-colors: active)'];

function decide(): Exclude<GlassMode, 'pending'> {
  if (!('userAgentData' in navigator)) return 'frost';
  if (QUIET.some((q) => window.matchMedia(q).matches)) return 'frost';
  if (isLowEndCapability()) return 'frost';
  return 'refract';
}

export function GlassFilters() {
  const svg = useRef<SVGSVGElement>(null);
  const defs = useRef<SVGDefsElement>(null);

  useEffect(() => {
    const root = svg.current?.closest<HTMLElement>('.rmhc-root') ?? null;
    const apply = () => {
      const mode = decide();
      root?.setAttribute('data-rc-glass', mode);
      setGlassHost(defs.current, mode);
    };
    apply();
    const lists = QUIET.map((q) => window.matchMedia(q));
    for (const l of lists) l.addEventListener('change', apply);
    return () => {
      for (const l of lists) l.removeEventListener('change', apply);
      root?.removeAttribute('data-rc-glass');
      setGlassHost(null, 'pending');
    };
  }, []);

  return (
    <svg ref={svg} className="rc-glass-defs" width="0" height="0" aria-hidden="true" focusable="false">
      <defs ref={defs} />
    </svg>
  );
}

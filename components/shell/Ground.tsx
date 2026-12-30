import { useLayoutEffect, useRef } from 'react';
import { useRouterState } from '@tanstack/react-router';
import { drawing } from '@/lib/planet/space/drawing';
import { groundOf, type Set } from '@/lib/planet/space/sets';
import '@/web-rs/crates/ui/sheets/ground.css';

/**
 * What stands behind a page that React draws: the same space the Rust pages stand in, still (docs/design/epoch.md). The
 * colour is `data-set` on <html> (app/routes/__root.tsx). The drawing is in the server's HTML and never in this page's
 * code: only a move to another set, without a new document, fetches what draws it.
 */
export function Ground() {
  const set = useRouterState({ select: (state) => groundOf(state.location.pathname) });
  return <Drawing key={set} set={set} />;
}

function Drawing({ set }: { set: Set }) {
  const svg = useRef<SVGSVGElement>(null);
  useLayoutEffect(() => {
    const el = svg.current;
    if (!el || el.childElementCount) return;
    void import('@/lib/planet/space/drawing').then((space) => {
      el.innerHTML = space.drawing(set);
    });
  }, [set]);
  return (
    <svg
      ref={svg}
      className="set-ground"
      aria-hidden="true"
      focusable="false"
      viewBox="0 0 1600 1000"
      preserveAspectRatio="xMaxYMid slice"
      suppressHydrationWarning
      dangerouslySetInnerHTML={{ __html: import.meta.env.SSR ? drawing(set) : '' }}
    />
  );
}

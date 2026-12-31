import { useLayoutEffect, useRef, type CSSProperties } from 'react';
import { useRouterState } from '@tanstack/react-router';
import { drawing, middleOf } from '@/lib/planet/space/drawing';
import { groundOf, type Set } from '@/lib/planet/space/sets';
import '@/web-rs/crates/ui/sheets/ground.css';

/**
 * What stands behind a page that React draws: the same space the Rust pages stand in (docs/design/epoch.md). The
 * colour is `data-set` on <html> (app/routes/__root.tsx). The drawing is in the server's HTML and never in this page's
 * code: only a move to another set, without a new document, fetches what draws it.
 */
export function Ground() {
  const set = useRouterState({ select: (state) => groundOf(state.location.pathname) });
  return <Drawing key={set} set={set} />;
}

function Drawing({ set }: { set: Set }) {
  const space = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = space.current;
    if (!el || el.childElementCount) return;
    void import('@/lib/planet/space/drawing').then((made) => {
      for (const [name, value] of Object.entries(made.middleOf(set))) el.style.setProperty(name, value);
      el.innerHTML = made.drawing(set);
    });
  }, [set]);
  return (
    <div
      ref={space}
      className="set-ground"
      aria-hidden="true"
      style={import.meta.env.SSR ? (middleOf(set) as CSSProperties) : undefined}
      suppressHydrationWarning
      dangerouslySetInnerHTML={{ __html: import.meta.env.SSR ? drawing(set) : '' }}
    />
  );
}

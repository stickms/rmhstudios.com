import { useEffect, useMemo, useRef } from 'react';
import type { ReactNode } from 'react';
import { ScrollTrigger } from './gsap';
import { useWebglEffect } from './useWebglEffect';
import { tunnelState } from './webgl/tunnel-math';
import type { TunnelParams } from './webgl/tunnel';

/**
 * The foot of a page. Server HTML, no JS, reduced motion, no WebGL, a lost context: the closing copy as plain text
 * on black, as it always was.
 *
 * When the effect is ready the band becomes 2.5 screens tall with a sticky full-screen stage inside it. A
 * ScrollTrigger over the whole band feeds its progress to `tunnelState`: streaks rush toward the viewer as the band
 * arrives, then fade to black as the closing copy (the children) comes up. The copy stays focusable while it is
 * still invisible and shows itself in full when focus lands in it, so a keyboard visitor is never stuck behind a
 * black screen.
 */
export function Tunnel({ children }: { children: ReactNode }) {
  const root = useRef<HTMLElement>(null);
  const gl = useRef<HTMLDivElement>(null);
  const copy = useRef<HTMLDivElement>(null);
  const forced = useRef(false);
  const params = useMemo<TunnelParams>(() => ({ state: { progress: 0, speed: 0, fade: 1, copy: 0 } }), []);

  const status = useWebglEffect<TunnelParams>({
    host: gl,
    watch: root,
    load: () => import('./webgl/tunnel'),
    params,
    rootMargin: '300px 0px',
    className: 'fx-tunnel',
  });
  const live = status === 'live';

  useEffect(() => {
    const section = root.current;
    const text = copy.current;
    if (!live || !section || !text) return;
    const apply = () => {
      text.style.opacity = forced.current ? '1' : String(params.state.copy);
    };
    const update = (self: { progress: number }) => {
      tunnelState(self.progress, params.state);
      apply();
    };
    const trigger = ScrollTrigger.create({
      trigger: section,
      start: 'top bottom',
      end: 'bottom bottom',
      onUpdate: update,
      onRefresh: update,
    });
    update(trigger);
    ScrollTrigger.refresh();
    const onIn = () => {
      forced.current = true;
      apply();
    };
    const onOut = () => {
      forced.current = false;
      apply();
    };
    text.addEventListener('focusin', onIn);
    text.addEventListener('focusout', onOut);
    return () => {
      text.removeEventListener('focusin', onIn);
      text.removeEventListener('focusout', onOut);
      trigger.kill();
      text.style.opacity = '';
    };
  }, [live, params]);

  return (
    <section ref={root} className={`closing${live ? ' closing-live' : ''}`}>
      <div className="closing-stage">
        <div ref={gl} className="closing-gl" aria-hidden="true" />
        <div ref={copy} className="closing-copy wrap sec">
          {children}
        </div>
      </div>
    </section>
  );
}

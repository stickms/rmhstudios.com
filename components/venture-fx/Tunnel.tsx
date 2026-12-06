import { useEffect, useMemo, useRef } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { parseRgb } from './color';
import { ScrollTrigger } from './gsap';
import { useWebglEffect } from './useWebglEffect';
import { tunnelState } from './webgl/tunnel-math';
import type { TunnelParams } from './webgl/tunnel';

export interface TunnelProps {
  /** The closing copy the tunnel resolves into. Always rendered and always readable without the effect. */
  children: ReactNode;
  /** Three streak colours (hex or rgb()): the body, an accent (~30%) and a rare highlight. */
  colors?: [string, string, string];
  /** The tunnel's ground (hex or rgb()). Also set it as the section's CSS background for the fallback. */
  background?: string;
  /** `add` (light on a dark ground, default) or `normal` (ink on a light ground). */
  blend?: 'add' | 'normal';
  /** Streak density multiplier, 0.25..2. Default 1. */
  density?: number;
  /** How long the band is when live, in screen heights. Default 2.5. */
  length?: number;
  className?: string;
  style?: CSSProperties;
}

const DEFAULT_COLORS: [string, string, string] = ['#bddbff', '#ff9933', '#fff0d1'];

/**
 * Hyperspace tunnel (joshpuckett.me): the foot of a page pulls the reader down a tunnel that resolves into the close.
 *
 * Server HTML, no JS, reduced motion, no WebGL, a lost context: the closing copy (children) as plain content on the
 * section's own background. When the effect is ready the band becomes `length` screens tall with a sticky full-screen
 * stage inside it. A ScrollTrigger over the whole band feeds its progress to `tunnelState`: streaks rush toward the
 * viewer as the band arrives, then fade as the copy comes up. The copy stays focusable while it is still invisible and
 * shows itself in full when focus lands in it, so a keyboard visitor is never stuck behind an empty screen.
 */
export function Tunnel({
  children,
  colors = DEFAULT_COLORS,
  background = '#000000',
  blend = 'add',
  density = 1,
  length = 2.5,
  className = '',
  style,
}: TunnelProps) {
  const root = useRef<HTMLElement>(null);
  const gl = useRef<HTMLDivElement>(null);
  const copy = useRef<HTMLDivElement>(null);
  const forced = useRef(false);
  const colorKey = `${colors.join(',')}|${background}|${blend}|${density}`;
  const params = useMemo<TunnelParams>(
    () => ({
      state: { progress: 0, speed: 0, fade: 1, copy: 0 },
      colors: [parseRgb(colors[0]), parseRgb(colors[1]), parseRgb(colors[2])],
      background: parseRgb(background),
      blend,
      density,
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- colorKey captures every input
    [colorKey],
  );

  const status = useWebglEffect<TunnelParams>({
    host: gl,
    watch: root,
    load: () => import('./webgl/tunnel'),
    params,
    resetKey: colorKey,
    rootMargin: '300px 0px',
    className: 'vfx-tunnel-canvas',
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
    <section
      ref={root}
      className={`vfx-tunnel${live ? ' vfx-is-live' : ''} ${className}`.trim()}
      style={{ '--vfx-tunnel-len': `${Math.max(1.5, length) * 100}svh`, ...style } as CSSProperties}
      data-vfx="tunnel"
    >
      <div className="vfx-tunnel-stage">
        <div ref={gl} className="vfx-tunnel-gl" aria-hidden="true" />
        <div ref={copy} className="vfx-tunnel-copy">
          {children}
        </div>
      </div>
    </section>
  );
}

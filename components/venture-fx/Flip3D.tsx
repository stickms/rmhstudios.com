import { useEffect, useRef, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { gsap, ScrollTrigger } from './gsap';
import { isRtl, prefersReducedMotion } from './prefers';

export interface Flip3DProps {
  /** The face shown first. Real HTML: text, pictures, links. */
  front: ReactNode;
  /** The face shown after the turn. Real HTML too; it is in the DOM (and read by screen readers) at all times. */
  back: ReactNode;
  /**
   * `hover` (default): turns on mouse hover, on keyboard focus (to whichever face holds the focus) and on tap.
   * `scroll`: turns over as the card crosses the screen (scrubbed). `manual`: follows `flipped`.
   */
  trigger?: 'hover' | 'scroll' | 'manual';
  /** With `trigger="manual"`: show the back. */
  flipped?: boolean;
  /** Turn about the vertical (`y`, default) or horizontal (`x`) axis. */
  axis?: 'x' | 'y';
  /** How far the card lifts toward the viewer mid-turn, px. Default 80. */
  depth?: number;
  /** Seconds for a hover/tap/manual turn. Default 0.95. */
  duration?: number;
  /** Accessible name for the card when neither face holds a focusable element (it then becomes focusable itself). */
  label?: string;
  className?: string;
  style?: CSSProperties;
}

const INTERACTIVE = 'a[href], button, input, select, textarea, label, summary, [tabindex]:not([tabindex="-1"])';

/**
 * 3D product flip (manayerbamate.com): a card with two HTML faces turns over with weight (a lift toward the viewer, a
 * slight overshoot, a settling shadow).
 *
 * Server HTML: the front faces the reader and the back is turned away (pure CSS, `backface-visibility`). No JS or
 * reduced motion: both faces stand one after the other, flat, so nothing is ever hidden. After hydration the root is
 * marked `vfx-flip-armed` and GSAP owns the turn. The lift is also published as `--vfx-flip-lift` (0..1) on the root
 * so a site can drive its own shadow or glint from it. In RTL a Y turn runs the other way.
 */
export function Flip3D({
  front,
  back,
  trigger = 'hover',
  flipped = false,
  axis = 'y',
  depth = 80,
  duration = 0.95,
  label,
  className = '',
  style,
}: Flip3DProps) {
  const root = useRef<HTMLDivElement>(null);
  const card = useRef<HTMLDivElement>(null);
  const [armed, setArmed] = useState(false);
  const [selfFocus, setSelfFocus] = useState(false);
  const turnRef = useRef<((toBack: boolean) => void) | null>(null);

  useEffect(() => {
    const el = root.current;
    if (!el) return;
    setArmed(!prefersReducedMotion());
    setSelfFocus(trigger === 'hover' && !el.querySelector(INTERACTIVE));
  }, [trigger]);

  useEffect(() => {
    const host = root.current;
    const c = card.current;
    if (!armed || !host || !c) return;
    const sign = axis === 'y' && isRtl(host) ? -1 : 1;
    const prop = axis === 'y' ? 'rotationY' : 'rotationX';
    const lift = { v: 0 };
    const writeLift = () => host.style.setProperty('--vfx-flip-lift', lift.v.toFixed(3));
    let showingBack = false;
    const mark = (toBack: boolean) => {
      showingBack = toBack;
      host.dataset.side = toBack ? 'back' : 'front';
    };
    mark(false);

    if (trigger === 'scroll') {
      const tl = gsap.timeline({
        scrollTrigger: {
          trigger: host,
          start: 'top 78%',
          end: 'bottom 30%',
          scrub: 0.8,
          onUpdate: (self) => mark(self.progress > 0.5),
        },
      });
      tl.to(c, { [prop]: 180 * sign, duration: 1, ease: 'power2.inOut' }, 0)
        .to(c, { z: depth, scale: 1.03, duration: 0.5, ease: 'sine.out' }, 0)
        .to(c, { z: 0, scale: 1, duration: 0.5, ease: 'sine.in' }, 0.5)
        .to(lift, { v: 1, duration: 0.5, ease: 'sine.out', onUpdate: writeLift }, 0)
        .to(lift, { v: 0, duration: 0.5, ease: 'sine.in', onUpdate: writeLift }, 0.5);
      return () => {
        tl.scrollTrigger?.kill();
        tl.kill();
        gsap.set(c, { clearProps: 'transform' });
        host.style.removeProperty('--vfx-flip-lift');
        delete host.dataset.side;
      };
    }

    let tl: gsap.core.Timeline | null = null;
    const turn = (toBack: boolean) => {
      if (toBack === showingBack) return;
      mark(toBack);
      tl?.kill();
      tl = gsap
        .timeline()
        .to(c, { [prop]: toBack ? 180 * sign : 0, duration, ease: 'back.out(1.25)' }, 0)
        .to(c, { z: depth, scale: 1.035, duration: duration * 0.38, ease: 'power2.out' }, 0)
        .to(c, { z: 0, scale: 1, duration: duration * 0.62, ease: 'power3.inOut' }, duration * 0.38)
        .to(lift, { v: 1, duration: duration * 0.38, ease: 'power2.out', onUpdate: writeLift }, 0)
        .to(lift, { v: 0, duration: duration * 0.62, ease: 'power3.inOut', onUpdate: writeLift }, duration * 0.38);
    };
    turnRef.current = turn;

    const cleanups: Array<() => void> = [];
    const on = <K extends keyof HTMLElementEventMap>(type: K, fn: (e: HTMLElementEventMap[K]) => void) => {
      host.addEventListener(type, fn);
      cleanups.push(() => host.removeEventListener(type, fn));
    };
    if (trigger === 'hover') {
      let downX = 0;
      let downY = 0;
      on('pointerenter', (e) => {
        if (e.pointerType === 'mouse') turn(true);
      });
      on('pointerleave', (e) => {
        if (e.pointerType === 'mouse' && !host.contains(document.activeElement)) turn(false);
      });
      on('pointerdown', (e) => {
        downX = e.clientX;
        downY = e.clientY;
      });
      on('pointerup', (e) => {
        if (e.pointerType === 'mouse') return;
        if (Math.hypot(e.clientX - downX, e.clientY - downY) > 8) return;
        if ((e.target as Element).closest(INTERACTIVE) && e.target !== host) return;
        turn(!showingBack);
      });
      on('focusin', (e) => {
        const back = host.querySelector('.vfx-flip-back');
        const target = e.target as Node;
        // Turn to whichever face holds the focus; the card itself (no focusable faces) turns to the back.
        turn(target === host ? true : Boolean(back?.contains(target)));
      });
      on('focusout', (e) => {
        if (!host.contains(e.relatedTarget as Node | null) && !host.matches(':hover')) turn(false);
      });
      on('keydown', (e) => {
        if (e.target === host && (e.key === 'Enter' || e.key === ' ')) {
          e.preventDefault();
          turn(!showingBack);
        }
      });
    }

    return () => {
      turnRef.current = null;
      cleanups.forEach((fn) => fn());
      tl?.kill();
      gsap.set(c, { clearProps: 'transform' });
      host.style.removeProperty('--vfx-flip-lift');
      delete host.dataset.side;
    };
  }, [armed, trigger, axis, depth, duration]);

  useEffect(() => {
    if (trigger === 'manual') turnRef.current?.(flipped);
  }, [trigger, flipped, armed]);

  useEffect(() => {
    // A layout change above a scroll-scrubbed card moves its trigger.
    if (armed && trigger === 'scroll') ScrollTrigger.refresh();
  }, [armed, trigger]);

  return (
    <div
      ref={root}
      className={`vfx-flip${armed ? ' vfx-flip-armed' : ''} ${className}`.trim()}
      style={{ '--vfx-flip-depth': `${depth}px`, ...style } as CSSProperties}
      data-axis={axis}
      data-trigger={trigger}
      data-vfx="flip"
      {...(selfFocus ? { tabIndex: 0, role: 'group', 'aria-label': label } : {})}
    >
      <div ref={card} className="vfx-flip-card">
        <div className="vfx-flip-face vfx-flip-front">{front}</div>
        <div className="vfx-flip-face vfx-flip-back">{back}</div>
      </div>
    </div>
  );
}

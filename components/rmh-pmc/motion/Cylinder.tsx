import { useEffect, useRef, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { gsap, ScrollTrigger } from './gsap';
import { ApertureOpen } from './Aperture';
import { angleForFace, faceFacing, faceLight, faceStep, ringRadius, snapAngle, throwDuration, throwTarget } from './cylinder-math';
import { prefersReducedMotion } from './prefers';

export interface CylinderItem {
  id: string;
  /** Extra class for this item's `<li>`; used by the stacked fallback layout. */
  className?: string;
  node: ReactNode;
}

/** Degrees the ring turns per pixel dragged, and per pixel of horizontal wheel. */
const DEG_PER_PX = 0.25;
const DEG_PER_WHEEL = 0.2;
/** Idle drift, degrees per second, and how long the ring must be left alone before it drifts. */
const DRIFT = 5;
const IDLE_MS = 2600;
/** Pointer travel before a press becomes a drag (and stops being a click). */
const DRAG_SLOP = 6;
/** Where the ring stands; below it the panels stay a stacked list. */
export const CYLINDER_QUERY = '(min-width: 760px)';

/**
 * A ring of links standing on a 3D cylinder.
 *
 * Server HTML, no-JS and reduced motion: a plain stacked list (the `ul` keeps the
 * list's own classes). After hydration with motion allowed the root gains
 * `.is-cylinder`: faces are placed by `rotateY(i * 72deg) translateZ(r)` (CSS,
 * `--cyl-r` measured here) and this component only turns the ring.
 *
 * Turning: a horizontal pointer drag or horizontal wheel moves it directly; on
 * release the throw's velocity carries it (exponential decay, see
 * `cylinder-math.ts`) and it settles on the nearest face. Left alone it drifts
 * slowly. Vertical gestures are never taken (`touch-action: pan-y`; vertical
 * wheel is ignored), so the page still scrolls. Focusing a face rotates it to
 * the front. In RTL the faces run the other way round. Frame work stops while
 * the ring is off screen or the tab is hidden.
 */
export function Cylinder({ items, className = '', listClassName = '' }: { items: CylinderItem[]; className?: string; listClassName?: string }) {
  const { t } = useTranslation('c-rmh-pmc');
  const [armed, setArmed] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const ring = useRef<HTMLUListElement>(null);
  const count = items.length;

  useEffect(() => {
    // Phones keep the stacked list: the ring's side faces would run past the screen edge.
    const wide = window.matchMedia(CYLINDER_QUERY);
    const update = () => setArmed(!prefersReducedMotion() && count > 1 && wide.matches);
    update();
    wide.addEventListener('change', update);
    return () => wide.removeEventListener('change', update);
  }, [count]);

  useEffect(() => {
    const host = root.current;
    const list = ring.current;
    if (!armed || !host || !list) return;
    const faces = Array.from(list.children) as HTMLElement[];
    const n = faces.length;
    const dir: 1 | -1 = getComputedStyle(host).direction === 'rtl' ? -1 : 1;
    host.style.setProperty('--cyl-dir', String(dir));

    let angle = 0;
    let radius = 0;
    let tween: gsap.core.Tween | null = null;
    const proxy = { a: 0 };

    let cull = 0; // cos of the angle at which a face is edge-on to the eye
    const render = () => {
      list.style.transform = `translateZ(${-radius}px) rotateY(${angle}deg)`;
      for (let i = 0; i < n; i++) {
        const facing = faceFacing(angle, i, n, dir);
        const face = faces[i]!;
        face.style.setProperty('--cyl-facing', facing.toFixed(3));
        // Opacity, not visibility: a turned-away face must stay focusable so focus can bring it round.
        face.style.opacity = facing <= cull ? '0' : String(faceLight(angle, i, n, dir));
      }
    };
    const measure = () => {
      const w = faces[0]?.offsetWidth ?? 0;
      if (!w) return;
      radius = ringRadius(w, n, Math.round(w * 0.16));
      const perspective = parseFloat(getComputedStyle(host).perspective) || 1600;
      cull = radius / (perspective + radius);
      host.style.setProperty('--cyl-r', `${radius}px`);
      render();
    };
    const killTween = () => {
      tween?.kill();
      tween = null;
    };
    /** Ease the ring to `target` degrees. */
    const turnTo = (target: number, duration: number, ease: string) => {
      killTween();
      proxy.a = angle;
      tween = gsap.to(proxy, {
        a: target,
        duration,
        ease,
        onUpdate: () => {
          angle = proxy.a;
          render();
        },
        onComplete: () => {
          tween = null;
          lastTouch = performance.now();
        },
      });
    };
    const settle = () => turnTo(snapAngle(angle, n), 0.6, 'power3.out');
    const release = (v: number) => {
      const target = throwTarget(angle, v, n);
      turnTo(target, throwDuration(angle, target, v), 'power3.out');
    };

    // Interaction state: one place decides whether the idle drift may run.
    let lastTouch = performance.now() - IDLE_MS;
    let pressed = false;
    let hovered = false;
    let focused = false;
    let onScreen = false;
    let wheeling: number | undefined;

    const touch = () => {
      lastTouch = performance.now();
    };

    /* drag */
    let startX = 0;
    let lastX = 0;
    let lastT = 0;
    let velocity = 0;
    let dragging = false;
    let swallowClick = false;
    const onDown = (e: PointerEvent) => {
      if (e.pointerType === 'mouse' && e.button !== 0) return;
      pressed = true;
      dragging = false;
      startX = lastX = e.clientX;
      lastT = e.timeStamp;
      velocity = 0;
      killTween();
      touch();
    };
    const onMove = (e: PointerEvent) => {
      if (!pressed) return;
      if (!dragging) {
        if (Math.abs(e.clientX - startX) < DRAG_SLOP) return;
        dragging = true;
        killTween();
        host.setPointerCapture(e.pointerId);
        host.classList.add('is-dragging');
      }
      const dx = e.clientX - lastX;
      const dt = Math.max((e.timeStamp - lastT) / 1000, 0.001);
      angle += dx * DEG_PER_PX;
      velocity = velocity * 0.6 + ((dx * DEG_PER_PX) / dt) * 0.4;
      lastX = e.clientX;
      lastT = e.timeStamp;
      render();
      touch();
    };
    const onUp = (e: PointerEvent) => {
      if (!pressed) return;
      pressed = false;
      host.classList.remove('is-dragging');
      if (host.hasPointerCapture(e.pointerId)) host.releasePointerCapture(e.pointerId);
      if (!dragging) return;
      dragging = false;
      swallowClick = true;
      window.setTimeout(() => (swallowClick = false), 60);
      // A hand that stopped before letting go throws nothing.
      if (e.type === 'pointercancel' || e.timeStamp - lastT > 90) velocity = 0;
      release(velocity);
    };
    const onClick = (e: MouseEvent) => {
      if (!swallowClick) return;
      e.preventDefault();
      e.stopPropagation();
    };

    /* horizontal wheel; vertical wheel is left to the page */
    let wheelV = 0;
    let wheelT = 0;
    const onWheel = (e: WheelEvent) => {
      if (Math.abs(e.deltaX) <= Math.abs(e.deltaY)) return;
      e.preventDefault();
      killTween();
      const px = e.deltaMode === 1 ? e.deltaX * 16 : e.deltaX;
      const d = -px * DEG_PER_WHEEL;
      const now = e.timeStamp;
      const dt = Math.max((now - wheelT) / 1000, 0.008);
      wheelV = wheelV * 0.5 + (d / dt) * 0.5;
      wheelT = now;
      angle += d;
      render();
      touch();
      window.clearTimeout(wheeling);
      wheeling = window.setTimeout(() => {
        wheeling = undefined;
        release(wheelV);
        wheelV = 0;
      }, 130);
    };

    /* hover settles the ring so a face can be read and clicked; focus brings the face round */
    const onEnter = (e: PointerEvent) => {
      if (e.pointerType !== 'mouse') return;
      hovered = true;
      if (!pressed && !tween) settle();
    };
    const onLeave = (e: PointerEvent) => {
      if (e.pointerType !== 'mouse') return;
      hovered = false;
      touch();
    };
    const onFocusIn = (e: FocusEvent) => {
      focused = true;
      // Only keyboard focus steers the ring; a press on a face is the start of a drag or a click.
      if (!(e.target as Element).matches(':focus-visible')) return;
      const i = faces.findIndex((f) => f.contains(e.target as Node));
      if (i < 0) return;
      turnTo(angleForFace(angle, i, n, dir), 0.75, 'power3.inOut');
    };
    const onFocusOut = (e: FocusEvent) => {
      if (!host.contains(e.relatedTarget as Node | null)) {
        focused = false;
        touch();
      }
    };
    const onDragStart = (e: Event) => e.preventDefault();

    /* idle drift, only while on screen and visible */
    const tick = (_time: number, deltaMs: number) => {
      if (!onScreen || document.hidden || tween || pressed || hovered || focused || wheeling !== undefined) return;
      if (performance.now() - lastTouch < IDLE_MS) return;
      angle -= dir * DRIFT * (Math.min(deltaMs, 64) / 1000);
      render();
    };

    const io = new IntersectionObserver(([entry]) => {
      onScreen = Boolean(entry?.isIntersecting);
    });
    const ro = new ResizeObserver(measure);
    io.observe(host);
    ro.observe(faces[0]!);
    measure();
    // The stacked list was much taller than the ring: every trigger below (and the pictures' shutters on the
    // faces) was measured against that layout. Re-measure now the ring stands, or the shutters may never open.
    ScrollTrigger.refresh();
    gsap.ticker.add(tick);

    host.addEventListener('pointerdown', onDown);
    host.addEventListener('pointermove', onMove);
    host.addEventListener('pointerup', onUp);
    host.addEventListener('pointercancel', onUp);
    host.addEventListener('pointerenter', onEnter);
    host.addEventListener('pointerleave', onLeave);
    host.addEventListener('click', onClick, true);
    host.addEventListener('wheel', onWheel, { passive: false });
    host.addEventListener('focusin', onFocusIn);
    host.addEventListener('focusout', onFocusOut);
    host.addEventListener('dragstart', onDragStart);

    return () => {
      killTween();
      window.clearTimeout(wheeling);
      gsap.ticker.remove(tick);
      io.disconnect();
      ro.disconnect();
      host.removeEventListener('pointerdown', onDown);
      host.removeEventListener('pointermove', onMove);
      host.removeEventListener('pointerup', onUp);
      host.removeEventListener('pointercancel', onUp);
      host.removeEventListener('pointerenter', onEnter);
      host.removeEventListener('pointerleave', onLeave);
      host.removeEventListener('click', onClick, true);
      host.removeEventListener('wheel', onWheel);
      host.removeEventListener('focusin', onFocusIn);
      host.removeEventListener('focusout', onFocusOut);
      host.removeEventListener('dragstart', onDragStart);
      host.classList.remove('is-dragging');
      host.style.removeProperty('--cyl-dir');
      host.style.removeProperty('--cyl-r');
      list.style.transform = '';
      faces.forEach((f) => {
        f.style.removeProperty('opacity');
        f.style.removeProperty('--cyl-facing');
      });
    };
  }, [armed]);

  return (
    <div
      ref={root}
      className={`cyl${armed ? ' is-cylinder' : ''} ${className}`.trim()}
      style={{ '--cyl-n': count, '--cyl-step': `${faceStep(count)}deg` } as CSSProperties}
      {...(armed ? { 'data-cursor': 'drag', 'data-cursor-label': t('cursor-drag', { defaultValue: 'Drag' }) } : {})}
    >
      <ApertureOpen.Provider value={armed}>
        <ul ref={ring} className={`cyl-ring ${listClassName}`.trim()}>
          {items.map((it, i) => (
            <li key={it.id} className={`cyl-face ${it.className ?? ''}`.trim()} style={{ '--i': i } as CSSProperties}>
              {it.node}
            </li>
          ))}
        </ul>
      </ApertureOpen.Provider>
    </div>
  );
}

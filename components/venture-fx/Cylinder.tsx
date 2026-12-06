import { useEffect, useRef, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { gsap } from './gsap';
import {
  angleForFace,
  faceLight,
  faceStep,
  frontFace,
  ringRadius,
  snapAngle,
  throwDuration,
  throwTarget,
} from './cylinder-math';
import { prefersReducedMotion } from './prefers';

/** Degrees the ring turns per pixel dragged, and per pixel of horizontal wheel. */
const DEG_PER_PX = 0.25;
const DEG_PER_WHEEL = 0.2;
/** How long the ring must be left alone before it drifts. */
const IDLE_MS = 2600;
/** Pointer travel before a press becomes a drag (and stops being a click). */
const DRAG_SLOP = 6;

export interface CylinderProps<T> {
  items: readonly T[];
  /** Draws one face. Faces are `<li>`s; put a link or button inside for an action. */
  renderItem: (item: T, index: number) => ReactNode;
  /** Stable key per item. Default: the index. */
  getKey?: (item: T, index: number) => string;
  /** Accessible name for the carousel region. */
  label: string;
  /** Ring radius in px. Default: measured so faces touch edge to edge, plus `gap`. */
  radius?: number;
  /** Extra px between faces on the measured ring. Default 28. */
  gap?: number;
  /** Idle drift in degrees per second (0 = still). Default 5. */
  drift?: number;
  /** Called with the index of the face nearest the front whenever it changes. */
  onFrontChange?: (index: number) => void;
  className?: string;
  /** Class on the `<ul>`; style the stacked fallback list with it. */
  listClassName?: string;
  /** Class on each `<li>`. */
  faceClassName?: string;
  style?: CSSProperties;
}

/**
 * Cylinder carousel (outpacestudios.com): items stand on a rotating 3D cylinder.
 *
 * Server HTML, no JS and reduced motion: a plain list (`listClassName` styles it). After hydration with motion
 * allowed and more than two items the root gains `vfx-is-cylinder`: faces are placed by `rotateY(i * step)
 * translateZ(r)` (CSS, `--vfx-cyl-r` measured here) and this component only turns the ring.
 *
 * Turning: a horizontal drag or horizontal wheel moves it directly; on release the throw's velocity carries it
 * (exponential decay, `cylinder-math.ts`) and it settles on the nearest face. Left alone it drifts. Vertical gestures
 * are never taken (`touch-action: pan-y`; vertical wheel is ignored), so the page still scrolls. Keyboard: focusing a
 * face rotates it to the front, and ArrowLeft/ArrowRight (mirrored in RTL) step to the neighbouring face and move
 * focus into it. Frame work stops while the ring is off screen or the tab is hidden.
 */
export function Cylinder<T>({
  items,
  renderItem,
  getKey,
  label,
  radius,
  gap = 28,
  drift = 5,
  onFrontChange,
  className = '',
  listClassName = '',
  faceClassName = '',
  style,
}: CylinderProps<T>) {
  const [armed, setArmed] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const ring = useRef<HTMLUListElement>(null);
  const count = items.length;
  const onFront = useRef(onFrontChange);
  onFront.current = onFrontChange;

  useEffect(() => {
    setArmed(!prefersReducedMotion() && count > 2);
  }, [count]);

  useEffect(() => {
    const host = root.current;
    const list = ring.current;
    if (!armed || !host || !list) return;
    const faces = Array.from(list.children) as HTMLElement[];
    const n = faces.length;
    const dir: 1 | -1 = getComputedStyle(host).direction === 'rtl' ? -1 : 1;
    host.style.setProperty('--vfx-cyl-dir', String(dir));

    let angle = 0;
    let r = 0;
    let front = -1;
    let tween: gsap.core.Tween | null = null;
    const proxy = { a: 0 };

    const render = () => {
      list.style.transform = `translateZ(${-r}px) rotateY(${angle}deg)`;
      for (let i = 0; i < n; i++) faces[i]!.style.opacity = String(faceLight(angle, i, n, dir));
      const f = frontFace(angle, n, dir);
      if (f !== front) {
        if (front >= 0) faces[front]?.removeAttribute('data-front');
        faces[f]?.setAttribute('data-front', 'true');
        front = f;
        onFront.current?.(f);
      }
    };
    const measure = () => {
      const w = faces[0]?.offsetWidth ?? 0;
      if (!w) return;
      r = radius ?? ringRadius(w, n, gap);
      host.style.setProperty('--vfx-cyl-r', `${r}px`);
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
        host.classList.add('vfx-is-dragging');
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
      host.classList.remove('vfx-is-dragging');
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
      const target = e.target as Element;
      if (!target.matches(':focus-visible')) return;
      const i = faces.findIndex((f) => f.contains(target));
      if (i < 0) return;
      turnTo(angleForFace(angle, i, n, dir), 0.75, 'power3.inOut');
    };
    const onFocusOut = (e: FocusEvent) => {
      if (!host.contains(e.relatedTarget as Node | null)) {
        focused = false;
        touch();
      }
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'ArrowLeft' && e.key !== 'ArrowRight') return;
      e.preventDefault();
      // Visual order: the next face is to the right in LTR, to the left in RTL.
      const step = (e.key === 'ArrowRight' ? 1 : -1) * dir;
      const next = (((front < 0 ? 0 : front) + step) % n + n) % n;
      turnTo(angleForFace(angle, next, n, dir), 0.75, 'power3.inOut');
      const focusable = faces[next]?.querySelector<HTMLElement>('a[href], button, [tabindex]:not([tabindex="-1"])');
      focusable?.focus({ preventScroll: true });
      touch();
    };
    const onDragStart = (e: Event) => e.preventDefault();

    /* idle drift, only while on screen and visible */
    const tick = (_time: number, deltaMs: number) => {
      if (!drift || !onScreen || document.hidden || tween || pressed || hovered || focused || wheeling !== undefined) return;
      if (performance.now() - lastTouch < IDLE_MS) return;
      angle -= dir * drift * (Math.min(deltaMs, 64) / 1000);
      render();
    };
    let ticking = false;
    const syncTicker = () => {
      const want = Boolean(drift) && onScreen && !document.hidden;
      if (want && !ticking) gsap.ticker.add(tick);
      if (!want && ticking) gsap.ticker.remove(tick);
      ticking = want;
    };

    const io = new IntersectionObserver(([entry]) => {
      onScreen = Boolean(entry?.isIntersecting);
      syncTicker();
    });
    const ro = new ResizeObserver(measure);
    io.observe(host);
    ro.observe(faces[0]!);
    measure();
    document.addEventListener('visibilitychange', syncTicker);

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
    host.addEventListener('keydown', onKey);
    host.addEventListener('dragstart', onDragStart);

    return () => {
      killTween();
      window.clearTimeout(wheeling);
      if (ticking) gsap.ticker.remove(tick);
      io.disconnect();
      ro.disconnect();
      document.removeEventListener('visibilitychange', syncTicker);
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
      host.removeEventListener('keydown', onKey);
      host.removeEventListener('dragstart', onDragStart);
      host.classList.remove('vfx-is-dragging');
      host.style.removeProperty('--vfx-cyl-dir');
      host.style.removeProperty('--vfx-cyl-r');
      list.style.transform = '';
      faces.forEach((f) => {
        f.style.removeProperty('opacity');
        f.removeAttribute('data-front');
      });
    };
  }, [armed, radius, gap, drift]);

  return (
    <div
      ref={root}
      className={`vfx-cyl${armed ? ' vfx-is-cylinder' : ''} ${className}`.trim()}
      style={{ '--vfx-cyl-n': count, '--vfx-cyl-step': `${faceStep(Math.max(count, 1))}deg`, ...style } as CSSProperties}
      role="region"
      aria-roledescription="carousel"
      aria-label={label}
      data-vfx="cylinder"
    >
      <ul ref={ring} className={`vfx-cyl-ring ${listClassName}`.trim()}>
        {items.map((it, i) => (
          <li
            key={getKey ? getKey(it, i) : String(i)}
            className={`vfx-cyl-face ${faceClassName}`.trim()}
            style={{ '--i': i } as CSSProperties}
          >
            {renderItem(it, i)}
          </li>
        ))}
      </ul>
    </div>
  );
}

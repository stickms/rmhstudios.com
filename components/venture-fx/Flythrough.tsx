import { useCallback, useEffect, useRef, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';
import { cameraAt, nearestSection, planeAt, planeOpacity, progressFor } from './flythrough-math';
import type { Camera, PlaneOptions } from './flythrough-math';
import { gsap, ScrollTrigger } from './gsap';
import { isRtl, useReducedMotion } from './prefers';

export interface FlythroughToggleState {
  /** The page is laid out in 3D. */
  on: boolean;
  toggle: () => void;
}

export interface FlythroughProps {
  /** `FlythroughSection`s, top to bottom. Anything else is rendered as is in flat mode and hidden in 3D. */
  children: ReactNode;
  /** Text of the default toggle button when the page is flat, e.g. "Fly through". */
  enterLabel: string;
  /** Text of the default toggle button in 3D, e.g. "Back to the page". */
  exitLabel: string;
  /** Accessible name of the section list shown in 3D, e.g. "Sections". */
  navLabel: string;
  /** Draw your own toggle instead of the default button (it is only rendered after hydration, motion allowed). */
  renderToggle?: (state: FlythroughToggleState) => ReactNode;
  /** Distance between sections along Z, px. Default 1400. */
  depth?: number;
  /** Sideways offset of alternate sections, px (scaled down on phones). Default 260. */
  spread?: number;
  /** Scroll length per section in 3D, in screen heights. Default 0.9. */
  perSection?: number;
  /** Start in 3D (still only after hydration, motion allowed). Default false. */
  defaultOn?: boolean;
  /** Called when the mode changes. */
  onToggle?: (on: boolean) => void;
  className?: string;
  /** Class on the default toggle button. */
  toggleClassName?: string;
  style?: CSSProperties;
}

export interface FlythroughSectionProps {
  /** Short name: the section's entry in the 3D section list and its accessible name. */
  label: string;
  children: ReactNode;
  id?: string;
  className?: string;
  style?: CSSProperties;
}

/** One plane of a `Flythrough`. In flat mode it is an ordinary `<section>`. Give it the site's own background. */
export function FlythroughSection({ label, children, id, className = '', style }: FlythroughSectionProps) {
  return (
    <section id={id} className={`vfx-fly-section ${className}`.trim()} style={style} aria-label={label} data-fly-label={label}>
      <div className="vfx-fly-body">{children}</div>
    </section>
  );
}

/**
 * 3D page flythrough (shopify.com/editions/fall2026): a toggle lays the page's sections out in 3D, hung one behind
 * another, and the camera flies through them as the visitor scrolls (native scroll; nothing is hijacked).
 *
 * Server HTML, no JS and reduced motion: the sections as an ordinary page, and no toggle. After hydration (motion
 * allowed) the toggle appears. In 3D the root becomes `n * perSection` screens tall with a sticky full-screen stage in
 * CSS perspective; each section is a plane (`transform` only, no WebGL), cropped to the screen with a fade, its content
 * inert. A list of the sections (buttons) stays reachable: choosing one, clicking a plane or pressing Escape returns
 * to the flat page at that section. Turning 3D on starts the camera at the section that was on screen.
 *
 * The sticky stage needs every ancestor to leave `overflow` visible (as any `position: sticky` does).
 */
export function Flythrough({
  children,
  enterLabel,
  exitLabel,
  navLabel,
  renderToggle,
  depth = 1400,
  spread = 260,
  perSection = 0.9,
  defaultOn = false,
  onToggle,
  className = '',
  toggleClassName = '',
  style,
}: FlythroughProps) {
  const reduced = useReducedMotion();
  const allowed = reduced === false;
  const [on, setOn] = useState(false);
  const [labels, setLabels] = useState<string[]>([]);
  const root = useRef<HTMLDivElement>(null);
  const world = useRef<HTMLDivElement>(null);
  /** The section to land on after the next mode change. */
  const landing = useRef(0);
  const onToggleRef = useRef(onToggle);
  onToggleRef.current = onToggle;

  const sections = useCallback(
    () => Array.from(world.current?.querySelectorAll<HTMLElement>(':scope > .vfx-fly-section') ?? []),
    [],
  );

  useEffect(() => {
    setLabels(sections().map((s) => s.dataset.flyLabel ?? ''));
  }, [sections, children]);

  useEffect(() => {
    if (allowed && defaultOn) setOn(true);
  }, [allowed, defaultOn]);
  useEffect(() => {
    if (reduced) setOn(false);
  }, [reduced]);

  /** The section nearest the viewport's centre in flat mode. */
  const flatNearest = useCallback(() => {
    const mid = window.innerHeight / 2;
    let best = 0;
    let bestD = Infinity;
    sections().forEach((s, i) => {
      const r = s.getBoundingClientRect();
      const d = r.top <= mid && r.bottom >= mid ? 0 : Math.min(Math.abs(r.top - mid), Math.abs(r.bottom - mid));
      if (d < bestD) {
        bestD = d;
        best = i;
      }
    });
    return best;
  }, [sections]);

  const camRef = useRef<Camera>({ x: 0, y: 0, z: 0, at: 0 });

  const setMode = useCallback(
    (next: boolean, target?: number) => {
      if (next === on) return;
      landing.current = target ?? (next ? flatNearest() : nearestSection(camRef.current.at, sections().length));
      setOn(next);
      onToggleRef.current?.(next);
    },
    [on, flatNearest, sections],
  );
  const toggle = useCallback(() => setMode(!on), [on, setMode]);

  // The 3D layout and the camera.
  useEffect(() => {
    const host = root.current;
    const w = world.current;
    if (!on || !host || !w) return;
    const planes = sections();
    const n = planes.length;
    if (n === 0) return;
    const dir: 1 | -1 = isRtl(host) ? -1 : 1;
    const phone = window.innerWidth < 700;
    const opts: PlaneOptions = { depth: phone ? depth * 0.75 : depth, spread: phone ? spread * 0.35 : spread };
    host.style.setProperty('--vfx-fly-len', `${Math.max(2, n * perSection) * 100}svh`);
    const layout = planes.map((_, i) => planeAt(i, opts, dir));
    planes.forEach((p) => p.querySelector('.vfx-fly-body')?.setAttribute('inert', ''));

    const cam = camRef.current;
    const render = (progress: number) => {
      cameraAt(progress, n, opts, dir, cam);
      w.style.transform = `translate3d(${(-cam.x).toFixed(1)}px, ${(-cam.y).toFixed(1)}px, ${cam.z.toFixed(1)}px)`;
      for (let i = 0; i < n; i++) {
        const pl = layout[i]!;
        const dz = pl.z + cam.z;
        const a = planeOpacity(dz, opts.depth);
        const el = planes[i]!;
        el.style.transform = `translate(-50%, -50%) translate3d(${pl.x}px, ${pl.y}px, ${pl.z}px) rotateY(${pl.ry}deg)`;
        el.style.opacity = a.toFixed(3);
        el.style.visibility = a < 0.01 ? 'hidden' : 'visible';
      }
    };

    // Land the camera on the section that was on screen, then let scroll drive it.
    const proxy = { p: progressFor(landing.current, n) };
    render(proxy.p);
    const travel = () => host.offsetHeight - window.innerHeight;
    window.scrollTo({ top: host.getBoundingClientRect().top + window.scrollY + proxy.p * travel(), behavior: 'instant' });
    ScrollTrigger.refresh();
    const tween = gsap.to(proxy, {
      p: 1,
      ease: 'none',
      scrollTrigger: { trigger: host, start: 'top top', end: 'bottom bottom', scrub: 0.6 },
      onUpdate: () => render(proxy.p),
    });
    // Planes arrive out of the depth.
    const intro = gsap.fromTo(w, { opacity: 0 }, { opacity: 1, duration: 0.6, ease: 'power2.out' });

    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setMode(false);
    };
    const onClick = (e: MouseEvent) => {
      const i = planes.findIndex((p) => p.contains(e.target as Node));
      if (i >= 0) setMode(false, i);
    };
    window.addEventListener('keydown', onKey);
    w.addEventListener('click', onClick);

    return () => {
      window.removeEventListener('keydown', onKey);
      w.removeEventListener('click', onClick);
      tween.scrollTrigger?.kill();
      tween.kill();
      intro.kill();
      w.style.transform = '';
      w.style.opacity = '';
      host.style.removeProperty('--vfx-fly-len');
      planes.forEach((p) => {
        p.style.transform = '';
        p.style.opacity = '';
        p.style.visibility = '';
        p.querySelector('.vfx-fly-body')?.removeAttribute('inert');
      });
    };
  }, [on, depth, spread, perSection, sections, setMode]);

  // Back on the flat page: put the chosen section on screen.
  const wasOn = useRef(false);
  useEffect(() => {
    if (wasOn.current && !on) {
      const target = sections()[landing.current];
      target?.scrollIntoView({ block: 'start', behavior: 'instant' });
      ScrollTrigger.refresh();
    }
    wasOn.current = on;
  }, [on, sections]);

  const goTo = (i: number) => setMode(false, i);

  return (
    <div
      ref={root}
      className={`vfx-fly${on ? ' vfx-fly-on' : ''} ${className}`.trim()}
      style={style}
      data-vfx="flythrough"
    >
      {allowed && (
        <div className="vfx-fly-bar">
          {renderToggle ? (
            renderToggle({ on, toggle })
          ) : (
            <button type="button" className={`vfx-fly-toggle ${toggleClassName}`.trim()} aria-pressed={on} onClick={toggle}>
              {on ? exitLabel : enterLabel}
            </button>
          )}
          {on && (
            <nav className="vfx-fly-nav" aria-label={navLabel}>
              <ol>
                {labels.map((l, i) => (
                  <li key={`${i}-${l}`}>
                    <button type="button" onClick={() => goTo(i)}>
                      {l}
                    </button>
                  </li>
                ))}
              </ol>
            </nav>
          )}
        </div>
      )}
      <div className="vfx-fly-stage">
        <div ref={world} className="vfx-fly-world">
          {children}
        </div>
      </div>
    </div>
  );
}

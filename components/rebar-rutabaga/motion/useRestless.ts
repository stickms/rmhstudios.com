/**
 * Keep every picture and shape on a Rebar & Rutabaga page moving, erratically and without repeating, while the reader
 * sits still (owner, 2026-12-17: "even when not actively scrolling … non-text elements should be moving some amount
 * and erratically and not repetitively, but there should always be motion").
 *
 * The pages' own CSS loops move a minority of their pictures at rest (measured at 1280px: about 0 to 60% of the
 * visible non-text elements per screen, the house aside). This hook walks the shell after the page paints and gives
 * each remaining picture, cut-out and torn shape a drift of its own:
 *
 * - A Web Animations chain on the individual `translate`, `rotate` and `scale` properties with `composite: 'add'`, so
 *   it rides on top of whatever the element already has (its static tilt, a page's CSS loop, a scroll-driven
 *   animation) instead of replacing it. Those three properties run on the compositor.
 * - Each link of the chain is a fresh random walk of two to five waypoints with uneven timings and easings, and now and
 *   then a twitch (a jump in a fifth of a second, then a hold), so no two elements share a rhythm and none repeats.
 * - The reach follows the element's size: a small cut-out wanders and spins, a section's ground breathes by a few
 *   pixels and a fraction of a degree so its torn edges never open a gap, and the paper behind a block of text moves
 *   least of all, so the words stay on it.
 *
 * Text never moves: an element holding words, or anything a reader can focus, is passed over and its children are
 * looked at instead. The nav strip is left alone (it is the reader's handhold).
 *
 * Cost: one IntersectionObserver; a chain runs only while its element is within 80px of the viewport and is cancelled
 * (its compositor layer freed) once it leaves. The walk reads one computed style per element, once per page and once
 * per inserted subtree. Under the Still tier nothing is walked or animated, and switching to Still cancels every chain.
 * At most 240 walks run at once (110 on the lite tier): those that came near first. While the page scrolls the walks let
 * go (the scroll is the motion, and it keeps its frames) and set off again a fifth of a second after it stops. On the
 * lite tier the sheets wider than half the screen, and what lies inside them, take no walk.
 */
import { useEffect, type RefObject } from 'react';
import { useRouterState } from '@tanstack/react-router';
import type { MotionTier } from './useLiveLoop';

const SKIP_TAGS = new Set([
  'A', 'BUTTON', 'INPUT', 'SELECT', 'TEXTAREA', 'LABEL', 'SUMMARY', 'OPTION', 'IFRAME', 'SCRIPT', 'STYLE', 'NOSCRIPT',
  'SOURCE', 'BR', 'HR', 'DIALOG', 'TEMPLATE',
]);
/** Never moved themselves (they hold the page's layout or its words), only looked inside. */
const FRAME = new Set(['MAIN', 'SECTION', 'FOOTER', 'ARTICLE', 'FORM', 'TABLE', 'THEAD', 'TBODY', 'TFOOT', 'TR', 'TD', 'TH', 'UL', 'OL', 'LI', 'DL', 'FIGURE']);
const MEDIA = new Set(['IMG', 'SVG', 'PICTURE', 'CANVAS', 'VIDEO']);
const FOCUSABLE = 'a[href], button, input, select, textarea, summary, [tabindex]:not([tabindex="-1"]), [contenteditable]';
const EASE = [
  'ease-in-out',
  'cubic-bezier(.45,0,.2,1)',
  'cubic-bezier(.7,0,.3,1)',
  'linear',
  'cubic-bezier(.6,-0.35,.35,1.35)',
  'cubic-bezier(.2,.8,.3,1)',
];

interface Reach {
  /** Wander in px from the element's own place. */
  px: number;
  /** Turn in degrees either way. */
  deg: number;
  /** Swell either way, as a fraction. */
  grow: number;
  /** Seconds per waypoint, low and high. */
  slow: [number, number];
  /** Chance of a twitch per link. */
  twitch: number;
}

interface Pose {
  x: number;
  y: number;
  r: number;
  s: number;
}

/** The reach for an element of this box: the bigger it is, the less it moves. */
function reachFor(el: Element, w: number, h: number, vw: number): Reach {
  const phone = vw < 640 ? 0.7 : 1;
  const parent = el.parentElement;
  // The paper behind words: it fills its parent, and the parent holds text.
  if (parent && parent.textContent?.trim() && !el.textContent?.trim()) {
    const pr = layoutSize(parent);
    if (Math.abs(pr.width - w) < 24 && Math.abs(pr.height - h) < 24) {
      return { px: 2.5 * phone, deg: 0.7, grow: 0.01, slow: [1, 2.4], twitch: 0.05 };
    }
  }
  const small = Math.min(w, h);
  if (w > vw * 0.7 || small > 520) return { px: 7 * phone, deg: 0.6, grow: 0.018, slow: [1.2, 2.8], twitch: 0.06 };
  if (small > 220) return { px: 11 * phone, deg: 3, grow: 0.035, slow: [0.9, 2.6], twitch: 0.14 };
  if (small > 90) return { px: 14 * phone, deg: 7, grow: 0.06, slow: [0.6, 2.2], twitch: 0.22 };
  return { px: 16 * phone, deg: 12, grow: 0.09, slow: [0.4, 1.8], twitch: 0.3 };
}

const between = (lo: number, hi: number) => lo + Math.random() * (hi - lo);
const pick = <T,>(xs: readonly T[]) => xs[Math.floor(Math.random() * xs.length)];
const frame = (p: Pose, easing: string, offset: number): Keyframe => ({
  translate: `${p.x.toFixed(2)}px ${p.y.toFixed(2)}px`,
  rotate: `${p.r.toFixed(3)}deg`,
  scale: (1 + p.s).toFixed(4),
  easing,
  offset,
});

/** A pose near `from`, inside the reach: a biased random walk, so the path wanders instead of orbiting. */
function step(from: Pose, reach: Reach, far = 1): Pose {
  const walk = (v: number, lim: number) => {
    const push = between(0.35, 1) * (Math.random() < 0.5 ? -1 : 1);
    const next = v + push * lim * 0.9 * far;
    // pulled back towards home in proportion to how far out it is
    return Math.max(-lim, Math.min(lim, next - v * Math.random() * 0.5));
  };
  return { x: walk(from.x, reach.px), y: walk(from.y, reach.px), r: walk(from.r, reach.deg), s: walk(from.s, reach.grow) };
}

class Drift {
  private anim: Animation | null = null;
  private pose: Pose = { x: 0, y: 0, r: 0, s: 0 };
  private on = false;
  private held = false;
  constructor(
    readonly el: HTMLElement | SVGElement,
    private readonly reach: Reach,
  ) {}

  start() {
    if (this.on) return;
    this.on = true;
    this.pose = { x: 0, y: 0, r: 0, s: 0 };
    this.next();
  }

  stop() {
    this.on = false;
    this.held = false;
    this.anim?.cancel();
    this.anim = null;
  }

  /**
   * Let go while a scroll is under way (the piece settles back to its place and its layer is freed, which a paused
   * walk would keep), then set off again from there.
   */
  hold(yes: boolean) {
    if (yes) {
      if (this.on) this.stop();
      this.held = true;
    } else if (this.held) {
      this.held = false;
      this.start();
    }
  }

  private next() {
    if (!this.on || !this.el.isConnected) return;
    const reach = this.reach;
    const legs: { pose: Pose; ms: number; easing: string }[] = [];
    let at = this.pose;
    const count = 2 + Math.floor(Math.random() * 4);
    for (let i = 0; i < count; i++) {
      if (Math.random() < reach.twitch) {
        // a twitch: a sudden jump, then a hold
        at = step(at, reach, 1.6);
        legs.push({ pose: at, ms: between(90, 220), easing: 'cubic-bezier(.2,.9,.3,1.4)' });
        // the hold is never quite still: a shiver of a pixel or so
        at = { x: at.x + between(-1, 1), y: at.y + between(-1, 1), r: at.r + between(-0.4, 0.4), s: at.s };
        legs.push({ pose: at, ms: between(160, 420), easing: 'linear' });
      } else {
        at = step(at, reach);
        legs.push({ pose: at, ms: between(reach.slow[0], reach.slow[1]) * 1000, easing: pick(EASE) });
      }
    }
    const total = legs.reduce((n, l) => n + l.ms, 0);
    let t = 0;
    const frames: Keyframe[] = [frame(this.pose, legs[0].easing, 0)];
    legs.forEach((leg, i) => {
      t += leg.ms;
      frames.push(frame(leg.pose, legs[i + 1]?.easing ?? 'linear', Math.min(1, t / total)));
    });
    const prev = this.anim;
    const anim = this.el.animate(frames, { duration: total, composite: 'add', fill: 'forwards' });
    prev?.cancel();
    this.anim = anim;
    this.pose = at;
    anim.onfinish = () => {
      if (this.anim === anim) this.next();
    };
  }
}

function layoutSize(el: Element): { width: number; height: number } {
  if (el instanceof HTMLElement) return { width: el.offsetWidth, height: el.offsetHeight };
  return { width: el.clientWidth, height: el.clientHeight };
}

/** Is there anything to see on this element itself? */
function visible(el: Element, cs: CSSStyleDeclaration): boolean {
  if (MEDIA.has(el.tagName.toUpperCase())) return true;
  return (
    cs.backgroundImage !== 'none' ||
    !/rgba\(0, 0, 0, 0\)|transparent/.test(cs.backgroundColor) ||
    cs.clipPath !== 'none' ||
    cs.maskImage !== 'none' ||
    cs.borderStyle !== 'none'
  );
}

export function useRestless(root: RefObject<HTMLElement | null>, tier: MotionTier): void {
  const path = useRouterState({ select: (s) => s.location.pathname });
  useEffect(() => {
    const host = root.current;
    if (!host || tier === 'still' || typeof IntersectionObserver === 'undefined') return;
    if (typeof host.animate !== 'function') return;
    const drifts = new Map<Element, Drift>();
    // How many walks may run at once: those near the viewport, up to this many, in page order.
    const cap = tier === 'lite' ? 110 : 240;
    const near = new Set<Drift>();
    // While the page scrolls, the scroll is the motion: every walk holds where it is and carries on once the reader
    // stops, so the frames a scroll needs are not shared with a few hundred walks.
    let scrolling = false;
    let rest = 0;
    const onScroll = () => {
      if (!scrolling) {
        scrolling = true;
        for (const d of near) d.hold(true);
      }
      window.clearTimeout(rest);
      rest = window.setTimeout(() => {
        scrolling = false;
        for (const d of near) d.hold(false);
      }, 180);
    };
    window.addEventListener('scroll', onScroll, { passive: true });
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          const d = drifts.get(e.target);
          if (!d) continue;
          if (e.isIntersecting) near.add(d);
          else {
            near.delete(d);
            d.stop();
          }
        }
        let n = 0;
        for (const d of near) {
          if (n++ < cap) {
            if (scrolling) d.hold(true);
            else d.start();
          } else d.stop();
        }
      },
      { rootMargin: '80px 0px' },
    );

    const visit = (el: Element, vw: number) => {
      if (drifts.has(el)) return;
      const tag = el.tagName.toUpperCase();
      if (SKIP_TAGS.has(tag) || el.classList.contains('rrx-nav') || el.classList.contains('rr-skip')) return;
      // The layout size, not the drawn box: a piece still scaled to nothing by its entrance animation is measured as
      // it will be.
      const box = layoutSize(el);
      if (box.width < 14 || box.height < 14) {
        // a zero-size wrapper (display: contents, an absolutely placed host) can still hold pieces
        if (box.width === 0 || box.height === 0) for (const c of el.children) visit(c, vw);
        return;
      }
      const words = !!el.textContent?.trim();
      const handles = el.matches(FOCUSABLE) || !!el.querySelector(FOCUSABLE);
      if (words || handles || FRAME.has(tag)) {
        if (MEDIA.has(tag)) return;
        for (const c of el.children) visit(c, vw);
        return;
      }
      const cs = getComputedStyle(el);
      if (cs.position === 'fixed' || cs.display === 'none') return;
      const own = visible(el, cs);
      const media = MEDIA.has(tag) || !!el.querySelector('img, svg, picture, canvas, video');
      // a plain wrapper: move what it holds, each piece on its own walk
      if (!own && !MEDIA.has(tag)) {
        for (const c of el.children) visit(c, vw);
        return;
      }
      if (!own && !media) return;
      const reach = reachFor(el, box.width, box.height, vw);
      // On the lite tier a sheet wider than half the screen (or taller than most of it) holds still, and so do the
      // pieces laid inside it: moving them is most of a software-composited frame (measured at 1280 without a GPU:
      // resting frames 50-83 ms p50 with them drifting, 33-50 ms without, 17 ms with no walks at all). Pieces beside
      // the sheets, and the CSS loops inside them, still move.
      const sheet = tier === 'lite' && (box.width > vw * 0.5 || box.height > window.innerHeight * 0.6);
      if (!sheet) {
        drifts.set(el, new Drift(el as HTMLElement, reach));
        io.observe(el);
      }
      // A ground or a sheet of paper only breathes, so the pieces laid on it get walks of their own on top.
      if (reach.px <= 7 && !sheet && !MEDIA.has(tag)) for (const c of el.children) visit(c, vw);
    };

    const scan = (from: Element) => {
      const vw = window.innerWidth;
      for (const c of from.children) visit(c, vw);
    };

    let idle = 0;
    const later = (fn: () => void, ms: number) => window.setTimeout(fn, ms);
    const first = later(() => scan(host), 300);
    const again = later(() => scan(host), 2500);

    // Pages that mount a part late (a lazy chunk, a Suspense fallback giving way): look at what was added.
    const pending = new Set<Element>();
    const mo = new MutationObserver((records) => {
      for (const r of records) for (const n of r.addedNodes) if (n instanceof Element && !drifts.has(n)) pending.add(n);
      if (!pending.size || idle) return;
      idle = later(() => {
        idle = 0;
        const vw = window.innerWidth;
        for (const n of pending) {
          if (!n.isConnected || n.closest('.rrx-nav') || n.parentElement?.closest(FOCUSABLE)) continue;
          visit(n, vw);
        }
        pending.clear();
      }, 600);
    });
    mo.observe(host, { childList: true, subtree: true });

    return () => {
      window.clearTimeout(first);
      window.clearTimeout(again);
      window.clearTimeout(idle);
      window.clearTimeout(rest);
      window.removeEventListener('scroll', onScroll);
      mo.disconnect();
      io.disconnect();
      for (const d of drifts.values()) d.stop();
      drifts.clear();
      near.clear();
    };
  }, [root, tier, path]);
}

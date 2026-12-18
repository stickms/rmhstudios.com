/**
 * Keep every picture and shape on a Rebar & Rutabaga page moving, erratically and without repeating, while the reader
 * sits still (owner, 2026-12-17: "even when not actively scrolling … non-text elements should be moving some amount
 * and erratically and not repetitively, but there should always be motion").
 *
 * This hook walks the shell after the page paints and gives each picture, cut-out and torn shape a drift of its own:
 *
 * - A Web Animations chain on the individual `translate`, `rotate` and `scale` properties. Each keyframe carries the
 *   element's own still value plus the walk, so the effect replaces that value without losing it. A replacing effect
 *   on those properties runs on the compositor; an additive one (`composite: 'add'`) cannot, and it pulls every other
 *   animation on the same element back onto the main thread with it (owner, 2026-12-18: the pages lagged on fast
 *   machines; measured, every walk and most of the pages' own CSS loops were running on the main thread).
 * - A property something else already drives is left to it: a CSS animation or transition on the element, or a value
 *   the stylesheet builds from a custom property a page's script writes as it runs (a gauge, a swing). That part of
 *   the walk goes onto `transform` after the element's own transform instead, or is left out when both are taken.
 * - Each link of the chain is a fresh random walk of sixty to 120 waypoints with uneven timings and easings, and now
 *   and then a twitch (a jump in a fifth of a second, then a hold), so no two elements share a rhythm and none repeats.
 * - The reach follows the element's size: a small cut-out wanders and spins, a section's ground breathes by a few
 *   pixels and a fraction of a degree so its torn edges never open a gap, and the paper behind a block of text moves
 *   least of all, so the words stay on it.
 *
 * Text never moves: an element holding words, or anything a reader can focus, is passed over and its children are
 * looked at instead. The nav strip is left alone (it is the reader's handhold).
 *
 * Cost: one IntersectionObserver and one MutationObserver; a chain runs only while its element is within 80px of the
 * viewport and is cancelled (its compositor layer freed) once it leaves. New links start in batches a tenth of a
 * second apart, and an element's still values are read once per link only when something said they changed. At most
 * 240 walks run at once (110 on the lite tier). On the lite tier the walks let go while the page scrolls, and the
 * sheets wider than half the screen, with what lies inside them, take no walk. Under the Still tier nothing is walked
 * or animated, and switching to Still cancels every chain.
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
const pick = <T>(xs: readonly T[]) => xs[Math.floor(Math.random() * xs.length)];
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

/** The transform-family properties a drift can ride on. */
type Prop = 'translate' | 'rotate' | 'scale' | 'transform';
const PROPS: readonly Prop[] = ['translate', 'rotate', 'scale', 'transform'];
const CAMEL: Record<string, Prop> = {
  translate: 'translate',
  rotate: 'rotate',
  scale: 'scale',
  transform: 'transform',
};

/**
 * Where each part of the walk goes on this element, and the element's own still value of each property used. A part
 * rides on its own property when nothing else drives that property, else on `transform` appended after the element's
 * own transform, else it is left out (the element already moves that way twice).
 */
interface Plan {
  t: 'translate' | 'transform' | null;
  r: 'rotate' | 'transform' | null;
  s: 'scale' | 'transform' | null;
  base: Partial<Record<Prop, string>>;
}

const n2 = (v: number) => v.toFixed(2);

/** One keyframe of the walk at `p`, written onto the element's own still values so it can replace them. */
function poseFrame(plan: Plan, p: Pose, easing: string, offset: number): Keyframe {
  const f: Keyframe = { easing, offset };
  const tail: string[] = [];
  if (plan.t === 'translate') {
    const [bx = '0px', by = '0px', bz] = splitTop(plan.base.translate);
    f.translate = `calc(${bx} + ${n2(p.x)}px) calc(${by} + ${n2(p.y)}px)${bz ? ' ' + bz : ''}`;
  } else if (plan.t === 'transform') tail.push(`translate(${n2(p.x)}px, ${n2(p.y)}px)`);
  if (plan.r === 'rotate') f.rotate = `${(parseFloat(plan.base.rotate ?? '0') || 0) + p.r}deg`;
  else if (plan.r === 'transform') tail.push(`rotate(${p.r.toFixed(3)}deg)`);
  if (plan.s === 'scale') {
    const [sx = '1', sy = sx, sz] = splitTop(plan.base.scale);
    const k = 1 + p.s;
    f.scale = `${(parseFloat(sx) * k).toFixed(4)} ${(parseFloat(sy) * k).toFixed(4)}${sz ? ' ' + sz : ''}`;
  } else if (plan.s === 'transform') tail.push(`scale(${(1 + p.s).toFixed(4)})`);
  if (tail.length) f.transform = (plan.base.transform ? plan.base.transform + ' ' : '') + tail.join(' ');
  return f;
}

/** Split a computed value at its top-level spaces (`calc(1px + 2%) 3px` is two parts). */
function splitTop(v: string | undefined): string[] {
  if (!v || v === 'none') return [];
  const out: string[] = [];
  let depth = 0;
  let cur = '';
  for (const ch of v) {
    if (ch === '(') depth++;
    if (ch === ')') depth--;
    if (ch === ' ' && depth === 0) {
      if (cur) out.push(cur);
      cur = '';
    } else cur += ch;
  }
  if (cur) out.push(cur);
  return out;
}

/** Does a declared value use any of these custom properties? */
function refersTo(value: string, vars: Set<string>): boolean {
  if (!value || !value.includes('var(')) return false;
  for (const m of value.matchAll(/var\(\s*(--[\w-]+)/g)) if (vars.has(m[1]!)) return true;
  return false;
}

function matchesAny(el: Element, selectors: string[]): boolean {
  for (const sel of selectors) {
    try {
      if (el.matches(sel)) return true;
    } catch {
      // a selector this engine cannot match (a pseudo-element) does not apply to the element itself
    }
  }
  return false;
}

class Drift {
  anim: Animation | null = null;
  pose: Pose = { x: 0, y: 0, r: 0, s: 0 };
  on = false;
  held = false;
  /** Set when the element's own still values must be read again before the next link. */
  stale = true;
  plan: Plan | null = null;
  /** The running link's waypoints and their times, to know where the element is if the link is cut short. */
  private track: { at: number[]; poses: Pose[] } = { at: [0], poses: [{ x: 0, y: 0, r: 0, s: 0 }] };
  /** Non-custom inline declarations, to tell a real style change from a script writing a custom property. */
  sig = '';
  constructor(
    readonly el: HTMLElement | SVGElement,
    readonly reach: Reach,
    private readonly queue: (d: Drift) => void,
  ) {}

  start() {
    if (this.on) return;
    this.on = true;
    // Declares the walk ahead of its first link (rebar-rutabaga.css gives it will-change), so the element already has
    // its transform node when the link starts. Without one, Chrome judged the walk to have no visible effect, kept that
    // verdict for the link's one to three minutes and ran it on the main thread (measured on Visit at rest: one
    // poster's walk, 48 main frames a second; on any page a fifth of the walks, at random).
    this.el.setAttribute('data-rr-walk', '');
    this.stale = true;
    this.pose = { x: 0, y: 0, r: 0, s: 0 };
    this.queue(this);
  }

  stop() {
    this.on = false;
    this.held = false;
    this.anim?.cancel();
    this.anim = null;
    this.el.removeAttribute('data-rr-walk');
  }

  /** Let go during a scroll on the lite tier (frees the layer), then set off again from home. */
  hold(yes: boolean) {
    if (yes) {
      if (this.on) this.stop();
      this.held = true;
    } else if (this.held) {
      this.held = false;
      this.start();
    }
  }

  /** The element's own values changed under the walk (a class, a transition): read them again and carry on. */
  rebase() {
    this.stale = true;
    if (this.on) this.queue(this);
  }

  /** Where the element is now along the running link (straight between waypoints, close enough to carry on from). */
  now(): Pose {
    const t = Number(this.anim?.currentTime ?? 0);
    const { at, poses } = this.track;
    for (let i = 1; i < at.length; i++) {
      if (t <= at[i]!) {
        const k = (t - at[i - 1]!) / Math.max(1, at[i]! - at[i - 1]!);
        const a = poses[i - 1]!;
        const b = poses[i]!;
        return {
          x: a.x + (b.x - a.x) * k,
          y: a.y + (b.y - a.y) * k,
          r: a.r + (b.r - a.r) * k,
          s: a.s + (b.s - a.s) * k,
        };
      }
    }
    return this.pose;
  }

  /**
   * Build and start the next link: sixty to a hundred and twenty waypoints, so a link lasts one to three minutes.
   * Each link's start is main-thread work (a new animation, and a main frame in which the browser restyles every running
   * animation on the page); at six to twelve waypoints a page's walks restarted several times a second between them,
   * which was most of what was left of House's and Cellar's main thread at rest. The walk itself is unchanged: every
   * waypoint is fresh, with its own timing and easing.
   */
  link() {
    if (!this.on || !this.el.isConnected || !this.plan) return;
    const reach = this.reach;
    const legs: { pose: Pose; ms: number; easing: string }[] = [];
    let at = this.pose;
    const count = 60 + Math.floor(Math.random() * 61);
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
    const plan = this.plan;
    const frames: Keyframe[] = [poseFrame(plan, this.pose, legs[0].easing, 0)];
    legs.forEach((leg, i) => {
      t += leg.ms;
      frames.push(poseFrame(plan, leg.pose, legs[i + 1]?.easing ?? 'linear', Math.min(1, t / total)));
    });
    // Replace, not add: an additive effect cannot run on the compositor, and it drags every other animation on the
    // element onto the main thread with it. The frames carry the element's own values, so nothing is lost.
    // The old link goes first. Chrome decides once, as an animation starts, whether it can run on the compositor; a new
    // link started while the old one still held the same properties was refused (an incompatible animation on the
    // element) and spent its whole one to three minutes on the main thread. Both happen in this task, before any style
    // update, so nothing snaps between them.
    const start = this.pose;
    this.anim?.cancel();
    const anim = this.el.animate(frames, { duration: total, fill: 'forwards' });
    this.anim = anim;
    anim.onfinish = () => {
      if (this.anim === anim) this.queue(this);
    };
    const times: number[] = [0];
    let sum = 0;
    for (const leg of legs) times.push((sum += leg.ms));
    this.track = { at: times, poses: [start, ...legs.map((l) => l.pose)] };
    this.pose = at;
  }
}

function layoutSize(el: Element): { width: number; height: number } {
  if (el instanceof HTMLElement) return { width: el.offsetWidth, height: el.offsetHeight };
  return { width: el.clientWidth, height: el.clientHeight };
}

/** The element's inline declarations other than custom properties. */
function ownSig(el: HTMLElement): string {
  let out = '';
  for (let i = 0; i < el.style.length; i++) {
    const n = el.style[i]!;
    if (!n.startsWith('--')) out += n + ':' + el.style.getPropertyValue(n) + ';';
  }
  return out;
}

/**
 * Is there anything to see on this element itself? A filter counts: the box is then walked whole with its filter,
 * never the pieces inside it, because Chrome cannot run a walk on the compositor under an ancestor's pixel-moving
 * filter (a drop-shadow) and ticks the main thread every frame instead.
 */
function visible(el: Element, cs: CSSStyleDeclaration): boolean {
  if (MEDIA.has(el.tagName.toUpperCase())) return true;
  return (
    cs.filter !== 'none' ||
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

    // Custom properties a page's script writes on an element while the page runs (a scroll gauge, a swing): a value
    // built from one of them is live, so a walk must never write its still value into a keyframe. Recorded from the
    // style attribute as the scripts write it.
    const liveVars = new Map<HTMLElement, Set<string>>();
    let liveVersion = 0;
    const planVersion = new WeakMap<Drift, number>();
    const noteLive = (el: HTMLElement) => {
      let set = liveVars.get(el);
      for (let i = 0; i < el.style.length; i++) {
        const name = el.style[i]!;
        if (!name.startsWith('--')) continue;
        if (!set) liveVars.set(el, (set = new Set()));
        if (!set.has(name)) {
          set.add(name);
          liveVersion++;
        }
      }
    };

    // The stylesheet rules that build a transform-family value from a live custom property (directly, or through
    // another custom property that refers to one), by property; rebuilt when a new live property is seen.
    let liveCache: { version: number; vars: Set<string>; sel: Partial<Record<Prop, string[]>> } | null = null;
    const liveSelectors = () => {
      if (liveCache && liveCache.version === liveVersion) return liveCache;
      const vars = new Set<string>();
      for (const names of liveVars.values()) for (const n of names) vars.add(n);
      const rules: { style: CSSStyleDeclaration; sel: string }[] = [];
      // Nested rules (`.rp-p-index { .ix-bg { … } }`) are matched with their parents' selectors spelled out.
      const collect = (list: CSSRuleList, parent: string | null) => {
        for (const r of list) {
          if (r instanceof CSSStyleRule) {
            const own = r.selectorText;
            const sel =
              parent === null
                ? own
                : own.includes('&')
                  ? own.replaceAll('&', `:is(${parent})`)
                  : `:is(${parent}) ${own}`;
            rules.push({ style: r.style, sel });
            if (r.cssRules?.length) collect(r.cssRules, sel);
          } else if ('cssRules' in r && !(r instanceof CSSKeyframesRule))
            collect((r as CSSGroupingRule).cssRules, parent);
        }
      };
      for (const sheet of document.styleSheets) {
        try {
          collect(sheet.cssRules, null);
        } catch {
          // a sheet from another origin cannot be read; none of the pages' own are
        }
      }
      for (let round = 0, grew = true; grew && round < 6; round++) {
        grew = false;
        for (const r of rules) {
          for (let i = 0; i < r.style.length; i++) {
            const name = r.style[i]!;
            if (name.startsWith('--') && !vars.has(name) && refersTo(r.style.getPropertyValue(name), vars)) {
              vars.add(name);
              grew = true;
            }
          }
        }
      }
      const sel: Partial<Record<Prop, string[]>> = {};
      for (const r of rules) {
        for (const k of PROPS) if (refersTo(r.style.getPropertyValue(k), vars)) (sel[k] ??= []).push(r.sel);
      }
      liveCache = { version: liveVersion, vars, sel };
      return liveCache;
    };

    // New links start in batches, a tenth of a second apart, so the main thread wakes a few times a second at most
    // and every element whose values must be read is read in one style pass.
    const due = new Set<Drift>();
    let flushAt = 0;
    const queue = (d: Drift) => {
      due.add(d);
      if (!flushAt) flushAt = window.setTimeout(flush, 100);
    };

    /** Which properties drive this element already: a CSS animation or transition, or a live custom property. */
    const plan = (batch: Drift[]) => {
      const busy = new Map<Drift, Set<Prop>>();
      for (const d of batch) {
        const set = new Set<Prop>();
        for (const a of d.el.getAnimations()) {
          if (a === d.anim) continue;
          const effect = a.effect as KeyframeEffect | null;
          if (!effect || effect.target !== d.el || effect.pseudoElement) continue;
          for (const f of effect.getKeyframes()) for (const k of Object.keys(f)) if (CAMEL[k]) set.add(CAMEL[k]);
        }
        busy.set(d, set);
      }
      // A walk's own effect hides the values underneath, so read them with it gone; the next link starts in this same
      // task, so no frame shows the gap.
      for (const d of batch) {
        if (d.anim) d.pose = d.now();
        d.anim?.cancel();
        d.anim = null;
      }
      const read = (d: Drift) => {
        const cs = getComputedStyle(d.el);
        return { translate: cs.translate, rotate: cs.rotate, scale: cs.scale, transform: cs.transform } as Record<
          Prop,
          string
        >;
      };
      const before = new Map<Drift, Record<Prop, string>>();
      for (const d of batch) before.set(d, read(d));
      // Which values are built from a live custom property: the rules that write them, matched against the element.
      if (liveVars.size) {
        const live = liveSelectors();
        for (const d of batch) {
          const own = d.el instanceof HTMLElement ? d.el.style : null;
          for (const k of PROPS) {
            if (live.vars.size && own && refersTo(own.getPropertyValue(k), live.vars)) busy.get(d)!.add(k);
            else if (live.sel[k] && matchesAny(d.el, live.sel[k])) busy.get(d)!.add(k);
          }
        }
      }
      for (const d of batch) {
        const b = busy.get(d)!;
        const was = before.get(d)!;
        const rot = was.rotate;
        // A rotation about another axis (`x 10deg`) is not a plain angle to add to.
        const rotOk = rot === 'none' || /^-?[\d.]+deg$/.test(rot);
        const free = (k: Prop) => !b.has(k);
        const viaT = free('transform');
        // On an SVG element (the outer <svg> included) only `transform` runs on the compositor; the individual
        // properties are the fallback when its transform is taken.
        const svg = d.el instanceof SVGElement;
        const own = (k: 'translate' | 'rotate' | 'scale', ok = true) => (svg && viaT ? false : free(k) && ok);
        const p: Plan = {
          t: own('translate') ? 'translate' : viaT ? 'transform' : null,
          r: own('rotate', rotOk) ? 'rotate' : viaT ? 'transform' : null,
          s: own('scale') ? 'scale' : viaT ? 'transform' : null,
          base: {},
        };
        if (p.t === 'translate') p.base.translate = was.translate;
        if (p.r === 'rotate') p.base.rotate = was.rotate === 'none' ? '0deg' : was.rotate;
        if (p.s === 'scale') p.base.scale = was.scale;
        if (p.t === 'transform' || p.r === 'transform' || p.s === 'transform')
          p.base.transform = was.transform === 'none' ? '' : was.transform;
        d.plan = p.t || p.r || p.s ? p : null;
        d.stale = false;
        planVersion.set(d, liveVersion);
      }
    };

    function flush() {
      flushAt = 0;
      const batch = [...due].filter((d) => d.on && d.el.isConnected);
      due.clear();
      if (!batch.length) return;
      // A link that simply ran out keeps its plan: its values were read when it began and nothing has said they
      // changed. Everything else is read again first.
      const toPlan = batch.filter((d) => d.stale || !d.plan || planVersion.get(d) !== liveVersion);
      if (toPlan.length) plan(toPlan);
      for (const d of batch) d.link();
    }

    // The element's own values change under a walk: a transition or a CSS animation starts or ends on it, or its class
    // or style attribute changes. Read them again before the next link.
    const onChange = (e: Event) => drifts.get(e.target as Element)?.rebase();
    const EVENTS = [
      'transitionrun',
      'transitionend',
      'transitioncancel',
      'animationstart',
      'animationend',
      'animationcancel',
    ];
    for (const ev of EVENTS) host.addEventListener(ev, onChange);

    // On the lite tier, a scroll is the motion: every walk lets go and sets off again a fifth of a second after it
    // stops, so a weak device keeps its frames for the scroll. On the full tier the walks run on the compositor and go
    // on through the scroll.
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
    if (tier === 'lite') window.addEventListener('scroll', onScroll, { passive: true });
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
      // A transform does nothing on a plain inline box, so a walk there would show nothing, and Chrome cannot run it
      // on the compositor: it ticked the main thread every frame (measured: one such walk, 60 main frames a second).
      // Look inside instead.
      if (cs.display === 'inline' && el instanceof HTMLElement && !MEDIA.has(tag)) {
        for (const c of el.children) visit(c, vw);
        return;
      }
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
        const d = new Drift(el as HTMLElement, reach, queue);
        if (el instanceof HTMLElement) d.sig = ownSig(el);
        drifts.set(el, d);
        io.observe(el);
      }
      // A ground or a sheet of paper only breathes, so the pieces laid on it get walks of their own on top; not under
      // its own filter, though (see `visible`): those pieces move with it.
      if (reach.px <= 7 && !sheet && !MEDIA.has(tag) && cs.filter === 'none') for (const c of el.children) visit(c, vw);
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
      for (const r of records) {
        if (r.type === 'attributes') {
          const el = r.target as Element;
          const d = drifts.get(el);
          if (r.attributeName === 'style' && el instanceof HTMLElement) {
            noteLive(el);
            if (d) {
              const sig = ownSig(el);
              if (sig !== d.sig) {
                d.sig = sig;
                d.rebase();
              }
            }
          } else d?.rebase();
          continue;
        }
        for (const n of r.addedNodes) if (n instanceof Element && !drifts.has(n)) pending.add(n);
      }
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
    mo.observe(host, { childList: true, subtree: true, attributes: true, attributeFilter: ['class', 'style'] });

    return () => {
      window.clearTimeout(first);
      window.clearTimeout(again);
      window.clearTimeout(idle);
      window.clearTimeout(rest);
      window.clearTimeout(flushAt);
      window.removeEventListener('scroll', onScroll);
      for (const ev of EVENTS) host.removeEventListener(ev, onChange);
      mo.disconnect();
      io.disconnect();
      for (const d of drifts.values()) d.stop();
      drifts.clear();
      near.clear();
    };
  }, [root, tier, path]);
}

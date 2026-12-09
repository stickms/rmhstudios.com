/**
 * The glide: the site tier's one moving marker per tab strip (components/ui/tabs.tsx).
 *
 * At rest the active tab draws its own marker (the droplet in `.site-shell`, the 2px rule elsewhere), so the server
 * markup, a page with no script and a visitor on Still all show a complete, correct strip with nothing measured. Only
 * while the selection changes does the strip carry `data-tab-gliding`: the active tab's own marker steps aside and
 * the strip's single `[data-tab-indicator]` travels from the old tab to the new one, then hands back. The hand-back is
 * invisible because the indicator is drawn from the same tokens, the same box and the same rim as the tab's marker.
 *
 * Transform only. A droplet cannot simply be scaled (its round ends would squash), so the indicator is three slices:
 * two half-round caps that only translate, and a straight middle that translates and scales on x. The rim is a
 * vertical gradient, so scaling the middle on x leaves it untouched. Everything runs on the compositor through the Web
 * Animations API, which also makes the start point explicit (no reliance on a before-change style).
 *
 * Geometry is read only after layout: in a ResizeObserver callback or a requestAnimationFrame, never in a mount
 * effect (tabs.tsx, NAV-1).
 */
import { DURATION, EASE } from '@/lib/motion';
import { motionStill } from '@/lib/appearance/prefs';
import { lerp } from '@/lib/core/math';

/** A tab's box in the strip's scrolled content, plus the strip's scroll when it was read. */
export interface TabGeometry {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** What a route strip leaves behind when it unmounts with its page, so its successor can start where it ended. */
interface Remembered {
  /** The active tab's box relative to the strip's visible box, when it was read. */
  vis: TabGeometry;
  /** The strip's scrollLeft when `vis` was read, and its latest scrollLeft. */
  scrollAtRead: number;
  scroll: number;
  activeId: string;
  /** The indicator's origin relative to the strip's visible box when `vis` was read, to place a glide's geometry. */
  offset: { dx: number; dy: number };
  /** When the strip unmounted (performance.now()), or undefined while it is mounted. */
  leftAt?: number;
}

/**
 * Link mode: a route strip usually remounts with the page, so its last marker position is kept here by strip identity
 * (aria-label plus tab ids). Bounded by the number of distinct strips a visitor opens in one session.
 */
const remembered = new Map<string, Remembered>();

/**
 * How soon after the old strip left the new one may still glide from it. A route swap unmounts and mounts in one
 * commit; a visitor who comes back to the same strip minutes later should see it at rest, not sliding.
 */
const RECALL_WINDOW_MS = 1000;

export function stripKey(label: string | undefined, ids: readonly string[]): string {
  return `${label ?? ''}|${ids.join(',')}`;
}

export function rememberStrip(
  key: string,
  activeId: string,
  vis: TabGeometry,
  scroll: number,
  offset: { dx: number; dy: number } = { dx: 0, dy: 0 },
): void {
  remembered.set(key, {
    vis,
    scrollAtRead: scroll,
    scroll,
    activeId,
    offset,
  });
}

/**
 * The strip is leaving while its marker glides: remember where the indicator is (`geo`, in its own coordinates)
 * rather than the tab it left, so the successor carries on from there instead of starting the glide over.
 */
export function noteStripGlide(key: string, geo: TabGeometry): void {
  const entry = remembered.get(key);
  if (!entry || entry.leftAt !== undefined) return;
  entry.vis = {
    ...geo,
    // In the coordinates of the read, like `vis`: `recallStrip` moves it by the scroll since.
    x: geo.x + entry.offset.dx,
    y: geo.y + entry.offset.dy,
  };
}

/** The strip scrolled: its remembered marker moved with it. */
export function noteStripScroll(key: string, scroll: number): void {
  const entry = remembered.get(key);
  if (entry && entry.leftAt === undefined) entry.scroll = scroll;
}

export function noteStripLeft(key: string): void {
  const entry = remembered.get(key);
  if (entry) entry.leftAt = performance.now();
}

/**
 * Where the strip that just left had its marker, relative to the strip's visible box, if it left within the recall
 * window and marked another tab than `activeId`.
 */
export function recallStrip(key: string, activeId: string): TabGeometry | undefined {
  const entry = remembered.get(key);
  if (!entry || entry.activeId === activeId || entry.leftAt === undefined) return undefined;
  if (performance.now() - entry.leftAt > RECALL_WINDOW_MS) return undefined;
  return {
    ...entry.vis,
    x: entry.vis.x - (entry.scroll - entry.scrollAtRead),
  };
}

/** Test hook. */
export function forgetStrips(): void {
  remembered.clear();
}

/**
 * Whether a strip may glide at all: never under Still (design.md section 1, the still path), never without the Web
 * Animations API, and never where the strip's stylesheet hides the indicator (home's head draws its own droplet).
 */
export function canGlide(indicator: HTMLElement | null): indicator is HTMLElement {
  if (!indicator || typeof indicator.animate !== 'function') return false;
  if (motionStill(indicator.ownerDocument)) return false;
  return indicator.getClientRects().length > 0;
}

/**
 * The active tab's box in the indicator's own coordinates. The indicator's container never moves (only its slices
 * do), so subtracting its box from the tab's box works the same in LTR, in RTL (where scrollLeft runs 0 to -max), at
 * any scroll offset and inside wrappers: no offsetLeft and no direction maths.
 */
export function measureTab(indicator: HTMLElement, tab: HTMLElement): TabGeometry {
  shapeOf(indicator);
  const base = indicator.getBoundingClientRect();
  const box = tab.getBoundingClientRect();
  return {
    x: box.left - base.left,
    y: box.top - base.top,
    w: box.width,
    h: box.height,
  };
}

/** The offset from the strip's visible box to the indicator's origin, to convert between the two coordinate spaces. */
export function originOffset(indicator: HTMLElement, strip: HTMLElement): { dx: number; dy: number } {
  const base = indicator.getBoundingClientRect();
  const box = strip.getBoundingClientRect();
  return {
    dx: base.left - box.left,
    dy: base.top - box.top,
  };
}

/**
 * Which marker the strip draws: a rounded marker in three slices (its stylesheet shows the caps: the droplet in
 * `.site-shell`, the app tier's raised thumb) or the flat 2px rule. Read once from the computed style after layout,
 * then kept on the element so the commit-time hold never reads style.
 */
function shapeOf(indicator: HTMLElement): 'drop' | 'rule' {
  const known = indicator.dataset.tabIndicatorShape;
  if (known === 'drop' || known === 'rule') return known;
  const cap = indicator.firstElementChild;
  const view = indicator.ownerDocument.defaultView;
  const capStyle = cap && view ? view.getComputedStyle(cap) : null;
  const shape = capStyle && capStyle.display !== 'none' ? 'drop' : 'rule';
  indicator.dataset.tabIndicatorShape = shape;
  if (shape === 'drop' && capStyle) {
    // The cap's own corner: a pill's (the droplet: half the height) or the thumb's `--tab-radius`.
    const radius = parseFloat(capStyle.borderTopLeftRadius);
    if (Number.isFinite(radius)) indicator.dataset.tabCapRadius = String(radius);
  }
  if (shape === 'rule' && view) {
    // A strip's own line: how thick it is and how far it hangs below the tab's box (`<Tabs>` sits its 2px on the
    // strip's 1px rule; a game's inset underline hangs 0).
    const style = view.getComputedStyle(indicator);
    const thickness = parseFloat(style.getPropertyValue('--tab-glide-thickness'));
    const overhang = parseFloat(style.getPropertyValue('--tab-glide-overhang'));
    indicator.dataset.tabRule = `${Number.isFinite(thickness) ? thickness : 2},${Number.isFinite(overhang) ? overhang : 1}`;
  }
  return shape;
}

/** The rule's thickness and overhang, as `shapeOf` read them (2px hanging 1px, `<Tabs>`'s own, by default). */
function ruleOf(indicator: HTMLElement): RuleLine | null {
  if (shapeOf(indicator) !== 'rule') return null;
  const [thickness, overhang] = (indicator.dataset.tabRule ?? '2,1').split(',').map(Number);
  return {
    thickness,
    overhang,
  };
}

/** The cap radius: the marker's corner, at most half its height (a pill's round end), or 0 for the rule. */
function capRadius(indicator: HTMLElement, geo: TabGeometry): number {
  if (shapeOf(indicator) !== 'drop') return 0;
  const corner = Number(indicator.dataset.tabCapRadius ?? Infinity);
  return Math.max(0, Math.min(corner, geo.h / 2, geo.w / 2));
}

/** The middle slice's layout width; it is scaled from this, so a whole number keeps the scale factor readable. */
const MID_BASE = 100;

/** A flat line marker: its thickness and how far below the tab's box its bottom edge sits. */
export interface RuleLine {
  thickness: number;
  overhang: number;
}

export interface SliceTransforms {
  start: string;
  mid: string;
  end: string;
}

/** The three slices' transforms for one geometry. `r` is the cap radius (0 for a rule). */
export function sliceTransforms(geo: TabGeometry, r: number, rule: RuleLine | null): SliceTransforms {
  // The middle tucks 1px under each cap: two separately moving layers meeting edge to edge at fractional positions
  // antialias into a hairline seam that shows the track through.
  const tuck = r > 0 ? 1 : 0;
  const midW = Math.max(0, geo.w - 2 * r + 2 * tuck);
  // A rule lines the tab's bottom edge (`<Tabs>`: 2px sitting on the strip's 1px rule, as the tab's own ::after does).
  const y = rule ? geo.y + geo.h + rule.overhang - rule.thickness : geo.y;
  return {
    start: `translate(${geo.x}px, ${y}px)`,
    mid: `translate(${geo.x + r - tuck}px, ${y}px) scaleX(${midW / MID_BASE})`,
    end: `translate(${geo.x + geo.w - r}px, ${y}px)`,
  };
}

export function mixGeometry(a: TabGeometry, b: TabGeometry, t: number): TabGeometry {
  return {
    x: lerp(a.x, b.x, t),
    y: lerp(a.y, b.y, t),
    w: lerp(a.w, b.w, t),
    h: lerp(a.h, b.h, t),
  };
}

/** The glide's curve as CSS, from the `EASE.glide` token. */
const GLIDE_EASING = `cubic-bezier(${EASE.glide.join(', ')})`;
const GLIDE_MS = DURATION.glide * 1000;

/** The glide's curve at time fraction `t`: the cubic-bezier's y where its x is `t` (bisection, ample for pixels). */
export function glideEase(t: number): number {
  if (t <= 0) return 0;
  if (t >= 1) return 1;
  const [x1, y1, x2, y2] = EASE.glide;
  const at = (a: number, b: number, u: number) => 3 * a * u * (1 - u) ** 2 + 3 * b * u * u * (1 - u) + u ** 3;
  let lo = 0;
  let hi = 1;
  for (let i = 0; i < 24; i++) {
    const mid = (lo + hi) / 2;
    if (at(x1, x2, mid) < t) lo = mid;
    else hi = mid;
  }
  return at(y1, y2, (lo + hi) / 2);
}

interface Running {
  from: TabGeometry;
  to: TabGeometry;
  animations: Animation[];
  /** The marker stays with the indicator when the glide lands, until `releaseGlide` (the selection has not committed). */
  held: boolean;
  /** The animations have finished; the indicator rests on `to`. */
  done: boolean;
  /** When the glide set off, on the clock of `performance.now()` and the document timeline. */
  startedAt: number;
}
const running = new WeakMap<HTMLElement, Running>();

/**
 * Where the indicator is right now: mid-glide, the eased point between its ends (so a second click starts from where
 * the eye is, not from the tab it left); landed but still held, its destination; otherwise undefined.
 */
export function currentGeometry(indicator: HTMLElement): TabGeometry | undefined {
  const run = running.get(indicator);
  if (!run) return undefined;
  if (run.done) return run.to;
  // From the clock, not from the animation's own timing: the glide runs on the compositor, and while a long task holds
  // the main thread the animation's main-thread time stands still (it may not even have learned its start time yet),
  // so its computed progress lags what is on screen. Read that way, a retarget or a remount mid-glide stepped back.
  const t = (now() - run.startedAt) / GLIDE_MS;
  return mixGeometry(run.from, run.to, glideEase(t));
}

function now(): number {
  return typeof performance === 'undefined' ? Date.now() : performance.now();
}

/** Whether the indicator owns the marker: a glide is running, or has landed and is held. */
export function isGliding(indicator: HTMLElement): boolean {
  return running.has(indicator);
}

function slices(indicator: HTMLElement): [HTMLElement, HTMLElement, HTMLElement] | null {
  const [start, mid, end] = Array.from(indicator.children) as HTMLElement[];
  return start && mid && end ? [start, mid, end] : null;
}

/** Write the slices' static sizes and transforms for `geo`. Sizes never animate: only the transforms move. */
function place(
  parts: [HTMLElement, HTMLElement, HTMLElement],
  geo: TabGeometry,
  r: number,
  rule: RuleLine | null,
): SliceTransforms {
  const t = sliceTransforms(geo, r, rule);
  const [start, mid, end] = parts;
  for (const el of parts) el.style.height = `${rule ? rule.thickness : geo.h}px`;
  start.style.width = `${r}px`;
  end.style.width = `${r}px`;
  start.style.transform = t.start;
  mid.style.transform = t.mid;
  end.style.transform = t.end;
  return t;
}

export interface GlideOptions {
  /** Keep the marker on the indicator after it lands, until `releaseGlide`: the selection has not committed yet. */
  held?: boolean;
  /**
   * Start the animations at this time (`performance.now()`, the document timeline's clock) instead of at the next
   * frame. A retarget passes the time its `from` was read at, so the compositor (which kept the old glide moving while
   * the main thread worked) and the new glide agree on where the indicator is: no step back.
   */
  startTime?: number | null;
}

/**
 * Move the indicator from `from` to `to` and hand the marker back to the tab when it lands. `strip` carries
 * `data-tab-gliding` for the duration. Returns false when nothing glided (the tab's own marker simply switched).
 */
export function glide(
  strip: HTMLElement,
  indicator: HTMLElement,
  from: TabGeometry,
  to: TabGeometry,
  options: GlideOptions = {},
): boolean {
  const parts = slices(indicator);
  if (!parts) return false;
  stopGlide(strip, indicator);
  if (Math.abs(from.x - to.x) < 0.5 && Math.abs(from.y - to.y) < 0.5 && Math.abs(from.w - to.w) < 0.5) return false;

  const rule = ruleOf(indicator);
  const r = capRadius(indicator, to);
  const a = sliceTransforms(from, r, rule);
  // Rest on the destination, then animate in from the origin: if the animation is cut short, the indicator is home.
  const b = place(parts, to, r, rule);
  const [start, mid, end] = parts;
  const timing: KeyframeAnimationOptions = {
    duration: GLIDE_MS,
    easing: GLIDE_EASING,
    // A start time a moment ahead of the frame's (a retarget's, read from `performance.now()`) holds the origin, not
    // the resting destination, until it begins.
    fill: 'backwards',
  };
  const animations = [
    start.animate([{ transform: a.start }, { transform: b.start }], timing),
    mid.animate([{ transform: a.mid }, { transform: b.mid }], timing),
    end.animate([{ transform: a.end }, { transform: b.end }], timing),
  ];
  // One clock for the three slices, so a stalled main thread can never start them a frame apart (a seam).
  const startedAt = typeof options.startTime === 'number' ? options.startTime : now();
  if (typeof options.startTime === 'number') for (const anim of animations) anim.startTime = options.startTime;
  strip.dataset.tabGliding = '';
  const run: Running = {
    from,
    to,
    animations,
    held: Boolean(options.held),
    done: false,
    startedAt,
  };
  running.set(indicator, run);
  void animations[0].finished.then(
    () => {
      if (running.get(indicator) !== run) return;
      run.done = true;
      if (run.held) return;
      running.delete(indicator);
      delete strip.dataset.tabGliding;
    },
    // Cancelled by a newer glide or by stopGlide: that caller owns the attribute.
    () => undefined,
  );
  return true;
}

/**
 * Point a running (or landed, held) glide at `to` without stopping it: from where the indicator is at this frame's
 * time, on the same clock. A destination within half a pixel of the current one changes nothing. Returns false when
 * no glide owns the marker.
 */
export function retarget(strip: HTMLElement, indicator: HTMLElement, to: TabGeometry): boolean {
  const run = running.get(indicator);
  if (!run) return false;
  if (Math.abs(run.to.x - to.x) < 0.5 && Math.abs(run.to.y - to.y) < 0.5 && Math.abs(run.to.w - to.w) < 0.5) {
    return true;
  }
  // Where the eye is now, and the new glide starts now on the same clock: no step back on the compositor.
  const at = now();
  const from = currentGeometry(indicator) ?? run.to;
  const held = run.held;
  if (!glide(strip, indicator, from, to, { held, startTime: run.done ? null : at })) {
    // Already there. Held: rest on `to` and keep the marker; otherwise hand it back to the tab, which is at `to`.
    if (held) {
      holdAt(strip, indicator, to);
      running.set(indicator, {
        from: to,
        to,
        animations: [],
        held,
        done: true,
        startedAt: at,
      });
    } else stopGlide(strip, indicator);
  }
  return true;
}

/** Keep the marker on the indicator when the running glide lands: the selection is committing, not yet measured. */
export function holdGlide(indicator: HTMLElement): void {
  const run = running.get(indicator);
  if (run) run.held = true;
}

/** The selection has committed and been measured: the glide may hand the marker back when it lands (now, if it has). */
export function releaseGlide(strip: HTMLElement, indicator: HTMLElement): void {
  const run = running.get(indicator);
  if (!run) return;
  run.held = false;
  if (!run.done) return;
  running.delete(indicator);
  delete strip.dataset.tabGliding;
}

/**
 * Pin the indicator at `geo` and take the marker from the tab, writing only (no layout read): for the commit in which
 * the selection changed while nothing was gliding, so the frame before the glide is measured never shows the new tab
 * already marked. A running glide is never pinned: it keeps moving (`holdGlide`) and is retargeted once measured.
 */
export function holdAt(strip: HTMLElement, indicator: HTMLElement, geo: TabGeometry): void {
  const parts = slices(indicator);
  if (!parts) return;
  stopGlide(strip, indicator);
  const rule = ruleOf(indicator);
  place(parts, geo, capRadius(indicator, geo), rule);
  strip.dataset.tabGliding = '';
}

/** Stop a glide where it is and give the marker back to the tab at once. */
export function stopGlide(strip: HTMLElement, indicator: HTMLElement): void {
  const run = running.get(indicator);
  if (run) {
    running.delete(indicator);
    for (const anim of run.animations) anim.cancel();
  }
  delete strip.dataset.tabGliding;
}

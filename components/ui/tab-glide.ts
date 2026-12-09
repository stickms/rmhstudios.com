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

export function rememberStrip(key: string, activeId: string, vis: TabGeometry, scroll: number): void {
  remembered.set(key, {
    vis,
    scrollAtRead: scroll,
    scroll,
    activeId,
  });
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
 * Which marker the strip draws: the droplet (its stylesheet shows the round caps, `.site-shell`) or the flat 2px rule.
 * Read once from the computed style after layout, then kept on the element so the commit-time hold never reads style.
 */
function shapeOf(indicator: HTMLElement): 'drop' | 'rule' {
  const known = indicator.dataset.tabIndicatorShape;
  if (known === 'drop' || known === 'rule') return known;
  const cap = indicator.firstElementChild;
  const view = indicator.ownerDocument.defaultView;
  const shape = cap && view && view.getComputedStyle(cap).display !== 'none' ? 'drop' : 'rule';
  indicator.dataset.tabIndicatorShape = shape;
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

/** The droplet's cap radius (half its height), or 0 for the rule. */
function capRadius(indicator: HTMLElement, geo: TabGeometry): number {
  return shapeOf(indicator) === 'drop' ? Math.min(geo.h / 2, geo.w / 2) : 0;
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

interface Running {
  from: TabGeometry;
  to: TabGeometry;
  animations: Animation[];
}
const running = new WeakMap<HTMLElement, Running>();

/**
 * Where the indicator is right now: mid-glide, the eased point between its ends (so a second click starts from where
 * the eye is, not from the tab it left); otherwise undefined.
 */
export function currentGeometry(indicator: HTMLElement): TabGeometry | undefined {
  const run = running.get(indicator);
  if (!run) return undefined;
  const progress = run.animations[0]?.effect?.getComputedTiming().progress;
  if (typeof progress !== 'number') return run.to;
  return mixGeometry(run.from, run.to, progress);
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

/**
 * Move the indicator from `from` to `to` and hand the marker back to the tab when it lands. `strip` carries
 * `data-tab-gliding` for the duration. Returns false when nothing glided (the tab's own marker simply switched).
 */
export function glide(strip: HTMLElement, indicator: HTMLElement, from: TabGeometry, to: TabGeometry): boolean {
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
    duration: DURATION.glide * 1000,
    easing: GLIDE_EASING,
  };
  const animations = [
    start.animate([{ transform: a.start }, { transform: b.start }], timing),
    mid.animate([{ transform: a.mid }, { transform: b.mid }], timing),
    end.animate([{ transform: a.end }, { transform: b.end }], timing),
  ];
  strip.dataset.tabGliding = '';
  const run: Running = {
    from,
    to,
    animations,
  };
  running.set(indicator, run);
  void animations[0].finished.then(
    () => {
      if (running.get(indicator) !== run) return;
      running.delete(indicator);
      delete strip.dataset.tabGliding;
    },
    // Cancelled by a newer glide or by stopGlide: that caller owns the attribute.
    () => undefined,
  );
  return true;
}

/**
 * Pin the indicator at `geo` and take the marker from the tab, writing only (no layout read): for the commit in which
 * the selection changed, so the frame before the glide is measured never shows the new tab already marked.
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

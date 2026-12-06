/**
 * Draws the part of the page the takeover will cover into a square canvas (spec 8.2). The page is split into groups,
 * each a DOM subtree captured on its own: the base (the document in flow) and the layers the browser positions
 * against the window. Canvases are read directly rather than through the DOM image. The clone runs as a series of
 * short tasks and stops when the signal aborts.
 */
import { redrawCanvasNow } from '@/lib/render/canvas-redraw';
import {
  CAPTURE_MAX_LAYERS,
  CAPTURE_MAX_NODES,
  CAPTURE_MAX_SCALE,
  CAPTURE_MAX_SCAN,
  CAPTURE_MAX_SIDE,
  CAPTURE_MEDIA_TIMEOUT_MS,
  CAPTURE_YIELD_EVERY,
} from '../engine/constants';
import { handled } from '../engine/handled';
import { collectImageSources, createImageFetch } from './capture-images';
import {
  alphaOf,
  applyCover,
  coverHidesLayer,
  fontFamilyNames,
  hitPoint,
  isCover,
  keepsScale,
  keepsWhole,
  marginPins,
  paintOrder,
  stickyBudget,
  type FlowChild,
  type MarginPin,
} from './capture-plan';

export interface PageCapture {
  canvas: HTMLCanvasElement;
  /** Edge of `canvas` in device pixels. */
  side: number;
  scale: number;
  /** The square on the page in CSS pixels. */
  rect: { left: number; top: number; size: number };
}

interface Square {
  left: number;
  top: number;
  size: number;
}

interface Layer {
  el: Element;
  fixed: boolean;
  z: number;
  order: number;
  canvas: boolean;
  covers: boolean;
  plates: HTMLCanvasElement[];
}

interface Discovery {
  layers: Layer[];
  /** Absolute or fixed canvases that are not layers, in document order, with the layer that contains each. */
  plates: { canvas: HTMLCanvasElement; layer: Layer | null }[];
}

/** What the budget walk decided about one group's subtree. */
interface GroupWalk {
  omit: Set<Element>;
  pruned: Set<Element>;
  hide: Element[];
  /** Margins to pin on clones, by the element on the page (see marginPins). */
  pins: Map<Element, MarginPin>;
}

const MARK = 'data-mjify-cap';
const PIN = 'data-mjify-pin';
const pinValue = (v: number | undefined) => (v === undefined ? '' : String(Math.round(v * 1000) / 1000));

/** The `@font-face` text the first capture of this page load produced; later captures skip the font scan. */
let fontCss: string | null = null;

const intersects = (r: DOMRect, s: Square) =>
  r.right > s.left && r.left < s.left + s.size && r.bottom > s.top && r.top < s.top + s.size;

const hasArea = (r: DOMRect) => r.width > 0 && r.height > 0;

const outside = (r: DOMRect, s: Square) => hasArea(r) && !intersects(r, s);

const containsSquare = (r: DOMRect, s: Square) =>
  r.left <= s.left && r.top <= s.top && r.right >= s.left + s.size && r.bottom >= s.top + s.size;

function isVisible(el: Element): boolean {
  // The options are newer than the DOM typings.
  const check = (el as { checkVisibility?: (o: object) => boolean }).checkVisibility;
  return (
    check?.call(el, {
      checkOpacity: true,
      checkVisibilityCSS: true,
      opacityProperty: true,
      visibilityProperty: true,
    }) ?? true
  );
}

const zIndexOf = (style: CSSStyleDeclaration) => {
  const z = Number.parseInt(style.zIndex, 10);
  return Number.isFinite(z) ? z : 0;
};

const depthOf = (el: Element) => {
  let d = 0;
  for (let p = el.parentElement; p; p = p.parentElement) d++;
  return d;
};

/** Ancestors of `el` below `stop` (exclusive), as elements. */
function ancestorsBelow(el: Element, stop: Element, into: Set<Element>) {
  for (let p = el.parentElement; p && p !== stop; p = p.parentElement) into.add(p);
}

const outermostFirst = (els: Iterable<Element>) => [...els].sort((a, b) => depthOf(a) - depthOf(b));

/** Step 1. Null when the page has too many elements or layers to capture. */
function discover(square: Square): Discovery | null {
  const all = document.body.querySelectorAll('*');
  if (all.length > CAPTURE_MAX_SCAN) return null;

  const fixedCands: Layer[] = [];
  const stickyCands: Layer[] = [];
  const canvasCands: HTMLCanvasElement[] = [];
  all.forEach((el, order) => {
    const style = getComputedStyle(el);
    const pos = style.position;
    const isCanvas = el instanceof HTMLCanvasElement;
    if (pos !== 'fixed' && pos !== 'sticky' && !(isCanvas && pos === 'absolute')) return;
    const rect = el.getBoundingClientRect();
    if (!hasArea(rect) || !intersects(rect, square) || !isVisible(el)) return;
    if (isCanvas && pos !== 'sticky') canvasCands.push(el);
    if (pos === 'absolute') return;
    const layer: Layer = {
      el,
      fixed: pos === 'fixed',
      z: zIndexOf(style),
      order,
      canvas: isCanvas,
      covers: isCover({
        canvas: isCanvas,
        containsSquare: containsSquare(rect, square),
        opacity: Number.parseFloat(style.opacity),
        backgroundAlpha: alphaOf(style.backgroundColor),
      }),
      plates: [],
    };
    (layer.fixed ? fixedCands : stickyCands).push(layer);
  });

  const fixed: Layer[] = [];
  for (const c of fixedCands) if (!fixed.some((f) => f.el.contains(c.el))) fixed.push(c);
  if (fixed.length > CAPTURE_MAX_LAYERS) return null;

  const stickyAll: Layer[] = [];
  for (const c of stickyCands) {
    if (![...fixed, ...stickyAll].some((l) => l.el.contains(c.el))) stickyAll.push(c);
  }
  const layers = [...fixed, ...stickyBudget(fixed.length, stickyAll, CAPTURE_MAX_LAYERS)];

  const layerEls = new Set(layers.map((l) => l.el));
  const plates: Discovery['plates'] = [];
  for (const canvas of canvasCands) {
    if (layerEls.has(canvas)) continue;
    // Later in document order means deeper, for layers that contain one another.
    const owner = layers.filter((l) => l.el.contains(canvas)).sort((a, b) => b.order - a.order)[0] ?? null;
    owner?.plates.push(canvas);
    plates.push({ canvas, layer: owner });
  }
  return { layers, plates };
}

const FLOW_CONTAINERS = new Set(['block', 'flow-root', 'list-item', 'inline-block', 'table-cell']);
const BLOCK_LEVEL = new Set(['block', 'flex', 'grid', 'flow-root', 'list-item', 'table']);

const px = (v: string) => Number.parseFloat(v) || 0;

const untransformed = (s: CSSStyleDeclaration) =>
  (s.transform === 'none' || s.transform === 'matrix(1, 0, 0, 1, 0, 0)') &&
  (!s.translate || s.translate === 'none') &&
  (!s.rotate || s.rotate === 'none') &&
  (!s.scale || s.scale === 'none');

/** `keepsScale` for a computed style. */
const drawnAtLaidOutSize = (s: CSSStyleDeclaration) =>
  keepsScale({
    transform: s.transform,
    rotate: s.rotate ?? '',
    scale: s.scale ?? '',
    zoom: s.getPropertyValue('zoom'),
  });

/** Whether the block children of this element are laid out as plain block flow, top to bottom. */
const isFlowContainer = (el: Element, s: CSSStyleDeclaration) =>
  FLOW_CONTAINERS.has(s.display) &&
  s.writingMode === 'horizontal-tb' &&
  s.columnCount === 'auto' &&
  el.tagName !== 'FIELDSET' &&
  el.tagName !== 'DETAILS';

/** A line of text or an inline box, and a box that is not where the flow put it: the measured edge is lost at both. */
const LINE: FlowChild = { kind: 'inline', still: false, top: 0, bottom: 0, marginTop: 0, marginBottom: 0 };
const ADRIFT: FlowChild = { kind: 'block', still: false, top: 0, bottom: 0, marginTop: 0, marginBottom: 0 };

function flowChild(s: CSSStyleDeclaration, rect: DOMRect): FlowChild {
  const base = {
    still: false,
    top: rect.top,
    bottom: rect.bottom,
    marginTop: px(s.marginTop),
    marginBottom: px(s.marginBottom),
  };
  if (s.display === 'contents' || s.cssFloat !== 'none') return { ...base, kind: 'stop' };
  if (s.position === 'absolute' || s.position === 'fixed') return { ...base, kind: 'out' };
  if (!BLOCK_LEVEL.has(s.display)) return { ...base, kind: 'inline' };
  const inPlace = s.position === 'static' || (s.position === 'relative' && px(s.top) === 0 && px(s.bottom) === 0);
  return { ...base, kind: 'block', still: inPlace && untransformed(s) && s.clear === 'none' };
}

/** Whether the element generates a `::before` box that takes space in its flow. */
function hasFlowBefore(el: Element): boolean {
  const s = getComputedStyle(el, '::before');
  return (
    s.content !== 'none' &&
    s.content !== 'normal' &&
    s.display !== 'none' &&
    s.position !== 'absolute' &&
    s.position !== 'fixed'
  );
}

/**
 * Step 4: what to clone in one group, and whether the page is within budget. `count.n` is shared by every group.
 * `base` also leaves out fixed layers and hides sticky ones. Boxes that take part in baseline alignment are cloned
 * whole, since emptying them moves their neighbors. It also records the margins to pin on the clones.
 */
function walkGroup(
  root: Element,
  base: boolean,
  square: Square,
  disc: Discovery,
  count: { n: number },
): GroupWalk | null {
  const walk: GroupWalk = { omit: new Set(), pruned: new Set(), hide: [], pins: new Map() };
  const fixedEls = new Set(disc.layers.filter((l) => l.fixed).map((l) => l.el));
  const stickyEls = new Set(disc.layers.filter((l) => !l.fixed).map((l) => l.el));
  const plateEls = new Set(disc.plates.map((p) => p.canvas));
  if (++count.n > CAPTURE_MAX_NODES) return null;

  // `whole`: inside a box that takes part in baseline alignment, where nothing may be emptied.
  // `warped`: inside a box that scales, rotates or zooms its content, where a gap on screen is not a gap in CSS pixels.
  const visit = (parent: Element, parentStyle: CSSStyleDeclaration, whole: boolean, warped: boolean): boolean => {
    const flow: FlowChild[] | null = !warped && isFlowContainer(parent, parentStyle) ? [] : null;
    const flowEls: (Element | null)[] = [];
    const note = (child: FlowChild, el: Element | null) => {
      if (!flow) return;
      flow.push(child);
      flowEls.push(el);
    };
    // A generated box before the first child is a line the walk cannot see.
    if (flow && hasFlowBefore(parent)) note(LINE, null);
    for (const node of parent.childNodes) {
      if (node.nodeType === 3) {
        if (flow && /\S/.test((node as Text).data)) note(LINE, null);
        continue;
      }
      if (node.nodeType !== 1) continue;
      const el = node as Element;
      const style = getComputedStyle(el);
      if (style.display === 'none') {
        walk.omit.add(el);
        continue;
      }
      if (base && fixedEls.has(el)) {
        walk.omit.add(el);
        continue;
      }
      if (plateEls.has(el as HTMLCanvasElement)) {
        walk.omit.add(el);
        continue;
      }
      if (base && stickyEls.has(el)) {
        if (++count.n > CAPTURE_MAX_NODES) return false;
        walk.pruned.add(el);
        walk.hide.push(el);
        // A stuck box is not where the flow put it.
        note(ADRIFT, null);
        continue;
      }
      const rect = el.getBoundingClientRect();
      note(flowChild(style, rect), el);
      const keep =
        whole ||
        keepsWhole(
          {
            tag: el.tagName,
            display: style.display,
            alignSelf: style.alignSelf,
            hasChildren: el.childNodes.length > 0,
          },
          { display: parentStyle.display, alignItems: parentStyle.alignItems },
        );
      if (!keep && outside(rect, square)) {
        if (++count.n > CAPTURE_MAX_NODES) return false;
        walk.pruned.add(el);
        continue;
      }
      if (el.tagName === 'IFRAME' && intersects(rect, square) && isVisible(el)) return false;
      if (++count.n > CAPTURE_MAX_NODES) return false;
      if (!visit(el, style, keep, warped || !drawnAtLaidOutSize(style))) return false;
    }
    if (flow && flow.length) {
      const box = parent.getBoundingClientRect();
      const contentTop = box.top + px(parentStyle.borderTopWidth) + px(parentStyle.paddingTop) - parent.scrollTop;
      for (const p of marginPins(contentTop, flow)) {
        const el = flowEls[p.index];
        if (el) walk.pins.set(el, p);
      }
    }
    return true;
  };
  let warped = false;
  for (let a: Element | null = root; a && !warped; a = a.parentElement)
    warped = !drawnAtLaidOutSize(getComputedStyle(a));
  return visit(root, getComputedStyle(root), false, warped) ? walk : null;
}

function yieldToEventLoop(): Promise<void> {
  return new Promise((resolve) => {
    const channel = new MessageChannel();
    channel.port1.onmessage = () => {
      channel.port1.close();
      resolve();
    };
    channel.port2.postMessage(0);
  });
}

/**
 * The library measures default styles in a hidden `srcdoc` iframe it creates mid-clone. That frame has no body until
 * its navigation commits, which happens at our first yield, so the clone would resume into a document that cannot
 * be written to. Wait for its load before going on.
 */
async function waitForStyleSandbox(frame: HTMLIFrameElement | undefined | null): Promise<void> {
  if (!frame) return;
  const win = frame.contentWindow;
  if (win && win.location.href === 'about:srcdoc' && win.document.readyState === 'complete') return;
  await new Promise<void>((resolve) => {
    const done = () => {
      clearTimeout(timer);
      frame.removeEventListener('load', done);
      resolve();
    };
    const timer = setTimeout(done, 250);
    frame.addEventListener('load', done);
  });
}

function pageBackground(): string {
  for (const el of [document.documentElement, document.body]) {
    const c = getComputedStyle(el).backgroundColor;
    if (c && alphaOf(c) > 0) return c;
  }
  return '#fff';
}

/** Captures the largest centered square of the layout viewport. Resolves null on any refusal, taint or abort. */
export async function capturePageSquare(signal: AbortSignal): Promise<PageCapture | null> {
  if (signal.aborted) return null;
  let onAbort: (() => void) | null = null;
  const marked: Element[] = [];
  const unmark = () => {
    for (const el of marked) {
      el.removeAttribute(MARK);
      el.removeAttribute(PIN);
    }
    marked.length = 0;
  };
  try {
    const aborted = new Promise<never>((_, reject) => {
      onAbort = () => reject(new Error('aborted'));
      signal.addEventListener('abort', onAbort, { once: true });
    });
    // The loser of a race must not surface as an unhandled rejection.
    handled(aborted);
    const guard = <T>(p: Promise<T>): Promise<T> => {
      handled(p);
      return Promise.race([p, aborted]);
    };

    const root = document.documentElement;
    const cw = root.clientWidth;
    const ch = root.clientHeight;
    const size = Math.min(cw, ch);
    if (size <= 0) return null;
    const square: Square = { left: Math.floor((cw - size) / 2), top: Math.floor((ch - size) / 2), size };

    const disc = discover(square);
    if (!disc) return null;
    const order = paintOrder(disc.layers);
    const covered = applyCover(order.below, order.above);
    const baseKept = covered.base;
    // Layers of different stacking contexts are not ordered by z-index: the browser's hit test settles them.
    const sorted = [...covered.below, ...covered.above];
    const cover = sorted.find((l) => l.covers);
    const hidden = new Set<Layer>();
    if (cover) {
      for (const l of sorted.slice(sorted.indexOf(cover) + 1)) {
        const point = hitPoint(l.el.getBoundingClientRect(), square);
        if (!point) continue;
        const hits = document.elementsFromPoint(point.x, point.y);
        if (
          coverHidesLayer(
            hits,
            (el) => cover.el.contains(el),
            (el) => l.el.contains(el),
          )
        ) {
          hidden.add(l);
        }
      }
    }
    const below = covered.below.filter((l) => !hidden.has(l));
    const above = covered.above.filter((l) => !hidden.has(l));
    const keptLayers = [...below, ...above];

    // Step 4 over every group that is cloned; the budget is shared.
    const count = { n: 0 };
    const walks = new Map<Element, GroupWalk>();
    if (baseKept) {
      const w = walkGroup(document.body, true, square, disc, count);
      if (!w) return null;
      walks.set(document.body, w);
    }
    for (const l of keptLayers) {
      if (l.canvas) continue;
      const w = walkGroup(l.el, false, square, disc, count);
      if (!w) return null;
      walks.set(l.el, w);
    }

    // Step 5: what sits behind a plate or a negative layer must not be painted over it.
    const basePlates = disc.plates.filter((p) => !p.layer).map((p) => p.canvas);
    const baseUnder = new Set<Element>([document.body]);
    if (baseKept) {
      for (const el of [...below.map((l) => l.el), ...basePlates]) ancestorsBelow(el, document.body, baseUnder);
    }
    const layerUnder = new Map<Layer, Set<Element>>();
    for (const l of keptLayers) {
      if (l.canvas || !l.plates.length) continue;
      const set = new Set<Element>([l.el]);
      for (const p of l.plates) ancestorsBelow(p, l.el, set);
      layerUnder.set(l, set);
    }

    const scale = Math.min(window.devicePixelRatio || 1, CAPTURE_MAX_SCALE, CAPTURE_MAX_SIDE / size);
    const side = Math.round(size * scale);
    // Started here so the proxy requests run while the library loads and the page is cloned.
    const fetchImage = createImageFetch(collectImageSources(square), scale);

    const { createContext, destroyContext, domToCanvas } = await guard(import('modern-screenshot'));
    if (signal.aborted) return null;

    let nodes = 0;
    // The clone in progress; its hidden iframe is the one `waitForStyleSandbox` waits for.
    let cloning: Awaited<ReturnType<typeof createContext>> | null = null;
    // The font-family value last added to the clone in progress; most boxes repeat their parent's.
    let lastFamily = '';
    // Step 6 reads the marks and the margin pins off each clone; step 8 drops the <picture> sources.
    const onCloneEachNode = async (node: Node) => {
      if (signal.aborted) throw new Error('aborted');
      if (node.nodeType !== 1) return;
      const el = node as Element;
      // The library inlines the <img> the browser chose, but a <source> still outranks it and points at a URL the
      // rendered SVG cannot load, so every <picture> would come out blank.
      if (el instanceof HTMLPictureElement) for (const s of el.querySelectorAll(':scope > source')) s.remove();
      const mark = el.getAttribute(MARK);
      if (mark) {
        el.removeAttribute(MARK);
        const style = (el as HTMLElement).style;
        if (mark === 'hide') style.setProperty('opacity', '0', 'important');
        else style.setProperty('background', 'transparent', 'important');
      }
      // The library embeds a web font only where text uses it, but a font with no text in the square still sets the
      // height of the lines its boxes lay out (an icon button on a line of its own), so each kept box names its fonts.
      const family = el.childNodes.length > 0 ? (el as HTMLElement).style?.fontFamily : '';
      if (family && family !== lastFamily && cloning) {
        lastFamily = family;
        for (const name of fontFamilyNames(family)) {
          if (!cloning.fontFamilies.has(name)) cloning.fontFamilies.set(name, new Set());
        }
      }
      const pin = el.getAttribute(PIN);
      if (pin !== null) {
        el.removeAttribute(PIN);
        const [top, bottom] = pin.split(',');
        const style = (el as HTMLElement).style;
        if (top) style.setProperty('margin-top', `${top}px`);
        if (bottom) style.setProperty('margin-bottom', `${bottom}px`);
      }
      if (++nodes % CAPTURE_YIELD_EVERY !== 0) return;
      await yieldToEventLoop();
      await waitForStyleSandbox(cloning?.sandbox);
    };

    const faces = new Set<string>();
    // The empty string means the page has no web fonts: false skips the library's stylesheet scan.
    const fontOption = () => (fontCss === null ? undefined : fontCss ? { cssText: fontCss } : false);

    const domImage = async (group: Element, extraStyle: Partial<CSSStyleDeclaration>, isBase: boolean) => {
      const w = walks.get(group)!;
      const underOthers = isBase ? baseUnder : (layerUnder.get(layers.get(group)!) ?? new Set<Element>());
      const context = await guard(
        createContext(group, {
          scale,
          timeout: CAPTURE_MEDIA_TIMEOUT_MS,
          fetchFn: fetchImage,
          onCloneEachNode,
          font: fontOption(),
          filter: (node) => {
            if (node.nodeType === 1) {
              const el = node as Element;
              if (w.omit.has(el)) return false;
              // The library reads an in-flow canvas synchronously after this returns.
              if (el instanceof HTMLCanvasElement) redrawCanvasNow(el);
            }
            const parent = node.parentNode;
            return !(parent && w.pruned.has(parent as Element));
          },
          style: underOthers.has(group) ? { ...extraStyle, background: 'transparent' } : extraStyle,
          ...(isBase ? { width: cw, height: ch, features: { restoreScrollPosition: true } } : {}),
          onCreateForeignObjectSvg: (svg) => {
            if (fontCss !== null) return;
            const text = svg.querySelector('style')?.textContent ?? '';
            for (const f of text.match(/@font-face\s*\{[^}]*\}/g) ?? []) faces.add(f);
          },
        }),
      );
      cloning = context;
      lastFamily = '';
      try {
        for (const el of underOthers) {
          if (el === group) continue;
          el.setAttribute(MARK, 'under');
          marked.push(el);
        }
        for (const el of w.hide) {
          el.setAttribute(MARK, 'hide');
          marked.push(el);
        }
        for (const [el, p] of w.pins) {
          el.setAttribute(PIN, `${pinValue(p.marginTop)},${pinValue(p.marginBottom)}`);
          marked.push(el);
        }
        return await guard(domToCanvas(context));
      } finally {
        unmark();
        // The library destroys a context only when a clone completes, so an aborted clone would leave its iframe in the page.
        destroyContext(context);
        if (cloning === context) cloning = null;
      }
    };
    const layers = new Map<Element, Layer>(keptLayers.map((l) => [l.el, l]));

    // The base goes first so its text decides the fonts kept for later captures.
    const images = new Map<Element, HTMLCanvasElement>();
    if (baseKept) {
      images.set(
        document.body,
        await domImage(
          document.body,
          {
            transform: `translate(${-window.scrollX}px, ${-window.scrollY}px)`,
            transformOrigin: '0 0',
            overflow: 'visible',
            // The library strips the root's margin, which would shift everything by the browser's default.
            margin: getComputedStyle(document.body).margin,
          },
          true,
        ),
      );
    }
    for (const l of keptLayers) {
      if (l.canvas) continue;
      images.set(l.el, await domImage(l.el, { transform: 'none', translate: 'none', margin: '0' }, false));
    }
    if (signal.aborted) return null;
    if (fontCss === null) fontCss = [...faces].join('\n');

    // Step 12: compose.
    const out = document.createElement('canvas');
    out.width = side;
    out.height = side;
    const ctx = out.getContext('2d');
    if (!ctx) return null;
    ctx.fillStyle = pageBackground();
    ctx.fillRect(0, 0, side, side);

    const underRects = (els: Iterable<Element>) => {
      for (const el of outermostFirst(els)) {
        const color = getComputedStyle(el).backgroundColor;
        if (alphaOf(color) <= 0) continue;
        const r = el.getBoundingClientRect();
        ctx.fillStyle = color;
        ctx.fillRect((r.left - square.left) * scale, (r.top - square.top) * scale, r.width * scale, r.height * scale);
      }
    };
    const drawCanvas = (canvas: HTMLCanvasElement) => {
      redrawCanvasNow(canvas);
      const r = canvas.getBoundingClientRect();
      const opacity = Number.parseFloat(getComputedStyle(canvas).opacity);
      ctx.globalAlpha = Number.isFinite(opacity) ? opacity : 1;
      ctx.drawImage(
        canvas,
        (r.left - square.left) * scale,
        (r.top - square.top) * scale,
        r.width * scale,
        r.height * scale,
      );
      ctx.globalAlpha = 1;
    };
    const drawLayer = (l: Layer) => {
      if (l.canvas) {
        drawCanvas(l.el as HTMLCanvasElement);
        return;
      }
      const under = layerUnder.get(l);
      if (under) underRects(under);
      for (const p of l.plates) drawCanvas(p);
      const r = l.el.getBoundingClientRect();
      ctx.drawImage(
        images.get(l.el)!,
        (r.left - square.left) * scale,
        (r.top - square.top) * scale,
        r.width * scale,
        r.height * scale,
      );
    };

    if (baseKept) underRects(baseUnder);
    for (const l of below) drawLayer(l);
    if (baseKept) {
      for (const p of basePlates) drawCanvas(p);
      ctx.drawImage(images.get(document.body)!, square.left * scale, square.top * scale, side, side, 0, 0, side, side);
    }
    for (const l of above) drawLayer(l);
    if (signal.aborted) return null;

    // A tainted canvas throws here, and the takeover could not read it back.
    ctx.getImageData(0, 0, 1, 1);
    return { canvas: out, side, scale, rect: { left: square.left, top: square.top, size } };
  } catch {
    return null;
  } finally {
    unmark();
    if (onAbort) signal.removeEventListener('abort', onAbort);
  }
}

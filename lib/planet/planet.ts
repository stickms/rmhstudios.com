/**
 * THE GLOBE: how the site is navigated (docs/design/navigation.md). A ball of clear glass in the page's own colours with the
 * page's own space in it, and every place's name on its curve.
 *
 *  - On a desktop it stands at the window's start edge, always. The place on screen is large and the others grow smaller
 *    round the curve. Under the pointer the names come nearer, and the globe shows the space of the place pointed at. Press,
 *    and that space pours out over the page (./space/space.ts).
 *  - On a phone it is small and floats over the bottom edge. A press, or a pull upward, and it grows to fill the window with
 *    every name on it. The finger that pulled it up can go on along the names and let go on one: one stroke.
 *
 * It works on the server's plain links (`.site-sidebar`, `.globe-nav`), which stand on the curve without it, and owns the
 * attributes it writes: `data-open`, `data-live` and `data-swipe` on `.globe-nav`, `inert` and `aria-expanded` on its parts,
 * `data-hand` on the shell's frame, `data-globe`, `-out` and `-wide` on the root, `data-named` on a name, and `--y` and `--s`
 * on a row.
 *
 * COST: this file runs when something is pointed at or pressed, never by the frame: the names move by transitions on the
 * compositor and the globe is drawn by a worker, which stops when it is at rest.
 */
import { motionStill } from '@/lib/core/motion-still';
import { VelocityTracker, classifyDockGesture, pullOpens, swipeStep, type DockGestureKind } from './gesture';
import { HALF, lay, wide as wideOf, type Item } from './globe/lay';
import { globeKeyAction } from './keys';
import { canDraw, inksOf, listen, tell } from './space/engine';
import { springEasing } from './spring';
import { setOf, viewOf, type Set as Look } from './space/sets';
import type { Ball } from './globe/glass';
import type { Pane, Point } from './space/worker';

/** The worker's springs for a swell of the skin and for the ball itself (./space/worker.ts). */
const NAMES = springEasing(240, 24, 0.62);
const GROWS = springEasing(210, 25, 0.6);

interface Row {
  id: string;
  el: HTMLElement;
  link: HTMLElement | null;
}
interface List {
  rows: Row[];
  items: Item[];
  middle: boolean;
}
/** What goes from one page to the next that takes its place in the same document. */
export interface Hand {
  /** Where every name was when the page was left. */
  names: Map<string, [string, string]>;
  hand: number | null;
  pointer: Point | null;
}

const panes: Partial<Record<Pane, HTMLCanvasElement>> = {};
let heard = false;

/** Moves an element without its picture going out for a frame, where the browser can. */
function put(parent: Element, el: Element): void {
  const at = parent as Element & { moveBefore?: (node: Node, child: Node | null) => void };
  if (at.moveBefore && el.isConnected) at.moveBefore(el, null);
  else at.append(el);
}

/** Puts the next page's names where the last page's were seen, before it is drawn. The globe's own script comes later. */
export function carry({ names }: Hand): void {
  for (const el of document.querySelectorAll<HTMLElement>('.site-sidebar__list > li')) {
    const at = names.get(el.dataset.place ?? '');
    if (!at) continue;
    // Not on a transition from where the server put them.
    el.style.transition = 'none';
    ['--y', '--s'].forEach((name, i) => el.style.setProperty(name, at[i]!));
  }
  const first = document.querySelector<HTMLElement>('.site-sidebar__list > li');
  if (first) void getComputedStyle(first).transform;
  for (const el of document.querySelectorAll<HTMLElement>('.site-sidebar__list > li'))
    el.style.removeProperty('transition');
}

export function mountPlanet(root: HTMLElement, from?: Hand): (over?: boolean) => Hand | undefined {
  const stop = new AbortController();
  const on = <T extends Event>(target: EventTarget, type: string, run: (event: T) => void, options = {}) =>
    target.addEventListener(type, run as EventListener, { signal: stop.signal, ...options });
  const part = <T extends HTMLElement = HTMLElement>(name: string) => root.querySelector<T>(`.globe-nav__${name}`);
  const html = document.documentElement;
  const frame = root.closest<HTMLElement>('.site-shell__frame');
  const aside = frame?.querySelector<HTMLElement>('.site-sidebar') ?? null;
  const [dock, button, still0, sky, pins] = [
    part('dock'),
    part<HTMLButtonElement>('globe'),
    part('planet'),
    part('sky'),
    part('pins'),
  ];
  if (!frame || !dock || !button || !still0 || !sky || !pins) return () => undefined;

  const desk = matchMedia('(min-width: 1024px)');
  const still = () => motionStill();
  let open = false;
  let flip = false;
  let rest: Ball = { x: 0, y: 0, r: 0 };
  let big: Ball = { x: 0, y: 0, r: 0 };
  let list: List = { rows: [], items: [], middle: false };
  /** Where the hand is on the globe, from its middle in its radius. */
  let hand: number | null = from?.hand ?? null;
  let pointer: Point | null = from?.pointer ?? null;
  let named: Row | undefined;
  /** The place pressed, until its page is here. */
  let headed: string | undefined;
  let shown = '';

  html.style.setProperty('--spring-names', NAMES);
  html.style.setProperty('--spring-globe', GROWS);
  root.setAttribute('data-live', '');

  // ── The names ─────────────────────────────────────────────────────────────────────────────────────────────────

  function collect(): void {
    const rows: Row[] = [];
    const items: Item[] = [];
    const middle = !desk.matches;
    const all = middle
      ? pins!.querySelectorAll<HTMLElement>('.globe-nav__pin')
      : (aside?.querySelectorAll<HTMLElement>('.site-sidebar__list > li') ?? []);
    for (const el of all) {
      const link = middle ? el : el.querySelector<HTMLElement>('.site-sidebar__link');
      const word = el.querySelector(middle ? '.globe-nav__pin-name' : '.site-sidebar__label')?.textContent ?? '';
      rows.push({ id: el.dataset.place ?? '', el, link });
      items.push(link ? { room: 1, wide: wideOf(word) } : { room: el.firstElementChild ? 0.8 : 0.35 });
    }
    list = { rows, items, middle };
  }

  const isHere = (row: Row) => row.link?.getAttribute('aria-current') === 'page';
  function here(): Row | undefined {
    return list.rows.find((row) => (headed ? row.id === headed : isHere(row)));
  }

  function place(): void {
    const at = here();
    const places = list.rows.filter((row) => row.link);
    const stands = lay(list.items, {
      here: at ? places.indexOf(at) : null,
      hand: still() ? null : hand,
      middle: list.middle,
    });
    named = undefined;
    stands.forEach(({ y, high, size }, i) => {
      const { el, link } = list.rows[i]!;
      const [top, scale] = [y.toFixed(4), size.toFixed(4)];
      if (el.style.getPropertyValue('--y') !== top) el.style.setProperty('--y', top);
      if (el.style.getPropertyValue('--s') !== scale) el.style.setProperty('--s', scale);
      if (link && hand !== null && Math.abs(hand - y) <= high / 2) named = list.rows[i];
    });
    for (const row of list.rows) row.el.toggleAttribute('data-named', row === named);
    const stand = at && stands[list.rows.indexOf(at)];
    const angle = (y: number) => {
      const a = Math.asin(Math.max(-0.98, Math.min(0.98, y)));
      return flip ? Math.PI - a : a;
    };
    if (canDraw())
      tell({
        to: 'swell',
        here: stand && !list.middle ? angle(stand.y) : null,
        hand: hand === null || list.middle || still() ? null : angle(hand),
      });
    // The space of the place pointed at, or of this page.
    const seen = named && named !== at ? named : headed ? at : undefined;
    show(seen?.link instanceof HTMLAnchorElement ? setOf(new URL(seen.link.href).pathname) : undefined);
  }

  function show(set: Look | undefined, snap = false): void {
    if (!canDraw()) return;
    const own = (html.dataset.set ?? 'home') as Look;
    const inks = inksOf(set);
    const key = `${set ?? own}${JSON.stringify(inks)}`;
    if (key === shown && !snap) return;
    shown = key;
    const ball = open ? big : rest;
    tell({
      to: 'world',
      view: viewOf(set ?? own) ?? null,
      inks,
      from: pointer ?? [ball.x, ball.y],
      snap,
    });
  }

  // ── The globe ─────────────────────────────────────────────────────────────────────────────────────────────────

  const round = (el: Element): Ball => {
    const box = el.getBoundingClientRect();
    return { x: box.left + box.width / 2, y: box.top + box.height / 2, r: box.width / 2 };
  };
  /** Where the names stand once they are out: a fixed box, whatever it is moved by on the way. */
  const out = (el: HTMLElement): Ball => ({
    x: el.offsetLeft + el.offsetWidth / 2,
    y: el.offsetTop + el.offsetHeight / 2,
    r: el.offsetWidth / 2,
  });

  function pane(name: Pane): void {
    if (!canDraw() || (name === 'wide' && !open)) return;
    const old = panes[name];
    const canvas = old ?? document.createElement('canvas');
    if (!old) {
      canvas.className = `globe-nav__water globe-nav__water--${name}`;
      canvas.setAttribute('aria-hidden', 'true');
      panes[name] = canvas;
    }
    if (canvas.parentElement !== sky) put(sky!, canvas);
    const { left, top, width, height } = canvas.getBoundingClientRect();
    const box = { left, top, width, height, dpr: devicePixelRatio };
    const off = old ? undefined : canvas.transferControlToOffscreen();
    tell({ to: 'pane', name, canvas: off, box, flip, still: still() }, off ? [off] : []);
  }

  /** Reads the page once: where the stylesheet has put the globe, small and large. */
  function measure(snap = true): void {
    flip = html.dir === 'rtl';
    rest = round(still0!);
    big = out(pins!);
    if (canDraw()) {
      pane('rest');
      pane('wide');
      tell({ to: 'ball', ball: open ? big : rest, on: open ? 'wide' : 'rest', snap });
    }
  }

  function setOpen(value: boolean): void {
    if (value === open || (value && desk.matches)) return;
    open = value;
    // Where it goes from, while the page is as it was.
    if (value) big = out(pins!);
    root.toggleAttribute('data-open', value);
    html.toggleAttribute('data-globe-out', value);
    // The window's canvas stays until the globe is home again.
    if (value) html.toggleAttribute('data-globe-wide', canDraw());
    button!.setAttribute('aria-expanded', String(value));
    button!.setAttribute('aria-label', value ? (button!.dataset.close ?? shut) : shut);
    pins!.inert = !value;
    const bar = part('bar');
    if (bar) bar.inert = !value;
    if (!value) hand = null;
    if (canDraw()) {
      pane('wide');
      tell({ to: 'ball', ball: value ? big : rest, on: value ? 'wide' : 'rest' });
      tell({ to: 'wave', at: value ? -Math.PI / 2 : Math.PI / 2 });
    }
    place();
    if (value) here()?.link?.focus({ preventScroll: true });
    else if (root.contains(document.activeElement)) button!.focus({ preventScroll: true });
  }
  const shut = button.getAttribute('aria-label') ?? '';

  // ── Hands ─────────────────────────────────────────────────────────────────────────────────────────────────────

  let press: { id: number; x: number; y: number; kind: DockGestureKind; pulled: boolean } | null = null;
  const track = new VelocityTracker();
  let dragging = false;

  /** Takes the hand to a point of the window, or away from the globe. */
  function point(x: number, y: number, always = false): void {
    const ball = open ? big : rest;
    const [dx, dy] = [(x - ball.x) / ball.r, (y - ball.y) / ball.r];
    const near = always ? Math.abs(dy) < HALF + 0.12 : Math.hypot(dx, dy) < 1.04 && Math.abs(dy) < HALF + 0.1;
    const was = hand;
    pointer = [x, y];
    hand = near ? dy : null;
    if (hand === was) return;
    if (was !== null && hand !== null && canDraw()) tell({ to: 'roll', by: (hand - was) * -2.2 });
    // It comes up and goes down on the spring, and follows a hand at once.
    frame!.toggleAttribute('data-hand', was !== null && hand !== null);
    place();
  }

  let next: PointerEvent | null = null;
  on<PointerEvent>(
    window,
    'pointermove',
    (event) => {
      if (press && event.pointerId === press.id) return dragged(event);
      if (event.pointerType === 'touch' || (!open && !desk.matches)) return;
      if (hand === null && Math.abs(event.clientX - rest.x) > rest.r * 1.1 && !open) return;
      // Once a frame is as often as it is seen.
      if (!next)
        requestAnimationFrame(() => (next && !stop.signal.aborted && point(next.clientX, next.clientY), (next = null)));
      next = event;
    },
    { passive: true },
  );
  on(html, 'pointerleave', () => point(-1e4, -1e4));

  // A finger has no way to point first: the names come up to it as it lands, and the one under it is as large as a finger.
  if (aside) {
    on<PointerEvent>(aside, 'pointerdown', (event) => {
      if (event.pointerType === 'touch') point(event.clientX, event.clientY);
    });
    on<PointerEvent>(window, 'pointercancel', () => press || point(-1e4, -1e4));
    on<PointerEvent>(window, 'pointerup', (event) => {
      if (event.pointerType === 'touch' && !press && hand !== null)
        setTimeout(() => headed || stop.signal.aborted || point(-1e4, -1e4), 300);
    });
  }

  on<PointerEvent>(root, 'pointerdown', (event) => {
    if (event.button !== 0 || desk.matches) return;
    const target = event.target as Element;
    if (open ? !pins.contains(target) : !dock.contains(target)) return;
    press = { id: event.pointerId, x: event.clientX, y: event.clientY, kind: 'pending', pulled: false };
    track.reset(event.clientX, event.clientY, event.timeStamp);
    if (open) point(event.clientX, event.clientY, true);
  });
  const peek = (way: string) => root.querySelector<HTMLElement>(`.globe-nav__peek > [data-side="${way}"]`);
  function dragged(event: PointerEvent): void {
    const [dx, dy] = [event.clientX - press!.x, event.clientY - press!.y];
    track.add(event.clientX, event.clientY, event.timeStamp);
    if (press!.kind === 'pending') press!.kind = open ? 'pull' : classifyDockGesture(dx, dy);
    if (press!.kind === 'pull') {
      if (!open && dy < -28) {
        press!.pulled = true;
        setOpen(true);
      }
      if (open) point(event.clientX, event.clientY, true);
    } else if (press!.kind === 'swipe') {
      const way = dx < 0 === !flip ? 'next' : 'prev';
      if (Math.abs(dx) > 16 && peek(way)) root.dataset.swipe = way;
      else delete root.dataset.swipe;
    }
  }
  const release = (event: PointerEvent) => {
    if (!press || event.pointerId !== press.id) return;
    const { kind, x, y } = press;
    press = null;
    // The click that follows a drag is not a press.
    dragging = kind !== 'pending';
    if (dragging) setTimeout(() => (dragging = false), 0);
    delete root.dataset.swipe;
    if (event.type !== 'pointerup') return point(-1e4, -1e4);
    const { vx, vy } = track.velocity(event.timeStamp);
    if (kind === 'swipe') {
      const step = swipeStep(event.clientX - x, vx, flip);
      if (step) peek(step > 0 ? 'next' : 'prev')?.click();
    } else if (kind === 'pull' && !open) {
      if (pullOpens(event.clientY - y, vy, 120)) setOpen(true);
    } else if (kind === 'pull' && named) named.link?.click();
    else if (kind === 'pull') point(-1e4, -1e4);
  };
  on(window, 'pointerup', release);
  on(window, 'pointercancel', release);
  on<DragEvent>(root, 'dragstart', (event) => event.preventDefault());

  on<MouseEvent>(
    window,
    'click',
    (event) => {
      if (!(event.target instanceof Element)) return;
      if (dragging && event.isTrusted && root.contains(event.target)) {
        event.preventDefault();
        event.stopPropagation();
      } else if (button.contains(event.target)) setOpen(!open);
      else if (event.target.closest('.globe-nav__veil')) setOpen(false);
    },
    { capture: true },
  );
  on<MouseEvent>(document, 'click', (event) => {
    const target = event.target as Element;
    if (open && target.closest?.('.globe-nav__bar-item')) return setOpen(false);
    const link = target.closest?.<HTMLElement>('.site-sidebar__link, .globe-nav__pin');
    const row = link && list.rows.find((r) => r.link === link);
    if (!row || event.metaKey || event.ctrlKey || event.shiftKey || event.button !== 0) return;
    if (!isHere(row)) {
      headed = row.id;
      // Should no page come, the place on screen is again the one that is.
      setTimeout(() => ((headed = undefined), stop.signal.aborted || place()), 6000);
    }
    place();
    const ball = open ? big : rest;
    if (canDraw() && !still()) {
      const [dx, dy] = pointer ? [pointer[0] - ball.x, pointer[1] - ball.y] : [ball.r, 0];
      tell({ to: 'wave', at: Math.atan2(dy, dx) });
    }
    if (open && isHere(row)) setOpen(false);
  });

  // The keyboard's place comes nearer as a hand's does.
  const focused = (event: FocusEvent) => {
    const link = event.target as HTMLElement;
    const row = list.rows.find((r) => r.link === link);
    if (event.type === 'focusout' || !row || !link.matches(':focus-visible')) return;
    hand = Number.parseFloat(row.el.style.getPropertyValue('--y')) || 0;
    pointer = null;
    place();
  };
  for (const box of [aside, pins]) if (box) on(box, 'focusin', focused);
  if (aside)
    on<FocusEvent>(aside, 'focusout', (event) => {
      if (pointer || aside.contains(event.relatedTarget as Node | null)) return;
      hand = null;
      place();
    });
  on<KeyboardEvent>(document, 'keydown', (event) => {
    if (!open) return;
    const stops = [...root.querySelectorAll<HTMLElement>('.globe-nav__pin, [data-globe-stop], [data-globe-button]')];
    const action = globeKeyAction({
      key: event.key,
      shiftKey: event.shiftKey,
      open,
      stops: stops.length,
      active: stops.indexOf(document.activeElement as HTMLElement),
    });
    if (action.type === 'none') return;
    event.preventDefault();
    if (action.type === 'close') setOpen(false);
    else stops[action.index]?.focus();
  });

  // ── What changes under it ─────────────────────────────────────────────────────────────────────────────────────

  const all = () => {
    if (open && desk.matches) setOpen(false);
    collect();
    measure();
    place();
    show(undefined, true);
  };
  let was = '';
  const sizes = new ResizeObserver(() => {
    const now = [innerWidth, innerHeight, still0.offsetWidth].join();
    if (now === was) return;
    was = now;
    all();
  });
  sizes.observe(frame);
  sizes.observe(still0);
  on(window, 'resize', () => innerWidth && all());
  const changes = new MutationObserver((records) => {
    if (records.some((r) => r.type === 'childList')) collect();
    else {
      headed = undefined;
      if (open) setOpen(false);
    }
    place();
  });
  for (const box of [aside, pins])
    if (box)
      changes.observe(box, { subtree: true, childList: true, attributes: true, attributeFilter: ['aria-current'] });
  const looks = new MutationObserver(() => all());
  looks.observe(html, { attributes: true, attributeFilter: ['class', 'data-user-theme', 'data-jelly-motion', 'dir'] });
  on<PageTransitionEvent>(window, 'pageshow', (event) => {
    if (!event.persisted) return;
    headed = undefined;
    setOpen(false);
    all();
  });
  if (canDraw() && !heard) {
    heard = true;
    listen(
      (said) => {
        if (said === 'rest') html.toggleAttribute('data-globe', true);
        if (said === 'home') html.removeAttribute('data-globe-wide');
      },
      () => {
        for (const name of ['data-globe', 'data-globe-wide']) html.removeAttribute(name);
        Object.values(panes).forEach((canvas) => canvas.remove());
      },
    );
  }

  collect();
  measure();
  if (hand !== null && !desk.matches) hand = null;
  place();

  return (over = false) => {
    const names: Hand['names'] = new Map();
    if (over && desk.matches && aside) {
      for (const { id, el } of list.rows) {
        if (!id) continue;
        const { m22, m42 } = new DOMMatrixReadOnly(getComputedStyle(el).transform);
        names.set(id, [(m42 / rest.r).toFixed(4), m22.toFixed(4)]);
      }
    }
    if (open) setOpen(false);
    stop.abort();
    for (const observer of [sizes, changes, looks]) observer.disconnect();
    for (const name of ['data-live', 'data-open', 'data-swipe']) root.removeAttribute(name);
    frame.removeAttribute('data-hand');
    for (const name of ['data-globe-out', 'data-globe-wide']) html.removeAttribute(name);
    // The pictures wait beside the page until the next one has its globe.
    for (const canvas of Object.values(panes)) put(html, canvas);
    if (!over) for (const canvas of Object.values(panes)) canvas.remove();
    return over ? { names, hand, pointer } : undefined;
  };
}

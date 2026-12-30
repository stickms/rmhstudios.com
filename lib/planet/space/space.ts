/**
 * The way from one page to the next (docs/design/epoch.md). The space behind a page is drawn and moved by the stylesheet
 * (web-rs/crates/ui/sheets/ground.css), without this file. When a place is pressed, its colour opens as a drop where the
 * hand was, the space begins to turn, and the page swings away on the globe's arm. In the drop comes the next page's own
 * space, drawn here, before the page itself; when that arrives it takes the space over as it stands. Everything that
 * moves here is `transform`, `scale`, `rotate` or `opacity` of something painted once, so it goes on while the page's own
 * thread is busy with the next page.
 *
 * No easing here is a `linear()` with points: Safari runs those on the page's thread, at 60 frames of a screen's 120.
 */
import { motionStill } from '@/lib/appearance/prefs';
import { drawing, middleOf } from './drawing';
import { inksOf, type Inks } from '../inks';
import { setOf, type Set as Look } from './sets';

const root = document.documentElement;
/**
 * Out, and in. A page starts to go at the press, and waits at `DIM` for a page that is slow to come. The next page takes
 * its place once this one is nearly gone (`LAST`), because that holds up everything but the compositor: a browser that
 * shows nothing meanwhile (Firefox, on a slow machine) would cut from one page to the other.
 */
const OUT = 110;
const DIM = 0.3;
/** And for how long. */
const HOLD = 9000;
const LAST = 45;
const IN = 520;
/** How long a drop takes to fill the window, and what is under or in it to show. */
const FILL = 480;
const SHOW = 420;
const REST = 'cubic-bezier(.2, .8, .2, 1)';

type Hand = { x: number; y: number; at: number };
/** A colour on its way over the window, and the space that comes in it, where it is known. */
type Drop = { el: HTMLElement; ground: string; set?: Look; space?: HTMLElement; full: boolean };

const spaces = () => document.querySelectorAll<HTMLElement>('.set-ground');

export function startSpace(): void {
  if (!spaces().length) return;
  let hand: Hand | null = null;
  document.addEventListener(
    'pointerdown',
    ({ clientX, clientY, timeStamp }) => {
      hand = { x: clientX, y: clientY, at: timeStamp };
    },
    { capture: true, passive: true },
  );

  // ── The space and its drops ─────────────────────────────────────────────────────────────────────────────────

  const wide = matchMedia('(min-width: 1024px)');
  let way = 1;
  let drops: Drop[] = [];
  /** The next page has not come yet. */
  let waiting = false;
  /** The space of the page that is on screen, and of the one it took the place of. */
  let mine = spaces()[0]!;
  let past: HTMLElement | null = null;
  /** How far down the page was that is being taken out. */
  let left: number | null = null;
  /** How each was turned by hand, so that it can be put back. */
  const turned = new WeakMap<HTMLElement, Animation>();

  /** Puts a page's space back as the page had it. */
  function own(el: HTMLElement): void {
    for (const mark of ['rmhLingers', 'rmhAhead', 'rmhStays', 'rmhHeld']) delete el.dataset[mark];
    el.style.removeProperty('top');
    for (const name of ['--cx', '--ground', '--set', '--ground-lit', '--up']) el.style.removeProperty(name);
    for (const sheet of el.querySelectorAll('i')) sheet.removeAttribute('style');
  }
  /** And as it stands by itself. */
  function rest(el: HTMLElement): void {
    turned.get(el)?.cancel();
    turned.delete(el);
  }
  function letPast(): void {
    if (!past) return;
    past.remove();
    rest(past);
    own(past);
    past = null;
  }

  /** The router leaves it where it is (web-rs/crates/client/pages.js), and so after every page: over its space. */
  function over(name: string, look: string): HTMLElement {
    const el = document.createElement('div');
    el.className = name;
    el.style.cssText = look;
    el.setAttribute('aria-hidden', 'true');
    el.dataset.rmhStays = '';
    return el;
  }
  const show = { duration: SHOW, easing: 'ease-out', fill: 'backwards' } as const;
  const fade = (el: HTMLElement) => {
    el.animate([{ opacity: 1 }, { opacity: 0 }], { ...show, fill: 'both' }).onfinish = () => el.remove();
  };
  const gone = ({ el, space }: Drop) => (el.remove(), space !== mine && space?.remove());

  /** Another colour opens where the hand was, or from the side the way goes to; and in it the space of `set`. */
  function pour({ ground, set: tone, lit }: Inks, set?: Look): void {
    const recent = hand && performance.now() - hand.at < 1500 ? hand : null;
    const [w, h] = [innerWidth, innerHeight];
    const [x, y] = recent ? [recent.x, recent.y] : [way > 0 ? w : 0, h / 2];
    const inks = `--ground:${ground};--set:${tone};--ground-lit:${lit}`;
    const drop: Drop = { el: over('space-drop', inks), ground, set, full: false };
    const dot = document.createElement('b');
    dot.style.cssText = `left:${x}px;top:${y + scrollY}px`;
    drop.el.append(dot);
    drops.push(drop);
    // Both at once: whatever goes into the body has the browser look over the styles of the whole page (35 ms on a phone).
    document.body.append(drop.el, ...(set ? [(drop.space = coming(set, inks))] : []));
    // Four fifths of it are full colour, and those have to reach the farthest corner.
    const whole = (Math.hypot(Math.max(x, w - x), Math.max(y, h - y)) * 1.04) / 128;
    dot.animate(
      [
        { transform: 'rotate(0deg) scale(.24, .2)' },
        { transform: `rotate(${way * 50}deg) scale(${whole * 1.12}, ${whole})` },
      ],
      { duration: FILL, easing: 'cubic-bezier(.3, .3, .3, 1)', fill: 'both' },
    ).onfinish = () => {
      drop.full = true;
      ends();
    };
    if (!drop.space) return;
    follow(mine, drop.space);
    drop.space.animate([{ opacity: 0 }, { opacity: 1 }], { ...show, delay: FILL / 2 });
    turn(drop.space, true);
    turned.get(drop.space)!.play();
  }

  /** The space of `set`, before its page is here. */
  function coming(set: Look, inks: string): HTMLElement {
    const space = over('set-ground', inks);
    for (const [name, value] of Object.entries(middleOf(set))) space.style.setProperty(name, value);
    space.innerHTML = drawing(set);
    space.dataset.rmhAhead = set;
    if (!wide.matches) space.style.top = `${scrollY}px`;
    return space;
  }

  /** A full drop hides the last page's space, and goes once the page it belongs to is here. */
  function ends(): void {
    const top = drops.at(-1);
    if (!top?.full) return;
    drops.splice(0, drops.length - 1).forEach(gone);
    if (waiting) return;
    letPast();
    drops = [];
    // The page has the same colour behind it, unless this one stayed.
    const { el, space } = top;
    if (top.ground === inks.ground) el.remove();
    else fade(el);
    if (space && space !== mine) fade(space);
  }

  /** It goes on from where the last one is: two pages of one set are one space. */
  function follow(last: HTMLElement, now: HTMLElement): void {
    const [was, is] = [last, now].map((el) => el.getAnimations({ subtree: true }));
    // Not by when it was begun, which one that is held does not have.
    const clock = was!.find((move) => (move as CSSAnimation).animationName === 'space-turn')?.currentTime;
    if (typeof clock !== 'number') return;
    for (const move of is!)
      if (/^space-(turn|back|lean)$/.test((move as CSSAnimation).animationName)) move.currentTime = clock;
  }

  /** The space turns as it is left, and comes to rest as it is reached. */
  function turn(el: HTMLElement, coming: boolean): void {
    const sheets = el.firstElementChild as HTMLElement | null;
    if (!sheets) return;
    // Its own middle, and not the title's, where a first visit had it born (ground.css).
    sheets.style.transformOrigin = 'var(--cx) var(--cy)';
    const off = { rotate: `${way * (coming ? -34 : 30)}deg`, scale: coming ? '.8' : '1.16' };
    const none = { rotate: '0deg', scale: '1' };
    const move = sheets.animate(coming ? [off, none] : [none, off], {
      duration: coming ? 1400 : 900,
      easing: coming ? REST : 'cubic-bezier(.3, 0, .4, 1)',
      fill: coming ? 'backwards' : 'both',
    });
    if (coming) move.pause();
    turned.set(el, move);
  }

  /**
   * It holds still under a page that is being scrolled. Nobody sees a sheet turn three degrees a second then, and where
   * there is no graphics card three moving sheets cost a scroll a quarter of its frames.
   */
  let holds: ReturnType<typeof setTimeout> | undefined;
  const goOn = () => {
    holds = undefined;
    for (const el of spaces()) delete el.dataset.rmhHeld;
  };
  addEventListener(
    'scroll',
    () => {
      if (!holds) mine.dataset.rmhHeld = '';
      clearTimeout(holds);
      holds = setTimeout(goOn, 160);
    },
    { passive: true },
  );

  // ── From page to page ───────────────────────────────────────────────────────────────────────────────────────

  const places = () => [
    ...document.querySelectorAll<HTMLAnchorElement>('.site-sidebar a[href], .globe-nav__pin[href]'),
  ];
  const place = (path: string) => {
    const all = places().map((a) => new URL(a.href).pathname);
    return all.findLastIndex((p) => p === path || (p.length > 1 && path.startsWith(`${p}/`)));
  };
  type Going = { seen: (opacity: number) => Keyframe; from: number };
  let leaving: (Going & { move: Animation })[] = [];
  let giveUp: ReturnType<typeof setTimeout> | undefined;
  let inks = inksOf();

  /** The globe's arm: the page is held at its far end, and swings round the globe with it. */
  const arm = (el: HTMLElement) => {
    const [middle, side] = [innerHeight / 2 + scrollY - el.offsetTop, root.dir === 'rtl'];
    el.style.transformOrigin = wide.matches
      ? `${side ? 'calc(100% + 720px)' : '-720px'} ${middle}px`
      : `50% ${middle + innerHeight * 0.75}px`;
    return wide.matches ? (side ? -1 : 1) * 5 : -9;
  };
  const main = () => document.querySelector<HTMLElement>('main');
  /** Explore's sky is in the page and as wide as the window. What is turned holds what is placed in it: the sky shrank to
   * the page's column, with an edge down the sidebar. That page only fades. */
  const skied = (el: HTMLElement) => Boolean(el.querySelector('.xn-canvas'));
  /** What stands beside the page and goes with it, in its own place. */
  const beside = () => [...document.querySelectorAll<HTMLElement>('.site-margin, .altimeter')];

  /** No page came: this one is still here. */
  function stay(): void {
    waiting = false;
    document.querySelector('.site-shell')?.removeAttribute('data-sky');
    for (const { move } of leaving) move.cancel();
    leaving = [];
    rest(mine);
    ends();
  }

  document.addEventListener('rmh:go', (event) => {
    const { url, back, top } = (event as CustomEvent<{ url: string; back: boolean; top?: number }>).detail;
    const [from, to] = [place(location.pathname), place(new URL(url).pathname)];
    way = back || (to >= 0 && to < from) ? -1 : 1;
    if (motionStill()) return;
    waiting = true;
    inks = inksOf();
    // A place whose colour is known opens at once, under the hand: the page that leaves goes away over it. One that comes
    // back scrolled (`top`) has its space elsewhere.
    const path = new URL(url).pathname;
    const set = setOf(path);
    // Explore opens on its sky, which has a colour of its own, and words in another ink (site-shell.css): in the page's
    // pale ground first, the whole window flashed.
    const sky = path === '/explore' && !new URL(url).search && !top;
    const next = set && { ...inksOf(set), ...(sky && { ground: 'var(--nebula-deep-3)' }) };
    if (next && next.ground !== (drops.at(-1) ?? inks).ground) pour(next, top || sky ? undefined : set);
    document.querySelector('.site-shell')?.toggleAttribute('data-sky', sky);
    // The drop is the answer to the press. The page follows in the next frame, when the browser has made it a layer.
    requestAnimationFrame(() => {
      if (waiting && next?.ground !== inks.ground && !turned.has(mine)) turn(mine, false);
      setOff();
    });
    clearTimeout(giveUp);
    giveUp = setTimeout(stay, HOLD - 100);
  });

  /**
   * How a page goes, from `from`: to `DIM` at once, and from the `rest`th ms on to nothing. It is one animation that then
   * holds until the page is let go. One that had ended while this thread was busy was dropped by Chromium's compositor, and
   * the page stood there whole again; and a second one over it takes both off the compositor, which left it half gone.
   */
  const course = ({ seen, from }: Going, rest = HOLD): Keyframe[] => {
    const at = (opacity: number, ms: number, easing = 'linear') => ({ ...seen(opacity), offset: ms / HOLD, easing });
    const end = rest < HOLD ? [at(DIM, rest), at(0, rest + LAST), at(0, HOLD)] : [at(DIM, HOLD)];
    return [at(from, 0, 'ease-out'), at(DIM, OUT), ...end];
  };
  /** The page swings away from the window as far as it fades, and what stands beside it fades with it. */
  function setOff(): void {
    const el = main();
    if (!waiting || leaving.length || !el || document.hidden) return;
    // Under the open globe there is no page to see (globe-nav.css), and it does not come back in order to go.
    const from = Number(getComputedStyle(el).opacity);
    if (from <= DIM) return;
    const deg = arm(el) * way * -0.7;
    const turning = (opacity: number) =>
      skied(el) ? { opacity } : { transform: `rotate(${deg * (1 - opacity)}deg)`, opacity };
    for (const [one, seen] of [
      [el, turning] as const,
      ...beside().map((side) => [side, (opacity: number) => ({ opacity })] as const),
    ]) {
      const move = one.animate(course({ seen, from }), { duration: HOLD, fill: 'both' });
      leaving.push({ move, seen, from });
    }
  }

  document.addEventListener('rmh:out', (event) => {
    if (motionStill()) return;
    setOff();
    const gone = Number(leaving[0]?.move.currentTime ?? 0);
    if (!leaving.length || gone > HOLD - 500) return;
    const { wait } = (event as CustomEvent<{ wait: Promise<unknown>[] }>).detail;
    const rest = Math.max(OUT, gone + 16);
    for (const one of leaving) (one.move.effect as KeyframeEffect).setKeyframes(course(one, rest));
    // By its own clock, which starts a frame or two late where the browser is busy: the page was taken out half there.
    const { move } = leaving[0]!;
    const go = () => rest + LAST * 0.7 - Number(move.currentTime ?? 0);
    const late = new Promise((done) => setTimeout(done, 300));
    // And seen there: a busy browser's timer comes before the frame that shows it. A few frames at the most.
    const seen = (left: number): Promise<void> =>
      go() > 0 && left ? new Promise((done) => requestAnimationFrame(() => done(seen(left - 1)))) : Promise.resolve();
    wait.push(
      Promise.any([move.ready, late])
        .then(() => new Promise((done) => setTimeout(done, go())))
        // A tab that was left has no frames.
        .then(() => Promise.any([seen(8), new Promise((done) => setTimeout(done, 200))])),
    );
  });

  // The page is about to be taken out. Its space stays as it is seen: in its own colours, and where scrolling had it.
  document.addEventListener('rmh:leave', () => {
    left = scrollY;
    letPast();
    if (motionStill()) return;
    past = mine;
    past.dataset.rmhLingers = '';
    const cx = getComputedStyle(past).getPropertyValue('--cx');
    const seen = { '--cx': cx, '--ground': inks.ground, '--set': inks.set, '--ground-lit': inks.lit };
    for (const [name, value] of Object.entries(seen)) past.style.setProperty(name, value);
    if (!scrollY) return;
    if (getComputedStyle(past).position === 'absolute') past.style.setProperty('--up', `${-scrollY}px`);
    const held = [...past.querySelectorAll('i')].map((el) => {
      const { animationName, translate } = getComputedStyle(el);
      return [el, { animationName: animationName.replace('space-lag', 'none'), translate }] as const;
    });
    for (const [el, look] of held) Object.assign(el.style, look);
  });

  document.addEventListener('rmh:page', (event) => {
    if ((event as CustomEvent<{ filled?: boolean } | null>).detail?.filled) return;
    clearTimeout(giveUp);
    // The next page stands elsewhere in its scroll, and a drop that is still opening stays where the window has it.
    if (left !== null && left !== scrollY)
      for (const { el } of drops) {
        const dot = el.firstElementChild as HTMLElement;
        dot.style.top = `${parseFloat(dot.style.top) + scrollY - left}px`;
      }
    left = null;
    for (const { move } of leaving) move.cancel();
    leaving = [];
    waiting = false;
    document.querySelector('.site-shell')?.removeAttribute('data-sky');
    // A page's own space comes before what lingers.
    let now = spaces()[0];
    if (!now) return letPast();
    const next = inksOf();
    const ahead = drops.at(-1);
    if (ahead?.space && ahead.ground === next.ground && ahead.set === root.dataset.set && !scrollY) {
      // It has come already. The page's own was not painted yet, and never is.
      now.remove();
      now = ahead.space;
    } else rest(now);
    root.toggleAttribute('data-moved', true);
    const again = now === past || now === mine;
    if (now === past) past = null;
    own(now);
    const last = again ? null : past;
    mine = now;
    const still = motionStill();
    if (still) {
      letPast();
      drops.forEach(gone);
      drops = [];
    }
    // One that came ahead has it already, and would be seen to jump.
    if (last && now !== ahead?.space) follow(last, now);
    if (still) return;
    const same = next.ground === inks.ground;
    if (next.ground !== (drops.at(-1) ?? inks).ground) pour(next);
    else if (!drops.length) letPast();
    inks = next;
    const moves: Animation[] = [];
    if (!same && !again && now !== ahead?.space) {
      // Over the drop, as it opens.
      for (const { el } of drops) el.style.zIndex = '-2';
      turn(now, true);
      moves.push(turned.get(now)!, now.animate([{ opacity: 0 }, { opacity: 1 }], show));
    }
    ends();
    hand = null;
    const el = main();
    if (!el) return moves.forEach((move) => move.play());
    const deg = arm(el) * way;
    const how = { duration: IN, easing: REST, fill: 'backwards' } as const;
    if (!skied(el)) {
      const swing = el.animate([{ transform: `rotate(${deg}deg)` }, { transform: 'none' }], how);
      swing.onfinish = () => el.style.removeProperty('transform-origin');
      moves.push(swing);
    }
    for (const side of [el, ...beside()])
      moves.push(
        side.animate([{ opacity: 0 }, { opacity: 1 }], {
          duration: IN / 2,
          delay: side === el ? 0 : 90,
          fill: 'backwards',
        }),
      );
    // Its first picture is the dear one. The swing starts from it, not under it.
    for (const move of moves) move.pause();
    requestAnimationFrame(() => requestAnimationFrame(() => moves.forEach((move) => move.play())));
  });
}

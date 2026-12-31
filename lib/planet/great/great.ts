/**
 * THE WHOLE SITE ON THE GLOBE (docs/design/navigation.md): on a desktop a press on the globe's glass and the ball grows out
 * of the column until it is the window, with every place on its great limbs and what lies under each on their boughs.
 *
 * ../planet.ts loads this on the first sign that somebody wants it: a pointer on the glass, a finger, the keyboard on the
 * button. By the press the names are laid out, the light's second canvas is drawn on once and what lies under the places is
 * here. It lives on <html>, beside the body, so that a page takes another one's place under it (web-rs/crates/client/pages.js)
 * and the ball never leaves the screen.
 *
 * HOW IT MOVES. One element is the ball, with the light and the names in it, laid out where it is open, and one animation
 * of its transform carries all of it. The column's ball is narrower than it is tall, so on the way the great one is a little
 * squeezed; each name has an animation of its own that takes the squeeze out again and leads it from its row in the column
 * to its limb. All of them are the compositor's and begin in the same frame. The light has the same two ends in its own
 * thread (../globe/worker.ts), in shares of the ball, and so a knot stays before its name.
 */
import { lerp as mix } from '@/lib/core/math';
import { motionStill } from '@/lib/core/motion-still';
import { readJson } from '@/lib/core/persist';
import { api } from '@/lib/contract/client';
import { ORBIT, ease } from '../globe/ease';
import { canDraw, tell } from '../globe/engine';
import { BALL, NAMES, PARTS, PER, SIZE, type Part, type Pose, type Said } from '../globe/pose';
import { MOST, wide, type Point } from '../globe/tree';
import { globeKeyAction } from '../keys';
import { setOf, type Set as Look } from '../space/sets';
import sheet from './great.css?inline';
import { ROOT, bough, great, near, type Great as Layout, type Mark } from './layout';
import { getGreatTreeApi, type GreatTree, type Leaf } from './tree.contract';
import { find, walk, type Spot } from './walk';

const OPEN = 720;
const CLOSE = 520;
const HAND_MS = 240;
/** As in ../planet.ts: two frames before it sets off, and how much later the light goes if it hears nothing. */
const LEAD = 34;
const WORD = 60;
/** How long the light may take to its first picture before the still one goes instead, and to its last, ms. */
const PATIENCE = 260;
const HOME = 700;
/** The canvas reaches as far past the ball as great.css has it; and the most px it has. */
const PAST = 1.16;
const MOST_PX = 2_600_000;
/** How near a limb the pointer is on it, px. */
const REACH = 22;
const CURVE = `cubic-bezier(${ORBIT.join()})`;
/** In how many steps a name's way is written: between them it is straight. */
const STEPS = 10;

type Ball = { x: number; y: number; rx: number; ry: number };
/** A name of the column, as ../planet.ts has it. */
export interface Place {
  id: string;
  link: HTMLElement;
  label: HTMLElement;
}
/** What the page's own globe does for this one. Another page has another. */
export interface Stem {
  button: HTMLButtonElement;
  column: HTMLElement;
  dock: HTMLElement;
  places(): Place[];
  ball(): Ball;
  /** The light in the column, as it is now. */
  pose(): Pose;
  /** A hand is on this place: its limb takes its colour. */
  hold(at: number): void;
  strike(limb: number): void;
  head(id: string | undefined, set?: Look): void;
  behind(value: boolean): void;
  /** It is back in the column. */
  back(): void;
}

interface Name {
  spot: Spot;
  el: HTMLAnchorElement;
  word: string;
  mark: Mark;
  /** Its place's name in the column, which it comes from and goes back to. */
  from?: HTMLElement;
}
type Fly = { from: number; to: number; start: number; last: number };

const html = document.documentElement;
const same = (a: Spot | undefined, b: Spot | undefined) => JSON.stringify(a) === JSON.stringify(b);

function make<K extends keyof HTMLElementTagNameMap>(tag: K, name: string, into?: Element): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  el.className = name;
  into?.append(el);
  return el;
}

/** What lies under each place, asked for once in a document: a page that takes another one's place has the same reader. */
let tree: GreatTree | undefined;
let asking: Promise<void> | undefined;
/** The games opened on this device come first: a visitor has no others (hooks/useRecents.ts writes them). */
function played(leaves: Leaf[]): Leaf[] {
  const last = readJson<{ href: string; title: string }[]>('rmh-recents', []);
  const mine = Array.isArray(last) ? last.slice(0, 3).map(({ href, title }) => ({ href, word: title })) : [];
  return [...new Map([...mine, ...leaves].map((leaf) => [leaf.href, leaf])).values()];
}

export class Great {
  /** It is on the screen, or on its way there or back. */
  out = false;
  private stem!: Stem;
  private box = make('div', 'great space-ink');
  private ball = make('div', 'great__ball', this.box);
  private list = make('ul', 'great__list', this.ball);
  private cross = make('button', 'great__close', this.box);
  private typed = make('div', 'great__typed', this.box);
  private canvas: HTMLCanvasElement | undefined;
  private names: Name[] = [];
  private under: HTMLElement[] = [];
  private laid!: Layout;
  /** Its own box, px: its middle and its size. A page may keep room for a scrollbar, and that is not part of it. */
  private view = { x: 0, y: 0, w: 1, h: 1 };
  private built = '';
  private home: Ball = { x: 0, y: 0, rx: 1, ry: 1 };
  /** 0 in the column, 1 open. */
  private rests = 0;
  private open = false;
  private fly: Fly | undefined;
  private moves: Animation[] = [];
  private turn = 0;
  private held: Spot | undefined;
  private letters = '';
  private forget: ReturnType<typeof setTimeout> | undefined;
  private waits = new Map<Said, () => void>();
  private lit = false;
  private byHand = false;

  constructor(stem: Stem) {
    const css = new CSSStyleSheet();
    css.replaceSync(sheet);
    document.adoptedStyleSheets.push(css);
    const { box, cross, typed } = this;
    box.role = 'dialog';
    box.ariaModal = 'true';
    box.inert = true;
    box.id = 'globe-great';
    cross.type = 'button';
    typed.ariaHidden = 'true';
    html.append(box);
    this.bind(stem);
    box.addEventListener('click', (event) => this.press(event));
    box.addEventListener('pointermove', (event) => this.point(event), {
      passive: true,
    });
    box.addEventListener('pointerleave', () => this.away());
    box.addEventListener('pointerdown', () => (this.byHand = true), {
      passive: true,
    });
    box.addEventListener('dragstart', (event) => event.preventDefault());
    // The page under it stays where it is.
    box.addEventListener('wheel', (event) => event.preventDefault(), {
      passive: false,
    });
    box.addEventListener('touchmove', (event) => event.preventDefault(), {
      passive: false,
    });
    box.addEventListener('focusin', (event) => {
      const link = event.target as HTMLElement;
      if (link.matches(':focus-visible')) this.hold(this.names.find((n) => n.el === link)?.spot);
    });
    document.addEventListener('keydown', (event) => this.key(event));
    addEventListener('resize', () => this.resized());
  }

  /** The page it belongs to now. */
  bind(stem: Stem): void {
    this.stem = stem;
    stem.button.setAttribute('aria-controls', this.box.id);
    this.cross.ariaLabel = stem.button.dataset.close ?? '';
    this.box.ariaLabel = stem.button.getAttribute('aria-label');
    if (this.out) this.cover(true);
    else this.prepare();
  }

  // ── What is on it ─────────────────────────────────────────────────────────────────────────────────────────────

  private prepare(): void {
    this.build();
    this.pane();
    asking ??= api(getGreatTreeApi, { query: { lang: html.lang } }).then(
      (got) => {
        tree = got;
        this.build();
      },
      // Without it the places are there. The next hand asks again.
      () => void (asking = undefined),
    );
  }

  /** Every name, where it stands when the ball is open. */
  private build(): void {
    const { left, width: w, height: h } = this.box.getBoundingClientRect();
    this.view = { x: left + w / 2, y: h / 2, w, h };
    const places = this.stem.places();
    const coarse = matchMedia('(pointer: coarse)').matches;
    const here = places.findIndex(({ link }) => link.getAttribute('aria-current') === 'page');
    const words = places.map(({ label }) => label.textContent ?? '');
    // The toolbox has a limb here and no name in the column, but for one who put it there.
    const more = places.length < MOST && !places.some(({ id }) => id === '/tools');
    const key = JSON.stringify([
      w,
      h,
      words,
      places.map(({ link }) => link.getAttribute('href')),
      coarse,
      Boolean(tree),
    ]);
    if (key === this.built) return;
    this.built = key;
    const ids = [...places.map(({ id }) => id), ...(more ? ['/tools'] : [])];
    const leaves = ids.map((id) => {
      const own = tree?.places[id] ?? [];
      return tree && id === '/games' ? played(own) : own;
    });
    const roots = tree?.roots ?? [];
    this.laid = great(
      { w, h, coarse },
      [...words, ...(more ? [tree?.toolbox.word ?? ''] : [])].map(wide),
      leaves.map((all) => all.map(({ word }) => wide(word) * 1.03)),
      roots.map(({ word }) => wide(word) * 1.03),
      here < 0 ? null : here,
    );
    const { r, places: marks, twigs, band } = this.laid;
    const { box, list } = this;
    const look = places[0] && getComputedStyle(places[0].label);
    if (look) box.style.fontFamily = look.fontFamily;
    box.style.setProperty('--r', `${r}px`);
    box.style.setProperty('--band', `${(band * r).toFixed(1)}px`);
    const focused = this.names.find((name) => name.el === document.activeElement)?.spot;
    this.names = [];
    this.under = [];
    list.textContent = '';
    const flip = this.flip ? -1 : 1;
    const add = (spot: Spot, href: string, word: string, mark: Mark, into: Element, name: string): Name => {
      const el = make('a', name, make('li', '', into));
      el.href = href;
      el.draggable = false;
      make('span', 'great__word', el).textContent = word;
      el.style.fontSize = `${(mark.size * r).toFixed(2)}px`;
      el.style.transform = `translate(-50%, -50%) translate(${(mark.at[0] * flip * r).toFixed(1)}px, ${(mark.at[1] * r).toFixed(1)}px)`;
      const made = { spot, el, word, mark };
      this.names.push(made);
      return made;
    };
    ids.forEach((id, of) => {
      const place = places[of];
      const href = place ? (place.link.getAttribute('href') ?? id) : tree?.toolbox.href;
      const word = place ? words[of]! : tree?.toolbox.word;
      if (!href || !word) return;
      const name = add({ of }, href, word, marks[of]!, list, 'great__name');
      name.el.dataset.place = id;
      if (place) name.from = place.label;
      const count = place?.link.querySelector('.site-sidebar__count');
      if (count) {
        const copy = make('span', 'great__count', name.el);
        copy.append(...[...count.childNodes].map((node) => node.cloneNode(true)));
      }
      const own = twigs.filter((twig) => twig.of === of);
      if (!own.length) return;
      const group = make('ul', 'great__under', name.el.parentElement!);
      this.under.push(group);
      for (const twig of own) {
        const { href, word } = leaves[of]![twig.nth]!;
        add({ of, nth: twig.nth }, href, word, twig, group, 'great__small');
      }
    });
    if (roots.length) {
      const group = make('ul', 'great__roots', make('li', '', list));
      this.under.push(group);
      roots.forEach(({ href, word }, i) => add({ root: i }, href, word, this.laid.roots[i]!, group, 'great__small'));
    }
    this.mark();
    if (canDraw()) tell({ to: 'boughs', boughs: this.laid.boughs });
    this.ball.querySelectorAll('.globe-nav__still').forEach((el) => el.remove());
    if (!this.out) return;
    // It came while the ball was out already: what is new comes in softly, and the rest is where it was.
    if (focused) this.at(focused)?.el.focus({ preventScroll: true });
    if (!this.lit) this.draw();
    this.go(HAND_MS, performance.now());
    if (this.fly) this.launch(this.fly.start);
    else if (!motionStill())
      for (const el of this.late())
        el.animate([{ opacity: 0 }, { opacity: 1 }], {
          duration: 260,
          easing: 'ease-out',
        });
  }
  private get flip(): boolean {
    return html.dir === 'rtl';
  }
  private at(spot: Spot): Name | undefined {
    return this.names.find((name) => same(name.spot, spot));
  }
  /** What is not in the column, and so has nowhere to come from: it grows out of the limbs. */
  private late(): HTMLElement[] {
    return [
      ...this.under,
      ...this.names
        .filter(({ spot, from }) => !from && !('root' in spot) && spot.nth === undefined)
        .map(({ el }) => el),
    ];
  }
  /** Which place the page is, and which of that page's names each came from. */
  private mark(): void {
    const places = this.stem.places();
    for (const name of this.names) {
      const { spot, el } = name;
      if ('root' in spot || spot.nth !== undefined) continue;
      const place = places.find(({ id }) => id === el.dataset.place);
      name.from = place?.label;
      const on = place?.link.getAttribute('aria-current');
      if (on) el.setAttribute('aria-current', on);
      else el.removeAttribute('aria-current');
    }
  }

  // ── The light ─────────────────────────────────────────────────────────────────────────────────────────────────

  /** Its canvas, made and warmed up while nobody waits for it. It is as large as the open ball, and never changes. */
  private pane(): void {
    if (!canDraw()) return;
    const { r } = this.laid;
    const part: Part = [-PAST, -PAST, PAST, PAST];
    const [w, h] = [this.view.w / 2 / r, this.view.h / 2 / r];
    // A little more than the window shows: half a pixel at its edge would be a line.
    const seen: Part = [-w * 1.01, -h * 1.02, w * 1.01, h * 1.02];
    if (this.canvas) return tell({ to: 'pane', name: 'wide', part, seen });
    const canvas = (this.canvas = document.createElement('canvas'));
    canvas.className = 'great__light';
    canvas.ariaHidden = 'true';
    this.ball.prepend(canvas);
    const side = 2 * r * PAST;
    const px = Math.round(side * Math.min(devicePixelRatio, 2, Math.sqrt(MOST_PX) / side));
    const off = canvas.transferControlToOffscreen();
    tell({ to: 'pane', name: 'wide', canvas: off, part, seen, size: [px, px] }, [off]);
  }
  /** What the light says (../globe/engine.ts), as ../planet.ts hears it. */
  heard(said: Said): void {
    if (said === 'wide') this.light(true);
    if (said === 'lost' || said === 'none') this.light(false);
    if (said === 'none') {
      this.canvas?.remove();
      this.canvas = undefined;
    }
    this.waits.get(said)?.();
    this.waits.delete(said);
  }
  private light(on: boolean): void {
    this.lit = on;
    this.box.toggleAttribute('data-lit', on);
    if (!on && this.out) this.draw();
  }
  private until(said: Said, ms: number): Promise<void> {
    return new Promise((done) => {
      if (!canDraw()) return done();
      this.waits.set(said, done);
      setTimeout(done, ms);
    });
  }
  /** The still pictures, where there is no light or not yet: the column's, which goes, and the great one, which comes. */
  private draw(): void {
    if (this.ball.querySelector('.globe-nav__still')) return;
    const box = (of: string) => {
      const el = document.createElement('div');
      el.className = 'globe-nav__still';
      el.dataset.of = of;
      el.ariaHidden = 'true';
      this.list.before(el);
      return el;
    };
    const old = this.stem.column.querySelector('.globe-nav__still')?.innerHTML;
    const [column, tall] = [old && box('column'), box('great')];
    if (column && old) column.innerHTML = old;
    this.fade();
    void import('../globe/still').then(
      ({ still }) => {
        const { places, limbs, boughs } = this.laid;
        const lines = Array.from({ length: boughs.length / 4 }, (_, i) => {
          const [of, from, x, y] = boughs.subarray(i * 4, i * 4 + 4) as unknown as [number, number, number, number];
          return { of, line: bough(limbs[of]!, from, [x, y]) };
        });
        const here = this.here();
        const knots = places.map(({ knot }) => knot);
        tall.innerHTML = still('great', knots, here < 0 ? null : here, {
          limbs,
          boughs: lines,
        });
        if (this.flip) tall.style.scale = '-1 1';
      },
      () => undefined,
    );
  }
  private here(): number {
    return this.stem.places().findIndex(({ link }) => link.getAttribute('aria-current') === 'page');
  }

  /** The great tree as the light is told it. */
  private picture(): Pose {
    const pose: Pose = new Float32Array(SIZE);
    const { r, places, limbs, lines, twigs } = this.laid;
    const small = twigs[0]?.size ?? 0;
    const { w, h } = this.view;
    const { held } = this;
    const here = this.here();
    const thread = r;
    limbs.forEach((limb, i) => {
      if (!limb) return;
      const root = i - ROOT;
      const mine = held && ('root' in held ? held.root === root : i < ROOT && held.of === i);
      const own = i < ROOT ? 1 : root < 4 ? 0.85 : 0.42;
      const heat = mine ? 1 : i === here ? 0.62 : held || i >= ROOT + 4 ? 0 : 0.12;
      const there = i < ROOT && !this.at({ of: i }) ? 0 : held && !mine ? own * 0.7 : own;
      pose.set([...limb, 1, heat, there], i * PER);
    });
    const ball: Record<(typeof PARTS)[number], number> = {
      ...{
        rx: thread,
        ry: thread,
        x: 0,
        y: 0,
        core: 0.085,
        fat: Math.max(1.25, Math.min(w * 0.6, h) / 475),
      },
      ...{
        weave: 1,
        twigs: 1,
        halo: 40,
        disc: 0,
        up: 0,
        pull: held ? 0.35 : 1,
        grown: 1,
      },
    };
    pose.set(
      PARTS.map((name) => ball[name]),
      BALL,
    );
    for (let i = 0; i < MOST; i++) {
      const [mark, line] = [places[i], lines[i]];
      pose.set(line ? [...line.at, line.wide / 2, small * 0.55] : [0, 9, 0, 0], NAMES + (MOST + i) * 4);
      pose.set(mark ? [...mark.at, mark.wide / 2, mark.size * 0.42] : [0, 9, 0, 0], NAMES + i * 4);
    }
    return pose;
  }
  private go(last: number, start: number, guess?: number): void {
    if (!canDraw()) return;
    const { timeOrigin } = performance;
    const pose = this.rests ? this.picture() : this.stem.pose();
    tell({
      to: 'go',
      pose,
      at: timeOrigin + start,
      last,
      guess: guess && timeOrigin + guess,
    });
  }

  // ── Out and home ──────────────────────────────────────────────────────────────────────────────────────────────

  private way(at: number): number {
    const { fly } = this;
    return fly ? mix(fly.from, fly.to, ease((at - fly.start) / fly.last)) : this.rests;
  }
  /** Where the ball is, `way` of the way out: the ends are its place in the column and the window. */
  private ballAt(way: number): Ball {
    const { home, laid, view } = this;
    const { r } = laid;
    return {
      x: mix(home.x, view.x, way),
      y: mix(home.y, view.y, way),
      rx: mix(home.rx, r, way),
      ry: mix(home.ry, r, way),
    };
  }
  /** What goes along, and the keyframes of its way from `from` to `to`. */
  private *parts(from: number, to: number): Generator<[HTMLElement, Keyframe[]]> {
    const { r } = this.laid;
    const { x: cx, y: cy } = this.view;
    const ball = (way: number) => {
      const { x, y, rx, ry } = this.ballAt(way);
      return {
        transform: `matrix(${rx / r}, 0, 0, ${ry / r}, ${x - cx}, ${y - cy})`,
      };
    };
    yield [this.ball, [ball(from), ball(to)]];
    const ways = Array.from({ length: STEPS + 1 }, (_, i) => mix(from, to, i / STEPS));
    const { home } = this;
    const flip = this.flip ? -1 : 1;
    // Everything is read before anything is written.
    const read = this.names.flatMap((name) => {
      if (!name.from) return [];
      const box = name.from.getBoundingClientRect();
      return [[name, box, name.el.offsetWidth] as const];
    });
    for (const [{ el, mark }, box, width] of read) {
      const start: Point = [
        (box.left + box.width / 2 - home.x) / home.rx,
        (box.top + box.height / 2 - home.y) / home.ry,
      ];
      const small = box.width / width;
      yield [
        el,
        ways.map((way) => {
          const { rx, ry } = this.ballAt(way);
          const [x, y] = [mix(start[0], mark.at[0] * flip, way) * r, mix(start[1], mark.at[1], way) * r];
          const size = mix(small, 1, way);
          return {
            transform: `translate(-50%, -50%) translate(${x.toFixed(2)}px, ${y.toFixed(2)}px) scale(${((size * r) / rx).toFixed(4)}, ${((size * r) / ry).toFixed(4)})`,
          };
        }),
      ];
    }
    const comes = (after: number, over: number) =>
      ways.map((way) => ({
        opacity: Math.max(0, Math.min(1, (way - after) / over)).toFixed(3),
      }));
    for (const el of this.late()) yield [el, comes(0.45, 0.45)];
    yield [this.cross, comes(0.75, 0.25)];
    const [column, tall] = this.stills();
    if (column) yield [column, ways.map((way) => ({ opacity: Math.max(0, 1 - way * 2.4).toFixed(3) }))];
    if (tall && column) yield [tall, comes(0.5, 0.45)];
  }
  private stills(): (HTMLElement | null)[] {
    return ['column', 'great'].map((of) => this.ball.querySelector<HTMLElement>(`.globe-nav__still[data-of="${of}"]`));
  }
  /** A still picture that came while the ball stands. */
  private fade(): void {
    const [column] = this.stills();
    if (column && this.rests === 1 && !this.fly) column.style.opacity = '0';
  }

  /**
   * Sets all of it off, or lets it go on from where it was. `turned` on its way, what it was doing goes on until then: were
   * the new way held at its first frame, the ball would leap ahead to it.
   */
  private launch(since?: number, turned = false): void {
    const old = this.moves;
    const stop = () => old.forEach((move) => move.cancel());
    if (turned && since) setTimeout(stop, since - performance.now() + 50);
    else stop();
    this.moves = [];
    const { fly, box } = this;
    const all = [...this.parts(fly?.from ?? this.rests, fly?.to ?? this.rests)];
    for (const [el, frames] of all) Object.assign(el.style, frames.at(-1));
    box.toggleAttribute('data-moving', Boolean(fly));
    if (!fly) return;
    this.moves = all.map(([el, frames]) =>
      el.animate(frames, {
        duration: fly.last,
        delay: since ? 0 : LEAD,
        easing: CURVE,
        fill: turned ? 'none' : 'backwards',
      }),
    );
    if (since) for (const move of this.moves) move.startTime = since;
    const [first] = this.moves;
    first!.onfinish = () => {
      if (this.fly !== fly) return;
      this.fly = undefined;
      this.moves = [];
      box.removeAttribute('data-moving');
      if (!this.open) void this.leave();
    };
    if (since) return;
    void first!.ready.then(
      () => {
        if (this.fly !== fly || first!.startTime === null) return;
        const guess = fly.start;
        fly.start = Number(first!.startTime) + LEAD;
        this.go(fly.last, fly.start, guess);
        if (!this.open) this.restSoon();
      },
      () => undefined,
    );
  }
  /** To `way` from wherever it is; or it is there, where nothing may travel. */
  private carry(way: number, last: number): void {
    // The browser may take a while to the frame it sets off in, and says when that was: until then this is a guess.
    const start = performance.now() + LEAD;
    const from = this.way(start);
    this.rests = way;
    if (this.fly && last) {
      this.fly = { from, to: way, start, last };
      this.go(last, start);
      this.launch(start, true);
      if (!way) this.restSoon();
      return;
    }
    this.fly = last ? { from, to: way, start: start + WORD, last } : undefined;
    this.go(last, this.fly?.start ?? start);
    this.launch();
  }

  /** The page's side of it: what is under the ball is out of reach, and the column's own globe is this one now. */
  private cover(value: boolean): void {
    const { stem, box } = this;
    html.toggleAttribute('data-great', value);
    box.toggleAttribute('data-out', value);
    for (const el of [stem.column, stem.dock]) el.inert = value;
    stem.behind(value);
    stem.button.setAttribute('aria-expanded', String(value && this.open));
  }

  async show(byHand: boolean): Promise<void> {
    if (this.open) return;
    const turn = ++this.turn;
    this.open = true;
    this.byHand = byHand;
    const last = motionStill() ? 0 : OPEN;
    if (!this.out) {
      this.prepare();
      this.mark();
      this.stem.button.setAttribute('aria-expanded', 'true');
      this.home = this.stem.ball();
      const here = this.here();
      if (here >= 0) this.stem.strike(here);
      if (canDraw()) {
        tell({ to: 'on', name: 'wide' });
        if (last) await this.until('wide', PATIENCE);
        if (this.turn !== turn) return;
      }
      if (!this.lit) this.draw();
      this.rests = 0;
      this.out = true;
      this.launch();
      this.cover(true);
      // As it stands in the column, for the two frames it takes to be there: nobody sees one ball become the other.
      if (last) await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
      if (this.turn !== turn) return;
    } else this.cover(true);
    html.toggleAttribute('data-globe-out', true);
    this.box.inert = false;
    this.carry(1, last);
    (this.at({ of: Math.max(0, this.here()) })?.el ?? this.cross).focus(this.how());
  }
  /** Someone who opened it by hand is not shown where the keyboard is. */
  private how(): FocusOptions {
    return {
      preventScroll: true,
      ...(this.byHand && { focusVisible: false }),
    } as FocusOptions;
  }

  /** `focus`: back to the button, unless another page has come. */
  hide(last = motionStill() ? 0 : CLOSE, focus = true): void {
    if (!this.open) return;
    this.turn++;
    this.open = false;
    this.say('');
    this.hold(undefined);
    if (canDraw()) tell({ to: 'hand', want: 0 });
    html.removeAttribute('data-globe-out');
    this.stem.button.setAttribute('aria-expanded', 'false');
    // It was asked for and taken back before it had set off.
    if (!this.out) return void (canDraw() && tell({ to: 'on', name: 'rest' }));
    this.home = this.stem.ball();
    this.mark();
    this.box.inert = true;
    this.stem.dock.inert = false;
    if (focus) this.stem.button.focus(this.how());
    this.stem.behind(false);
    this.carry(0, last);
    if (last) return;
    if (canDraw()) tell({ to: 'on', name: 'rest' });
    void this.leave();
  }
  private small: ReturnType<typeof setTimeout> | undefined;
  /** The column's canvas is asked for its picture before the ball is home, so that it is under it by then. */
  private restSoon(): void {
    clearTimeout(this.small);
    const { fly } = this;
    const left = fly ? fly.start + fly.last * 0.5 - performance.now() : 0;
    this.small = setTimeout(() => !this.open && canDraw() && tell({ to: 'on', name: 'rest' }), Math.max(0, left));
  }
  /** Home. It goes once the column has its own light again: both are one picture, so nobody sees it go. */
  private async leave(): Promise<void> {
    const { turn } = this;
    if (this.lit && !motionStill()) await this.until('rest', HOME);
    if (this.turn !== turn || this.open) return;
    this.away();
    this.out = false;
    this.cover(false);
    this.stem.back();
    setTimeout(() => this.out || !canDraw() || tell({ to: 'clear', name: 'wide' }), 60);
  }
  /** Another page is here, in the same document, and has its globe: this one goes home to it. */
  arrive(): void {
    if (!this.out) return;
    const turn = ++this.turn;
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        if (this.turn === turn) this.hide(undefined, false);
      }),
    );
  }
  /** At once, and with no light of its own any more where the window has become a phone's. */
  drop(whole = false): void {
    this.turn++;
    if (this.open) this.hide(0, false);
    if (this.out) {
      for (const move of this.moves) move.cancel();
      this.fly = undefined;
      this.rests = 0;
      this.out = false;
      this.cover(false);
    }
    html.removeAttribute('data-globe-out');
    if (!whole) return;
    this.canvas?.remove();
    this.canvas = undefined;
    this.light(false);
  }
  private resized(): void {
    if (!this.stem.button.isConnected || !this.laid) return;
    this.build();
    if (this.canvas) this.pane();
    if (!this.out) return;
    this.home = this.stem.ball();
    if (this.fly) return this.launch(this.fly.start);
    this.go(0, performance.now());
    this.launch();
  }

  // ── Hands and keys ────────────────────────────────────────────────────────────────────────────────────────────

  private struck = 0;
  private hold(spot: Spot | undefined, strike = true): void {
    if (same(spot, this.held)) return;
    const before = this.held;
    this.held = spot;
    for (const name of this.names) name.el.toggleAttribute('data-on', Boolean(spot) && same(name.spot, spot));
    const limb = !spot ? -1 : 'root' in spot ? ROOT + spot.root : spot.of;
    this.stem.hold(spot && 'of' in spot ? spot.of : -1);
    if (!this.out || !this.open) return;
    this.go(HAND_MS, performance.now());
    if (!canDraw()) return;
    const nth =
      spot && 'of' in spot && spot.nth !== undefined
        ? this.laid.twigs.findIndex((twig) => same({ of: twig.of, nth: twig.nth }, spot))
        : -1;
    tell({ to: 'bough', at: nth });
    // The one that is pointed at is struck; not again for every name along it, and not by a hand that only sweeps over.
    const was = !before ? -1 : 'root' in before ? ROOT + before.root : before.of;
    const now = performance.now();
    if (strike && limb >= 0 && limb !== was && now - this.struck > 140) {
      this.struck = now;
      this.stem.strike(limb);
    }
  }

  private next: PointerEvent | undefined;
  private point(event: PointerEvent): void {
    // Once a frame is as often as it is seen.
    if (!this.next) requestAnimationFrame(() => this.pointed());
    this.next = event;
  }
  /** The limb under a point of the window, if one is. */
  private limbAt(x: number, y: number): Spot | undefined {
    const { r, limbs, places, roots } = this.laid;
    let [best, spot] = [REACH / r, undefined as Spot | undefined];
    const at: Point = [((x - this.view.x) / r) * (this.flip ? -1 : 1), (y - this.view.y) / r];
    limbs.forEach((limb, i) => {
      const of: Spot | undefined =
        i < places.length ? { of: i } : i >= ROOT && i - ROOT < roots.length ? { root: i - ROOT } : undefined;
      if (!limb || !of || !this.at(of)) return;
      const far = near(at, limb);
      if (far < best) [best, spot] = [far, of];
    });
    return spot;
  }
  private pointed(): void {
    const event = this.next;
    this.next = undefined;
    if (!event || !this.open) return;
    const { clientX: x, clientY: y } = event;
    const target = document.elementFromPoint(x, y);
    const link = target?.closest('.great a');
    const on = link
      ? this.names.find(({ el }) => el === link)?.spot
      : target === this.cross
        ? undefined
        : this.limbAt(x, y);
    this.box.toggleAttribute('data-limb', Boolean(on));
    this.hold(on);
    if (!canDraw() || motionStill()) return;
    const { r } = this.laid;
    const bare = !on && target !== this.cross;
    const side = ((x - this.view.x) / r) * (this.flip ? -1 : 1);
    tell({
      to: 'hand',
      x: side,
      y: (y - this.view.y) / r,
      want: bare ? 1 : 0,
    });
  }
  private away(): void {
    this.next = undefined;
    this.box.removeAttribute('data-limb');
    this.hold(undefined);
    if (canDraw()) tell({ to: 'hand', want: 0 });
  }

  private press(event: MouseEvent): void {
    const target = event.target as Element;
    const link = target.closest<HTMLAnchorElement>('a');
    if (link) return this.follow(link, event);
    const spot = target.closest('button') ? undefined : this.limbAt(event.clientX, event.clientY);
    if (spot) this.at(spot)?.el.click();
    else this.hide();
  }
  /** A name was pressed. The document goes where the page's own links go: a page that Rust drew hears the press itself. */
  private follow(link: HTMLAnchorElement, event: MouseEvent): void {
    if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey || event.button) return;
    const { spot } = this.names.find(({ el }) => el === link)!;
    const url = new URL(link.href);
    this.hold(spot, false);
    this.stem.strike('root' in spot ? ROOT + spot.root : spot.of);
    if (url.pathname + url.search === location.pathname + location.search) {
      if (!url.hash) event.preventDefault();
      return this.hide();
    }
    const place = 'of' in spot ? this.stem.places()[spot.of] : undefined;
    this.stem.head(place?.id, setOf(url.pathname));
    const { __rmhGo, __TSR_ROUTER__ } = window as {
      __rmhGo?: unknown;
      __TSR_ROUTER__?: { navigate(to: { href: string }): Promise<void> };
    };
    if (__rmhGo || !__TSR_ROUTER__ || url.origin !== location.origin) return;
    event.preventDefault();
    const back = () => this.arrive();
    void __TSR_ROUTER__.navigate({ href: url.pathname + url.search + url.hash }).then(back, back);
  }

  /** What was typed so far, under the core. */
  private say(letters: string): void {
    this.letters = letters;
    this.typed.textContent = letters;
    clearTimeout(this.forget);
    if (letters) this.forget = setTimeout(() => this.say(''), 1600);
  }
  private key(event: KeyboardEvent): void {
    if (!this.open || !this.out || event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey) return;
    this.byHand = false;
    const stops = [...this.names.map(({ el }) => el), this.cross];
    const active = stops.indexOf(document.activeElement as HTMLAnchorElement);
    const { key, shiftKey } = event;
    const action = globeKeyAction({
      key,
      shiftKey,
      open: true,
      stops: stops.length,
      active,
    });
    const focus = (el: HTMLElement | undefined) => el?.focus({ preventScroll: true });
    const arrow = {
      ArrowUp: 'up',
      ArrowDown: 'down',
      ArrowLeft: 'left',
      ArrowRight: 'right',
    }[key] as 'up' | 'down' | 'left' | 'right' | undefined;
    if (action.type === 'close') this.hide();
    else if (action.type === 'focus') focus(stops[action.index]);
    else if (arrow) {
      const from = this.names[active]?.spot ?? { of: Math.max(0, this.here()) };
      const { places, twigs, roots } = this.laid;
      const all = {
        places: places.filter((_, of) => this.at({ of })).length,
        under: places.map((_, i) => twigs.filter(({ of }) => of === i).length),
        roots: roots.length,
      };
      const turned = this.flip && arrow === 'left' ? 'right' : this.flip && arrow === 'right' ? 'left' : arrow;
      focus(this.at(walk(all, from, turned))?.el);
    } else if (key === 'Home' || key === 'End') focus(key === 'Home' ? this.names[0]?.el : this.names.at(-1)?.el);
    else if (key === 'Backspace') this.say(this.letters.slice(0, -1));
    else if (key.length === 1 && (key !== ' ' || this.letters)) {
      this.say(this.letters + key);
      // The great names before the small ones.
      const order = [...this.names].sort(
        (a, b) => Number(!a.el.matches('.great__name')) - Number(!b.el.matches('.great__name')),
      );
      focus(
        order[
          find(
            order.map(({ word }) => word),
            this.letters,
          )
        ]?.el,
      );
    } else if (key !== ' ') return;
    event.preventDefault();
  }
}

/**
 * A tiny synthetic DOM and window for the flyover's node tests (jsdom is not installed). It implements exactly what the
 * engine, the plane set, the layers and the hit listener touch: elements with attributes, an inline style that behaves
 * like a browser's (a property written and removed leaves `style=""` behind), a selector matcher for the compound
 * selectors the code uses, `outerHTML` for exact before/after comparison, events, a controllable clock with
 * `requestAnimationFrame` and timers, and recording `ResizeObserver` / `IntersectionObserver`.
 */
import type { DocRect } from '../types';
import type { Probe } from '../planes';

type Listener = (e: unknown) => void;

function camelToKebab(name: string): string {
  return name.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);
}

export class FakeStyle {
  private readonly map = new Map<string, { value: string; priority: string }>();
  constructor(private readonly owner: FakeElement) {
    return new Proxy(this, {
      get: (target, prop, receiver) => {
        if (typeof prop === 'string' && !(prop in target)) return target.getPropertyValue(camelToKebab(prop));
        return Reflect.get(target, prop, receiver) as unknown;
      },
      set: (target, prop, value) => {
        if (typeof prop === 'string' && !(prop in target)) {
          target.setProperty(camelToKebab(prop), String(value));
          return true;
        }
        return Reflect.set(target, prop, value);
      },
    });
  }
  setProperty(name: string, value: string, priority = ''): void {
    if (value === '') {
      this.removeProperty(name);
      return;
    }
    this.map.set(name, { value, priority });
    this.sync();
  }
  getPropertyValue(name: string): string {
    return this.map.get(name)?.value ?? '';
  }
  getPropertyPriority(name: string): string {
    return this.map.get(name)?.priority ?? '';
  }
  removeProperty(name: string): string {
    const old = this.getPropertyValue(name);
    this.map.delete(name);
    this.sync();
    return old;
  }
  get cssText(): string {
    return [...this.map].map(([k, v]) => `${k}: ${v.value}${v.priority ? ' !important' : ''};`).join(' ');
  }
  get size(): number {
    return this.map.size;
  }
  private sync(): void {
    this.owner.attrs.set('style', this.cssText);
  }
}

export class FakeText {
  readonly nodeType = 3;
  parentElement: FakeElement | null = null;
  constructor(public textContent: string) {}
}

const VOID_ATTR_ORDER = ['id', 'class'];

export class FakeElement {
  readonly nodeType = 1;
  readonly attrs = new Map<string, string>();
  readonly childNodes: Array<FakeElement | FakeText> = [];
  parentElement: FakeElement | null = null;
  readonly style: FakeStyle;
  rect: DocRect = { x: 0, y: 0, w: 0, h: 0 };
  /** Probe inputs the tests set. */
  foreign = false;
  contents = false;
  paintsList: string[] = [];
  overflow = 'visible';
  readonly listeners = new Map<string, Set<Listener>>();
  canvasWidth = 300;
  canvasHeight = 150;
  readonly ctx2d = { setTransform: (..._a: number[]) => undefined };

  constructor(
    readonly tagName: string,
    readonly ownerDocument: FakeDocument | null = null,
  ) {
    this.style = new FakeStyle(this);
  }

  get localName(): string {
    return this.tagName.toLowerCase();
  }
  get children(): FakeElement[] {
    return this.childNodes.filter((n): n is FakeElement => n instanceof FakeElement);
  }
  get parentNode(): FakeElement | null {
    return this.parentElement;
  }
  get id(): string {
    return this.attrs.get('id') ?? '';
  }
  get className(): string {
    return this.attrs.get('class') ?? '';
  }
  set className(v: string) {
    this.attrs.set('class', v);
  }
  get dir(): string {
    return this.attrs.get('dir') ?? '';
  }
  get lang(): string {
    return this.attrs.get('lang') ?? '';
  }
  get clientWidth(): number {
    return this.rect.w;
  }
  get width(): number {
    return this.canvasWidth;
  }
  set width(v: number) {
    this.canvasWidth = v;
  }
  get height(): number {
    return this.canvasHeight;
  }
  set height(v: number) {
    this.canvasHeight = v;
  }
  getContext(kind: string): typeof this.ctx2d | null {
    return kind === '2d' ? this.ctx2d : null;
  }
  get classList(): { contains(c: string): boolean; add(c: string): void; remove(c: string): void } {
    const read = (): string[] => this.className.split(/\s+/).filter(Boolean);
    return {
      contains: (c) => read().includes(c),
      add: (c) => {
        if (!read().includes(c)) this.className = [...read(), c].join(' ');
      },
      remove: (c) => {
        this.className = read()
          .filter((x) => x !== c)
          .join(' ');
      },
    };
  }
  get textContent(): string {
    return this.childNodes.map((n) => n.textContent).join('');
  }
  set textContent(v: string) {
    for (const n of this.childNodes) n.parentElement = null;
    this.childNodes.length = 0;
    if (v !== '') this.appendChild(new FakeText(v));
  }

  getAttribute(name: string): string | null {
    return this.attrs.get(name) ?? null;
  }
  setAttribute(name: string, value: string): void {
    this.attrs.set(name, value);
  }
  hasAttribute(name: string): boolean {
    return this.attrs.has(name);
  }
  removeAttribute(name: string): void {
    this.attrs.delete(name);
  }

  appendChild<T extends FakeElement | FakeText>(node: T): T {
    node.parentElement?.removeChild(node);
    node.parentElement = this;
    this.childNodes.push(node);
    return node;
  }
  append(...nodes: Array<FakeElement | FakeText | string>): void {
    for (const n of nodes) this.appendChild(typeof n === 'string' ? new FakeText(n) : n);
  }
  removeChild(node: FakeElement | FakeText): void {
    const i = this.childNodes.indexOf(node);
    if (i >= 0) this.childNodes.splice(i, 1);
    node.parentElement = null;
  }
  remove(): void {
    this.parentElement?.removeChild(this);
  }
  contains(node: unknown): boolean {
    let n: FakeElement | null = node instanceof FakeElement ? node : null;
    while (n) {
      if (n === this) return true;
      n = n.parentElement;
    }
    return false;
  }

  getBoundingClientRect(): { left: number; top: number; right: number; bottom: number; width: number; height: number } {
    const { x, y, w, h } = this.rect;
    return { left: x, top: y, right: x + w, bottom: y + h, width: w, height: h };
  }

  matches(selector: string): boolean {
    return selector.split(',').some((part) => matchesCompound(this, part.trim()));
  }
  closest(selector: string): FakeElement | null {
    if (this.matches(selector)) return this;
    return this.parentElement ? this.parentElement.closest(selector) : null;
  }
  querySelectorAll(selector: string): FakeElement[] {
    const out: FakeElement[] = [];
    const walk = (el: FakeElement): void => {
      for (const c of el.children) {
        if (c.matches(selector)) out.push(c);
        walk(c);
      }
    };
    walk(this);
    return out;
  }
  querySelector(selector: string): FakeElement | null {
    return this.querySelectorAll(selector)[0] ?? null;
  }

  addEventListener(type: string, fn: Listener): void {
    let set = this.listeners.get(type);
    if (!set) this.listeners.set(type, (set = new Set()));
    set.add(fn);
  }
  removeEventListener(type: string, fn: Listener): void {
    this.listeners.get(type)?.delete(fn);
  }

  get outerHTML(): string {
    const attrs = [...this.attrs].sort(([a], [b]) => {
      const ia = VOID_ATTR_ORDER.indexOf(a);
      const ib = VOID_ATTR_ORDER.indexOf(b);
      return (ia < 0 ? 99 : ia) - (ib < 0 ? 99 : ib) || a.localeCompare(b);
    });
    const open = `<${this.localName}${attrs.map(([k, v]) => ` ${k}="${v}"`).join('')}>`;
    const inner = this.childNodes.map((n) => (n instanceof FakeElement ? n.outerHTML : n.textContent)).join('');
    return `${open}${inner}</${this.localName}>`;
  }
}

function matchesCompound(el: FakeElement, compound: string): boolean {
  if (compound === '') return false;
  const re = /^([a-zA-Z][a-zA-Z0-9]*)|^#([\w-]+)|^\.([\w-]+)|^\[([\w-]+)(?:=(?:'([^']*)'|"([^"]*)"|([^\]]*)))?\]/;
  let rest = compound;
  while (rest !== '') {
    const m = re.exec(rest);
    if (!m) return false;
    rest = rest.slice(m[0].length);
    const [, tag, id, cls, attr, v1, v2, v3] = m;
    if (tag !== undefined && el.localName !== tag.toLowerCase()) return false;
    if (id !== undefined && el.id !== id) return false;
    if (cls !== undefined && !el.classList.contains(cls)) return false;
    if (attr !== undefined) {
      const want = v1 ?? v2 ?? v3;
      const have = el.getAttribute(attr);
      if (have === null) return false;
      if (want !== undefined && have !== want) return false;
    }
  }
  return true;
}

export class FakeDocument {
  readonly documentElement: FakeElement;
  readonly body: FakeElement;
  visibilityState: 'visible' | 'hidden' = 'visible';
  readonly listeners = new Map<string, Set<Listener>>();
  constructor() {
    this.documentElement = new FakeElement('HTML', this);
    this.body = new FakeElement('BODY', this);
    this.documentElement.appendChild(this.body);
  }
  createElement(tag: string): FakeElement {
    return new FakeElement(tag.toUpperCase(), this);
  }
  createElementNS(_ns: string, tag: string): FakeElement {
    return new FakeElement(tag.toUpperCase(), this);
  }
  getElementById(id: string): FakeElement | null {
    return this.documentElement.querySelector(`#${id}`);
  }
  querySelector(selector: string): FakeElement | null {
    return this.documentElement.querySelector(selector);
  }
  querySelectorAll(selector: string): FakeElement[] {
    return this.documentElement.querySelectorAll(selector);
  }
  addEventListener(type: string, fn: Listener): void {
    let set = this.listeners.get(type);
    if (!set) this.listeners.set(type, (set = new Set()));
    set.add(fn);
  }
  removeEventListener(type: string, fn: Listener): void {
    this.listeners.get(type)?.delete(fn);
  }
  dispatch(type: string): void {
    for (const fn of [...(this.listeners.get(type) ?? [])]) fn({ type });
  }
}

export class FakeObserver {
  static instances: FakeObserver[] = [];
  readonly targets = new Set<unknown>();
  disconnected = false;
  constructor(readonly callback: (entries: unknown[]) => void) {
    FakeObserver.instances.push(this);
  }
  observe(target: unknown): void {
    this.targets.add(target);
  }
  disconnect(): void {
    this.targets.clear();
    this.disconnected = true;
  }
}
export class FakeRO extends FakeObserver {
  static all: FakeRO[] = [];
  constructor(cb: (entries: unknown[]) => void) {
    super(cb);
    FakeRO.all.push(this);
  }
}
export class FakeIO extends FakeObserver {
  static all: FakeIO[] = [];
  constructor(cb: (entries: unknown[]) => void) {
    super(cb);
    FakeIO.all.push(this);
  }
}

export interface World {
  win: Window;
  doc: FakeDocument;
  fakeWin: FakeWindow;
  /** The current clock, ms. */
  readonly now: number;
  /** Run one animation frame `ms` later (callbacks queued by requestAnimationFrame). */
  frame(ms?: number): void;
  /** Advance the clock, running due timers in order. */
  advance(ms: number): void;
  pendingFrames(): number;
  pendingTimers(): number;
  /** Build a block with a document rect. */
  el(
    tag: string,
    attrs?: Record<string, string>,
    rect?: Partial<DocRect>,
    children?: Array<FakeElement | string>,
  ): FakeElement;
  /** The shell as SiteShell renders it: host, frame with main and its column, margin column, tail. Returns the parts. */
  shell(): { shell: FakeElement; host: FakeElement; tail: FakeElement; main: FakeElement; column: FakeElement };
  probe: Probe;
}

export class FakeWindow {
  innerWidth = 1280;
  innerHeight = 800;
  devicePixelRatio = 1;
  scrollX = 0;
  scrollY = 0;
  readonly navigator: { hardwareConcurrency: number; deviceMemory?: number } = { hardwareConcurrency: 8 };
  location = { search: '', pathname: '/' };
  readonly listeners = new Map<string, Set<Listener>>();
  readonly storage = new Map<string, string>();
  readonly sessionStorage = {
    getItem: (k: string): string | null => this.storage.get(k) ?? null,
    setItem: (k: string, v: string): void => {
      this.storage.set(k, v);
    },
  };
  readonly ResizeObserver = FakeRO;
  readonly IntersectionObserver = FakeIO;
  readonly rafQueue = new Map<number, (t: number) => void>();
  readonly timers = new Map<number, { due: number; fn: () => void }>();
  private nextId = 1;
  clock = 0;
  readonly performance = { now: (): number => this.clock };
  readonly rafCalls: number[] = [];
  customProps: Record<string, string> = {};

  requestAnimationFrame = (cb: (t: number) => void): number => {
    const id = this.nextId++;
    this.rafQueue.set(id, cb);
    this.rafCalls.push(this.clock);
    return id;
  };
  cancelAnimationFrame = (id: number): void => {
    this.rafQueue.delete(id);
  };
  setTimeout = (fn: () => void, ms = 0): number => {
    const id = this.nextId++;
    this.timers.set(id, { due: this.clock + ms, fn });
    return id;
  };
  clearTimeout = (id: number): void => {
    this.timers.delete(id);
  };
  addEventListener(type: string, fn: Listener, _opts?: unknown): void {
    let set = this.listeners.get(type);
    if (!set) this.listeners.set(type, (set = new Set()));
    set.add(fn);
  }
  removeEventListener(type: string, fn: Listener, _opts?: unknown): void {
    this.listeners.get(type)?.delete(fn);
  }
  dispatch(type: string, event: Record<string, unknown> = {}): void {
    for (const fn of [...(this.listeners.get(type) ?? [])]) fn({ type, ...event });
  }
  listenerCount(): number {
    let n = 0;
    for (const set of this.listeners.values()) n += set.size;
    return n;
  }
  getComputedStyle = (): { direction: string; getPropertyValue(name: string): string } => ({
    direction: 'ltr',
    getPropertyValue: (name) => this.customProps[name] ?? '',
  });
  matchMedia = (): { matches: boolean } => ({ matches: false });
}

export function createWorld(): World {
  const doc = new FakeDocument();
  const fw = new FakeWindow();
  FakeObserver.instances.length = 0;
  FakeRO.all.length = 0;
  FakeIO.all.length = 0;
  doc.documentElement.rect = { x: 0, y: 0, w: 1280, h: 800 };

  const world: World = {
    win: fw as unknown as Window,
    doc,
    fakeWin: fw,
    get now() {
      return fw.clock;
    },
    frame(ms = 16) {
      fw.clock += ms;
      const queued = [...fw.rafQueue];
      fw.rafQueue.clear();
      for (const [, cb] of queued) cb(fw.clock);
    },
    advance(ms) {
      const end = fw.clock + ms;
      for (;;) {
        let next: [number, { due: number; fn: () => void }] | null = null;
        for (const entry of fw.timers) if (entry[1].due <= end && (!next || entry[1].due < next[1].due)) next = entry;
        if (!next) break;
        fw.timers.delete(next[0]);
        fw.clock = Math.max(fw.clock, next[1].due);
        next[1].fn();
      }
      fw.clock = end;
    },
    pendingFrames: () => fw.rafQueue.size,
    pendingTimers: () => fw.timers.size,
    el(tag, attrs = {}, rect = {}, children = []) {
      const e = doc.createElement(tag);
      for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
      e.rect = { x: 0, y: 0, w: 0, h: 0, ...rect };
      for (const c of children) e.append(c);
      return e;
    },
    shell() {
      const host = world.el('div', { 'data-flyover-host': '', hidden: '' });
      const column = world.el('div', { 'data-slot': 'site-main-column' }, { x: 260, y: 0, w: 640, h: 4000 });
      const main = world.el('main', { id: 'main-content', class: 'site-main' }, { x: 220, y: 0, w: 720, h: 4000 }, [
        column,
      ]);
      const frame = world.el('div', { class: 'site-shell__frame' }, { x: 0, y: 0, w: 1280, h: 4000 }, [main]);
      const tail = world.el('div', { 'data-flyover-tail': '', hidden: '' });
      const shell = world.el('div', { class: 'vibe-app site-shell' }, { x: 0, y: 0, w: 1280, h: 4000 }, [
        host,
        frame,
        tail,
      ]);
      doc.body.append(shell);
      return { shell, host, tail, main, column };
    },
    probe: {
      rect: (el) => {
        const r = (el as unknown as FakeElement).rect;
        return r.w > 0 && r.h > 0 ? { ...r } : null;
      },
      isContents: (el) => (el as unknown as FakeElement).contents,
      foreignTransform: (el) => (el as unknown as FakeElement).foreign,
      paints: (el) => (el as unknown as FakeElement).paintsList,
      contentBox: (el) => {
        const r = (el as unknown as FakeElement).rect;
        return { left: r.x, right: r.x + r.w, top: r.y, bottom: r.y + r.h };
      },
      overflowVisible: (el) => (el as unknown as FakeElement).overflow === 'visible',
    },
  };
  return world;
}

/** Cast a fake element for code that wants an HTMLElement. */
export const asHTML = (e: FakeElement): HTMLElement => e as unknown as HTMLElement;

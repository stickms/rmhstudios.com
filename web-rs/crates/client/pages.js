/**
 * Moves between the pages drawn by Rust without loading a document (docs/web-rs.md, "Page moves"). The next page's own
 * HTML is fetched and its body takes this one's place, so the stylesheets, the fonts, the compiled code and the planet's
 * canvas stay, and nothing on screen stops.
 *
 * Every page still starts as if it were loaded. It gets an instance of the WebAssembly of its own, and everything that
 * instance hangs on the window goes through its `Realm`, so a page that is left can be put on hold as it stands and
 * taken out again by the back button (what the browser's own cache does for whole documents), or be dropped for good.
 * The code of a page needs to know nothing of this: it hears `pagehide` and `pageshow`, as ever.
 *
 * `scripts/web-rs/client.mjs` puts this file, the glue wasm-bindgen writes and the call of `startPages` in one script.
 */

/* global DOOR */

/** Pages left behind that the back button finds as they were. */
const KEPT = 3;
/** What a page on hold may miss before it is not worth keeping. */
const MISSED = 300;
/** How long a page read ahead of a press is still good for, ms. */
const FRESH = 15000;
/** A page whose answers take longer than this is shown as far as it is, ms. */
const PATIENCE = 120;
/** What must be on the window for less than this is not waited for, ms. */
const SHEETS = 3000;

/** Everything one page's code has on what outlives the page. */
export class Realm {
  /** `on`, `held` (left, and may come back) or `gone`. */
  state = 'on';
  missed = [];
  spoiled = false;
  #heard = [];
  /** Listeners on what is no part of the page and no window either: a media query, the service worker. */
  #asides = [];
  #waits = new Set();
  #beats = new Set();
  #lines = new Set();
  #watched = new Set();

  constructor(win = window) {
    this.win = win;
  }

  /** The browser's own classes that go on by themselves. The glue makes them by these names. */
  makers() {
    const { win } = this;
    const own = (Kind, kept) =>
      Kind &&
      class extends Kind {
        constructor(...args) {
          super(...args);
          kept.add(this);
        }
      };
    const watched = this.#watched;
    return {
      IntersectionObserver: own(win.IntersectionObserver, watched),
      ResizeObserver: own(win.ResizeObserver, watched),
      // One that watches the body would see the pages change.
      MutationObserver:
        win.MutationObserver &&
        class extends win.MutationObserver {
          #of = [];
          constructor(heard) {
            super(heard);
            watched.add(this);
          }
          observe(target, options) {
            this.#of.push([target, options]);
            super.observe(target, options);
          }
          disconnect() {
            this.#of = [];
            super.disconnect();
          }
          rest() {
            super.disconnect();
          }
          again() {
            for (const [target, options] of this.#of) super.observe(target, options);
          }
        },
      WebSocket: own(win.WebSocket, this.#lines),
      EventSource: own(win.EventSource, this.#lines),
      PerformanceObserver: own(win.PerformanceObserver, this.#watched),
    };
  }

  /** Whether a call into this page's code goes ahead. One that must not is kept for later, or forgotten. */
  runs(call, args) {
    if (this.state === 'on') return true;
    if (this.state === 'held') {
      if (this.missed.length < MISSED) this.missed.push([call, args]);
      else this.spoiled = true;
    }
    return false;
  }

  #outlives(target) {
    const { document } = this.win;
    return [this.win, document, document.documentElement, document.body].includes(target);
  }

  listen(target, type, heard, options) {
    target.addEventListener(type, heard, options);
    if (this.#outlives(target)) this.#heard.push({ target, type, heard, options });
    else if (!target.nodeType) this.#asides.push({ target, type, heard, options });
  }

  unlisten(target, type, heard, options) {
    target.removeEventListener(type, heard, options);
    const capture = (of) => (typeof of === 'object' ? Boolean(of?.capture) : Boolean(of));
    const others = (one) =>
      one.target !== target || one.type !== type || one.heard !== heard || capture(one.options) !== capture(options);
    this.#heard = this.#heard.filter(others);
    this.#asides = this.#asides.filter(others);
  }

  every(target, beat, ms) {
    // A beat missed on hold is not made up for.
    const id = target.setInterval(() => this.state === 'on' && beat(), ms);
    this.#beats.add(id);
    return id;
  }

  stopEvery(id) {
    this.#beats.delete(id);
  }

  /** `target.onchange = heard`, which keeps a page as a listener does. */
  tie(target, name, heard) {
    target[name] = heard;
    if (heard && !target.nodeType) this.#asides.push({ target, name });
  }

  later(target, then, ms) {
    const id = target.setTimeout(() => {
      this.#waits.delete(id);
      then();
    }, ms);
    this.#waits.add(id);
    return id;
  }

  /** What a page's own listeners hear when a document is left and when it is back. */
  tell(type) {
    const event = new this.win.PageTransitionEvent(type, { persisted: true });
    for (const { target, type: of, heard } of [...this.#heard]) {
      if (target !== this.win || of !== type) continue;
      try {
        heard.call(this.win, event);
      } catch (error) {
        console.error(error);
      }
    }
  }

  /** Puts the page on hold. False when it cannot be: something in it goes on by itself. */
  hold() {
    this.tell('pagehide');
    if ([...this.#lines].some((line) => line.readyState < 2)) return false;
    this.#lines.clear();
    this.state = 'held';
    for (const watcher of this.#watched) watcher.rest?.();
    for (const { target, type, heard, options } of this.#heard) target.removeEventListener(type, heard, options);
    return true;
  }

  resume() {
    this.state = 'on';
    for (const watcher of this.#watched) watcher.again?.();
    for (const { target, type, heard, options } of this.#heard) target.addEventListener(type, heard, options);
    // As browsers do: the page hears that it is back, and then gets what it missed.
    this.tell('pageshow');
    for (const [call, args] of this.missed.splice(0)) {
      try {
        call(...args);
      } catch (error) {
        console.error(error);
      }
    }
  }

  end() {
    if (this.state === 'gone') return;
    if (this.state === 'on') this.tell('pagehide');
    this.state = 'gone';
    for (const { target, type, heard, options } of this.#heard) target.removeEventListener(type, heard, options);
    for (const { target, name, type, heard, options } of this.#asides) {
      if (name) target[name] = null;
      else target.removeEventListener(type, heard, options);
    }
    for (const id of this.#beats) this.win.clearInterval(id);
    for (const id of this.#waits) this.win.clearTimeout(id);
    for (const line of this.#lines) line.close();
    for (const watcher of this.#watched) watcher.disconnect();
    this.#heard = this.#asides = this.missed = [];
    this.#waits.clear();
    this.#watched.clear();
  }
}

/** Whether a path is one of `patterns` (`/u/:id`), with or without its language in front. */
export function drawnByRust(path, patterns, languages) {
  const named = new RegExp(`^/(?:${languages.join('|')})(?=/|$)`).exec(path);
  const plain = named ? path.slice(named[0].length) || '/' : path;
  const parts = plain.split('/');
  return patterns.some((pattern) => {
    const of = pattern.split('/');
    // `*name`, last, is all that is left.
    const rest = of[of.length - 1]?.[0] === '*';
    return (
      (rest ? parts.length >= of.length : of.length === parts.length) &&
      of.every((part, i) => (part[0] === ':' || part[0] === '*' ? !!parts[i] : part === parts[i]))
    );
  });
}

/** Where a plain press on a link goes, when that is a place of this site and not one on this page. */
export function followed(event, here) {
  if (event.defaultPrevented || event.button || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey)
    return;
  const link = event.target?.closest?.('a[href]');
  if (!link || link.hasAttribute('download') || (link.target && link.target !== '_self')) return;
  // An SVG's link has another kind of `href`.
  if (typeof link.href !== 'string') return;
  const url = new URL(link.href, here);
  if (url.origin !== here.origin) return;
  if (url.hash && url.pathname === here.pathname && url.search === here.search) return;
  return url;
}

/** The parts of a page's head that say what it is, and go with it. */
const SAID =
  'title, meta[name]:not([data-rmh-theme]), meta[property], link[rel="canonical"], link[rel="alternate"], script[type="application/ld+json"], style[data-sheet]';
/** What the server says on `<html>` about the page, and nothing in the browser changes. */
const ROOT = ['data-set', 'data-own-ground'];

const sheetName = (el) =>
  el.localName === 'style'
    ? el.dataset.rmhCss
    : el.hasAttribute('data-rmh-defer')
      ? undefined
      : new URL(el.getAttribute('href'), location.origin).pathname;
const SHEET = 'link[rel="stylesheet"][href], style[data-rmh-css]';

/** Whether a page can take this one's place: the same build, language and reader. */
export function fits(now, next) {
  const of = (doc) =>
    JSON.stringify([
      doc.documentElement.lang,
      doc.documentElement.dir,
      ...['main', 'reading', 'mono'].map((slot) => doc.documentElement.getAttribute(`data-font-${slot}`)),
      ...['site', 'planet'].map((name) => doc.querySelector(`script[data-rmh-${name}]`)?.getAttribute('src') ?? null),
      doc.querySelector('.site-shell')?.getAttribute('data-member') ?? null,
      doc.body.getAttribute('data-hub'),
      Boolean(doc.querySelector('.globe-nav')),
    ]);
  return Boolean(next.querySelector('script[data-rmh-site]')) && of(now) === of(next);
}

/**
 * Starts the page the browser loaded, and moves from there.
 *
 * `makePage(realm, moves)` gives a page's code: a function that starts it on the document as it stands.
 */
/**
 * A way in (`pages/door.rs`) does nothing without the compiled code, and a browser may have WebAssembly switched off or
 * lose the file on its way. Such a browser gets `door.js`, plain JavaScript, whose file name the build puts in `DOOR`.
 */
function plainDoor() {
  const stage = document.querySelector('.sd-stage');
  if (!stage || stage.hasAttribute('data-plain')) return;
  stage.setAttribute('data-plain', '');
  const script = document.createElement('script');
  script.src = new URL(DOOR, import.meta.url);
  document.head.append(script);
}

export function startPages(makePage) {
  // For the compiled code, when a part of it does not come (`door_lost`, `ui/src/browser/mod.rs`).
  window.__rmhPlainDoor = plainDoor;
  if (typeof WebAssembly !== 'object') return plainDoor();
  const { documentElement: root, body } = document;
  let count = Number(history.state?.rmhPage) || Date.now();
  const open = (id, url) => ({ id, url, realm: new Realm(), top: 0, left: 0, sheets: null });
  let page = open(count, location.href);
  /** The pages on hold, the one left last at the end. */
  const kept = [];
  /** The one move under way. */
  let going = null;
  let patterns = [];
  let languages = [];

  const mark = (state) => ({ ...(state && typeof state === 'object' ? state : null), rmhPage: page.id });
  const start = (of) => {
    const run = makePage(of.realm, {
      // `location.assign`, but another window's.
      assign: (to, url) => (to === location ? go(url) : to.assign(url)),
      push: (to, state, title, url) => to.pushState(mark(state), title, url),
      replace: (to, state, title, url) => {
        to.replaceState(mark(state), title, url);
        page.url = location.href;
      },
    });
    return run().then(
      () => {
        of.started = true;
      },
      (error) => {
        console.error(error);
        plainDoor();
      },
    );
  };

  // ── The head ──────────────────────────────────────────────────────────────────────────────────────────────────

  function partsGone() {
    const part = 'link[data-rmh-part]';
    if (!document.head.querySelector(part)) return;
    return new Promise((done) => {
      const look = () => document.head.querySelector(part) || stop();
      const watch = new MutationObserver(look);
      const late = setTimeout(stop, SHEETS);
      function stop() {
        watch.disconnect();
        clearTimeout(late);
        done();
      }
      watch.observe(document.head, { childList: true });
    });
  }

  /** Puts the next page's stylesheets beside this one's, switched off, and waits until they are here. */
  async function readSheets(next) {
    // On a first visit this page may have only its own part of a sheet (`critical.rs`). The next one needs the rest.
    await partsGone();
    const have = new Map([...document.head.querySelectorAll(SHEET)].map((el) => [sheetName(el), el]));
    const wanted = [];
    const waits = [];
    let after = null;
    for (const el of next.head.querySelectorAll(SHEET)) {
      const name = sheetName(el);
      if (!name) continue;
      let mine = have.get(name);
      if (!mine) {
        mine = document.createElement('link');
        mine.rel = 'stylesheet';
        mine.media = 'not all';
        waits.push(
          new Promise((done) => {
            mine.onload = mine.onerror = done;
          }),
        );
        mine.href = el.getAttribute('href') ?? el.dataset.rmhCss;
        if (after) after.after(mine);
        else document.head.append(mine);
        have.set(name, mine);
      }
      wanted.push(name);
      after = mine;
    }
    if (waits.length) await Promise.race([Promise.all(waits), new Promise((done) => setTimeout(done, SHEETS))]);
    return wanted;
  }

  function putSheets(wanted) {
    for (const el of document.head.querySelectorAll(SHEET)) {
      const name = sheetName(el);
      if (!name) continue;
      const media = wanted.includes(name) ? 'all' : 'not all';
      if ((el.media || 'all') !== media) el.media = media;
    }
  }

  function sheetsNow() {
    return [...document.head.querySelectorAll(SHEET)]
      .filter((el) => sheetName(el) && el.media !== 'not all')
      .map(sheetName);
  }

  /** What says which page this is: taken from the document, or put there. */
  function takeSaid() {
    const said = [...document.head.querySelectorAll(SAID)];
    const scroll = root.style;
    const own = ['--own-h', '--own-c'].map((name) => [name, scroll.getPropertyValue(name)]);
    return {
      said,
      root: ROOT.map((name) => [name, root.getAttribute(name)]),
      own,
      body: [...body.attributes].map(({ name, value }) => [name, value]),
    };
  }

  function putSaid(of) {
    for (const el of document.head.querySelectorAll(SAID)) el.remove();
    document.head.append(...of.said);
    for (const [name, value] of of.root) {
      if (value === null) root.removeAttribute(name);
      else if (root.getAttribute(name) !== value) root.setAttribute(name, value);
    }
    for (const [name, value] of of.own) {
      if (value) root.style.setProperty(name, value);
      else root.style.removeProperty(name);
    }
    for (const { name } of [...body.attributes]) if (!of.body.some(([own]) => own === name)) body.removeAttribute(name);
    for (const [name, value] of of.body) if (body.getAttribute(name) !== value) body.setAttribute(name, value);
  }

  const readSaid = (next) => ({
    said: [...next.head.querySelectorAll(SAID)].map((el) => document.adoptNode(el)),
    root: ROOT.map((name) => [name, next.documentElement.getAttribute(name)]),
    own: ['--own-h', '--own-c'].map((name) => [name, next.documentElement.style.getPropertyValue(name)]),
    body: [...next.body.attributes].map(({ name, value }) => [name, value]),
  });

  // ── Leaving and arriving ──────────────────────────────────────────────────────────────────────────────────────

  /** What says a page's name to a screen reader. It stays, or it would say nothing. */
  const said = document.createElement('div');
  said.className = 'sr-only';
  said.setAttribute('role', 'status');
  said.setAttribute('aria-live', 'polite');

  const stays = (node) => node === said || node.dataset?.rmhStays !== undefined;
  /** The boxes of this page that were scrolled. Asking each where it stands would lay the page out. */
  let moved = new Set();
  /** Where they stand: taking a box out of the document forgets it. */
  const scrolled = () => [...moved].filter((el) => body.contains(el)).map((el) => [el, el.scrollTop, el.scrollLeft]);

  function drop(old) {
    old.realm.end();
    // For the scripts that are every page's, and what they have on this one.
    document.dispatchEvent(new CustomEvent('rmh:gone', { detail: old.nodes }));
  }

  /** Puts this page aside, and keeps it for the back button where that is possible. */
  function leave() {
    window.__rmhMoved = true;
    document.dispatchEvent(new CustomEvent('rmh:leave'));
    const { realm } = page;
    page.top = scrollY;
    page.left = scrollX;
    page.boxes = scrolled();
    moved = new Set(page.boxes.map(([el]) => el));
    const keep = page.started && !page.partial && !body.querySelector('[data-no-keep]') && realm.hold();
    page.sheets = sheetsNow();
    page.said = takeSaid();
    page.nodes = [...body.childNodes].filter((node) => !stays(node));
    kept.push(page);
    if (!keep) drop(kept.pop());
    while (kept.length > KEPT) drop(kept.shift());
  }

  /** Puts a page in the document. It only writes: whatever asks where something is lays the page out, and that must
   * happen once. */
  function show(next) {
    page = next;
    moved = new Set((next.boxes ?? []).map(([el]) => el));
    // First the old page, then the sheets: taking away what has the keyboard brings the page's styles up to date, and that
    // would be the old page in the new one's. From its end: what follows a node that goes is styled again.
    // (Its space may stay for a moment, over the next one's: lib/planet/space/space.ts takes it away.)
    for (const node of [...body.childNodes].reverse())
      if (!stays(node) && node.dataset?.rmhLingers === undefined) node.remove();
    putSheets(next.sheets);
    putSaid(next.said);
    body.prepend(...next.nodes);
    next.nodes = null;
    next.said = null;
    // Twice the same title is said twice.
    said.textContent = '';
    setTimeout(() => {
      said.textContent = document.title;
    }, 100);
  }

  /** The small script at the top of the body, for what the reader's theme asks of it. One that came as text does not run
   * by itself. The head's own (`#rmh-prepaint`) has nothing left to do: what it wrote is on `<html>`, which stays. */
  function prepaint() {
    const from = body.querySelector(':scope > script');
    if (!from || from.src || from.type) return;
    const script = document.createElement('script');
    script.textContent = from.textContent;
    body.append(script);
    script.remove();
  }

  /** The page is in its place: where it stands, and what has the keyboard. */
  function arrive(url, back) {
    const at = url.hash && document.getElementById(decodeURIComponent(url.hash.slice(1)));
    if (back) scrollTo({ top: back.top, left: back.left, behavior: 'instant' });
    else if (at) at.scrollIntoView({ behavior: 'instant' });
    else scrollTo({ top: 0, left: 0, behavior: 'instant' });
    if (!back) {
      // Nothing has the keyboard once its page is gone. The next Tab starts at the page's top.
      const main = body.querySelector('main');
      if (main) {
        if (!main.hasAttribute('tabindex')) main.tabIndex = -1;
        main.focus({ preventScroll: true });
      }
    }
    document.dispatchEvent(new CustomEvent('rmh:page'));
    const bar = document.querySelector('meta[name="theme-color"][data-rmh-theme]');
    if (bar && root.dataset.set) bar.content = getComputedStyle(root).backgroundColor;
  }

  // ── The next page ─────────────────────────────────────────────────────────────────────────────────────────────

  const ahead = new Map();

  /** Asks for a page. `early` hears what there is of one whose answers are slow. */
  function read(url, signal) {
    const asked = { at: Date.now(), text: '', done: null, early: null };
    asked.done = (async () => {
      const answer = await fetch(url, { signal, headers: { accept: 'text/html' }, credentials: 'same-origin' });
      if (!answer.headers.get('server-timing')?.startsWith('rust')) {
        void answer.body?.cancel();
        return null;
      }
      const reader = answer.body.pipeThrough(new TextDecoderStream()).getReader();
      let slow;
      for (;;) {
        const { done, value } = await reader.read();
        clearTimeout(slow);
        if (done) break;
        asked.text += value;
        slow = setTimeout(() => {
          asked.slow = true;
          asked.early?.();
        }, PATIENCE);
      }
      return { text: asked.text, url: new URL(answer.url) };
    })();
    asked.done.catch(() => {});
    return asked;
  }

  const plain = (url) => url.href.slice(0, url.href.length - url.hash.length);
  function readAhead(url) {
    const name = plain(url);
    const old = ahead.get(name);
    if ((old && Date.now() - old.at < FRESH) || !ours(url) || name === plain(new URL(location.href))) return;
    ahead.clear();
    ahead.set(name, read(name));
  }

  const ours = (url) => url.origin === location.origin && drawnByRust(url.pathname, patterns, languages);
  const load = (url, replace) => (replace ? location.replace(url.href) : location.assign(url.href));

  /** Goes to an address: here if it is a page of this kind, and as the browser does otherwise. */
  function go(to, { replace = false } = {}) {
    const url = new URL(to, location.href);
    if (!ours(url) || window.__rmhStay) return load(url, replace);
    void move(url, replace ? 'replace' : 'push');
  }

  /** Whoever draws the way from page to page (lib/planet/space) may take a moment to move this one out. */
  function gone() {
    const wait = [];
    document.dispatchEvent(new CustomEvent('rmh:out', { detail: { wait } }));
    return Promise.all(wait);
  }

  async function move(url, how, back) {
    going?.abort();
    const mine = (going = new AbortController());
    const late = () => mine.signal.aborted;
    const name = plain(url);
    document.dispatchEvent(
      new CustomEvent('rmh:go', { detail: { url: url.href, back: Boolean(back), top: back?.top ?? 0 } }),
    );
    const early = ahead.get(name);
    ahead.clear();
    const asked = early && Date.now() - early.at < FRESH ? early : read(name, mine.signal);
    /** The page as far as it is, if that is already shown. */
    let part = null;
    const parse = (text) => new DOMParser().parseFromString(text, 'text/html');

    const place = async (next, to, partial) => {
      const [sheets] = await Promise.all([readSheets(next), gone()]);
      if (late()) return false;
      leave();
      const id = back?.id ?? ++count;
      const of = { ...open(id, to.href), sheets, said: readSaid(next), partial };
      of.nodes = [...next.body.childNodes].map((node) => document.adoptNode(node));
      if (how === 'push') history.pushState({ rmhPage: id }, '', to.href);
      else history.replaceState({ ...history.state, rmhPage: id }, '', to.href);
      show(of);
      prepaint();
      arrive(to, back);
      return true;
    };

    const slowly = async () => {
      if (part || late()) return;
      const next = parse(asked.text);
      if (!next.querySelector('main') || !fits(document, next)) return;
      part = place(next, url, true);
    };
    asked.early = () => void slowly();
    if (asked.slow) void slowly();

    let answer;
    try {
      answer = await asked.done;
    } catch {
      if (!late()) load(url, how === 'replace' || part);
      return;
    }
    if (late()) return;
    asked.early = null;
    if (!answer) return load(url, how === 'replace' || part);
    const next = parse(answer.text);
    const to = new URL(answer.url.href);
    to.hash = url.hash;
    if (!fits(document, next)) return load(to, how === 'replace' || part);
    if (part && (await part)) {
      if (late()) return;
      // The frame stands. What was waited for goes in, and what comes after it.
      const from = next.querySelector('main');
      const main = body.querySelector('main');
      main.replaceChildren(...[...from.childNodes].map((node) => document.adoptNode(node)));
      const has = new Set([...body.children].map((el) => el.id || el.getAttribute('src')).filter(Boolean));
      for (const el of [...next.body.children]) {
        const id = el.id || el.getAttribute('src');
        if (id && !has.has(id)) body.append(document.adoptNode(el));
      }
      page.partial = false;
      if (back) scrollTo({ top: back.top, left: back.left, behavior: 'instant' });
      document.dispatchEvent(new CustomEvent('rmh:page', { detail: { filled: true } }));
    } else if (!(await place(next, to, false))) return;
    going = null;
    runScripts();
    // The page is seen first, and then it starts.
    const now = page;
    requestAnimationFrame(() => setTimeout(() => page === now && start(now)));
  }

  /** The scripts of this page that no page before it had. */
  const ran = new Set([...document.scripts].map((el) => el.src).filter(Boolean));
  function runScripts() {
    for (const el of body.querySelectorAll('script[type="module"][src]')) {
      if (ran.has(el.src)) continue;
      ran.add(el.src);
      const script = document.createElement('script');
      script.type = 'module';
      script.src = el.src;
      el.replaceWith(script);
    }
  }

  /** The back button and its fellow: the page as it was left, or the page anew. */
  async function restore(id, url) {
    going?.abort();
    going = null;
    const place = () => kept.findIndex((one) => one.id === id && !one.realm.spoiled);
    if (place() < 0) {
      const old = kept.find((one) => one.id === id) ?? tops.get(id);
      return move(url, 'replace', { id, top: old?.top ?? 0, left: old?.left ?? 0 });
    }
    const mine = (going = new AbortController());
    document.dispatchEvent(
      new CustomEvent('rmh:go', { detail: { url: url.href, back: true, top: kept[place()].top } }),
    );
    await gone();
    if (mine.signal.aborted) return;
    going = null;
    const [next] = kept.splice(place(), 1);
    leave();
    show(next);
    page.url = url.href;
    for (const [el, top, left] of next.boxes ?? []) el.scrollTo({ top, left, behavior: 'instant' });
    arrive(url, next);
    next.realm.resume();
  }
  /** Where the pages stood that are not kept. */
  const tops = new Map();

  // ── Hands ─────────────────────────────────────────────────────────────────────────────────────────────────────

  function follow(event) {
    if (window.__rmhStay) return;
    const url = followed(event, new URL(location.href));
    if (!url || !ours(url)) return;
    event.preventDefault();
    void move(url, url.href === location.href ? 'replace' : 'push');
  }

  let over;
  function hover(event) {
    clearTimeout(over);
    const saving = navigator.connection?.saveData;
    const url = event.pointerType !== 'touch' && !saving && followed({ target: event.target }, new URL(location.href));
    if (url) over = setTimeout(readAhead, 90, url);
  }

  async function listen() {
    // First on the window for `popstate`, so that a page never hears of another's step; last for a press.
    window.addEventListener(
      'popstate',
      (event) => {
        if (window.__rmhStay) return;
        const url = new URL(location.href);
        const id = event.state?.rmhPage;
        // Back at this page while it was on its way out: it comes in again.
        if (id === page.id && going) {
          going.abort();
          going = null;
          return void document.dispatchEvent(new CustomEvent('rmh:page'));
        }
        // A place on this page, or a step the page made itself.
        if (id === page.id || (id === undefined && url.pathname === new URL(page.url).pathname)) return;
        event.stopImmediatePropagation();
        tops.set(page.id, { top: scrollY, left: scrollX });
        if (id === undefined) return void move(url, 'replace');
        void restore(id, url);
      },
      true,
    );
    const answer = await fetch('/assets/rs/pages.json');
    if (!answer.ok) return;
    const lists = await answer.json();
    const member = document.querySelector('.site-shell')?.hasAttribute('data-member');
    patterns = [...lists.pages, ...(member ? lists.members : lists.visitors)];
    ({ languages } = lists);
    history.replaceState(mark(history.state), '');
    history.scrollRestoration = 'manual';
    // Leaving for a page that loads whole, the browser puts this one back where it stood.
    window.addEventListener('pagehide', () => {
      history.scrollRestoration = 'auto';
    });
    window.addEventListener('pageshow', (event) => {
      if (event.persisted) history.scrollRestoration = 'manual';
    });
    document.addEventListener('scroll', (event) => event.target !== document && moved.add(event.target), {
      passive: true,
      capture: true,
    });
    window.addEventListener('click', follow);
    document.addEventListener('pointerover', hover, { passive: true });
    document.addEventListener(
      'pointerdown',
      (event) => {
        const url = !event.button && followed({ target: event.target }, new URL(location.href));
        if (url) readAhead(url);
      },
      { passive: true, capture: true },
    );
    body.append(said);
    // Chrome read every page a hand came near as a document. These are read above.
    const rules = document.querySelector('script[type="speculationrules"]');
    if (rules) {
      const spare = document.createElement('script');
      spare.type = 'speculationrules';
      const set = JSON.parse(rules.textContent);
      const at = (path) => [path, `/:lang(${languages.join('|')})${path === '/' ? '' : path}`];
      set.prefetch?.[0]?.where?.and?.push({ not: { href_matches: patterns.flatMap(at) } });
      spare.textContent = JSON.stringify(set);
      rules.replaceWith(spare);
    }
  }

  /** For the site's own small scripts (`lib/rust-pages/go.ts`). */
  window.__rmhGo = go;
  const ready = start(page);
  void listen().catch(() => {});
  return ready;
}

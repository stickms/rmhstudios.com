/** How a page drawn by Rust takes another's place (web-rs/crates/client/pages.js). In a browser: testing/e2e/page-moves.mjs. */
import { describe, expect, it, vi } from 'vitest';

import { drawnByRust, fits, followed, Realm } from '../../../web-rs/crates/client/pages.js';

class PageTransitionEvent extends Event {
  persisted: boolean;
  constructor(type: string, init: { persisted: boolean }) {
    super(type);
    this.persisted = init.persisted;
  }
}
/** As much of a window as a page's code has listeners on. */
function openWindow(more = {}) {
  const document = Object.assign(new EventTarget(), { documentElement: new EventTarget(), body: new EventTarget() });
  const timers = { setInterval, clearInterval };
  const win = Object.assign(new EventTarget(), { document, PageTransitionEvent, ...timers, ...more });
  return { win, document, realm: new Realm(win as never) };
}

describe('a page’s realm', () => {
  it('takes its listeners off the window when the page is left, and puts them back when it returns', () => {
    const { document, realm } = openWindow();
    const heard = vi.fn();
    realm.listen(document, 'rmh:x', heard, false);
    document.dispatchEvent(new Event('rmh:x'));
    expect(realm.hold()).toBe(true);
    document.dispatchEvent(new Event('rmh:x'));
    expect(heard).toHaveBeenCalledTimes(1);
    realm.resume();
    document.dispatchEvent(new Event('rmh:x'));
    expect(heard).toHaveBeenCalledTimes(2);
    realm.end();
    document.dispatchEvent(new Event('rmh:x'));
    expect(heard).toHaveBeenCalledTimes(2);
  });

  it('tells the page as a browser does, and only the page itself', () => {
    const { win, realm } = openWindow();
    const told: string[] = [];
    const tell = (event: Event) => told.push(`${event.type} ${(event as PageTransitionEvent).persisted}`);
    for (const type of ['pagehide', 'pageshow']) realm.listen(win, type, tell, false);
    const other = vi.fn();
    win.addEventListener('pagehide', other);
    realm.hold();
    realm.resume();
    expect(told).toEqual(['pagehide true', 'pageshow true']);
    expect(other).not.toHaveBeenCalled();
    win.removeEventListener('pagehide', other);
  });

  it('gives a held page what it missed, in order, and forgets it for a page that is gone', () => {
    const { win, realm } = openWindow();
    const did: number[] = [];
    const real = (n: number) => {
      if (realm.runs(real, [n])) did.push(n);
    };
    realm.hold();
    real(1);
    real(2);
    expect(did).toEqual([]);
    // A page that had not started its stream yet would otherwise open it twice: for this, and as it is back.
    realm.listen(win, 'pageshow', () => did.push(0), false);
    realm.resume();
    expect(did).toEqual([0, 1, 2]);
    realm.end();
    real(3);
    expect(did).toEqual([0, 1, 2]);
  });

  it('does not keep a page that missed too much', () => {
    const { realm } = openWindow();
    realm.hold();
    for (let i = 0; i < 400; i++) realm.runs(() => {}, []);
    expect(realm.spoiled).toBe(true);
  });

  it('stops what repeats, and closes what is open', () => {
    vi.useFakeTimers();
    const lines: { closed: boolean }[] = [];
    class Line {
      readyState = 1;
      closed = false;
      constructor() {
        lines.push(this);
      }
      close() {
        this.closed = true;
      }
    }
    const { win, realm } = openWindow({ EventSource: Line, setInterval, clearInterval });
    const beat = vi.fn();
    realm.every(win, beat, 100);
    vi.advanceTimersByTime(250);
    expect(beat).toHaveBeenCalledTimes(2);
    const Made = realm.makers().EventSource!;
    void new Made('/x');
    // A line still open after `pagehide` would go on for a page nobody sees.
    expect(realm.hold()).toBe(false);
    realm.end();
    vi.advanceTimersByTime(500);
    expect(beat).toHaveBeenCalledTimes(2);
    expect(lines[0]!.closed).toBe(true);
    vi.useRealTimers();
  });
});

describe('which links move', () => {
  const patterns = ['/', '/games', '/u/:id', '/u/:id/post/:post'];
  it.each([
    ['/', true],
    ['/games', true],
    ['/es', true],
    ['/es/games', true],
    ['/u/ana', true],
    ['/u/ana/post/4', true],
    ['/u/', false],
    ['/games/altair', false],
    ['/est/games', false],
    ['/altair', false],
  ])('%s: %s', (path, is) => expect(drawnByRust(path, patterns, ['es', 'fr'])).toBe(is));

  /** A press on something in a link with these attributes. */
  const press = (attributes: Record<string, string>, more = {}) => {
    const here = new URL('https://rmhstudios.com/games?a=1');
    const link = {
      href: new URL(attributes.href!, here).href,
      target: attributes.target ?? '',
      hasAttribute: (name: string) => name in attributes,
    };
    return followed({ target: { closest: () => link }, button: 0, ...more } as never, here)?.pathname;
  };
  it('leaves everything that is not a plain press to the browser', () => {
    expect(press({ href: '/news' })).toBe('/news');
    expect(press({ href: '/news' }, { ctrlKey: true })).toBeUndefined();
    expect(press({ href: '/news' }, { defaultPrevented: true })).toBeUndefined();
    expect(press({ href: '/news', target: '_blank' })).toBeUndefined();
    expect(press({ href: '/news', download: '' })).toBeUndefined();
    expect(press({ href: 'https://example.com/news' })).toBeUndefined();
    expect(press({ href: '/games?a=1#top' })).toBeUndefined();
    expect(press({ href: '/games?a=2#top' })).toBe('/games');
  });
});

describe('a page that can take this one’s place', () => {
  const page = (lang: string, member: string | null, js: string | null = '/a.js') => {
    const element = (attributes: Record<string, string | null>) => ({
      ...attributes,
      getAttribute: (name: string) => attributes[name] ?? null,
    });
    const parts: Record<string, unknown> = {
      'script[data-rmh-site]': js && element({ src: js }),
      '.site-shell': element({ 'data-member': member }),
      '.globe-nav': element({}),
    };
    return {
      documentElement: element({ lang, dir: 'ltr' }),
      body: element({}),
      querySelector: (selector: string) => parts[selector] ?? null,
    } as never;
  };
  it('is of the same build, language and reader', () => {
    const now = page('en', null);
    expect(fits(now, page('en', null))).toBe(true);
    expect(fits(now, page('es', null))).toBe(false);
    expect(fits(now, page('en', '1'))).toBe(false);
    expect(fits(now, page('en', null, '/b.js'))).toBe(false);
    expect(fits(now, page('en', null, null))).toBe(false);
  });
});

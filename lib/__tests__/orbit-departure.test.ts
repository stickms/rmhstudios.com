import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { installOrbitDeparture } from '@/lib/orbit-transition';

type Info = { fromLocation?: { pathname: string }; toLocation: { pathname: string }; pathChanged: boolean };

function fakeRouter() {
  const subs = new Map<string, ((info: Info) => void)[]>();
  return {
    subscribe(event: string, fn: (info: Info) => void) {
      subs.set(event, [...(subs.get(event) ?? []), fn]);
      return () => subs.set(event, (subs.get(event) ?? []).filter((f) => f !== fn));
    },
    emit(event: string, info: Info) {
      (subs.get(event) ?? []).forEach((fn) => fn(info));
    },
  };
}

const move = (from: string, to: string): Info => ({
  fromLocation: { pathname: from },
  toLocation: { pathname: to },
  pathChanged: from !== to,
});

function fakeDocument() {
  const attrs = new Map<string, string>();
  const html = {
    getAttribute: (k: string) => attrs.get(k) ?? null,
    setAttribute: (k: string, v: string) => void attrs.set(k, v),
    removeAttribute: (k: string) => void attrs.delete(k),
    hasAttribute: (k: string) => attrs.has(k),
  };
  const links = ['/', '/news', '/store'].map((href) => ({ getAttribute: () => href }));
  return {
    documentElement: html,
    startViewTransition: () => ({}),
    querySelector: (sel: string) => (sel === '.site-shell' ? {} : null),
    querySelectorAll: () => links,
    getElementById: () => null,
  };
}

describe('the orbit departure', () => {
  let doc: ReturnType<typeof fakeDocument>;
  beforeEach(() => {
    doc = fakeDocument();
    vi.stubGlobal('document', doc);
    vi.stubGlobal('window', { matchMedia: () => ({ matches: false }) });
    vi.stubGlobal('CSS', { supports: () => true });
  });
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('marks the page as leaving at the click and clears the mark at the commit', () => {
    const router = fakeRouter();
    const off = installOrbitDeparture(router);
    router.emit('onBeforeNavigate', move('/news', '/store'));
    expect(doc.documentElement.getAttribute('data-orbit-leaving')).toBe('orbit-next');
    router.emit('onLoad', move('/news', '/store'));
    expect(doc.documentElement.hasAttribute('data-orbit-leaving')).toBe(false);
    router.emit('onBeforeNavigate', move('/store', '/'));
    expect(doc.documentElement.getAttribute('data-orbit-leaving')).toBe('orbit-prev');
    off();
    expect(doc.documentElement.hasAttribute('data-orbit-leaving')).toBe(false);
  });

  it('does nothing under Still, or for a move that is not between places', () => {
    const router = fakeRouter();
    installOrbitDeparture(router);
    router.emit('onBeforeNavigate', move('/news', '/news'));
    expect(doc.documentElement.hasAttribute('data-orbit-leaving')).toBe(false);
    doc.documentElement.setAttribute('data-jelly-motion', 'still');
    router.emit('onBeforeNavigate', move('/news', '/store'));
    expect(doc.documentElement.hasAttribute('data-orbit-leaving')).toBe(false);
  });
});

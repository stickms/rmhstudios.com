// @vitest-environment node
import { afterEach, describe, expect, it, vi } from 'vitest';
import { idleAllowedByPref, idlePreconditionsOk, typingInProgress } from '../preconditions';

// The preconditions read these environment probes; none of them is under test here.
vi.mock('@/lib/appearance/prefs', () => ({ motionStill: () => false }));
vi.mock('@/lib/low-end', () => ({ isLowEndCapability: () => false }));
let storedPref: string | null = null;
vi.mock('@/lib/core/persist', () => ({ readString: () => storedPref }));
vi.mock('@/lib/network-quality', () => ({ prefersLessData: () => false }));

class FakeElement {
  tagName = 'DIV';
  type = '';
  value = '';
  textContent = '';
  isContentEditable = false;
  constructor(init: Partial<FakeElement> = {}) {
    Object.assign(this, init);
  }
}

function setup(activeElement: unknown, coarse = false): void {
  vi.stubGlobal('HTMLElement', FakeElement);
  vi.stubGlobal('document', { activeElement });
  vi.stubGlobal('matchMedia', (q: string) => ({ matches: coarse && q === '(pointer: coarse)' }));
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('typingInProgress', () => {
  it('no focused element -> false', () => {
    setup(null);
    expect(typingInProgress()).toBe(false);
  });

  it('focused element that is not an HTMLElement -> false', () => {
    setup({ tagName: 'INPUT', type: 'text', value: 'abc' });
    expect(typingInProgress()).toBe(false);
  });

  it('SELECT -> true', () => {
    setup(new FakeElement({ tagName: 'SELECT' }));
    expect(typingInProgress()).toBe(true);
  });

  it('INPUT type checkbox with value "on" -> false', () => {
    setup(new FakeElement({ tagName: 'INPUT', type: 'checkbox', value: 'on' }));
    expect(typingInProgress()).toBe(false);
  });

  it('empty INPUT type search, fine pointer -> false', () => {
    setup(new FakeElement({ tagName: 'INPUT', type: 'search' }));
    expect(typingInProgress()).toBe(false);
  });

  it('INPUT type search with text -> true', () => {
    setup(new FakeElement({ tagName: 'INPUT', type: 'search', value: 'abc' }));
    expect(typingInProgress()).toBe(true);
  });

  it('INPUT type password with text -> true', () => {
    setup(new FakeElement({ tagName: 'INPUT', type: 'password', value: 'secret' }));
    expect(typingInProgress()).toBe(true);
  });

  it('empty TEXTAREA, coarse pointer -> true', () => {
    setup(new FakeElement({ tagName: 'TEXTAREA' }), true);
    expect(typingInProgress()).toBe(true);
  });

  it('empty TEXTAREA, fine pointer -> false', () => {
    setup(new FakeElement({ tagName: 'TEXTAREA' }));
    expect(typingInProgress()).toBe(false);
  });

  it('contenteditable DIV with no text -> false', () => {
    setup(new FakeElement({ tagName: 'DIV', isContentEditable: true }));
    expect(typingInProgress()).toBe(false);
  });

  it('contenteditable DIV with text -> true', () => {
    setup(new FakeElement({ tagName: 'DIV', isContentEditable: true, textContent: 'hello' }));
    expect(typingInProgress()).toBe(true);
  });
});

describe('idlePreconditionsOk', () => {
  function setupPage(visibilityState: string, focused: boolean, media: unknown[] = []): void {
    vi.stubGlobal('HTMLElement', FakeElement);
    vi.stubGlobal('document', {
      visibilityState,
      hasFocus: () => focused,
      activeElement: null,
      fullscreenElement: null,
      documentElement: { clientWidth: 1280, clientHeight: 800, classList: { contains: () => false } },
      querySelectorAll: () => media,
    });
    vi.stubGlobal('matchMedia', () => ({ matches: false }));
    vi.stubGlobal('navigator', {});
  }

  it('passes in a visible window with focus', () => {
    setupPage('visible', true);
    expect(idlePreconditionsOk()).toBe(true);
  });

  it('passes in a visible window without focus', () => {
    setupPage('visible', false);
    expect(idlePreconditionsOk()).toBe(true);
  });

  it('fails in a hidden document with focus', () => {
    setupPage('hidden', true);
    expect(idlePreconditionsOk()).toBe(false);
  });

  it('fails in a hidden document without focus', () => {
    setupPage('hidden', false);
    expect(idlePreconditionsOk()).toBe(false);
  });

  const film = { tagName: 'VIDEO', paused: false, ended: false, muted: true, loop: true, controls: false };

  it('passes while a silent looping film with no controls plays behind the page', () => {
    setupPage('visible', true, [film]);
    expect(idlePreconditionsOk()).toBe(true);
  });

  it.each([
    ['a video with sound', { ...film, muted: false }],
    ['a video that does not loop', { ...film, loop: false }],
    ['a video with controls', { ...film, controls: true }],
    ['audio', { ...film, tagName: 'AUDIO' }],
  ])('fails while %s plays', (_name, el) => {
    setupPage('visible', true, [el]);
    expect(idlePreconditionsOk()).toBe(false);
  });

  it('passes when the only media is paused or has ended', () => {
    setupPage('visible', true, [
      { ...film, muted: false, paused: true },
      { ...film, loop: false, ended: true },
    ]);
    expect(idlePreconditionsOk()).toBe(true);
  });
});

describe('idleAllowedByPref', () => {
  afterEach(() => {
    storedPref = null;
  });

  it('is off when the visitor switched it off, even in a driven browser opt-in', () => {
    storedPref = 'off';
    vi.stubGlobal('navigator', { webdriver: false });
    expect(idleAllowedByPref()).toBe(false);
  });

  it('is on when the visitor switched it on, even in an automated browser', () => {
    storedPref = 'on';
    vi.stubGlobal('navigator', { webdriver: true });
    expect(idleAllowedByPref()).toBe(true);
  });

  it('is off in an automated browser with no choice', () => {
    vi.stubGlobal('navigator', { webdriver: true });
    expect(idleAllowedByPref()).toBe(false);
  });

  it('is on with no choice in an ordinary browser, whatever the path', () => {
    vi.stubGlobal('navigator', { webdriver: false });
    vi.stubGlobal('location', { pathname: '/mjify' });
    expect(idleAllowedByPref()).toBe(true);
  });
});

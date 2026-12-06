import { describe, it, expect, afterEach, vi } from 'vitest';
import {
  ALL_SHORTCUTS,
  SITE_SHORTCUTS,
  findShortcutConflicts,
  registerShortcuts,
  scopesOverlap,
  shortcutsForScope,
  isTypingTarget,
  answersWhileTyping,
  insideExploreModal,
  shortcutsForTarget,
  runWorldShortcut,
  worldShortcutLive,
  type Shortcut,
  type ShortcutScope,
} from '@/lib/shortcuts/registry';
import { DEFAULT_KEYBOARD_PREFS, effectiveBindings } from '@/lib/shortcuts/bindings';

/**
 * ─────────── two shortcuts may not claim the same keystroke (B4) ───────────
 *
 * A keyboard shortcut collision is the quietest bug a UI can ship. Nothing
 * throws, nothing logs, and both handlers are "working" — the browser simply
 * runs whichever listener was attached first (or both, doing two things at
 * once). It is discovered by a user, in a bug report that reads "the compose
 * shortcut stopped working", weeks after the commit that broke it.
 *
 * Before `lib/shortcuts/registry.ts` there was no way to detect one even
 * deliberately: bindings lived in the component that installed them
 * (`components/site/KeyboardShortcuts.tsx`, `CommandPalette.tsx`, and each
 * full-screen game's own `keydown` handler), so "does `c` already mean
 * something?" had no answer short of grepping for `keydown` and reading every
 * hit. The registry makes the set enumerable; this test is the reason that
 * matters.
 *
 * The interesting half is the **prefix** case, which is not intuitive and is
 * where the real collisions come from. The site's navigation shortcuts are
 * sequences — `g` then `h` for home, `g` then `n` for notifications. Adding a
 * bare `g` for anything does not merely tie with them: it makes all eleven of
 * them unreachable, because the first key resolves immediately and the sequence
 * timer never gets to see the second. A test that only compared full key
 * sequences for equality would pass on that change and ship it.
 *
 * Scope is what keeps the check from crying wolf. Altair's `p` (pause) and the
 * feed's `g p` (progress) are never live on the same screen — games are
 * full-screen routes outside the `_site` shell — so they are not a conflict.
 * `global` is the exception that overlaps everything, which is exactly why very
 * little should be `global`: a `global` binding spends the keystroke everywhere
 * on the site at once, including inside every game.
 */

/** Registrations made by a test, torn down after it. */
let cleanup: Array<() => void> = [];

function register(list: Shortcut[]): void {
  cleanup.push(registerShortcuts(list));
}

afterEach(() => {
  for (const undo of cleanup.reverse()) undo();
  cleanup = [];
});

/** Minimal valid shortcut — every test overrides only what it is about. */
function shortcut(id: string, keys: string[], scope: ShortcutScope): Shortcut {
  return {
    id,
    keys,
    scope,
    labelKey: `test-${id}`,
    label: id,
    ns: 'feed',
  };
}

describe('the shipped shortcut set', () => {
  it('registers a non-trivial set', () => {
    // Guards the assertions below: an empty registry would make "no conflicts"
    // vacuously true, which is the failure mode of every static gate.
    expect(ALL_SHORTCUTS().length).toBeGreaterThanOrEqual(10);
    expect(SITE_SHORTCUTS.length).toBeGreaterThanOrEqual(10);
  });

  it('has no two shortcuts claiming the same key combination', () => {
    const conflicts = findShortcutConflicts();
    const detail = conflicts
      .map(
        (c) =>
          `  ${c.kind}: ${c.a.id} [${c.a.keys.join(' ')}] (${c.a.scope}) ` +
          `vs ${c.b.id} [${c.b.keys.join(' ')}] (${c.b.scope})`,
      )
      .join('\n');
    expect(
      conflicts,
      `\nShortcut conflicts:\n${detail}\n\n` +
        `Two shortcuts that can be live at the same time may not claim the same ` +
        `keystroke, and one may not be a PREFIX of the other — a bare \`g\` makes ` +
        `every \`g …\` navigation sequence unreachable. Pick a different key, or ` +
        `narrow the scope so the two are never live together (a game shortcut is ` +
        `\`game:<slug>\`, not \`global\`).\n`,
    ).toEqual([]);
  });

  it('gives every shortcut a unique id', () => {
    // Ids are the registry's primary key — `registerShortcuts` REPLACES on a
    // repeat id, so a duplicate does not collide loudly, it silently deletes the
    // other shortcut from the help sheet and from this conflict check.
    const ids = ALL_SHORTCUTS().map((s) => s.id);
    const dupes = ids.filter((id, i) => ids.indexOf(id) !== i);
    expect(dupes, `duplicate shortcut ids: ${dupes.join(', ')}`).toEqual([]);
  });

  it('gives every shortcut a non-empty binding and label key', () => {
    const broken = ALL_SHORTCUTS()
      .filter((s) => s.keys.length === 0 || s.keys.some((k) => k.trim() === '') || !s.labelKey)
      .map((s) => s.id);
    expect(
      broken,
      `\nShortcuts with an empty binding or no labelKey: ${broken.join(', ')}\n` +
        `An entry with no keys can never fire; one with no labelKey renders as a ` +
        `blank row in the help sheet.\n`,
    ).toEqual([]);
  });
});

describe('conflict detection catches the shapes that actually ship', () => {
  it('flags an exact duplicate in the same scope', () => {
    register([shortcut('test.dup.a', ['x'], 'feed'), shortcut('test.dup.b', ['x'], 'feed')]);
    const conflicts = findShortcutConflicts().filter((c) => c.a.id.startsWith('test.'));
    expect(conflicts).toHaveLength(1);
    expect(conflicts[0].kind).toBe('duplicate');
  });

  it('flags a bare key that shadows an existing sequence', () => {
    // The real one: `g` on its own would eat `g h`, `g n`, `g m` … and the site
    // has eleven of those. This is the case a naive equality check misses.
    register([shortcut('test.prefix.bare', ['g'], 'feed')]);
    const conflicts = findShortcutConflicts().filter(
      (c) => c.a.id === 'test.prefix.bare' || c.b.id === 'test.prefix.bare',
    );
    expect(conflicts.length).toBeGreaterThanOrEqual(10);
    expect(conflicts.every((c) => c.kind === 'prefix')).toBe(true);
  });

  it('flags a `global` shortcut against a scoped one — global overlaps everything', () => {
    // The reason `global` should be rare: it spends the keystroke on every
    // screen of the site, including inside full-screen games.
    register([shortcut('test.global.x', ['q'], 'global'), shortcut('test.feed.x', ['q'], 'feed')]);
    const conflicts = findShortcutConflicts().filter((c) => c.a.id.startsWith('test.'));
    expect(conflicts).toHaveLength(1);
  });

  it('does NOT flag two non-global scopes that are never live together', () => {
    // Altair's pause and Vega's pause are the same key on two screens that
    // cannot both exist. Reporting that would train people to ignore the check.
    register([shortcut('test.altair.pause', ['p'], 'game:altair'), shortcut('test.vega.pause', ['p'], 'game:vega')]);
    expect(findShortcutConflicts().filter((c) => c.a.id.startsWith('test.'))).toEqual([]);
  });

  it('normalises modifier order — `mod+shift+k` is `shift+mod+k`', () => {
    // Otherwise the same binding written two ways passes the check and then
    // fires two handlers at runtime, which is worse than either failing.
    register([shortcut('test.mod.a', ['mod+shift+k'], 'feed'), shortcut('test.mod.b', ['shift+mod+k'], 'feed')]);
    const conflicts = findShortcutConflicts().filter((c) => c.a.id.startsWith('test.'));
    expect(conflicts).toHaveLength(1);
    expect(conflicts[0].kind).toBe('duplicate');
  });

  it('treats a modified key as distinct from the bare key', () => {
    // `mod+k` (command palette) must not be reported against a plain `k`, or
    // every browser-standard chord would look like a collision.
    register([shortcut('test.bare.k', ['k'], 'feed'), shortcut('test.mod.k', ['mod+k'], 'feed')]);
    expect(findShortcutConflicts().filter((c) => c.a.id.startsWith('test.'))).toEqual([]);
  });
});

describe('scope resolution', () => {
  it('overlaps a scope with itself and with global, and nothing else', () => {
    expect(scopesOverlap('feed', 'feed')).toBe(true);
    expect(scopesOverlap('global', 'game:altair')).toBe(true);
    expect(scopesOverlap('game:altair', 'global')).toBe(true);
    expect(scopesOverlap('feed', 'game:altair')).toBe(false);
    expect(scopesOverlap('game:altair', 'game:vega')).toBe(false);
  });

  it('lists a scope as its own shortcuts plus the global ones', () => {
    register([shortcut('test.scoped.only', ['z'], 'game:altair')]);
    const inGame = shortcutsForScope('game:altair').map((s) => s.id);
    expect(inGame).toContain('test.scoped.only');
    // `mod+k` is the site's one `global` binding — it survives into a game.
    expect(inGame).toContain('site.palette');
    // …and the feed-scoped ones do not.
    expect(inGame).not.toContain('site.compose');
  });

  it('honours a `when` guard so the help sheet never lists an inert shortcut', () => {
    register([
      {
        ...shortcut('test.guarded', ['y'], 'feed'),
        when: () => false,
      },
    ]);
    expect(shortcutsForScope('feed').map((s) => s.id)).not.toContain('test.guarded');
  });
});

describe('effective bindings (WCAG 2.1.4 settings)', () => {
  it('are the registry itself by default, so the shipped set still has no conflicts', () => {
    const effective = effectiveBindings(ALL_SHORTCUTS(), DEFAULT_KEYBOARD_PREFS);
    expect(effective.map((s) => [s.id, s.keys])).toEqual(ALL_SHORTCUTS().map((s) => [s.id, s.keys]));
    expect(findShortcutConflicts(effective)).toEqual([]);
  });

  it('declare the keys the dispatcher has an action for', () => {
    const ids = SITE_SHORTCUTS.map((s) => s.id);
    for (const id of ['site.palette', 'site.search', 'site.compose', 'site.help', 'site.go.home']) {
      expect(ids).toContain(id);
    }
  });
});

describe('shortcuts never fire in editable fields', () => {
  // The suite runs in node: stand in for the DOM class the guard checks against.
  class FakeElement {
    constructor(
      public tagName: string,
      public isContentEditable = false,
    ) {}
  }
  vi.stubGlobal('HTMLElement', FakeElement);

  it('treats inputs, textareas, selects and contenteditable as typing targets', () => {
    for (const tag of ['INPUT', 'TEXTAREA', 'SELECT']) {
      expect(isTypingTarget(new FakeElement(tag) as unknown as EventTarget)).toBe(true);
    }
    expect(isTypingTarget(new FakeElement('DIV', true) as unknown as EventTarget)).toBe(true);
  });

  it('lets shortcuts through everywhere else', () => {
    expect(isTypingTarget(new FakeElement('BUTTON') as unknown as EventTarget)).toBe(false);
    expect(isTypingTarget(new FakeElement('DIV') as unknown as EventTarget)).toBe(false);
    expect(isTypingTarget(null)).toBe(false);
  });
});

describe('~ opens the page in 3D (docs/world.md), behind the flyover toggle\'s guard', () => {
  // `~` is Explore's now (below); the world's handler stays until its own task retires it.
  const entry = () => ({ when: worldShortcutLive, run: runWorldShortcut });

  it('no longer holds a binding: `~` is declared once, for Explore', () => {
    expect(SITE_SHORTCUTS.some((s) => s.id === 'site.world')).toBe(false);
    expect(SITE_SHORTCUTS.filter((s) => s.keys.join(' ') === '~').map((s) => s.id)).toEqual(['site.explore']);
  });

  // The suite runs in node: a page is an object that answers `querySelector` and carries the root's class list.
  class FakeNode {
    constructor(private readonly inLayer = false) {}
    closest() {
      return this.inLayer ? this : null;
    }
  }
  const realDocument = (globalThis as { document?: unknown }).document;
  const realElement = (globalThis as { Element?: unknown }).Element;
  function page(opts: { surface?: boolean; appRoute?: boolean; modalOpen?: boolean }) {
    const attrs = new Map<string, string>();
    (globalThis as Record<string, unknown>).Element = FakeNode;
    (globalThis as Record<string, unknown>).document = {
      querySelector: (sel: string) => {
        if (sel === '#main-content') return opts.surface ? {} : null;
        return opts.modalOpen ? {} : null;
      },
      documentElement: {
        classList: { contains: (c: string) => c === 'app-route' && !!opts.appRoute },
        getAttribute: (k: string) => attrs.get(k) ?? null,
        setAttribute: (k: string, v: string) => void attrs.set(k, v),
        removeAttribute: (k: string) => void attrs.delete(k),
      },
    };
    return attrs;
  }
  afterEach(() => {
    (globalThis as Record<string, unknown>).document = realDocument;
    (globalThis as Record<string, unknown>).Element = realElement;
  });

  it('is live on a site page and never in a full-screen app', () => {
    page({ surface: true });
    expect(entry().when!()).toBe(true);
    page({ surface: false });
    expect(entry().when!()).toBe(false);
    page({ surface: true, appRoute: true });
    expect(entry().when!()).toBe(false);
  });

  const press = (over: Partial<Omit<KeyboardEvent, 'target'>> & { target?: unknown } = {}) =>
    ({
      key: '~',
      shiftKey: true,
      repeat: false,
      isComposing: false,
      metaKey: false,
      ctrlKey: false,
      altKey: false,
      target: new FakeNode(),
      ...over,
    }) as unknown as KeyboardEvent;

  // The guard in lib/flyover/page-toggle.ts decides; a request is heard as the world's event.
  async function raised(event: KeyboardEvent): Promise<number> {
    const { WORLD_EVENT } = await import('@/lib/world/open');
    let n = 0;
    const target = new EventTarget();
    const realWindow = (globalThis as { window?: unknown }).window;
    (globalThis as Record<string, unknown>).window = target;
    const on = () => {
      n += 1;
    };
    target.addEventListener(WORLD_EVENT, on);
    try {
      entry().run!(event);
    } finally {
      target.removeEventListener(WORLD_EVENT, on);
      (globalThis as Record<string, unknown>).window = realWindow;
    }
    return n;
  }

  it('asks for the world, and a press while it is open closes it past the modal guard', async () => {
    const attrs = page({ surface: true, modalOpen: true });
    expect(await raised(press())).toBe(0);
    attrs.set('data-world', 'open');
    expect(await raised(press())).toBe(1);
  });

  it('the flyover\'s one-page switch stays on the dock button (no keystroke)', async () => {
    const attrs = page({ surface: true });
    const { toggleFlyoverPage } = await import('@/lib/flyover/page-toggle');
    toggleFlyoverPage(undefined, document as unknown as Document);
    expect(attrs.get('data-flyover-page')).toBe('off');
    toggleFlyoverPage(undefined, document as unknown as Document);
    expect(attrs.has('data-flyover-page')).toBe(false);
  });

  it('asks on a plain press, and is ignored on repeat, in IME composition, with other modifiers', async () => {
    page({ surface: true });
    expect(await raised(press())).toBe(1);
    expect(await raised(press({ repeat: true }))).toBe(0);
    expect(await raised(press({ isComposing: true }))).toBe(0);
    expect(await raised(press({ ctrlKey: true }))).toBe(0);
    expect(await raised(press({ metaKey: true }))).toBe(0);
    expect(await raised(press({ altKey: true }))).toBe(0);
  });

  it('is ignored inside a dialog, menu, listbox, combobox, aria-modal or popover, and while a modal is open', async () => {
    page({ surface: true });
    expect(await raised(press({ target: new FakeNode(true) }))).toBe(0);
    page({ surface: true, modalOpen: true });
    expect(await raised(press())).toBe(0);
  });

  it('the dock button (no keystroke) is always allowed', async () => {
    const { pageToggleAllowed } = await import('@/lib/flyover/page-toggle');
    page({ surface: true, modalOpen: true });
    expect(pageToggleAllowed(undefined, document as unknown as Document)).toBe(true);
  });

  it('typing targets are filtered by the dispatcher before the handler (isTypingTarget)', () => {
    class Field {
      isContentEditable = false;
      constructor(public tagName: string) {}
    }
    vi.stubGlobal('HTMLElement', Field);
    expect(isTypingTarget(new Field('TEXTAREA') as unknown as EventTarget)).toBe(true);
    expect(isTypingTarget(new Field('INPUT') as unknown as EventTarget)).toBe(true);
    vi.unstubAllGlobals();
  });
});

describe('~ opens Explore as a modal over the page (docs/flyover.md), and closes it', () => {
  const entry = () => SITE_SHORTCUTS.find((s) => s.id === 'site.explore')!;

  it('is declared once, as ~, global, with a guard, a handler and a help row, and conflicts with nothing', () => {
    expect(entry().keys).toEqual(['~']);
    expect(entry().scope).toBe('global');
    expect(entry().ns).toBe('feed');
    expect(entry().labelKey).toBe('explore-shortcut');
    expect(entry().label).toBe('Open or close Explore');
    expect(entry().when).toBeTypeOf('function');
    expect(entry().run).toBeTypeOf('function');
    expect(findShortcutConflicts()).toEqual([]);
  });

  class FakeNode {
    constructor(private readonly inLayer = false) {}
    closest() {
      return this.inLayer ? this : null;
    }
  }
  const realDocument = (globalThis as { document?: unknown }).document;
  const realElement = (globalThis as { Element?: unknown }).Element;
  const realWindow = (globalThis as { window?: unknown }).window;
  function page(opts: { path?: string; surface?: boolean; appRoute?: boolean; modalOpen?: boolean } = {}) {
    const attrs = new Map<string, string>();
    (globalThis as Record<string, unknown>).Element = FakeNode;
    (globalThis as Record<string, unknown>).document = {
      location: { pathname: opts.path ?? '/u/maya' },
      querySelector: (sel: string) => {
        if (sel === '#main-content') return opts.surface === false ? null : {};
        return opts.modalOpen ? {} : null;
      },
      documentElement: {
        classList: { contains: (c: string) => c === 'app-route' && !!opts.appRoute },
        getAttribute: (k: string) => attrs.get(k) ?? null,
        setAttribute: (k: string, v: string) => void attrs.set(k, v),
        removeAttribute: (k: string) => void attrs.delete(k),
      },
    };
    return attrs;
  }
  afterEach(() => {
    (globalThis as Record<string, unknown>).document = realDocument;
    (globalThis as Record<string, unknown>).Element = realElement;
    (globalThis as Record<string, unknown>).window = realWindow;
  });

  const press = (over: Partial<Omit<KeyboardEvent, 'target'>> & { target?: unknown } = {}) =>
    ({
      key: '~',
      shiftKey: true,
      repeat: false,
      isComposing: false,
      metaKey: false,
      ctrlKey: false,
      altKey: false,
      target: new FakeNode(),
      ...over,
    }) as unknown as KeyboardEvent;

  /** The requests one press makes: Explore's (`open` / `close`) and the world's, in order. */
  async function requests(event: KeyboardEvent): Promise<string[]> {
    const { EXPLORE_MODAL_EVENT } = await import('@/lib/explore-modal');
    const { WORLD_EVENT } = await import('@/lib/world/open');
    const heard: string[] = [];
    const target = new EventTarget();
    (globalThis as Record<string, unknown>).window = target;
    const onExplore = (e: Event) => heard.push(`explore:${(e as CustomEvent<string>).detail}`);
    const onWorld = (e: Event) => heard.push(`world:${(e as CustomEvent<string>).detail}`);
    target.addEventListener(EXPLORE_MODAL_EVENT, onExplore);
    target.addEventListener(WORLD_EVENT, onWorld);
    try {
      entry().run!(event);
    } finally {
      target.removeEventListener(EXPLORE_MODAL_EVENT, onExplore);
      target.removeEventListener(WORLD_EVENT, onWorld);
    }
    return heard;
  }

  it('is live on every site page, but not on Explore itself, nor in a full-screen game or app', () => {
    page({ path: '/' });
    expect(entry().when!()).toBe(true);
    page({ path: '/tag/photography' });
    expect(entry().when!()).toBe(true);
    page({ path: '/explore' });
    expect(entry().when!()).toBe(false);
    page({ surface: false });
    expect(entry().when!()).toBe(false);
    page({ appRoute: true });
    expect(entry().when!()).toBe(false);
  });

  it('opens on a plain press, and a press while it is open closes it past the modal guard', async () => {
    page();
    expect(await requests(press())).toEqual(['explore:open']);
    const attrs = page({ modalOpen: true });
    attrs.set('data-explore-modal', 'open');
    expect(await requests(press())).toEqual(['explore:close']);
  });

  it('closes the 3D world and opens Explore when the world is open', async () => {
    const attrs = page({ modalOpen: true });
    attrs.set('data-world', 'open');
    expect(await requests(press())).toEqual(['world:close', 'explore:open']);
  });

  it('is ignored on repeat, in IME composition, with modifiers other than Shift, and inside another layer', async () => {
    page();
    expect(await requests(press({ repeat: true }))).toEqual([]);
    expect(await requests(press({ isComposing: true }))).toEqual([]);
    expect(await requests(press({ ctrlKey: true }))).toEqual([]);
    expect(await requests(press({ metaKey: true }))).toEqual([]);
    expect(await requests(press({ altKey: true }))).toEqual([]);
    expect(await requests(press({ target: new FakeNode(true) }))).toEqual([]);
    page({ modalOpen: true });
    expect(await requests(press())).toEqual([]);
  });

  it("matches ~ with Shift held, and not with Ctrl, Cmd or Alt (the dispatcher's matcher)", async () => {
    const { eventMatchesKeystroke } = await import('@/lib/shortcuts/bindings');
    const key = (over: Partial<KeyboardEvent> = {}) =>
      ({
        key: '~',
        code: 'Backquote',
        shiftKey: true,
        metaKey: false,
        ctrlKey: false,
        altKey: false,
        ...over,
      }) as KeyboardEvent;
    expect(eventMatchesKeystroke('~', key())).toBe(true);
    expect(eventMatchesKeystroke('~', key({ ctrlKey: true }))).toBe(false);
    expect(eventMatchesKeystroke('~', key({ metaKey: true }))).toBe(false);
    expect(eventMatchesKeystroke('~', key({ altKey: true }))).toBe(false);
  });

  it('never fires while typing: the dispatcher drops inputs, textareas, selects and contenteditable first', () => {
    class Field {
      constructor(
        public tagName: string,
        public isContentEditable = false,
      ) {}
      closest() {
        return null;
      }
    }
    vi.stubGlobal('HTMLElement', Field);
    for (const tag of ['INPUT', 'TEXTAREA', 'SELECT']) {
      expect(isTypingTarget(new Field(tag) as unknown as EventTarget)).toBe(true);
    }
    expect(isTypingTarget(new Field('DIV', true) as unknown as EventTarget)).toBe(true);
    expect(isTypingTarget(new Field('BUTTON') as unknown as EventTarget)).toBe(false);
    vi.unstubAllGlobals();
  });

  it('closes from the search field inside the modal: there, and only there, ~ is not typed into a field', () => {
    class Field {
      constructor(
        public tagName: string,
        private inModal: boolean,
      ) {}
      isContentEditable = false;
      closest(selector: string) {
        return selector === '.xm' && this.inModal ? {} : null;
      }
    }
    vi.stubGlobal('HTMLElement', Field);
    const search = new Field('INPUT', true) as unknown as EventTarget;
    const elsewhere = new Field('INPUT', false) as unknown as EventTarget;
    const button = new Field('BUTTON', true) as unknown as EventTarget;
    expect(insideExploreModal(search)).toBe(true);
    expect(insideExploreModal(elsewhere)).toBe(false);
    expect(insideExploreModal(null)).toBe(false);
    const ids = (target: EventTarget) => shortcutsForTarget(SITE_SHORTCUTS, target).map((s) => s.id);
    // In the modal's field the dispatcher may reach Explore's binding and nothing else; in any other field, nothing.
    expect(ids(search)).toEqual(['site.explore']);
    expect(ids(elsewhere)).toEqual([]);
    expect(ids(button)).toEqual(SITE_SHORTCUTS.map((s) => s.id));
    vi.unstubAllGlobals();
  });

  it('closes the modal when ~ comes from its search field', async () => {
    const attrs = page({ modalOpen: true });
    attrs.set('data-explore-modal', 'open');
    const input = { tagName: 'INPUT', isContentEditable: false, closest: (q: string) => (q === '.xm' ? {} : null) };
    expect(await requests(press({ target: input as unknown as EventTarget }))).toEqual(['explore:close']);
  });
});

describe('a shortcut that claims a field answers only keys that type nothing useful there', () => {
  it('answers ~ and named keys on a single-key binding, never a letter or a sequence a user remapped it to', () => {
    expect(answersWhileTyping({ keys: ['~'] }, '~')).toBe(true);
    expect(answersWhileTyping({ keys: ['F2'] }, 'F2')).toBe(true);
    expect(answersWhileTyping({ keys: ['e'] }, 'e')).toBe(false);
    expect(answersWhileTyping({ keys: ['g', 'x'] }, 'g')).toBe(false);
  });
});

/**
 * A chapter of a tape: the panels and stacks of one part of a longer tape (the journey, Journey.tsx), with the
 * address that names it and the axis it reads on.
 *
 * ```tsx
 * export function DealsChapter() {
 *   const { t, i18n } = useTranslation('c-rmh-capital');
 *   const axes = useAxes();
 *   return (
 *     <Chapter id="deals" path="/rmh-capital/deals" label={t('nav-deals', { defaultValue: 'Deals' })}
 *       axis={{ label: axes.deals, readout: (x) => usdInWords(t, 10 ** x, i18n.language) }} tone="deep">
 *       <Panel size="lead" tick="Overview">…</Panel>
 *       <Stack id="book" …>…</Stack>
 *     </Chapter>
 *   );
 * }
 * ```
 *
 * - A chapter component returns ONE `<Chapter>` whose children are its panels and stacks, directly (fragments and
 *   arrays are fine): the tape counts the stops and prints the first readout from them on the server.
 * - The DOM is one `div.rc-chapter[data-rc-chapter]` in the track, a flex row of its panels. It paints the chapter's
 *   ground (`tone`), so a deep chapter is deep from its first panel to its last whatever the tape's own tone, and
 *   `className` scopes the chapter's stylesheet (`rc-deals`). Panels stay ordinary panels inside it: stops, stacks,
 *   hashes and RTL work exactly as on a page.
 * - While the marker is over a chapter, the rail reads its `axis` (label and readout), the tape takes its tone, the
 *   top bar and the menu mark its link, and after a short settle the address becomes its `path` (useTape writes the
 *   first three; `useChapterAddress` the last).
 */
import { Children, Fragment, createContext, isValidElement, useContext, useEffect } from 'react';
import type { CSSProperties, ReactElement, ReactNode, RefObject } from 'react';
import { useRouter } from '@tanstack/react-router';
import { orFallback } from '@/lib/errors/settle';
import { JOURNEY } from '../journey/paths';
import { Panel } from './Panel';
import type { PanelProps, PanelTone } from './Panel';
import { Stack, stackItemsOf } from './Stack';
import type { StackProps } from './Stack';
import { chapterTravel, tapeStore } from './store';
import { hashId } from './tape-math';
import type { TapeControls } from './useTape';

export interface ChapterAxis {
  /** What x is in this chapter ("US dollars, log scale"). Printed on the rail after "x" while the chapter is read. */
  label: string;
  /** The readout for this chapter's panels that carry an `x`. Without it the readout is the panel's tick. */
  readout?: (x: number) => string;
}

export interface ChapterProps {
  /** The chapter's id ("deals"): `data-rc-chapter`, the store's `chapter`. */
  id: string;
  /** The address that names the chapter. The address follows the tape to it; a link to it travels here. */
  path: string;
  /** The chapter's name ("Deals"), as the top bar and the menu print it. */
  label: string;
  axis: ChapterAxis;
  /** The chapter's ground. `deep` re-maps the ink tokens for everything inside, and turns the rail deep. */
  tone?: PanelTone;
  /** Scopes the chapter's stylesheet, as a page's `<Tape className>` did. */
  className?: string;
  children?: ReactNode;
}

/** A stop-bearing piece of the track as the server sees it: a panel, or a stack and its item count. */
export interface ServerPanel {
  props: Pick<PanelProps, 'id' | 'tick' | 'x' | 'stop'>;
  /** Stops it adds: 1 for a stop panel, 0 otherwise; a stack adds one per item (its first item is its own stop). */
  stops: number;
}

/** The panels and stacks passed directly as children, through fragments and arrays. */
export function panelsOf(children: ReactNode): ServerPanel[] {
  const out: ServerPanel[] = [];
  Children.forEach(children, (child) => {
    if (!isValidElement(child)) return;
    const el = child as ReactElement<{ children?: ReactNode }>;
    if (el.type === Fragment) out.push(...panelsOf(el.props.children));
    else if (el.type === Panel) {
      const p = el.props as PanelProps;
      out.push({ props: p, stops: (p.stop ?? Boolean(p.id || p.tick)) ? 1 : 0 });
    } else if (el.type === Stack) {
      const p = el.props as StackProps;
      out.push({
        props: { id: p.id, tick: p.tick, x: p.x, stop: true },
        stops: Math.max(1, stackItemsOf(p.children).length),
      });
    }
  });
  return out;
}

/** What a chapter tells its tape when it renders: enough for the server rail and the live readout. */
export interface ChapterEntry {
  id: string;
  path: string;
  label: string;
  axis: ChapterAxis;
  tone: PanelTone;
  /** The stops its panels add. */
  stops: number;
  /** Its first panel, for the server readout; undefined for an empty chapter. */
  first?: ServerPanel['props'];
  /** Whether its first panel is a stop. */
  lead: boolean;
}

/**
 * The tape's list of chapters, filled as they render (in document order, keyed by id, so a second render of the
 * same chapter replaces its entry). The tape reads it for the server rail, which renders after the track, and
 * useTape reads each chapter's current axis from it.
 */
export class ChapterRegistry {
  readonly entries = new Map<string, ChapterEntry>();
  constructor(readonly initial: string | undefined) {}
  set(e: ChapterEntry): void {
    this.entries.set(e.id, e);
  }
  get(id: string): ChapterEntry | undefined {
    return this.entries.get(id);
  }
  list(): ChapterEntry[] {
    return [...this.entries.values()];
  }
}

export const ChapterContext = createContext<ChapterRegistry | null>(null);

export function Chapter({ id, path, label, axis, tone = 'paper', className = '', children }: ChapterProps) {
  const registry = useContext(ChapterContext);
  const panels = panelsOf(children);
  // The tape's first chapter is where it starts anyway.
  const first = registry ? (registry.list()[0]?.id ?? id) === id : true;
  registry?.set({
    id,
    path,
    label,
    axis,
    tone,
    stops: panels.reduce((n, p) => n + p.stops, 0),
    first: panels[0]?.props,
    lead: panels[0] ? panels[0].stops > 0 : false,
  });
  // The layout and the ground are in styles/core.css (.rc-chapter). Opened at this chapter: the browser scrolls the
  // tape to it on its first layout, before the script runs (scroll-initial-target, Chromium 133+), which only the
  // server can place per chapter. useTape positions it again once the stacks are measured.
  const style: (CSSProperties & { scrollInitialTarget?: string }) | undefined =
    registry?.initial === id && !first ? { scrollInitialTarget: 'nearest' } : undefined;
  return (
    <div
      className={`rc-chapter rc-tone-${tone} ${className}`.trim()}
      data-rc-chapter={id}
      data-path={path}
      data-label={label}
      data-axis={axis.label}
      data-rc-tone={tone}
      style={style}
    >
      {children}
    </div>
  );
}

/** An address without its trailing slash ("/rmh-capital/deals/" is "/rmh-capital/deals"). */
export function trimPath(p: string): string {
  return p.length > 1 ? p.replace(/\/+$/, '') : p;
}

/** The tape's position in the history entries a link's travel left, so Back returns there and not to the arrival. */
const leftAt = new Map<string, number>();

/** The history entry's key, the one the router's scroll restoration uses too. */
function entryKey(state: unknown): string | undefined {
  const s = state as { __TSR_key?: string; key?: string } | null | undefined;
  return s?.__TSR_key ?? s?.key;
}

/**
 * Where the journey stood in the history entry being opened, if a travel left it (physical scrollLeft). Read by
 * the tape on mount, before the router's own record.
 */
export function savedPosition(state: unknown): number | undefined {
  const k = entryKey(state);
  return k ? leftAt.get(k) : undefined;
}

/**
 * After a link's travel: focus moves to where the reader arrived, so keyboard and screen-reader users arrive too.
 * The element `hash` names, else the chapter's first heading; made focusable with `tabindex="-1"` when it is not, and
 * marked `data-rc-arrival` (useTape does not move the tape for it; styles/core.css draws no ring on a heading that
 * only receives focus). After the click's own work (the menu hands focus back to its button as it closes).
 */
export function focusArrival(chapter: string, hash?: string): void {
  window.setTimeout(() => {
    const ch = document.querySelector<HTMLElement>(`[data-rc-chapter="${CSS.escape(chapter)}"]`);
    if (!ch) return;
    const named = hash ? document.getElementById(hashId(hash)) : null;
    const el =
      named && ch.contains(named)
        ? (named.querySelector<HTMLElement>('h1, h2, h3') ?? named)
        : ch.querySelector<HTMLElement>('h1, h2');
    if (!el) return;
    if (!el.hasAttribute('tabindex') && !el.matches('a[href], button, input, select, textarea')) {
      el.setAttribute('tabindex', '-1');
    }
    el.setAttribute('data-rc-arrival', '');
    el.focus({ preventScroll: true });
  }, 0);
}

/**
 * Keyboard skip: focus the first heading of the chapter that is on screen right now (the chapter's own heading may
 * be scrolled away), so focus never lands on something the reader cannot see. With nothing visible, the chapter's
 * first heading as `focusArrival` picks it.
 */
export function focusVisibleHeading(chapter: string): void {
  window.setTimeout(() => {
    const ch = document.querySelector<HTMLElement>(`[data-rc-chapter="${CSS.escape(chapter)}"]`);
    if (!ch) return;
    const on = Array.from(ch.querySelectorAll<HTMLElement>('h1, h2, h3')).find((h) => {
      const r = h.getBoundingClientRect();
      return r.width > 0 && r.right > 0 && r.left < window.innerWidth && r.bottom > 0 && r.top < window.innerHeight;
    });
    if (!on) {
      focusArrival(chapter);
      return;
    }
    if (!on.hasAttribute('tabindex')) on.setAttribute('tabindex', '-1');
    on.setAttribute('data-rc-arrival', '');
    on.focus({ preventScroll: true });
  }, 0);
}

/** Settle time before the address follows the tape into another chapter. */
export const ADDRESS_SETTLE_MS = 150;

/**
 * Keeps the address on the chapter under the marker, and the tape on the address:
 *
 * - once the marker has stayed in another chapter for `ADDRESS_SETTLE_MS`, the address is replaced with that
 *   chapter's path through the router (no scroll reset, no view transition), so the title follows; never while a
 *   link's travel is easing (its own arrival changes the address, as a new history entry);
 * - a link to a chapter (`CapLink`, through `chapterTravel`) records where the tape stood, eases there, then pushes
 *   the chapter's address;
 * - Back and Forward between two chapters' entries put the tape where it stood in the entry (the router restores
 *   the scroller; a travel's record overrides it), or travel to the chapter when nothing was recorded.
 */
export function useChapterAddress(controls: RefObject<TapeControls | null>, enabled: boolean): void {
  const router = useRouter();
  useEffect(() => {
    if (!enabled) return;
    let timer = 0;
    let scheduled = '';
    /**
     * The addresses this hook asked the router for and has not yet seen rendered, so its own navigations are never
     * read as Back or Forward (which would put the tape somewhere).
     */
    const own: string[] = [];
    const pathOf = (id: string) => (tapeStore.get().chapters ?? []).find((c) => c.id === id)?.path;
    const chapterOfPath = (p: string) => (tapeStore.get().chapters ?? []).find((c) => c.path === trimPath(p))?.id;
    const here = () => trimPath(window.location.pathname);

    // Load the chapter routes now, so the address's replace navigation never waits on a chunk (a pending route
    // beside the journey would collapse the tape's scroll range).
    for (const c of JOURNEY) {
      void orFallback(() => router.preloadRoute({ to: c.path as '/rmh-capital' }), undefined, {
        source: 'rmh-capital:preload',
      });
    }

    const go = (path: string, replace: boolean, hash?: string) => {
      own.push(path);
      void router.navigate({
        to: path as '/rmh-capital',
        hash,
        replace,
        resetScroll: false,
        viewTransition: false,
      });
    };

    const flush = () => {
      timer = 0;
      const id = tapeStore.get().chapter ?? '';
      if (controls.current?.travelling()) {
        // A link's travel is easing: it changes the address itself on arrival. Look again after it.
        scheduled = '';
        return;
      }
      const path = pathOf(id);
      if (path && path !== here()) go(path, true);
    };

    const unsubscribe = tapeStore.subscribe((s) => {
      if (!s.chapter || s.chapter === scheduled) return;
      scheduled = s.chapter;
      window.clearTimeout(timer);
      timer = window.setTimeout(flush, ADDRESS_SETTLE_MS);
    });

    chapterTravel.to = (to, hash) => {
      const c = controls.current;
      const id = chapterOfPath(to);
      if (!c || !id) return false;
      const key = entryKey(router.history.location.state);
      if (key) leftAt.set(key, c.position());
      window.clearTimeout(timer);
      const path = pathOf(id)!;
      const started = c.travel({ chapter: id, hash }, () => {
        if (path !== here() || hash) go(path, false, hash);
        focusArrival(id, hash);
      });
      return started;
    };

    const offRendered = router.subscribe('onRendered', (ev) => {
      const to = trimPath(ev.toLocation.pathname);
      const mine = own.indexOf(to);
      if (mine >= 0) {
        own.splice(0, mine + 1);
        return;
      }
      const from = ev.fromLocation ? trimPath(ev.fromLocation.pathname) : null;
      const id = chapterOfPath(to);
      // Only between two of the journey's addresses: an arrival from another page is the mount's to place.
      if (!id || !from || !chapterOfPath(from)) return;
      const c = controls.current;
      if (!c) return;
      const saved = savedPosition(ev.toLocation.state);
      if (saved !== undefined) c.jump(saved);
      else if (c.chapterNow() !== id) c.travel({ chapter: id });
    });

    return () => {
      window.clearTimeout(timer);
      unsubscribe();
      offRendered();
      chapterTravel.to = null;
    };
  }, [controls, enabled, router]);
}

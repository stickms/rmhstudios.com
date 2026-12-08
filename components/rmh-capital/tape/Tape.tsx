/**
 * The page as one sideways sheet: the scroller (the only scroll container on the page, the full height of the screen,
 * under the top bar and the rail), its track of panels and stacks, the end panel as the track's last panel (the tape
 * ends exactly on it), the rail (the x-axis along the bottom over the scroller, with the minimap) and the crosshair.
 *
 * ```tsx
 * <Tape axis={{ label: axes.deals, readout: (x) => usdInWords(t, 10 ** x, i18n.language) }}>
 *   <Panel size="lead" tick="$1" x={0}>...</Panel>
 * </Tape>
 * ```
 *
 * Server HTML prints the first panel's readout and stop count from the panels passed directly as children (through
 * fragments and arrays too); a panel rendered inside another component is found once the page is live, or pass
 * `axis.initial`.
 *
 * A tape of chapters (the journey: `<Tape chapter="firm" restorationId="rc-journey"><OpeningChapter />…</Tape>`,
 * each chapter component returning one `<Chapter>`, tape/Chapter.tsx) reads its axis from the chapter under the
 * marker, opens at the chapter named by `chapter`, and on the server prints that chapter's label, its first readout
 * and the stop count from there, counted through every chapter.
 */
import { useState } from 'react';
import type { ReactNode } from 'react';
import { useElementScrollRestoration, useRouter, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { ChapterContext, ChapterRegistry, panelsOf, savedPosition, useChapterAddress } from './Chapter';
import { useTape } from './useTape';
import { chapterStopIndex } from './tape-math';
import { Crosshair } from '../chrome/Crosshair';
import { Rail } from '../chrome/Rail';
import { EndPanel, END_STOPS } from '../chrome/EndPanel';

export interface TapeAxis {
  /** What x is on this page ("US dollars, log scale"). Printed on the rail after "x". */
  label: string;
  /** The readout for panels with an `x`. Without it, the readout is the tick of the panel under the marker. */
  readout?: (x: number) => string;
  /** The server readout, when the first panel is not a direct child. */
  initial?: string;
  /**
   * `false` leaves out the rail's stop count ("3 / 11"), for a page whose readout already counts (the article's
   * "Page 3 of 9"), so the rail never shows two numbers that disagree. Back and Forward still move stop to stop.
   */
  count?: false;
}

export interface TapeProps {
  /** The page's axis. On a tape of chapters, each chapter's own axis replaces it while the chapter is read. */
  axis: TapeAxis;
  /** The end panel (the site index on deep green) as the last panel. Default true. */
  footer?: boolean;
  /** The ground behind the panels and under the rail. On a tape of chapters it follows the chapter's tone. */
  tone?: 'paper' | 'deep';
  className?: string;
  /** On a tape of chapters: the chapter it opens at (read on the first render only). */
  chapter?: string;
  /**
   * The scroll-restoration id. Default: one per address. A tape shown at several addresses (the journey) passes one
   * id for all of them, so Back from any page returns to where the reader was on it.
   */
  restorationId?: string;
  children?: ReactNode;
}

export function Tape({
  axis,
  footer = true,
  tone = 'paper',
  className = '',
  chapter,
  restorationId,
  children,
}: TapeProps) {
  const { t } = useTranslation('c-rmh-capital');
  const count = (n: number, total: number) =>
    axis.count === false ? '' : t('ax-chrome-rail-count', { defaultValue: '{{n}} / {{total}}', n, total });
  // The router restores a scroller's position by its place in the document unless it carries an id, and every page's
  // scroller sits in the same place: without one, a link to another page opens it as far along as the page just
  // left. An id per address keeps Back and Forward returning to where the reader was and opens a new page at its start.
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const restoreId = restorationId ?? `rc-tape:${pathname.replace(/[^\w/.~-]/g, '_')}`;
  const router = useRouter();
  const entry = useElementScrollRestoration({ id: restoreId });
  // Read once per mount: where the reader stood in this history entry (a travel's record first, then the router's).
  const [restore] = useState(() => {
    const own = typeof window === 'undefined' ? undefined : savedPosition(router.history.location.state);
    return own ?? entry?.scrollX;
  });

  const [registry] = useState(() => (chapter === undefined ? null : new ChapterRegistry(chapter)));
  const { tapeRef, controls } = useTape({
    readout: axis.readout,
    count,
    chapters: registry ?? undefined,
    restore: restore === undefined ? undefined : restore,
  });
  useChapterAddress(controls, registry !== null);

  // The server rail of a plain tape, from its direct children.
  const panels = registry ? [] : panelsOf(children);
  const first = panels[0]?.props;
  const initial =
    axis.initial ??
    (first ? (first.x !== undefined && axis.readout ? axis.readout(first.x) : (first.tick ?? '')) : '');
  const stops = panels.reduce((n, p) => n + p.stops, 0) + (footer ? END_STOPS : 0);

  return (
    <div ref={tapeRef} className={`rc-tape ${className}`.trim()} data-tone={tone}>
      <div className="rc-scroller" data-rc-scroller="" data-scroll-restoration-id={restoreId}>
        <div className="rc-track" data-rc-track="">
          <ChapterContext.Provider value={registry}>{children}</ChapterContext.Provider>
          {footer ? <EndPanel /> : null}
        </div>
      </div>
      <Crosshair controls={controls} />
      {registry ? (
        <ChapterRail registry={registry} footer={footer} count={count} controls={controls} fallback={axis.label} />
      ) : (
        <Rail
          label={axis.label}
          readout={initial}
          count={stops ? count(1, stops) : ''}
          onBack={() => controls.current?.back()}
          onForward={() => controls.current?.forward()}
          controls={controls}
          ground={tone}
        />
      )}
    </div>
  );
}

/**
 * The rail of a tape of chapters. It renders after the track, so every chapter has told the registry its panels by
 * then: the label, the first readout and the count are the chapter the tape opens at. Read once (the first render)
 * and kept: from then on useTape writes them, and React never rewrites what it wrote.
 */
function ChapterRail({
  registry,
  footer,
  count,
  controls,
  fallback,
}: {
  registry: ChapterRegistry;
  footer: boolean;
  count: (n: number, total: number) => string;
  controls: ReturnType<typeof useTape>['controls'];
  fallback: string;
}) {
  const [server] = useState(() => {
    const list = registry.list();
    const i = Math.max(
      0,
      list.findIndex((c) => c.id === registry.initial),
    );
    const c = list[i];
    const total = list.reduce((n, e) => n + e.stops, 0) + (footer ? END_STOPS : 0);
    const n = chapterStopIndex(
      list.map((e) => e.stops),
      list.map((e) => e.lead),
      i,
    );
    const first = c?.first;
    return {
      ground: c?.tone === 'deep' ? ('deep' as const) : ('paper' as const),
      label: c?.axis.label ?? fallback,
      readout: first ? (first.x !== undefined && c?.axis.readout ? c.axis.readout(first.x) : (first.tick ?? '')) : '',
      count: total ? count(n, total) : '',
    };
  });
  return (
    <Rail
      label={server.label}
      readout={server.readout}
      count={server.count}
      onBack={() => controls.current?.back()}
      onForward={() => controls.current?.forward()}
      controls={controls}
      ground={server.ground}
    />
  );
}

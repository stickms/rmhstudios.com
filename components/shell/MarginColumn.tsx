import { lazy, useId, type FormEvent } from 'react';
import { useNavigate, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Search } from 'lucide-react';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { useScrolledPast } from '@/components/ui/back-to-top';
import { Input } from '@/components/ui/input';
import { useMediaQuery } from '@/hooks/useMediaQuery';
import { MarginActions } from './MarginActions';
import { MarginFooter } from './MarginFooter';
import { ShellAccount } from './ShellAccount';
import { takeoverFor } from './margin-takeover';
import { trackNotesMore } from './notes-more';
import { useMarginSlotRef } from './margin-slot';

/** How far down the page "Back to top" appears; the phone's pill (`FabLane`) uses the same distance. */
const MARGIN_SCROLL_THRESHOLD = 600;

/** The lists are their own chunk, fetched only where the margin is displayed. */
const MarginLists = lazy(() => import('./MarginLists'));

/**
 * The margin column (Meniscus): the search capsule (a glyph, the field and its "/" key) and the account, then at most two short lists (Trending, Who to
 * follow), then whatever the page portals in (`ContextRail`). Nothing here is a card; the only pictures are the avatars.
 *
 * The search field is a real GET form to `/explore`, so it works with scripting off; with scripting it navigates in
 * place. `/` still opens the command palette (KeyboardShortcuts).
 */
export function MarginColumn() {
  const { t } = useTranslation('feed');
  const navigate = useNavigate();
  const fieldId = useId();
  const setSlot = useMarginSlotRef();
  // The margin is displayed from 1280px (site-shell.css); below it the lists would be fetched for nobody.
  const displayed = useMediaQuery('(min-width: 1280px)');
  const takeover = takeoverFor(useRouterState({ select: (s) => s.location.pathname }));
  // "Back to top" grows out of the compose icon once the page is scrolled this far (the phone's pill does the same).
  const { past, sentinelRef } = useScrolledPast(MARGIN_SCROLL_THRESHOLD);

  // Outside the aside and outside both branches below, so it is never remounted, and not inside the sticky dock (which
  // would become its containing block): it is parked `threshold` px down the page, like `FabLane`'s.
  const sentinel = (
    <div
      ref={sentinelRef}
      className="back-to-top-sentinel"
      style={{
        top: `${MARGIN_SCROLL_THRESHOLD}px`,
      }}
      aria-hidden
    />
  );

  const submit = (event: FormEvent<HTMLFormElement>) => {
    const q = String(new FormData(event.currentTarget).get('q') ?? '').trim();
    event.preventDefault();
    void navigate({
      to: '/explore',
      search: {
        q,
        tab: 'top',
      },
    });
  };

  if (takeover) {
    // A section's own rail replaces the search and the lists; it is not rendered (or fetched) below 1280px.
    const { Rail } = takeover;
    return (
      <>
        {sentinel}
        <aside
          className="site-margin"
          aria-label={t('shell-margin-label-medschools', { defaultValue: 'Live activity' })}
        >
          <div ref={trackNotesMore} className="site-margin__notes">
            {displayed && (
              <ArrivalSuspense>
                <Rail />
              </ArrivalSuspense>
            )}
            <div ref={setSlot} className="site-margin__page" />
          </div>
          <MarginDock past={past} />
        </aside>
      </>
    );
  }

  return (
    <>
      {sentinel}
      <aside
        className="site-margin"
        aria-label={t('shell-margin-label', {
          defaultValue: 'Search and what is new',
        })}
      >
        {/* The notes scroll inside themselves when they are taller than the window, so the dock below keeps its own
            room and never lands on them (owner, 2026-12-06: "right sidebar also has a lot of overlap"). */}
        <div ref={trackNotesMore} className="site-margin__notes">
          <div className="site-margin__top">
            <form
              role="search"
              action="/explore"
              method="get"
              className="site-margin__search lq-capsule"
              onSubmit={submit}
            >
              <Search aria-hidden />
              <label htmlFor={fieldId} className="sr-only">
                {t('search', {
                  defaultValue: 'Search',
                })}
              </label>
              <Input
                id={fieldId}
                type="search"
                name="q"
                autoComplete="off"
                aria-keyshortcuts="/"
                className="lq-capsule__field field-bare"
                // The margin is as wide as the stem, so the field's hint is the one word: "Search RMH Studios" was cut.
                placeholder={t('search', {
                  defaultValue: 'Search',
                })}
              />
              <kbd className="lq-kbd" aria-hidden>
                /
              </kbd>
            </form>
            <ShellAccount />
          </div>
          {displayed && (
            <ArrivalSuspense>
              <MarginLists />
            </ArrivalSuspense>
          )}
          <div ref={setSlot} className="site-margin__page" />
        </div>
        <MarginDock past={past} />
      </aside>
    </>
  );
}

/** The foot of the column: the two actions above the footer links, kept together at the bottom of the cell. */
function MarginDock({ past }: { past: boolean }) {
  return (
    <div className="site-margin__dock">
      <MarginActions past={past} />
      <MarginFooter />
    </div>
  );
}

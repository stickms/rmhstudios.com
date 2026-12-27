import { lazy, Suspense, useId, type FormEvent } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Search } from 'lucide-react';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { useScrolledPast } from '@/components/ui/back-to-top';
import { Input } from '@/components/ui/input';
import { useMediaQuery } from '@/hooks/useMediaQuery';
import { MarginActions } from './MarginActions';
import { MarginFooter } from './MarginFooter';
import { MarginListsReserve } from './MarginListsReserve';
import { ShellAccount } from './ShellAccount';
import { TakeoverRail, takeoverFor } from './margin-takeover';
import { useMarginSlotRef } from './margin-slot';
import { useRenderedPathname } from './shell-router-state';

/** How far down the page "Back to top" appears; the phone's pill (`FabLane`) uses the same distance. */
const MARGIN_SCROLL_THRESHOLD = 600;
/** How far down the page something is under the head, which then blurs it (site-shell.css `data-under`). */
const HEAD_THRESHOLD = 4;

/** The lists are their own chunk, fetched only where the margin is displayed. */
const MarginLists = lazy(() => import('./MarginLists'));

/**
 * Pages that run across the margin's track (`<NoMargin />`) and carry its search and lists themselves. The margin is not
 * displayed there, so its lists are neither drawn nor fetched. Chosen by path, so the server HTML agrees.
 */
const QUIET_MARGIN_PATHS: ReadonlySet<string> = new Set(['/explore']);

/**
 * The margin column. Its head (the search capsule, the account, and the globe while it is here) stays in view; under it
 * come the page's own notes (`ContextRail`), then the margin's sections or a section's own rail (margin-takeover.ts),
 * and at the bottom "Write a post", "Back to top" and the footer links.
 *
 * The search field is a real GET form to `/explore`, so it works with scripting off; with scripting it navigates in
 * place. `/` opens the command palette (KeyboardShortcuts), not this field, so the field claims no shortcut. On a
 * quiet page (`QUIET_MARGIN_PATHS`) neither the field nor the sections are drawn.
 */
export function MarginColumn() {
  const { t } = useTranslation('feed');
  const navigate = useNavigate();
  const fieldId = useId();
  const setSlot = useMarginSlotRef();
  // The margin is displayed from 1280px (site-shell.css); below it the lists would be fetched for nobody.
  const displayed = useMediaQuery('(min-width: 1280px)');
  // The page on screen, not the one being loaded: the search and the lists change with the page, not at the click.
  const pathname = useRenderedPathname();
  const takeover = takeoverFor(pathname);
  const quiet = QUIET_MARGIN_PATHS.has(pathname.replace(/\/$/, '') || '/');
  // "Back to top" grows out of the compose icon once the page is scrolled this far (the phone's pill does the same).
  const { past, sentinelRef } = useScrolledPast(MARGIN_SCROLL_THRESHOLD);
  const head = useScrolledPast(HEAD_THRESHOLD);

  // Outside the aside and outside both branches below, so it is never remounted, and not inside the sticky dock (which
  // would become its containing block): it is parked `threshold` px down the page, like `FabLane`'s.
  const sentinel = (
    <>
      <div ref={head.sentinelRef} className="back-to-top-sentinel" style={{ top: `${HEAD_THRESHOLD}px` }} aria-hidden />
      <div
        ref={sentinelRef}
        className="back-to-top-sentinel"
        style={{
          top: `${MARGIN_SCROLL_THRESHOLD}px`,
        }}
        aria-hidden
      />
    </>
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

  const label = takeover
    ? t('shell-margin-label-settings-search', { defaultValue: 'Search, your account and the settings pages' })
    : quiet
      ? t('shell-margin-label-quiet', { defaultValue: 'Your account' })
      : t('shell-margin-label', { defaultValue: 'Search and what is new' });

  return (
    <>
      {sentinel}
      <aside className="site-margin" aria-label={label}>
        {/* THE HEAD, held at the window's top: the search, the account and, while the stem needs its room, the globe
            (globe-home.ts lays it over this box's lower part). What scrolls under it blurs away. */}
        <div className="site-margin__pin" data-under={head.past ? '' : undefined}>
          <div className="site-margin__top">
            {!quiet && (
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
            )}
            <ShellAccount />
          </div>
        </div>
        {/* The rest rides with the page and holds once its foot is in view, so nothing in it is cut off however long it
            grows (owner, 2026-12-14). It is at least as tall as the window under the head, with the foot at its end. */}
        <div className="site-margin__track">
          <div className="site-margin__body">
            <div className="site-margin__notes">
              {/* What the page itself has to say comes first: it is about what is being read. */}
              <div ref={setSlot} className="site-margin__page" />
              {takeover ? (
                // The rail is drawn on the server at every width (the margin is not displayed below 1280px), from the
                // code its page has already loaded (`TakeoverRail`): gating it on the media query, or waiting for a lazy
                // chunk, would leave the server's page or the hydrated one without it for a moment (and stay without it
                // with scripting off).
                <Suspense>
                  <TakeoverRail takeover={takeover} />
                </Suspense>
              ) : (
                // The sections' space is held from the first paint, on the server too (MarginListsReserve), and they
                // take it over in place: their chunk and their data land about 200ms after the page. The chunk is
                // fetched only where the margin is displayed. The reserve gives way to the lists' own reserve, so the
                // swap takes no fade (`wrap={false}`); the rows fade when the data lands (MarginLists).
                !quiet &&
                (displayed ? (
                  <ArrivalSuspense fallback={<MarginListsReserve />} wrap={false}>
                    <MarginLists />
                  </ArrivalSuspense>
                ) : (
                  <MarginListsReserve />
                ))
              )}
            </div>
            <MarginDock past={past} />
          </div>
        </div>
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

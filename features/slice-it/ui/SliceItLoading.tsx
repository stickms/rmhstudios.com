/**
 * What Slice It shows if its menu suspends while a chunk inside it is still downloading.
 *
 * The route used to hand `GameCanvas`'s `Suspense` the shared `GameLoadingFallback`, which paints a full sheet of
 * `#000000` with a spinner on it: not this game's material.
 *
 * It draws only what it can draw truthfully:
 *
 * - The wordmark bar the menu opens with below 1024px (`MainMenu`'s `slice-bar`, the same logo). From 1024px the menu
 *   has no bar (the wordmark heads the sleeve), so neither does this.
 * - The library's own first-page skeleton rows (`SongLibrary`: `slice-trow slice-trow--skeleton`, the real row grid with
 *   the number, the 44px cover and two lines), so the rows that land sit where these were.
 *
 * It used to draw wells for the mode buttons, the search box, the sort control, the view toggle and the filter button,
 * copied from an older menu: the menu has moved on, and a skeleton that draws buttons invites a click on a button that
 * is not there yet (the library's own skeleton says the same). Still wells (Steel M6), no sweep.
 */
import { useTranslation } from 'react-i18next';
import './slice-menu.css';

/** One placeholder row: `SongLibrary`'s in-list skeleton row, verbatim. */
function SkeletonRow() {
  return (
    <li className="slice-trow slice-trow--skeleton">
      <span className="slice-skeleton h-3 w-6" />
      <span className="slice-skeleton size-11" />
      <span className="min-w-0 space-y-1.5">
        <span className="slice-skeleton block h-3.5 w-1/2 max-w-56" />
        <span className="slice-skeleton block h-2.5 w-1/3 max-w-40" />
      </span>
    </li>
  );
}

export function SliceItLoading() {
  const { t } = useTranslation('r-slice-it');
  return (
    <div className="slice-menu absolute inset-0 flex flex-col overflow-hidden bg-slice-bg text-slice-text">
      <p role="status" className="sr-only">
        {t('menu-loading', { defaultValue: 'Loading Slice It' })}
      </p>
      <header className="slice-bar lg:hidden">
        <span className="slice-bar__title">
          <img
            className="slice-bar__logo"
            src="/images/games/logos/slice-it-line.svg"
            alt=""
            width={1395}
            height={282}
            decoding="async"
          />
        </span>
      </header>
      {/* Enough rows to reach the fold at any height; the container clips. */}
      <ul aria-hidden className="min-h-0 flex-1 overflow-hidden">
        {Array.from({ length: 9 }, (_, i) => (
          <SkeletonRow key={i} />
        ))}
      </ul>
    </div>
  );
}

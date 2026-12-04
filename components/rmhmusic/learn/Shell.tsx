/**
 * Shell — the page around every RMH Music screen: a way back, the mode toggle and the screen's
 * title over its content, in one reading column (`max-w-3xl`) on the red-pencil margin.
 *
 * Wide screens: a screen that has more to show than a column holds passes `aside` (a side panel, kept
 * in view beside the content from `lg`) or `wide` (the column grows to `max-w-6xl` from `lg`). Neither
 * changes the phone layout: the side panel follows the content in the same single column. Running text
 * inside a wide page keeps a readable line with `.rmm-measure` (about 65 characters).
 */
import type { ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { ArrowLeft } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { cn } from '@/lib/utils';
import { ModeToggle } from './ModeToggle';

export function Shell({
  title,
  action,
  busy = false,
  back,
  aside,
  wide = false,
  children,
}: {
  /** The screen's heading. A loading screen whose title is data passes a placeholder bar in the heading's line. */
  title: ReactNode;
  action?: ReactNode;
  /** Where the back link goes instead of the learn home (a song goes back to the songbook). */
  back?: {
    to: '/rmhmusic/songs' | '/rmhmusic/sprint' | '/rmhmusic/history';
    label: string;
  };
  /** The lesson is still loading: the main region says so to screen readers. */
  busy?: boolean;
  /**
   * A side panel (filters, folders, controls). From `lg` it sits beside the content and stays in view as
   * the page scrolls; on a phone it follows the content.
   */
  aside?: ReactNode;
  /** Let the page grow past the reading column from `lg` (a grid, a score). */
  wide?: boolean;
  children: ReactNode;
}) {
  const { t } = useTranslation('c-rmhmusic');
  const split = aside !== undefined && aside !== null;
  const main = (
    <main aria-busy={busy || undefined} className="min-w-0 flex-1 space-y-4 pt-4 pb-[calc(2rem+var(--safe-bottom))]">
      {busy && (
        <p role="status" className="sr-only">
          {t('loading-lesson', {
            defaultValue: 'Loading the lesson…',
          })}
        </p>
      )}
      <h1 className="rmm-display text-[2.25rem] leading-[2.75rem] break-words text-app-text sm:text-[2.75rem] sm:leading-[3.25rem]">
        {title}
      </h1>
      {children}
    </main>
  );
  return (
    <div className="app-page">
      <div
        className={cn(
          'rmm-column mx-auto flex w-full max-w-3xl flex-1 flex-col pr-[max(1.25rem,var(--safe-right))] pl-[max(1.25rem,var(--safe-left))]',
          (split || wide) && 'lg:max-w-6xl',
        )}
      >
        {/* With large text the toggle and "Change input" wrap below the back link (kept at the
            end), and below each other if they must, rather than widen the page. */}
        <header className="flex flex-wrap items-center justify-between gap-2 pt-[calc(0.5rem+var(--safe-top))]">
          <Link
            to={back?.to ?? '/rmhmusic'}
            className="-ms-3 flex min-h-11 min-w-0 items-center gap-1.5 rounded-app-sm px-3 py-2 text-sm font-medium text-app-text-muted transition-colors hover:text-app-text"
          >
            <ArrowLeft className="h-4 w-4 shrink-0 rtl-flip" aria-hidden="true" />
            <span>
              {back?.label ??
                t('back-to-lessons', {
                  defaultValue: 'Back to lessons',
                })}
            </span>
          </Link>
          <div className="ms-auto flex min-w-0 flex-wrap items-center justify-end gap-2">
            <ModeToggle />
            {action}
          </div>
        </header>
        {split ? (
          <div className="flex flex-1 flex-col lg:grid lg:grid-cols-[minmax(0,1fr)_20rem] lg:items-start lg:gap-8 xl:grid-cols-[minmax(0,1fr)_24rem]">
            {main}
            <aside
              aria-label={t('side-panel', {
                defaultValue: 'Options',
              })}
              className="min-w-0 pb-[calc(2rem+var(--safe-bottom))] lg:sticky lg:top-4 lg:pt-4 lg:pb-8"
            >
              {aside}
            </aside>
          </div>
        ) : (
          main
        )}
      </div>
    </div>
  );
}

import { useId } from 'react';
import { Link } from '@tanstack/react-router';
import { ArrowLeft } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Breadcrumbs, type BreadcrumbItem } from '@/components/ui/breadcrumbs';
import { cn } from '@/lib/utils';
import { DEFAULT_WIDTH, WIDE_WIDTH } from '@/lib/layout-width';
import { AnimatedMain } from './AnimatedMain';
import { WorldButton } from '@/components/world/WorldButton';
import { useRenderedPathname } from '@/components/shell/shell-router-state';
import { isWorldRoute } from '@/lib/world/where';
import { ContextRail } from './ContextRail';

interface PageFrameProps {
  children: React.ReactNode;
  /**
   * Page-specific content for the shell's live rail. Portalled into the rail on
   * wide screens and dropped entirely on narrow ones — supplementary only.
   */
  rightSidebar?: React.ReactNode;
  wide?: boolean;
  /**
   * Extra classes for the scrolling column. The frame always supplies
   * `w-full min-w-0`; pass `noDockPadding` rather than fighting `pb-dock` here.
   */
  className?: string;
  /**
   * Drop the bottom inset that keeps content clear of the floating dock. Only
   * for pages that end in their own full-bleed element.
   */
  noDockPadding?: boolean;
}

/**
 * The page frame with no header — `AnimatedMain` at the right measure, the
 * dock inset, and the live-rail portal.
 *
 * This exists because 26 routes hand-rolled exactly this: they render a column
 * component that already draws its own `ColumnHeader` (Explore, Bookmarks,
 * Ranked, Drafts, Achievements, the thread and profile views …), so
 * `PageLayout` would have stacked a second title above the first, and the only
 * way out was to import `AnimatedMain` and `ContextRail` directly and repeat
 * the arithmetic. Which meant the frame — the measure, the `pb-dock` inset, the
 * rail reservation — was written out 26 more times and drifted: three widths,
 * two rail spellings, and 21 files still importing a `targetWidth` constant the
 * API had stopped taking.
 *
 * So: `PageLayout` when the page needs a title, `PageFrame` when its content
 * already has one. Nothing under `app/routes/_site/` should import
 * `AnimatedMain` directly — `lib/__tests__/design-consistency.test.ts` enforces
 * that, with an allowlist for the handful of genuinely bespoke shells.
 */
export function PageFrame({
  children,
  rightSidebar,
  wide,
  className,
  noDockPadding,
}: PageFrameProps) {
  const targetWidth = wide ? WIDE_WIDTH : DEFAULT_WIDTH;
  const worldRoute = isWorldRoute(useRenderedPathname());
  return (
    <>
      <AnimatedMain
        className={cn('w-full min-w-0', !noDockPadding && 'pb-dock', className)}
        targetWidth={targetWidth}
        wide={wide}
      >
        {worldRoute && <WorldButton />}
        {children}
      </AnimatedMain>
      <ContextRail>{rightSidebar}</ContextRail>
    </>
  );
}

interface PageLayoutProps {
  title: string;
  description?: string;
  children: React.ReactNode;
  /**
   * Page-specific content for the shell's live rail. Portalled into the rail on
   * wide screens and dropped entirely on narrow ones — supplementary only.
   */
  rightSidebar?: React.ReactNode;
  headerRight?: React.ReactNode;
  wide?: boolean;
  /**
   * Where the back link goes. It may carry a query (`/compete?tab=wagers`) so a
   * detail page returns to the tab of the hub it belongs to; the query is handed
   * to the router as `search`, because a router `to` is a path only.
   */
  backTo?: string;
  backLabel?: string;
  breadcrumbs?: BreadcrumbItem[];
  /**
   * Let the title run onto more than one line.
   *
   * Titles wrap by default so localized labels fit narrow screens. Pass false
   * only for explicitly compact headers that need truncation.
   */
  wrapTitle?: boolean;
  /**
   * The title and description are someone's own words (an article's title and lede), not the page's name. Each then
   * takes its direction from its own text (`dir="auto"`), so English inside an Arabic page keeps its punctuation at
   * the end. Page names stay in the page's direction.
   */
  userText?: boolean;
}

/**
 * Compact, mobile-first title block shared by standard routes.
 *
 * There is no kicker above the title. Every standard page used to print
 * "RMH STUDIOS PRESENTS" there — the same eyebrow on ~90 routes, directly under
 * a top bar that already says RMH Studios, so it carried no information about
 * the page it sat on and pushed every title down a line (UI minimalism audit,
 * 2026-10-09). The meta row now exists only when it has a job: the back link.
 *
 * Do not put a `{/* … *\/}` comment immediately before a `t()` call in this
 * file's JSX: `i18next-cli` silently skips the call that follows one, the key
 * never reaches `locales/`, and every non-English locale quietly falls back to
 * the English `defaultValue`. Explanations go here instead.
 */
export function PageLayout({
  title,
  description,
  children,
  rightSidebar,
  headerRight,
  wide,
  backTo,
  backLabel,
  breadcrumbs,
  wrapTitle,
  userText,
}: PageLayoutProps) {
  const { t } = useTranslation('feed');
  const descriptionId = useId();
  const worldRoute = isWorldRoute(useRenderedPathname());
  // The shell's frame owns the rail track now, so a page's own width no longer
  // depends on whether it supplies rail content — `wide` alone decides whether
  // the column takes its reading measure or the whole content track.
  const targetWidth = wide ? WIDE_WIDTH : DEFAULT_WIDTH;

  return (
    <>
      <AnimatedMain className="w-full min-w-0 pb-dock" targetWidth={targetWidth} wide={wide}>
        {worldRoute && <WorldButton />}
        <header
          data-slot="page-header"
          className="page-heading"
          aria-describedby={description ? descriptionId : undefined}
        >
          {backTo && (
            <div className="page-heading__meta">
              <Link
                to={backTo.split('?')[0]}
                search={
                  backTo.includes('?')
                    ? Object.fromEntries(new URLSearchParams(backTo.slice(backTo.indexOf('?') + 1)))
                    : undefined
                }
                className="page-heading__back"
                aria-label={backLabel ?? t('back', { defaultValue: 'Back' })}
              >
                <ArrowLeft aria-hidden />
                <span>{backLabel ?? t('back', { defaultValue: 'Back' })}</span>
              </Link>
            </div>
          )}

          {breadcrumbs && breadcrumbs.length > 0 && (
            <Breadcrumbs items={breadcrumbs} className="page-heading__breadcrumbs" />
          )}

          <div className="page-heading__content">
            <div className="min-w-0">
              <h1 className="t-title" dir={userText ? 'auto' : undefined}>
                <span
                  className={
                    wrapTitle === false ? 'block min-w-0 truncate' : 'block min-w-0 break-words'
                  }
                >
                  {title}
                </span>
              </h1>
              {description && (
                <p
                  id={descriptionId}
                  data-slot="page-description"
                  className="t-body"
                  dir={userText ? 'auto' : undefined}
                >
                  {description}
                </p>
              )}
            </div>
            {headerRight && <div data-slot="page-header-action">{headerRight}</div>}
          </div>
        </header>

        <div data-slot="page-content" className="min-w-0">
          {children}
        </div>
      </AnimatedMain>

      <ContextRail>{rightSidebar}</ContextRail>
    </>
  );
}

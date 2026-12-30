import { useId, type CSSProperties } from 'react';
import { Link } from '@tanstack/react-router';
import { ArrowLeft } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { NoMargin } from '@/components/shell/NoMargin';
import { Breadcrumbs, type BreadcrumbItem } from '@/components/ui/breadcrumbs';
import { titleEms } from '@/lib/title-ems';
import { cn } from '@/lib/utils';
import { AnimatedMain } from './AnimatedMain';
import { ContextRail } from './ContextRail';

interface PageFrameProps {
  children: React.ReactNode;
  /**
   * Page-specific content for the shell's live rail. Portalled into the rail on
   * wide screens and dropped entirely on narrow ones — supplementary only.
   */
  rightSidebar?: React.ReactNode;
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
 * API had stopped taking. There is one measure: every page's column has the same
 * box (site-shell.css, "ONE FRAME FOR EVERY PAGE"); no page opts into a wider one.
 *
 * So: `PageLayout` when the page needs a title, `PageFrame` when its content
 * already has one. Nothing under `app/routes/_site/` should import
 * `AnimatedMain` directly — `lib/__tests__/design-consistency.test.ts` enforces
 * that, with an allowlist for the handful of genuinely bespoke shells.
 */
export function PageFrame({
  children,
  rightSidebar,
  className,
  noDockPadding,
}: PageFrameProps) {
  return (
    <>
      <AnimatedMain className={cn('w-full min-w-0', !noDockPadding && 'pb-dock', className)}>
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
  /** The page takes the window up to its end edge, margin and all: for a wall of things, never for reading. */
  wide?: boolean;
}

/**
 * Compact, mobile-first title block shared by standard routes.
 *
 * Above the title, only the back link, when the page has somewhere to go back
 * to: no eyebrow (owner, 2026-12-14: "remove all eyebrows or unnecessary text").
 * A measuring rule closes the head (components/shell/orbit-signature.css). No
 * full stop after the title (owner, 2026-12-15: removed).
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
  backTo,
  backLabel,
  breadcrumbs,
  wrapTitle,
  userText,
  wide,
}: PageLayoutProps) {
  const { t } = useTranslation('feed');
  const descriptionId = useId();
  return (
    <>
      <AnimatedMain className="w-full min-w-0 pb-dock">
        {wide && <NoMargin wide />}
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

          {/* A trail of one unlinked crumb is the page's own title said twice above it: drawn only when it leads somewhere. */}
          {breadcrumbs && breadcrumbs.some((b) => b.to) && (
            <Breadcrumbs items={breadcrumbs} className="page-heading__breadcrumbs" />
          )}

          <div className="page-heading__content">
            <div className="min-w-0">
              <h1
                className="t-title"
                dir={userText ? 'auto' : undefined}
                style={{ '--w': titleEms(title).toFixed(2) } as CSSProperties}
              >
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
                >
                  {/* Isolated: a sentence still in English on an Arabic page (the catalog not landed yet) keeps its own
                      punctuation, and the paragraph keeps the page's direction, so it aligns to the page's start. */}
                  <bdi>{description}</bdi>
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

import { useId, type CSSProperties } from 'react';
import { Link, useRouter } from '@tanstack/react-router';
import { ArrowLeft } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { Breadcrumbs, type BreadcrumbItem } from '@/components/ui/breadcrumbs';
import { cn } from '@/lib/utils';
import { useRenderedPathname } from '@/components/shell/shell-router-state';
import { AnimatedMain } from './AnimatedMain';
import { ContextRail } from './ContextRail';

/**
 * The folio over a page's title (Broadsheet, 2026-12-14): the page's place in the site written as a file path,
 * `RMH / SETTINGS / APPEARANCE`, in the mono face, after the tab of a file in a drawer (Mosby's Files) and a print
 * shop's job ticket (Carter Ogunsola). It repeats what the URL and the breadcrumbs already say, so it is hidden from a
 * screen reader. A long segment (an id) is cut to its first eight characters.
 */
export function folioSegments(pathname: string): string[] {
  return pathname
    .split('/')
    .filter(Boolean)
    .map((seg) => {
      let s = seg;
      try {
        s = decodeURIComponent(seg);
      } catch {
        // A malformed escape stays as it was written.
      }
      s = s.replace(/^[$@]/, '').replace(/[-_.]+/g, ' ');
      return s.length > 18 ? `${s.slice(0, 8)}…` : s;
    });
}

function FolioPath() {
  // Rendered only under a router (a component test may mount PageLayout bare).
  const { t } = useTranslation('feed');
  const segments = folioSegments(useRenderedPathname());
  return (
    <div className="page-heading__folio" aria-hidden>
      <bdi dir="ltr" className="page-heading__folio-path">
        <span>{t('folio-root', { defaultValue: 'RMH' })}</span>
        {segments.map((seg, i) => (
          <span key={`${i}-${seg}`}>
            <span className="page-heading__folio-sep">/</span>
            {seg}
          </span>
        ))}
      </bdi>
    </div>
  );
}

function Folio() {
  const router = useRouter({ warn: false });
  return router ? <FolioPath /> : null;
}

/**
 * The title, word by word (Broadsheet): each word rises out of its own line box when the page arrives, 45ms after the
 * one before, so the name is set like a headline being pulled from a press. Words, never letters: splitting a word
 * would break Arabic shaping and ligatures. The heading keeps the whole title as its accessible name. Under Still and
 * reduced motion the words are simply there (feed/base.css).
 */
function KineticTitle({ text }: { text: string }) {
  const parts = text.split(/(\s+)/);
  let n = 0;
  return (
    <>
      {parts.map((part, i) => {
        if (!part) return null;
        if (/^\s+$/.test(part)) return part;
        const index = n++;
        return (
          <span key={i} className="page-heading__word" style={{ '--i': Math.min(index, 12) } as CSSProperties}>
            <span>{part}</span>
          </span>
        );
      })}
    </>
  );
}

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
  backTo,
  backLabel,
  breadcrumbs,
  wrapTitle,
  userText,
}: PageLayoutProps) {
  const { t } = useTranslation('feed');
  const descriptionId = useId();
  return (
    <>
      <AnimatedMain className="w-full min-w-0 pb-dock">
        <header
          data-slot="page-header"
          className="page-heading"
          aria-describedby={description ? descriptionId : undefined}
        >
          <Folio />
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
                className="t-title page-heading__title"
                data-user-text={userText ? '' : undefined}
                dir={userText ? 'auto' : undefined}
                aria-label={wrapTitle === false ? undefined : title}
              >
                <span
                  className={
                    wrapTitle === false ? 'block min-w-0 truncate' : 'block min-w-0 break-words'
                  }
                >
                  {wrapTitle === false ? title : <KineticTitle text={title} />}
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

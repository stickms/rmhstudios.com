import { lazy } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { BookMarked, Highlighter, NotebookPen, Target } from 'lucide-react';
import { useFlyoverEnd } from '@/components/flyover/useFlyoverEnd';
import { Tabs } from '@/components/ui/tabs';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { parseReadingTab, type ReadingTab } from '@/lib/reading/tabs';
import { ReadingTimeSkeleton } from './ReadingTimeSkeleton';
import { HighlightRowsSkeleton } from './HighlightRowsSkeleton';

const MyHighlightsPanel = lazy(() => import('./MyHighlightsPanel'));
const HighlightsNotebook = lazy(() => import('./HighlightsNotebook'));
const ShelvesPanel = lazy(() => import('./ShelvesPanel'));
const ReadingTimeSection = lazy(() => import('./ReadingTimeSection'));
const ChallengePanel = lazy(() => import('./ChallengePanel'));

/**
 * "My reading": highlights and notes (L1), shelves (L7) and the yearly reading
 * challenge (L3), as the library's `?view=reading` section. It was the
 * standalone /reading page until the 2026-11-19 consolidation; that route now
 * redirects here and carries its `?tab=` along. The sub-tab is `&tab=` on
 * /library, so each part still has its own address.
 */
export function MyReadingView({ tab }: { tab: ReadingTab }) {
  const { t } = useTranslation('f-reading');
  const navigate = useNavigate();
  // Flyover (26): the sections load inside the panel, the page itself has nothing more to fetch once hydrated.
  const flyEnd = useFlyoverEnd(true);
  return (
    <section
      className="w-full space-y-4 pt-2 pb-12"
      aria-labelledby="my-reading-title"
      data-flyover-surface="reading"
      data-fly-end={flyEnd}
    >
      <div>
        <h2 id="my-reading-title" className="t-heading">
          {t('my-reading', {
            defaultValue: 'My reading',
          })}
        </h2>
        <p className="t-body mt-1 text-site-text-muted">
          {t('my-reading-lede', {
            defaultValue: 'Your highlights and notes, your shelves, and your reading challenge.',
          })}
        </p>
      </div>
      <ArrivalSuspense fallback={<ReadingTimeSkeleton />}>
        <ReadingTimeSection />
      </ArrivalSuspense>
      <Tabs
        aria-label={t('my-reading-tabs', {
          defaultValue: 'My reading sections',
        })}
        value={tab}
        onChange={(id) =>
          void navigate({
            to: '/library',
            search: {
              view: 'reading',
              tab: parseReadingTab(id),
            },
            replace: true,
            resetScroll: false,
          })
        }
        tabs={[
          {
            id: 'highlights',
            label: t('tab-highlights', {
              defaultValue: 'Highlights',
            }),
            icon: Highlighter,
          },
          {
            id: 'notebook',
            label: t('tab-notebook', {
              ns: 'highlights',
              defaultValue: 'Notebook',
            }),
            icon: NotebookPen,
          },
          {
            id: 'shelves',
            label: t('tab-shelves', {
              defaultValue: 'Shelves',
            }),
            icon: BookMarked,
          },
          {
            id: 'challenge',
            label: t('tab-challenge', {
              defaultValue: 'Challenge',
            }),
            icon: Target,
          },
        ]}
      />
      <div>
        {/* While a tab's chunk loads: rows of the tab's own row shape, not one 160px block. */}
        <ArrivalSuspense fallback={<HighlightRowsSkeleton variant={tab === 'notebook' ? 'notebook' : 'list'} />}>
          {tab === 'highlights' ? <MyHighlightsPanel /> : null}
          {tab === 'notebook' ? <HighlightsNotebook /> : null}
          {tab === 'shelves' ? <ShelvesPanel /> : null}
          {tab === 'challenge' ? <ChallengePanel /> : null}
        </ArrivalSuspense>
      </div>
    </section>
  );
}

/**
 * The study section's pending views (`/study`, `/study/browse`, `/study/stats`). Each page draws its own title and the
 * shared `StudyTabs` strip, so when a page's loader (or its chunk) took longer than the router's `defaultPendingMs`, the
 * generic `RoutePending` replaced the whole column, title and strip included, and the page came back from 40%: the
 * strip's glide to the picked tab was undone by a skeleton. These draw the destination's own title and the real strip
 * (the strip remounts and keeps gliding from where its predecessor's marker was), with rows only under them; when the
 * page replaces one, the title and strip stay put and only what replaced the rows fades (`markRouteArrival('held')`).
 *
 * Each route loads its export with `lazyRouteComponent` through one shared import (`studyPending`), so none of this is
 * in the entry chunk: a route's pendingComponent is not split out of the route module.
 */
import { useLayoutEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { BarChart3, BookOpen, Library } from 'lucide-react';
import { ColumnHeader } from '@/components/feed/ColumnHeader';
import { PageFrame } from '@/components/feed/PageLayout';
import { StudyTabs } from '@/components/feed/StudyTabs';
import { markRouteArrival } from '@/components/ui/arrive';
import { PendingRows } from '@/components/ui/RoutePending';
import type { LucideIcon } from 'lucide-react';

function StudyPagePending({
  icon,
  title,
  active,
}: {
  icon: LucideIcon;
  title: string;
  active: '/study' | '/study/browse' | '/study/stats';
}) {
  const { t: tUi } = useTranslation('c-ui');
  useLayoutEffect(() => () => markRouteArrival('held'), []);
  return (
    <PageFrame>
      <ColumnHeader icon={icon} title={title} />
      <StudyTabs active={active} />
      <div role="status" aria-label={tUi('loading', { defaultValue: 'Loading…' })} aria-busy="true" className="min-w-0">
        <PendingRows />
      </div>
    </PageFrame>
  );
}

export function StudyDecksPending() {
  const { t } = useTranslation('feed');
  return <StudyPagePending icon={BookOpen} title={t('flashcards-title', { defaultValue: 'Flashcards' })} active="/study" />;
}

export function StudyBrowsePending() {
  const { t } = useTranslation('feed');
  return (
    <StudyPagePending icon={Library} title={t('deck-marketplace', { defaultValue: 'Browse decks' })} active="/study/browse" />
  );
}

export function StudyStatsPending() {
  const { t } = useTranslation('study-stats');
  return <StudyPagePending icon={BarChart3} title={t('title', { defaultValue: 'Study statistics' })} active="/study/stats" />;
}

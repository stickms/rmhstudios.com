/**
 * /sections: every destination as a plain list (Steel G7).
 *
 * It is what the phone globe's button links to with scripting off, so it is markup and links only: no data loader, no
 * client behaviour on the page's own content. The five sections come first, in the order of the globe and the sidebar,
 * then the destinations the five words do not name (the old navigation's other entries), then the reference pages the
 * margin's foot carries (`FOOT_LINKS`), then the account links.
 */
import { createFileRoute } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { SectionsList } from '@/components/shell/SectionsList';
import { buildCanonical, buildMeta } from '@/lib/seo';

export const Route = createFileRoute('/_site/sections')({
  head: () => ({
    meta: buildMeta({
      title: 'Sections | RMH Studios',
      description: 'Every place on RMH Studios, as one list.',
      path: '/sections',
    }),
    links: [buildCanonical('/sections')],
  }),
  component: SectionsPage,
});

function SectionsPage() {
  const { t } = useTranslation('feed');
  // The normal page frame and its margin, like every other page: the list reads in the one 640px column.
  return (
    <PageLayout title={t('shell-sections-title', { defaultValue: 'Sections' })}>
      <SectionsList />
    </PageLayout>
  );
}

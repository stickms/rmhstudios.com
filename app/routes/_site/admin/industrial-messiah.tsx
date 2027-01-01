import { createFileRoute } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AdminBody } from '@/components/admin/AdminBody';
import { CrashesTab } from '@/components/admin/game-reports/CrashesTab';
import { PageLayout } from '@/components/feed/PageLayout';
import { noindexHead } from '@/lib/seo';

export const Route = createFileRoute('/_site/admin/industrial-messiah')({
  head: () =>
    noindexHead(
      'Industrial Messiah | Admin',
      'Crash reports and play statistics of Industrial Messiah. Admins only.',
    ),
  component: IndustrialMessiahPage,
});

function IndustrialMessiahPage() {
  const { t } = useTranslation('f-ops');
  return (
    <PageLayout title={t('gr-title', { defaultValue: 'Industrial Messiah' })} backTo="/admin">
      <AdminBody>
        <CrashesTab />
      </AdminBody>
    </PageLayout>
  );
}

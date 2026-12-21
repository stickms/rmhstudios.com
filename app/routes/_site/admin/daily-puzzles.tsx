import { createFileRoute } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { AdminBody } from '@/components/admin/AdminBody';
import { DailyPuzzlesAdmin } from '@/components/admin/DailyPuzzlesAdmin';
import { PageLayout } from '@/components/feed/PageLayout';

export const Route = createFileRoute('/_site/admin/daily-puzzles')({
  head: () => ({
    meta: [{ title: 'Daily puzzles | Admin | RMH Studios' }],
  }),
  component: AdminDailyPuzzlesPage,
});

function AdminDailyPuzzlesPage() {
  const { t } = useTranslation('puzzle-reports');
  return (
    <PageLayout
      title={t('page-title', { defaultValue: 'Daily puzzles' })}
      backTo="/admin"
    >
      <AdminBody>
        <DailyPuzzlesAdmin />
      </AdminBody>
    </PageLayout>
  );
}

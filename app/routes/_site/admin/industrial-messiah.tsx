import { createFileRoute } from '@tanstack/react-router';
import { useState } from 'react';
import { Bug, Gauge } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { AdminBody } from '@/components/admin/AdminBody';
import { CrashesTab } from '@/components/admin/game-reports/CrashesTab';
import { PlayTab } from '@/components/admin/game-reports/PlayTab';
import { PageLayout } from '@/components/feed/PageLayout';
import { Tabs } from '@/components/ui/tabs';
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
  const [tab, setTab] = useState<'crashes' | 'play'>('crashes');
  return (
    <PageLayout title={t('gr-title', { defaultValue: 'Industrial Messiah' })} backTo="/admin">
      <AdminBody>
        <Tabs
          aria-label={t('gr-tabs', { defaultValue: 'Reports' })}
          value={tab}
          onChange={(id) => setTab(id as 'crashes' | 'play')}
          tabs={[
            { id: 'crashes', label: t('gr-tab-crashes', { defaultValue: 'Crashes' }), icon: Bug },
            { id: 'play', label: t('gr-tab-play', { defaultValue: 'Play' }), icon: Gauge },
          ]}
        />
        {tab === 'crashes' ? <CrashesTab /> : <PlayTab />}
      </AdminBody>
    </PageLayout>
  );
}

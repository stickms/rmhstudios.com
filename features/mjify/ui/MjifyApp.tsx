import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';

/** Placeholder page; the stage and controls replace it. */
export default function MjifyApp() {
  const { t } = useTranslation('mjify');
  return (
    <PageLayout
      title={t('title', { defaultValue: 'MJify' })}
      description={t('description', { defaultValue: 'Turn any image into Marlon Jack.' })}
    >
      {null}
    </PageLayout>
  );
}

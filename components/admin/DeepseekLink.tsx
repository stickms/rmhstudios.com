import { AdminHubCard } from '@/components/admin/AdminHubCard';
import { useTranslation } from 'react-i18next';

/** The /admin card that leads to the DeepSeek balance page. */
export function DeepseekLink() {
  const { t } = useTranslation('f-deepseek');
  return (
    <AdminHubCard
      to="/admin/deepseek"
      title={t('link-title', {
        defaultValue: 'DeepSeek Balance',
      })}
    />
  );
}

import { useTranslation } from 'react-i18next';
import { AdminHubCard } from '@/components/admin/AdminHubCard';

/** The /admin card that leads to Industrial Messiah's reports. */
export function GameReportsLink() {
  const { t } = useTranslation('f-ops');
  return (
    <AdminHubCard
      to="/admin/industrial-messiah"
      title={t('gr-title', { defaultValue: 'Industrial Messiah' })}
      description={t('gr-link-description', {
        defaultValue: 'The game’s crash reports and play statistics.',
      })}
    />
  );
}

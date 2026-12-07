/** RMH Capital is a parody. Every page that names a transaction carries this. */
import { useTranslation } from 'react-i18next';

export function SatireNotice({ className = '' }: { className?: string }) {
  const { t } = useTranslation('c-rmh-capital');
  return (
    <p className={`rc-notice rc-t-small ${className}`.trim()}>
      {t('satire-notice', {
        defaultValue:
          'RMH Capital is a work of satire. The transactions described on this site are fictional. No company or individual named has any connection to them.',
      })}
    </p>
  );
}

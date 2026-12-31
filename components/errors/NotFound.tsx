import { useTranslation } from 'react-i18next';
import { Astray } from '@/components/errors/Astray';

/**
 * The 404 used as the root (and site layout) `notFoundComponent`: inside the shell and outside it.
 * The design is `Astray`'s, which the Rust pages share.
 */
export function NotFound() {
  const { t } = useTranslation('c-ui');
  return (
    <Astray
      mark="404"
      title={t('astray-missing-title', { defaultValue: 'Nothing is at this address' })}
      said={t('astray-missing-body', { defaultValue: 'It may have moved or been removed.' })}
    />
  );
}

export default NotFound;

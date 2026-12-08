/** Predictions, leagues and markets exist for general elections only: elsewhere the page says so and links back. */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { useElectionsLive } from './context';

export function GeneralGate({ children }: { children: ReactNode }) {
  const { t } = useTranslation('c-elections');
  const { isGeneral, cycle, setCycle } = useElectionsLive();
  if (isGeneral) return <>{children}</>;
  return (
    <div className="pg-gate" role="note">
      <p>
        {t('site.generalOnly', {
          defaultValue: 'Predictions, leagues and markets open for general elections. This page is showing {{title}}.',
          title: cycle.title,
        })}
      </p>
      <button type="button" className="el-btn" onClick={() => setCycle(String(cycle.year - (cycle.year % 2)))}>
        {t('days.back', { defaultValue: '← Back to the general election' })}
      </button>
    </div>
  );
}

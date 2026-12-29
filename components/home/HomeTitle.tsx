import { useTranslation } from 'react-i18next';
import './home-orbit.css';

/**
 * Home's title card: "RMH Studios Presents", written in ink on arrival (owner, 2026-12-29). The motion is CSS only, so
 * it plays from the server's HTML, before any script.
 */
export function HomeTitle() {
  const { t } = useTranslation('feed');
  const line = `${t('home-hero-presents-a', { defaultValue: 'RMH Studios' })} ${t('home-hero-presents-b', { defaultValue: 'Presents' })}`;
  return (
    <h1 className="home-title" data-slot="home-title">
      <span className="home-title__ink" data-ink={line}>
        {line}
      </span>
    </h1>
  );
}

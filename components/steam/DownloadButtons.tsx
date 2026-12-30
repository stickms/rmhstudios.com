import { useEffect, useId, useState } from 'react';
import { Download } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { downloadPath, SYSTEM_NAMES, systemOf, type System } from '@/lib/games/downloads';

/**
 * A press for each system a game is made for: the newest version starts to download and the page stays. The green one is
 * the reader's own system once the browser has said which it is, and until then the first.
 */
export function DownloadButtons({ gameId, systems }: { gameId: string; systems: readonly System[] }) {
  const { t } = useTranslation('games-hub');
  const [own, setOwn] = useState<System | null>(null);
  useEffect(() => setOwn(systemOf(navigator.userAgent)), []);
  const heading = useId();
  const first = own && systems.includes(own) ? own : systems[0];
  return (
    <div className="stm-downloads" role="group" aria-labelledby={heading}>
      <span id={heading} className="stm-downloads-word">
        <Download aria-hidden />
        {t('steam-download', { defaultValue: 'Download' })}
      </span>
      {systems.map((system) => (
        <a
          key={system}
          className={system === first ? 'stm-btn stm-btn-get stm-btn-play' : 'stm-btn stm-btn-get'}
          href={downloadPath(gameId, system)}
          aria-label={t('steam-download-for', {
            defaultValue: 'Download for {{system}}',
            system: SYSTEM_NAMES[system],
          })}
        >
          <bdi>{SYSTEM_NAMES[system]}</bdi>
        </a>
      ))}
    </div>
  );
}

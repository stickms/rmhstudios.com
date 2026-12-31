import { useEffect, useRef, useState } from 'react';
import { ChevronDown, Download } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { downloadPath, SYSTEM_NAMES, systemOf, type System } from '@/lib/games/downloads';

/**
 * The green button of a game to download, with Steam's drop-down at its end. The button loads the newest version for the
 * system named beside it, which is the reader's own once the browser has said which; the list has the others, and a
 * press there loads that one at once. On a phone, which has no version, the button opens the list.
 */
export function DownloadButton({ gameId, systems }: { gameId: string; systems: readonly System[] }) {
  const { t } = useTranslation('games-hub');
  /** Not known until the page has looked, and null where the game is not made for it. */
  const [system, setSystem] = useState<System | null>();
  const menu = useRef<HTMLDetailsElement>(null);

  useEffect(() => {
    const own = systemOf(navigator.userAgent);
    setSystem(own && systems.includes(own) ? own : null);
  }, [systems]);

  // A native details element closes neither on a press outside it nor on Escape.
  useEffect(() => {
    const el = menu.current;
    if (!el) return;
    const onPointerDown = (e: PointerEvent) => {
      if (el.open && !el.contains(e.target as Node)) el.open = false;
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || !el.open) return;
      el.open = false;
      el.querySelector('summary')?.focus();
    };
    document.addEventListener('pointerdown', onPointerDown);
    el.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('pointerdown', onPointerDown);
      el.removeEventListener('keydown', onKeyDown);
    };
  }, []);

  const forSystem = (which: System) =>
    t('steam-download-for', { defaultValue: 'Download for {{system}}', system: SYSTEM_NAMES[which] });

  return (
    <div className="stm-get">
      <a
        className="stm-btn stm-btn-play stm-get-go"
        href={downloadPath(gameId, system ?? undefined)}
        aria-label={system ? forSystem(system) : undefined}
        onClick={(e) => {
          if (system !== null || !menu.current) return;
          e.preventDefault();
          menu.current.open = true;
          menu.current.querySelector('summary')?.focus();
        }}
      >
        <Download aria-hidden />
        {t('steam-download', { defaultValue: 'Download' })}
      </a>
      <details ref={menu} className="stm-collmenu stm-get-menu">
        <summary
          className="stm-btn stm-btn-play"
          aria-label={t('steam-download-system', { defaultValue: 'Choose your system' })}
        >
          <bdi>{system ? SYSTEM_NAMES[system] : null}</bdi>
          <ChevronDown aria-hidden />
        </summary>
        <ul className="stm-collmenu-panel">
          {systems.map((each) => (
            <li key={each}>
              <a
                className="stm-collmenu-row"
                href={downloadPath(gameId, each)}
                aria-label={forSystem(each)}
                aria-current={each === system || undefined}
                onClick={() => {
                  setSystem(each);
                  if (menu.current) menu.current.open = false;
                }}
              >
                <bdi>{SYSTEM_NAMES[each]}</bdi>
                <Download aria-hidden size={16} />
              </a>
            </li>
          ))}
        </ul>
      </details>
    </div>
  );
}

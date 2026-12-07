/**
 * /elections/watch: a control-room monitor wall. Full-bleed below the bar: a slate and a clock (Eastern time and the
 * next poll closing) across the top, the monitors on the left, and chat and the Briefing Room lobby riding a rail on
 * the right. On a phone the rail becomes two tabs. The one "on air" monitor carries a tally light and the word ON AIR.
 */
import { useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { useElectionsLive } from './context';
import { WatchParty } from '../WatchParty';
import { ElectionChat } from '../ElectionChat';
import { RoomLobby } from '../room/RoomLobby';
import { EditionHead } from './EditionHead';

function useNextClosing() {
  const { snapshot, now } = useElectionsLive();
  return useMemo(() => {
    if (!snapshot || !now) return null;
    const upcoming = Object.values(snapshot.pollClosings)
      .filter((c) => new Date(c.iso).getTime() > now.getTime())
      .sort((a, b) => a.iso.localeCompare(b.iso));
    if (!upcoming.length) return null;
    const first = upcoming[0].iso;
    return {
      n: upcoming.filter((c) => c.iso === first).length,
      minutes: Math.max(1, Math.round((new Date(first).getTime() - now.getTime()) / 60_000)),
    };
  }, [snapshot, now]);
}

export function WatchPage() {
  const { t } = useTranslation('c-elections');
  const { param, openRoom, now } = useElectionsLive();
  const [rail, setRail] = useState<'chat' | 'rooms'>('chat');
  const next = useNextClosing();
  const { time } = useLocaleFormat();
  const clock = now ? time(now, { hour: 'numeric', minute: '2-digit', timeZone: 'America/New_York' }) : '--:--';
  return (
    <div className="pg" data-page="watch">
      <div className="wt-page">
        <div className="wt-ed">
          <EditionHead page={t('site.nav.watch', { defaultValue: 'Watch' })} />
        </div>
        <header className="wt-bar">
          <h1 className="wt-slate-title">{t('watch.slate', { defaultValue: 'Watch: monitor wall' })}</h1>
          <p className="wt-clock">
            <span className="wt-clock__t" role="timer" aria-label={t('watch.clockLabel', { defaultValue: 'Eastern time' })}>
              {clock} <small>ET</small>
            </span>
            <span className="wt-clock__n">
              {next
                ? t('watch.closing', {
                    count: Number(next.n),
                    defaultValue_one: 'Polls closing: {{n}} state in {{m}} min',
                    defaultValue: 'Polls closing: {{n}} states in {{m}} min',
                    n: next.n,
                    m: next.minutes,
                  })
                : t('watch.noClosing', { defaultValue: 'No poll closings ahead' })}
            </span>
          </p>
        </header>
        <div className="wt-grid">
          <section id="live" className="wt-wall" aria-label={t('site.watch.party', { defaultValue: 'The watch party' })}>
            <WatchParty />
          </section>
          <aside className="wt-rail" data-show={rail}>
            <div className="wt-tabs" role="group" aria-label={t('watch.rail', { defaultValue: 'Side rail' })}>
              <button type="button" aria-pressed={rail === 'chat'} onClick={() => setRail('chat')}>
                {t('watch.tabChat', { defaultValue: 'Chat' })}
              </button>
              <button type="button" aria-pressed={rail === 'rooms'} onClick={() => setRail('rooms')}>
                {t('watch.tabRooms', { defaultValue: 'Rooms' })}
              </button>
            </div>
            <section className="wt-chat" aria-label={t('watch.tabChat', { defaultValue: 'Chat' })}>
              <ElectionChat cycle={param} height={420} />
            </section>
            <section id="rooms" className="wt-rooms" aria-labelledby="wt-rooms-h">
              <h2 id="wt-rooms-h">{t('rooms.briefing1', { defaultValue: 'Briefing' })} {t('rooms.briefing2', { defaultValue: 'Room' })}</h2>
              <p>
                {t('rooms.lede', {
                  defaultValue:
                    'Full-screen, up to four panes: streams from different services at once, live graphs, the map, the wire and chat. Follow the action automatically or pick your states.',
                })}
              </p>
              <RoomLobby cycle={param} onOpen={openRoom} />
            </section>
          </aside>
        </div>
      </div>
    </div>
  );
}

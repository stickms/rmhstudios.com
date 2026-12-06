/**
 * s17-10 — a member game night on its event card: the rotation, the game on now with "Join", and, for the host and
 * co-hosts, "Open lobby" to post that game's code. Rows on rules, no boxes. The end of the live game renders in UTC until
 * mount, then in the viewer's zone, so the server's first paint matches the client's.
 */
import { useState, useSyncExternalStore } from 'react';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { games } from '@/lib/catalog';
import { api } from '@/lib/contract/client';
import { joinHref } from '@/lib/competitive/game-night-join';
import { patchLobbyApi } from '@/lib/events/game-night-lobby.contract';
import type { EventGameNightDTO } from '@/lib/events/game-night';

const noSubscription = () => () => {};

function useViewerTimeZone(): string {
  return useSyncExternalStore(
    noSubscription,
    () => Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC',
    () => 'UTC',
  );
}

const gameOf = (id: string) => games.find((g) => g.id === id);

export function GameNightPanel({
  eventId,
  gameNight,
  canPost,
  canceled,
}: {
  eventId: string;
  gameNight: EventGameNightDTO;
  /** The viewer is the host or an accepted co-host. */
  canPost: boolean;
  canceled: boolean;
}) {
  const { t } = useTranslation('game-nights');
  const refusalText = useRefusalText();
  const fmt = useLocaleFormat();
  const timeZone = useViewerTimeZone();
  const [live, setLive] = useState(gameNight.live);
  const [code, setCode] = useState('');
  const [busy, setBusy] = useState(false);

  const rotation = gameNight.games.map((id) => gameOf(id)?.title ?? id).join(' → ');
  const game = live ? gameOf(live.gameId) : undefined;
  const title = live ? (game?.title ?? live.gameId) : '';
  const until = live ? fmt.time(live.endsAt, { hour: 'numeric', minute: '2-digit', timeZone }) : '';

  const post = async (next: string | null) => {
    if (!live) return;
    setBusy(true);
    try {
      const res = await api(patchLobbyApi, { params: { id: eventId }, body: { gameId: live.gameId, code: next } });
      setLive({ ...live, lobbyCode: res.code });
      setCode('');
    } catch (e) {
      toast.error(refusalText.maybe(e) ?? t('lobby-error', { defaultValue: 'Could not post the code.' }));
    } finally {
      setBusy(false);
    }
  };

  return (
    <section
      aria-label={t('night-heading', { defaultValue: 'Game night' })}
      className="flex flex-col gap-3 border-t border-site-border pt-3"
    >
      <p dir="auto" className="t-meta">
        {t('night-rotation', {
          minutes: gameNight.minutesPerGame,
          games: rotation,
          defaultValue: 'Rotation, {{minutes}} min each: {{games}}',
        })}
      </p>
      {live && !canceled && (
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="min-w-0">
            <p className="t-label">{t('night-now', { time: until, defaultValue: 'Now playing, until {{time}}' })}</p>
            <p className="t-heading truncate text-site-text">{title}</p>
            {live.lobbyCode && (
              <p className="t-meta">{t('night-code', { code: live.lobbyCode, defaultValue: 'Lobby code {{code}}' })}</p>
            )}
          </div>
          <Button asChild size="sm" variant="default">
            <a href={joinHref({ gameId: live.gameId, href: game?.href ?? '/games', lobbyCode: live.lobbyCode })}>
              {live.lobbyCode
                ? t('night-join', { defaultValue: 'Join the lobby' })
                : t('night-open', { defaultValue: 'Open game' })}
            </a>
          </Button>
        </div>
      )}
      {live && !canceled && canPost && (
        <form
          className="flex flex-wrap items-center gap-2"
          onSubmit={(e) => {
            e.preventDefault();
            if (code.trim()) void post(code.trim());
          }}
        >
          <Input
            className="min-w-0 flex-1"
            value={code}
            maxLength={40}
            autoComplete="off"
            onChange={(e) => setCode(e.target.value)}
            placeholder={t('lobby-placeholder', { defaultValue: 'Lobby code for this game' })}
            aria-label={t('lobby-label', { defaultValue: 'Lobby code' })}
          />
          <Button type="submit" size="sm" variant="default" disabled={busy || code.trim().length === 0}>
            {t('lobby-open', { defaultValue: 'Open lobby' })}
          </Button>
          {live.lobbyCode && (
            <Button type="button" size="sm" variant="ghost" disabled={busy} onClick={() => void post(null)}>
              {t('lobby-clear', { defaultValue: 'Clear code' })}
            </Button>
          )}
        </form>
      )}
    </section>
  );
}

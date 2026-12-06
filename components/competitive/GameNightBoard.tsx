import { useRefusalText } from '@/components/errors/useRefusalText';
import { useCallback, useEffect, useState } from 'react';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { Button } from '@/components/ui/button';
import { Section } from '@/components/ui/rules';
import { Input } from '@/components/ui/input';
import { Label } from '@/components/ui/label';
import { Select } from '@/components/ui/select';
import { EmptyState } from '@/components/ui/empty-state';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { Gamepad2 } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { games } from '@/lib/catalog';
import { joinHref } from '@/lib/competitive/game-night-join';
import { api, apiQuery } from '@/lib/contract/client';
import { listEventsApi } from '@/lib/events.contract';
import { GameNightPanel } from '@/components/events/GameNightPanel';
import {
  createGameNightApi,
  listGameNightsApi,
  patchGameNightApi,
} from '@/lib/competitive/game-night.contract';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { Checkbox } from '@/components/ui/checkbox';

interface Pick {
  gameId: string;
  title: string;
  href: string;
}
interface Night {
  id: string;
  title: string;
  weekday: number;
  startMinute: number;
  durationMinutes: number;
  minutesPerGame: number;
  gameIds: string[];
  state: 'live' | 'upcoming';
  startsAt: string;
  endsAt: string;
  nowPlaying: (Pick & { endsAt: string; lobbyCode: string | null }) | null;
  upNext: (Pick & { startsAt: string }) | null;
}

function AdminCreate({ onCreated }: { onCreated: () => void }) {
  const { t } = useTranslation('f-competitive');
  const refusalText = useRefusalText();
  const [picked, setPicked] = useState<string[]>([]);
  const [busy, setBusy] = useState(false);
  const days = [
    t('gn-sun', { defaultValue: 'Sunday' }),
    t('gn-mon', { defaultValue: 'Monday' }),
    t('gn-tue', { defaultValue: 'Tuesday' }),
    t('gn-wed', { defaultValue: 'Wednesday' }),
    t('gn-thu', { defaultValue: 'Thursday' }),
    t('gn-fri', { defaultValue: 'Friday' }),
    t('gn-sat', { defaultValue: 'Saturday' }),
  ];
  const submit = async (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault();
    const f = new FormData(e.currentTarget);
    const [h, m] = String(f.get('time')).split(':').map(Number);
    setBusy(true);
    try {
      await api(createGameNightApi, {
        body: {
          title: String(f.get('title') ?? ''),
          weekday: Number(f.get('weekday')),
          startMinute: h * 60 + m,
          durationMinutes: Number(f.get('duration')),
          minutesPerGame: Number(f.get('per')),
          games: picked,
        },
      });
      onCreated();
    } catch (e) {
      toast.error(refusalText.maybe(e) ?? t('gn-failed', { defaultValue: 'Could not save' }));
    } finally {
      setBusy(false);
    }
  };
  return (
    <Section className="p-4">
      <form onSubmit={submit} className="grid gap-3 sm:grid-cols-2">
        <div className="space-y-1.5">
          <Label htmlFor="gn-title">{t('gn-f-title', { defaultValue: 'Title' })}</Label>
          <Input id="gn-title" name="title" required defaultValue="Game night" />
        </div>
        <div className="space-y-1.5">
          <Label htmlFor="gn-day">{t('gn-f-day', { defaultValue: 'Day (UTC)' })}</Label>
          <Select id="gn-day" name="weekday" defaultValue="5">
            {days.map((d, i) => (
              <option key={i} value={i}>
                {d}
              </option>
            ))}
          </Select>
        </div>
        <div className="space-y-1.5">
          <Label htmlFor="gn-time">{t('gn-f-time', { defaultValue: 'Start time (UTC)' })}</Label>
          <Input id="gn-time" name="time" type="time" required defaultValue="20:00" />
        </div>
        <div className="space-y-1.5">
          <Label htmlFor="gn-dur">{t('gn-f-duration', { defaultValue: 'Length (minutes)' })}</Label>
          <Input
            id="gn-dur"
            name="duration"
            type="number"
            min={20}
            max={360}
            required
            defaultValue={120}
          />
        </div>
        <div className="space-y-1.5">
          <Label htmlFor="gn-per">{t('gn-f-per', { defaultValue: 'Minutes per game' })}</Label>
          <Input
            id="gn-per"
            name="per"
            type="number"
            min={5}
            max={120}
            required
            defaultValue={20}
          />
        </div>
        <fieldset className="sm:col-span-2 space-y-2">
          <legend className="text-sm font-medium">
            {t('gn-f-games', { defaultValue: 'Games, in order' })}
          </legend>
          <div className="flex flex-wrap gap-x-4 gap-y-2">
            {games.map((g) => (
              <label key={g.id} className="flex items-center gap-2 text-sm">
                <Checkbox checked={picked.includes(g.id)}
                  onChange={(e) =>
                    setPicked((p) =>
                      e.target.checked ? [...p, g.id] : p.filter((x) => x !== g.id),
                    )
                  }
                />
                {g.title}
              </label>
            ))}
          </div>
        </fieldset>
        <div className="sm:col-span-2">
          <Button type="submit" loading={busy} disabled={picked.length === 0}>
            {t('gn-create', { defaultValue: 'Add game night' })}
          </Button>
        </div>
      </form>
    </Section>
  );
}

function LobbyCodeForm({ night, onSaved }: { night: Night; onSaved: () => void }) {
  const { t } = useTranslation('f-competitive');
  const refusalText = useRefusalText();
  const [code, setCode] = useState('');
  if (!night.nowPlaying) return null;
  const gameId = night.nowPlaying.gameId;
  const save = async () => {
    try {
      await api(patchGameNightApi, {
        body: { id: night.id, lobby: { gameId, code: code.trim() || null } },
      });
      setCode('');
      onSaved();
    } catch (e) {
      toast.error(refusalText.maybe(e) ?? t('gn-failed', { defaultValue: 'Could not save' }));
    }
  };
  return (
    <div className="flex gap-2">
      <Input
        value={code}
        onChange={(e) => setCode(e.target.value)}
        placeholder={t('gn-code-ph', { defaultValue: 'Lobby code for the live game' })}
        aria-label={t('gn-code', { defaultValue: 'Lobby code' })}
      />
      <Button variant="default" onClick={save}>
        {t('gn-post-code', { defaultValue: 'Post code' })}
      </Button>
    </div>
  );
}

/**
 * s17-10 — the member game nights the viewer is part of (they host one, or were invited, or said they are going), each
 * with the game on now and "Join". Nothing renders for a signed-out viewer or when there are none.
 */
function MemberNights() {
  const { t } = useTranslation('game-nights');
  const { data: session } = useSession();
  const query = useQuery({
    ...apiQuery(listEventsApi, { query: { scope: 'mine' } }),
    enabled: !!session,
    retry: false,
    refetchInterval: 60_000,
  });
  const nights = (query.data?.events ?? []).filter((e) => e.gameNight && !e.canceledAt);
  const arrival = useArrival(query.data !== undefined);
  if (!session || nights.length === 0) return null;
  return (
    <section aria-label={t('board-heading', { defaultValue: 'Your game nights' })} className={cn('flex flex-col', arrival)}>
      <h2 className="t-heading border-b border-site-border pb-2">{t('board-heading', { defaultValue: 'Your game nights' })}</h2>
      {nights.map((n) =>
        n.gameNight ? (
          <div key={n.id} className="flex flex-col gap-3 border-b border-site-border py-4">
            <div className="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1">
              <h3 dir="auto" className="t-body min-w-0 truncate font-semibold text-site-text">
                {n.title}
              </h3>
              {n.viewerInvited && !n.viewerRsvp && (
                <span className="t-meta">{t('badge-invited', { defaultValue: 'Invited' })}</span>
              )}
            </div>
            <GameNightPanel
              key={`${n.gameNight.live?.gameId ?? ''}:${n.gameNight.live?.lobbyCode ?? ''}`}
              eventId={n.id}
              gameNight={n.gameNight}
              canPost={n.viewerRole === 'host' || n.viewerRole === 'cohost'}
              canceled={false}
            />
          </div>
        ) : null,
      )}
    </section>
  );
}

export function GameNightBoard() { const fmt = useLocaleFormat(); 
  const { t } = useTranslation('f-competitive');
  const { data: session } = useSession();
  const isAdmin = (session?.user as { isAdmin?: boolean } | undefined)?.isAdmin ?? false;
  const [nights, setNights] = useState<Night[] | null>(null);
  const arrival = useArrival(nights !== null);

  const load = useCallback(async () => {
    try {
      const data = await api(listGameNightsApi, { retries: 0 });
      setNights(data.nights);
    } catch {
      setNights([]);
    }
  }, []);
  useEffect(() => {
    void load();
    const id = window.setInterval(() => void load(), 60_000);
    return () => window.clearInterval(id);
  }, [load]);

  const time = (iso: string) =>
    fmt.time(new Date(iso), { hour: 'numeric', minute: '2-digit' });

  return (
    <div className="space-y-4 max-w-3xl">
      {nights === null ? (
        // A night's own section: the title and its time on one line, then the "now playing" line and its game.
        <div role="status" aria-label={t('gn-loading', { defaultValue: 'Loading game nights…' })}>
          <Section className="flex flex-col gap-3 py-4">
            <div className="flex h-6 items-center justify-between gap-2" aria-hidden>
              <Skeleton className="h-4 w-48" />
              <Skeleton className="h-3 w-28" />
            </div>
            <div className="flex flex-col gap-2" aria-hidden>
              <div className="flex h-4 items-center">
                <Skeleton className="h-3 w-32" />
              </div>
              <SkeletonText variant="t-body" widths={['40%']} />
            </div>
          </Section>
        </div>
      ) : nights.length === 0 ? (
        <EmptyState
          icon={Gamepad2}
          className={arrival}
          title={t('gn-none', { defaultValue: 'No game night is scheduled yet.' })}
        />
      ) : (
        nights.map((n) => (
          <Section key={n.id} className={cn('flex flex-col gap-3 py-4', arrival)}>
            <div className="flex items-center justify-between gap-2">
              <h2 className="font-semibold">{n.title}</h2>
              <span className="text-xs text-site-text-muted">
                {n.state === 'live'
                  ? t('gn-live-until', { defaultValue: 'Live until {{t}}', t: time(n.endsAt) })
                  : t('gn-next-at', {
                      defaultValue: 'Next: {{d}}',
                      d: fmt.dateTime(new Date(n.startsAt), {
                        weekday: 'long',
                        hour: 'numeric',
                        minute: '2-digit',
                      }),
                    })}
              </span>
            </div>
            {n.nowPlaying && (
              <div className="flex flex-col gap-2">
                <div className="text-xs font-medium text-site-text-muted">
                  {t('gn-now', { defaultValue: 'Now playing' })} · {time(n.nowPlaying.endsAt)}
                </div>
                <div className="flex items-center justify-between gap-2">
                  <span className="text-lg font-semibold">{n.nowPlaying.title}</span>
                  <a href={joinHref(n.nowPlaying)}>
                    <Button size="sm">
                      {n.nowPlaying.lobbyCode
                        ? t('gn-join', { defaultValue: 'Join the lobby' })
                        : t('gn-open', { defaultValue: 'Open game' })}
                    </Button>
                  </a>
                </div>
                {isAdmin && <LobbyCodeForm night={n} onSaved={load} />}
              </div>
            )}
            {n.upNext && (
              <p className="text-sm text-site-text-muted">
                {t('gn-up-next', {
                  defaultValue: 'Up next: {{game}} at {{t}}',
                  game: n.upNext.title,
                  t: time(n.upNext.startsAt),
                })}
              </p>
            )}
            <p className="text-xs text-site-text-muted">
              {t('gn-rotation', {
                defaultValue: 'Rotation, {{n}} min each: {{games}}',
                n: n.minutesPerGame,
                games: n.gameIds
                  .map((id) => games.find((g) => g.id === id)?.title ?? id)
                  .join(' → '),
              })}
            </p>
          </Section>
        ))
      )}
      {isAdmin && <AdminCreate onCreated={load} />}
      <MemberNights />
    </div>
  );
}

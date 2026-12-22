import { useEffect, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { Check, Flame, Gift, Play, Swords, Zap } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useSession } from '@/components/Providers';
import { PartyBar } from '@/components/party/PartyBar';
import { Skeleton } from '@/components/ui/skeleton';
import { CoinIcon } from '@/components/ui/CoinIcon';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { claimArcadeChallengeApi, getArcadeStateApi } from '@/lib/arcade/arcade.contract';
import type { ArcadePageData } from '@/lib/arcade/page.server';
import { openBoard } from '@/lib/arcade/board';
import { getCuratedBuild } from '@/lib/builds/curated';
import { api } from '@/lib/contract/client';
import type { ArcadeChallengeView } from '@/lib/quests/arcade';
import { toast } from '@/lib/toast';
import { PlayLabel } from './GameHero';
import { SteamShell } from './SteamShell';
import { WideArt } from './WideCapsule';
import steamCss from './steam.css?url';

/** Milliseconds until the next UTC midnight, when the challenges change. */
function msToReset(now = new Date()): number {
  return Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate() + 1) - now.getTime();
}

function clock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  return [Math.floor(total / 3600), Math.floor((total % 3600) / 60), total % 60]
    .map((n) => String(n).padStart(2, '0'))
    .join(':');
}

/**
 * The Arcade tab, drawn as a Steam event page: a banner with the Arcade Pass and the time left, the day's three
 * challenges as panels with the game's wide art and a green button, and the viewer's streak, party and ranked
 * standings down the side. Signed out, the same three challenges are there to play; only the numbers wait.
 */
export function ArcadePage({ data, pending = false }: { data: ArcadePageData; pending?: boolean }) {
  const { t } = useTranslation('site');
  const refusalText = useRefusalText();
  const [board, setBoard] = useState(data.board);
  const [claiming, setClaiming] = useState<string | null>(null);
  // The loader's answer wins when the route loads again (the sign-in round trip, a new day).
  useEffect(() => setBoard(data.board), [data.board]);

  async function claim(challengeId: string) {
    setClaiming(challengeId);
    try {
      const won = await api(claimArcadeChallengeApi, { body: { challengeId } });
      toast.success(
        t('arcade-claimed-v2', {
          xp: won.xp ?? 0,
          coins: won.coins ?? 0,
          count: Number(won.coins ?? 0),
          defaultValue_one: 'Reward claimed: {{xp}} XP and {{coins}} coin.',
          defaultValue: 'Reward claimed: {{xp}} XP and {{coins}} coins.',
        }),
      );
      setBoard(await api(getArcadeStateApi));
    } catch (e) {
      toast.error(refusalText.maybe(e) ?? t('arcade-claim-failed', { defaultValue: 'Could not claim reward' }));
    } finally {
      setClaiming(null);
    }
  }

  const done = board.challenges.filter((c) => c.completed).length;

  return (
    <div
      className="stm-web stm-arcade"
      aria-busy={pending || undefined}
      data-route-pending={pending ? '' : undefined}
    >
      <main>
        <header className="stm-arc-hero">
          <ArcadeBackdrop challenges={board.challenges} />
          <div className="stm-col">
            <h1>
              <span>{t('arcade-page-title', { defaultValue: 'Arcade' })}</span>
              {t('arcade-title', { defaultValue: 'Arcade Pass' })}
            </h1>
            <p>
              {t('arcade-hero-body', {
                defaultValue: 'Three challenges a day, each in a different game. Finish one to keep your streak.',
              })}
            </p>
            <div className="stm-arc-hero-row">
              <Link to="/compete" className="stm-btn stm-btn-blue">
                <Swords aria-hidden />
                {t('arcade-open-compete', { defaultValue: 'Compete' })}
              </Link>
              <ResetClock />
            </div>
          </div>
        </header>

        <div className="stm-col stm-arc-cols">
          <section aria-labelledby="stm-arc-today">
            <div className="stm-shelf-top">
              <div>
                <h2 id="stm-arc-today">{t('arcade-today', { defaultValue: 'Today’s challenges' })}</h2>
                <p>
                  {data.signedIn
                    ? t('arcade-today-done', {
                        defaultValue: 'Done today: {{done}} of {{total}}',
                        done,
                        total: board.challenges.length,
                      })
                    : t('arcade-today-out', { defaultValue: 'Sign in to have your runs counted.' })}
                </p>
              </div>
            </div>
            <ul className="stm-arc-list">
              {board.challenges.map((c) => (
                <li key={c.id}>
                  <Challenge challenge={c} busy={claiming === c.id} onClaim={() => void claim(c.id)} />
                </li>
              ))}
            </ul>
          </section>

          <aside>
            {data.signedIn ? (
              <>
                <section className="stm-box" aria-labelledby="stm-arc-streak">
                  <h2 id="stm-arc-streak">{t('arcade-streak-title', { defaultValue: 'Your streak' })}</h2>
                  <p className="stm-arc-streak">
                    <Flame aria-hidden />
                    {pending ? (
                      <Skeleton className="h-6 w-20" />
                    ) : (
                      t('arcade-streak-days', {
                        count: board.streak?.current ?? 0,
                        defaultValue_one: '{{count}} day',
                        defaultValue: '{{count}} days',
                      })
                    )}
                  </p>
                  <p className="stm-muted">
                    {pending ? (
                      <Skeleton className="inline-block h-3 w-14" />
                    ) : (
                      t('arcade-best-streak', { best: board.streak?.best ?? 0, defaultValue: 'Best: {{best}}' })
                    )}
                  </p>
                </section>
                {/* The party bar is the site's own component; the wrapper points its tokens at this palette. */}
                <div className="stm-box stm-legacy">
                  <PartyBar inline />
                </div>
              </>
            ) : (
              <section className="stm-box" aria-labelledby="stm-arc-signin">
                <h2 id="stm-arc-signin">{t('arcade-signin-title', { defaultValue: 'Keep your progress' })}</h2>
                <p>
                  {t('arcade-signin-body', {
                    defaultValue: 'Sign in to claim XP and coins, build a streak and play with a party.',
                  })}
                </p>
                <Link to="/login" search={{ callbackURL: '/arcade' }} className="stm-btn stm-btn-blue">
                  {t('sign-in', { defaultValue: 'Sign in' })}
                </Link>
              </section>
            )}
            {pending ? null : <Ranked ranked={data.ranked} signedIn={data.signedIn} />}
            <section className="stm-box" aria-labelledby="stm-arc-how">
              <h2 id="stm-arc-how">{t('arcade-how-title', { defaultValue: 'How it works' })}</h2>
              <p>
                {t('arcade-how-body-v2', {
                  defaultValue:
                    'Hit the target in the listed game, then come back here to claim the XP and coins. New challenges arrive at midnight UTC, and a day with none finished ends the streak.',
                })}
              </p>
            </section>
          </aside>
        </div>
      </main>
    </div>
  );
}

/** `/arcade` while its loader runs: the same page with the day's challenges in it, and the member's numbers waiting. */
export function ArcadePending() {
  const { data: session } = useSession();
  const [board] = useState(() => openBoard());
  return (
    <>
      {/* The route's own link applies once its loader resolves; React hoists and dedupes this one. */}
      <link rel="stylesheet" href={steamCss} precedence="default" />
      <SteamShell>
        <ArcadePage
          pending
          data={{
            signedIn: !!session,
            board,
            ranked: { games: [], ratings: [], incoming: 0 },
            pendingTrades: 0,
          }}
        />
      </SteamShell>
    </>
  );
}

/** The time left, ticking once a second. Written after mount only, so the server's HTML and the client's agree. */
function ResetClock() {
  const { t } = useTranslation('site');
  const [left, setLeft] = useState<string | null>(null);
  useEffect(() => {
    const tick = () => setLeft(clock(msToReset()));
    tick();
    const id = setInterval(tick, 1000);
    return () => clearInterval(id);
  }, []);
  return (
    <p className="stm-arc-clock">
      {t('arcade-resets-in', { defaultValue: 'Resets in' })} <span>{left ?? '--:--:--'}</span>
    </p>
  );
}

/** The banner's picture: the day's own games side by side, under the page's blue. */
function ArcadeBackdrop({ challenges }: { challenges: ArcadeChallengeView[] }) {
  return (
    <div className="stm-arc-backdrop" aria-hidden>
      {challenges.map((c) => {
        const build = getCuratedBuild(c.game);
        return build ? (
          <WideArt key={c.id} build={{ ...build, logoUrl: null }} sizes="(max-width: 767px) 200vw, 1000px" />
        ) : null;
      })}
    </div>
  );
}

function Challenge({
  challenge: c,
  busy,
  onClaim,
}: {
  challenge: ArcadeChallengeView;
  busy: boolean;
  onClaim: () => void;
}) {
  const { t } = useTranslation('site');
  const fmt = useLocaleFormat().number;
  const build = getCuratedBuild(c.game);
  const pct = Math.min(100, Math.round((c.progress / c.target) * 100));
  return (
    <article className="stm-arc-card" data-claimed={c.claimed || undefined}>
      {build ? (
        <Link to="/games/$gameId" params={{ gameId: build.id }} className="stm-arc-art" aria-label={build.title}>
          <WideArt build={{ ...build, logoUrl: build.logoUrl ?? null }} sizes="(max-width: 767px) 170vw, 500px" />
        </Link>
      ) : null}
      <div className="stm-arc-body">
        <h3>{c.title}</h3>
        <p className="stm-arc-reward">
          <span>
            <Zap aria-hidden />
            {t('arcade-reward-xp', { defaultValue: '{{n}} XP', n: c.xp })}
          </span>
          {c.coins > 0 ? (
            <span>
              <CoinIcon className="stm-arc-coin" />
              {t('arcade-reward-coins', {
                count: c.coins,
                defaultValue_one: '{{count}} coin',
                defaultValue: '{{count}} coins',
              })}
            </span>
          ) : null}
        </p>
        <div className="stm-ach-progress">
          <div className="stm-bar stm-bar-thin" aria-hidden>
            <div className="stm-bar-fill" style={{ width: `${pct}%` }} />
          </div>
          {/* Kept left to right: in Arabic the two numbers would swap sides around the slash. */}
          <span dir="ltr">
            {fmt(c.progress)} / {fmt(c.target)}
          </span>
        </div>
      </div>
      <div className="stm-arc-act">
        {c.claimed ? (
          <span className="stm-arc-done">
            <Check aria-hidden />
            {t('arcade-claimed-label', { defaultValue: 'Claimed' })}
          </span>
        ) : c.completed ? (
          <button type="button" className="stm-btn stm-btn-play" disabled={busy} aria-busy={busy} onClick={onClaim}>
            <Gift aria-hidden />
            {t('arcade-claim', { defaultValue: 'Claim' })}
          </button>
        ) : build ? (
          <Link to={build.href} className="stm-btn stm-btn-play">
            <Play aria-hidden />
            <PlayLabel kind={build.kind} />
          </Link>
        ) : null}
      </div>
    </article>
  );
}

/** The ranked box: the viewer's ratings, or the games that have a ladder. The ladders themselves are on `/compete`. */
function Ranked({ ranked, signedIn }: { ranked: ArcadePageData['ranked']; signedIn: boolean }) {
  const { t } = useTranslation('feed');
  const fmt = useLocaleFormat().number;
  const nameOf = (id: string) => ranked.games.find((g) => g.id === id)?.name ?? id;
  return (
    <section className="stm-box" aria-labelledby="stm-arc-ranked">
      <h2 id="stm-arc-ranked">
        {t('ranked', { defaultValue: 'Ranked' })}
        {ranked.incoming > 0 ? (
          <span className="stm-nav-badge">
            {t('ranked-summary-challenges', { count: ranked.incoming, defaultValue: '{{count}} new' })}
          </span>
        ) : null}
      </h2>
      {signedIn && ranked.ratings.length > 0 ? (
        <ul className="stm-arc-ratings">
          {ranked.ratings.map((r) => (
            <li key={r.game}>
              <span>{nameOf(r.game)}</span>
              <strong>{fmt(r.rating)}</strong>
              <span className="stm-muted">
                {t('ranked-summary-record', { wins: r.wins, losses: r.losses, defaultValue: '{{wins}}W · {{losses}}L' })}
              </span>
            </li>
          ))}
        </ul>
      ) : (
        <>
          <p>
            {signedIn
              ? t('ranked-summary-none', { defaultValue: 'Challenge other players to climb the leaderboards.' })
              : t('ranked-summary-signed-out', { defaultValue: 'Sign in to compete in ranked matches.' })}
          </p>
          <ul className="stm-tags">
            {ranked.games.map((g) => (
              <li key={g.id}>{g.name}</li>
            ))}
          </ul>
        </>
      )}
      <Link to="/compete" search={{ tab: 'ranked' }} className="stm-btn">
        {t('ranked-summary-open', { defaultValue: 'View ladders' })}
      </Link>
    </section>
  );
}

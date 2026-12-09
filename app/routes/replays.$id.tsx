/**
 * Full-screen replay viewer (platform expansion §7).
 *
 * Top-level route (outside `_site`) so it renders without the app sidebar —
 * it carries its own minimal chrome + a back link, like the game routes. The
 * board/timeline is driven by <GameReplayPlayer>. Public replays are viewable
 * by anyone (including signed-out); unlisted replays are owner-only.
 */

import { createFileRoute, Link, useNavigate } from '@tanstack/react-router';
import { createServerFn } from '@tanstack/react-start';
import { stringParam } from '@/lib/route/server-fn-input';
import { useTranslation } from 'react-i18next';
import { ArrowLeft, Clock, Trophy } from 'lucide-react';
import { getRequestSession } from '@/lib/auth-session.server';
import { canViewReplay, getReplay, isSpeedrunProof } from '@/lib/replays.server';
import { replayKind, type ReplayKind, type ReplayVisibility } from '@/lib/game/replay-library';
import { toast } from '@/lib/toast';
import { REPLAY_GAME_TITLES } from '@/lib/game/replay-meta';
import { buildMeta, buildCanonical, ogCardPath } from '@/lib/seo';
import { GameReplayPlayer } from '@/components/replays/GameReplayPlayer';
import { formatDurationMs } from '@/lib/core/format';
import { ReplayOwnerActions } from '@/components/replays/ReplayOwnerActions';
import { useState } from 'react';

const fetchReplay = createServerFn({ method: 'GET' })
  .validator(stringParam)
  .handler(async ({ data: id }) => {
    const replay = await getReplay(id);
    if (!replay) return { replay: null, mine: null };

    const session = await getRequestSession();
    const isOwner = !!session && session.user.id === replay.author.id;
    // Unlisted replays only render for their owner, and a blocked pair cannot open each other's.
    if (!(await canViewReplay(replay, session?.user.id ?? null))) return { replay: null, mine: null };

    // The owner's controls need to know what the replay is (a speedrun proof cannot be deleted or unlisted).
    const mine: { kind: ReplayKind; visibility: ReplayVisibility } | null = isOwner
      ? {
          kind: replayKind(replay.game, await isSpeedrunProof(replay.id)),
          visibility: replay.visibility === 'public' ? 'public' : 'unlisted',
        }
      : null;
    return { replay, mine };
  });

function gameTitle(game: string): string {
  return REPLAY_GAME_TITLES[game] ?? game;
}

export const Route = createFileRoute('/replays/$id')({
  loader: ({ params }) => fetchReplay({ data: params.id }),
  head: ({ loaderData, params }) => {
    const replay = loaderData?.replay;
    const title = replay
      ? `${gameTitle(replay.game)} replay${replay.score != null ? ` · ${replay.score}` : ''} | RMH Studios`
      : 'Replay | RMH Studios';
    const description = replay
      ? `Watch this ${gameTitle(replay.game)} run by ${replay.author.name ?? 'a player'} on RMH Studios.`
      : 'This replay is not available.';
    return {
      meta: buildMeta({
        title,
        description,
        path: `/replays/${params.id}`,
        image: replay ? ogCardPath('replay', params.id) : undefined,
        imageAlt: replay
          ? `${gameTitle(replay.game)} replay by ${replay.author.name ?? 'a player'}.`
          : undefined,
      }),
      links: [buildCanonical(`/replays/${params.id}`)],
    };
  },
  component: ReplayPage,
});

function ReplayPage() {
  const { t } = useTranslation('site');
  const { replay, mine } = Route.useLoaderData();
  const navigate = useNavigate();
  const { t: tl } = useTranslation('replay-library');
  // The owner's switch changes the visibility shown here without reloading the page.
  const [visibility, setVisibility] = useState<ReplayVisibility | null>(null);

  return (
    <div className="flex min-h-screen flex-col bg-site-bg text-site-text">
      <header className="flex min-h-14 items-center justify-between border-b border-site-border px-4">
        <Link
          to="/games"
          className="inline-flex min-h-11 items-center gap-2 text-sm font-medium text-site-text-muted hover:text-site-text"
        >
          <ArrowLeft className="size-4" aria-hidden />
          {t('replay-back-to-games', { defaultValue: 'Back to games' })}
        </Link>
        <span className="text-sm font-bold">RMH Studios</span>
      </header>

      <main className="mx-auto flex w-full max-w-2xl flex-1 flex-col px-4 pt-6 pb-12">
        {!replay ? (
          <div className="flex flex-1 flex-col items-center justify-center gap-3 text-center">
            <p className="font-medium text-site-text">
              {t('replay-not-available', { defaultValue: 'This replay isn’t available.' })}
            </p>
            <Link
              to="/games"
              className="inline-flex min-h-11 items-center text-sm font-semibold text-site-accent hover:underline"
            >
              {t('replay-browse-games', { defaultValue: 'Browse games' })}
            </Link>
          </div>
        ) : (
          <>
            <div className="mb-4 flex flex-col items-center gap-2 text-center">
              <h1 className="font-display text-2xl font-semibold tracking-tight">{gameTitle(replay.game)}</h1>
              <div className="flex flex-wrap items-center justify-center gap-x-4 gap-y-2 text-sm text-site-text-muted">
                <span className="inline-flex items-center gap-1.5">
                  <Trophy className="size-4" aria-hidden />
                  {replay.score != null
                    ? `${t('replay-score', { defaultValue: 'Score' })}: ${replay.score}`
                    : t('replay-unscored', { defaultValue: 'Unscored' })}
                </span>
                <span className="inline-flex items-center gap-1.5">
                  <Clock className="size-4" aria-hidden />
                  {formatDurationMs(replay.durationMs)}
                </span>
                <span>
                  {t('replay-by', { defaultValue: 'by' })}{' '}
                  {replay.author.handle ? (
                    <Link
                      to="/u/$userid"
                      params={{ userid: replay.author.handle }}
                      className="font-semibold text-site-accent hover:underline"
                    >
                      {replay.author.name ?? replay.author.handle}
                    </Link>
                  ) : (
                    <span className="font-semibold text-site-text">
                      {replay.author.name ?? 'Someone'}
                    </span>
                  )}
                </span>
              </div>
            </div>

            {mine ? (
              <div className="mb-4 border-b border-site-border pb-4">
                <ReplayOwnerActions
                  replay={{
                    id: replay.id,
                    game: replay.game,
                    score: replay.score,
                    kind: mine.kind,
                    visibility: visibility ?? mine.visibility,
                  }}
                  onVisibilityChanged={(row) => setVisibility(row.visibility)}
                  onDeleted={() => {
                    toast.success(tl('deleted', { defaultValue: 'Replay deleted.' }));
                    void navigate({ to: '/settings/replays' });
                  }}
                />
                <Link
                  to="/settings/replays"
                  className="t-meta mt-2 inline-block underline"
                >
                  {tl('your-replays', { defaultValue: 'Your replays' })}
                </Link>
              </div>
            ) : null}

            <GameReplayPlayer
              game={replay.game}
              version={replay.version}
              currentVersion={replay.currentVersion}
              versionMatch={replay.versionMatch}
              data={replay.data}
              score={replay.score}
              durationMs={replay.durationMs}
            />
          </>
        )}
      </main>
    </div>
  );
}

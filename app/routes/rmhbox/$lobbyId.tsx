/**
 * RMHbox Lobby Page
 *
 * Renders the appropriate view based on the current lobby state:
 * WAITING -> LobbyView, VOTING -> GameVoting, INSTRUCTIONS -> InstructionsScreen,
 * PRELOADING -> PreloadScreen, COUNTDOWN -> countdown overlay,
 * PLAYING -> MinigameRenderer, ROUND_RESULTS -> ResultsScreen, etc.
 *
 * Connects to the WebSocket server on mount and joins the lobby.
 * Shows a SpectatorBanner if the user is spectating.
 *
 * Reference: docs/rmhbox/implementation/phase-4.md §6.3
 */

import { createFileRoute, useNavigate } from '@tanstack/react-router';
import { noindexHead } from '@/lib/seo';
import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { connectToRMHbox, emit } from '@/lib/rmhbox/socket';
import { useRMHboxStore } from '@/lib/rmhbox/store';
import { C2S, S2C } from '@/lib/rmhbox/events';
import { toast } from '@/lib/shared/app-toast';
import { PartyPopper, Trophy } from 'lucide-react';
import LobbyView from '@/components/rmhbox/LobbyView';
import GameVoting from '@/components/rmhbox/GameVoting';
import GameSettingsPhase from '@/components/rmhbox/GameSettingsPhase';
import InstructionsScreen from '@/components/rmhbox/InstructionsScreen';
import PreloadScreen from '@/components/rmhbox/PreloadScreen';
import ResultsScreen from '@/components/rmhbox/ResultsScreen';
import SpectatorBanner from '@/components/rmhbox/SpectatorBanner';
import MinigameRenderer from '@/components/rmhbox/minigames/MinigameRenderer';
import GameShell from '@/components/rmhbox/GameShell';
import RMHboxHeader from '@/components/rmhbox/RMHboxHeader';
import type { VoteCandidate, PlayerRanking, SessionStanding, Award, RoundResultsPayload, MatchSummary } from '@/lib/rmhbox/types';
import { isInGameLobbyState } from '@/lib/rmhbox/lobby-state';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

function LobbyPage() {
  const { t } = useTranslation("r-rmhbox");
  const { lobbyId } = Route.useParams();
  const navigate = useNavigate();
  const lobby = useRMHboxStore((s) => s.lobby);
  const connectionStatus = useRMHboxStore((s) => s.connectionStatus);
  const spectatorTarget = useRMHboxStore((s) => s.spectatorTarget);
  const timerInfo = useRMHboxStore((s) => s.timerInfo);

  const backlinkLabel = t("leave", { defaultValue: "Leave" });
  const backlinkHref = '/rmhbox';

  // Voting state (received via separate events)
  const [voteCandidates, setVoteCandidates] = useState<VoteCandidate[]>([]);
  const [voteDuration, setVoteDuration] = useState(30);
  const [voteEndsAt, setVoteEndsAt] = useState(0);

  // Instructions state
  const [instructions, setInstructions] = useState<{
    title: string; description: string; rules: string[]; tips: string[]; durationSeconds: number;
  } | null>(null);

  // Preload state
  const [preloadPlayers, setPreloadPlayers] = useState<{ userId: string; userName: string; ready: boolean }[]>([]);

  // Countdown state
  const [countdownValue, setCountdownValue] = useState(3);

  // Round results state
  const [roundResults, setRoundResults] = useState<{
    rankings: PlayerRanking[];
    sessionStandings: SessionStanding[];
    awards: Award[];
    roundNumber: number;
  } | null>(null);

  // Session results state
  const [sessionResults, setSessionResults] = useState<{
    standings: SessionStanding[];
    matchHistory: MatchSummary[];
  } | null>(null);

  // Connect and join lobby on mount
  useEffect(() => {
    let mounted = true;
    const listeners: Array<() => void> = [];

    async function init() {
      try {
        const socket = await connectToRMHbox();
        if (!mounted) return;
        // Every listener goes through listen() so the cleanup can remove it:
        // they used to stack up on the shared socket with each remount.
        const listen = (event: string, handler: (...args: never[]) => void) => {
          socket.on(event, handler as (...args: unknown[]) => void);
          listeners.push(() => socket.off(event, handler as (...args: unknown[]) => void));
        };

        // Join the lobby
        socket.emit(C2S.LOBBY_JOIN, { lobbyId });

        // Listen for voting events
        listen(S2C.GAME_VOTE_STARTED, (data: { candidates: VoteCandidate[]; durationSeconds: number; endsAt: number }) => {
          if (mounted) {
            setVoteCandidates(data.candidates);
            setVoteDuration(data.durationSeconds);
            setVoteEndsAt(data.endsAt);
          }
        });

        // Listen for instructions
        listen(S2C.GAME_INSTRUCTIONS, (data: { title: string; description: string; rules?: string[]; tips?: string[]; durationSeconds: number }) => {
          if (mounted) {
            setInstructions({
              title: data.title,
              description: data.description,
              rules: data.rules ?? [],
              tips: data.tips ?? [],
              durationSeconds: data.durationSeconds,
            });
          }
        });

        // Listen for preload progress
        listen(S2C.GAME_PRELOAD_PROGRESS, (data: { players: { userId: string; userName: string; ready: boolean }[] }) => {
          if (mounted) setPreloadPlayers(data.players);
        });

        // Listen for preload start
        listen(S2C.GAME_PRELOAD_START, () => {
          if (mounted) setPreloadPlayers([]);
        });

        // Listen for countdown
        listen(S2C.GAME_COUNTDOWN, (data: { seconds: number }) => {
          if (mounted) setCountdownValue(data.seconds);
        });

        // Listen for round results
        listen(S2C.GAME_ROUND_RESULTS, (data: RoundResultsPayload) => {
          if (mounted) setRoundResults(data);
        });

        // Listen for session results
        listen(S2C.GAME_SESSION_RESULTS, (data: { standings: SessionStanding[]; matchHistory: MatchSummary[] }) => {
          if (mounted) setSessionResults(data);
        });

        // Listen for kick
        listen(S2C.LOBBY_KICKED, () => {
          if (mounted) {
            useRMHboxStore.getState().leaveLobby();
            navigate({ to: '/rmhbox' });
          }
        });

        // Listen for disband
        listen(S2C.LOBBY_DISBANDED, () => {
          if (mounted) {
            useRMHboxStore.getState().leaveLobby();
            navigate({ to: '/rmhbox' });
          }
        });

        // Listen for errors — only handle redirects here.
        // Toast display is handled by the global S2C.ERROR listener in socket.ts.
        listen(S2C.ERROR, (data: { code?: string; message?: string }) => {
          if (!mounted) return;
          if (data.code === 'LOBBY_NOT_FOUND') {
            useRMHboxStore.getState().leaveLobby();
            navigate({ to: '/rmhbox' });
          }
        });

        // If the server tells us we're not in any lobby (e.g. after long idle
        // and auto-reconnect), redirect back to the landing page.
        listen(S2C.NOT_IN_LOBBY, () => {
          if (!mounted) return;
          useRMHboxStore.getState().leaveLobby();
          navigate({ to: '/rmhbox' });
        });
      } catch (err) {
        if (mounted) toast.error(err instanceof Error ? err.message : t("failed-to-connect", { defaultValue: "Failed to connect" }));
      }
    }

    init();
    return () => {
      mounted = false;
      for (const off of listeners) off();
    };
  }, [lobbyId, navigate]);

  // Reset stale round results when entering a new game to prevent
  // the ResultsScreen from briefly rendering outdated data.
  useEffect(() => {
    if (lobby?.state === 'PLAYING' || lobby?.state === 'COUNTDOWN') {
      setRoundResults(null);
    }
  }, [lobby?.state]);

  const arrival = useArrival(
    !!lobby && connectionStatus !== 'connecting' && connectionStatus !== 'disconnected' && connectionStatus !== 'error',
  );

  // Loading state
  if (connectionStatus === 'connecting' || connectionStatus === 'disconnected') {
    return (
      <div className="app-viewport">
        <RMHboxHeader backLabel={backlinkLabel} backHref={backlinkHref}/>
        <div className="flex flex-1 items-center-safe justify-center-safe overflow-y-auto p-4">
          <div className="flex flex-col items-center gap-4 text-center">
            <div className="text-2xl text-app-text">{t("connecting", { defaultValue: "Connecting..." })}</div>
            <div role="status" aria-label={t("loading", { defaultValue: "Loading…" })} className="app-spin mx-auto h-8 w-8 rounded-full border-2 border-app-accent border-t-transparent" />
          </div>
        </div>
      </div>
    );
  }

  // Error state — no longer blocks the screen; errors go to toast
  if (connectionStatus === 'error') {
    return (
      <div className="app-viewport">
        <RMHboxHeader backLabel={backlinkLabel} backHref={backlinkHref}/>
        <div className="flex flex-1 items-center-safe justify-center-safe overflow-y-auto p-4">
          <div className="flex flex-col items-center gap-4 text-center">
            <div className="text-2xl text-app-danger">
              {t("connection-error", { defaultValue: "Connection error" })}
            </div>
            <button
              onClick={() => navigate({ to: '/rmhbox' })}
              className="rounded-app-sm bg-app-accent px-6 py-3 text-app-accent-fg font-semibold hover:bg-app-accent-hover transition-colors"
            >
              {t("back-to-lobby", { defaultValue: "Back to Lobby" })}
            </button>
          </div>
        </div>
      </div>
    );
  }

  // No lobby state yet
  if (!lobby) {
    return (
      <div className="app-viewport">
        <RMHboxHeader backLabel={backlinkLabel} backHref={backlinkHref}/>
        <div className="flex flex-1 items-center-safe justify-center-safe overflow-y-auto p-4">
          <div className="flex flex-col items-center gap-4 text-center">
            <div className="text-2xl text-app-text">{t("joining-lobby", { defaultValue: "Joining lobby {{lobbyId}}...", lobbyId })}</div>
            <div role="status" aria-label={t("loading", { defaultValue: "Loading…" })} className="app-spin mx-auto h-8 w-8 rounded-full border-2 border-app-accent border-t-transparent" />
          </div>
        </div>
      </div>
    );
  }

  const isSpectator = lobby.myRole === 'spectator';
  const isHost = lobby.hostUserId === lobby.myUserId;
  const spectatorMode = lobby.currentGame?.spectatorMode ?? null;

  // Determine header context and title based on current lobby state
  const isGamePhase = isInGameLobbyState(lobby.state);
  const headerContext = isGamePhase ? 'game' as const : 'lobby' as const;
  const headerTitle = lobby.currentGame ? lobby.currentGame.displayName : undefined;

  return (
    <div className="app-viewport relative">
      <RMHboxHeader
        context={headerContext}
        title={headerTitle}
        backLabel={backlinkLabel}
        backHref={backlinkHref}
      />

      {/* Content area below header */}
      <div className={cn('flex-1 min-h-0 overflow-y-auto relative', arrival)} style={lobby.state === 'WAITING' ? { scrollbarGutter: 'stable both-edges' } : undefined}>
        {/* Spectator Banner */}
        {isSpectator && (
          <SpectatorBanner
            lobbyState={lobby.state}
            onRequestPromotion={() => emit(C2S.LOBBY_REQUEST_PROMOTION, { lobbyId })}
            spectatorTarget={spectatorTarget}
            spectatorMode={spectatorMode}
            onSelectPlayer={(targetPlayerId) => emit(C2S.SPECTATOR_SELECT_PLAYER, { lobbyId, targetPlayerId })}
          />
        )}

      {/* State-based view rendering */}
      {lobby.state === 'WAITING' && <LobbyView />}

      {lobby.state === 'VOTING' && (
        <GameVoting
          candidates={voteCandidates}
          durationSeconds={voteDuration}
          endsAt={voteEndsAt}
          onVote={(minigameId: string) => emit(C2S.GAME_CAST_VOTE, { lobbyId, minigameId })}
        />
      )}

      {lobby.state === 'GAME_SETTINGS' && <GameSettingsPhase />}

      {lobby.state === 'INSTRUCTIONS' && instructions && (
        <InstructionsScreen
          title={instructions.title}
          description={instructions.description}
          rules={instructions.rules}
          tips={instructions.tips}
          durationSeconds={instructions.durationSeconds}
          isHost={isHost}
          onSkip={() => emit(C2S.GAME_FORCE_SKIP, { lobbyId, fromState: 'INSTRUCTIONS' })}
        />
      )}

      {lobby.state === 'PRELOADING' && (
        <PreloadScreen players={preloadPlayers} lobbyId={lobbyId} />
      )}

      {lobby.state === 'COUNTDOWN' && (
        <div className="flex items-center justify-center h-full">
          <div className="text-9xl font-bold animate-pulse text-app-accent" style={{ fontFamily: 'var(--app-font-display)' }}>
            {/* Read from the centralized timer (TIMER_START/TICK), not
                currentGame.timeRemaining — the latter is reset to null by every
                full sync, which would freeze the countdown on the stale
                countdownValue fallback if a sync lands mid-countdown. */}
            {timerInfo && !timerInfo.infinite ? Math.max(0, Math.ceil(timerInfo.remaining)) : countdownValue}
          </div>
        </div>
      )}

      {lobby.state === 'PLAYING' && (
        lobby.currentGame ? (
          <GameShell
            roundNumber={lobby.roundNumber}
            score={lobby.players.find((p) => p.userId === lobby.myUserId)?.score ?? 0}
            playerCount={lobby.players.length}
          >
            <MinigameRenderer minigameId={lobby.currentGame.minigameId} />
          </GameShell>
        ) : (
          /* Brief loading state while GAME_SELECTED action is in-flight */
          <div className="flex h-full items-center-safe justify-center-safe p-4">
            <div className="flex flex-col items-center gap-3 text-center">
              <div className="text-xl text-app-text">{t("starting-game", { defaultValue: "Starting game..." })}</div>
              <div role="status" aria-label={t("loading", { defaultValue: "Loading…" })} className="app-spin mx-auto h-8 w-8 rounded-full border-2 border-app-accent border-t-transparent" />
            </div>
          </div>
        )
      )}

      {lobby.state === 'ROUND_RESULTS' && roundResults && (
        <ResultsScreen
          rankings={roundResults.rankings}
          sessionStandings={roundResults.sessionStandings}
          awards={roundResults.awards}
          roundNumber={roundResults.roundNumber}
          isHost={isHost}
          lobbyId={lobbyId}
        />
      )}

      {lobby.state === 'SESSION_RESULTS' && (
        <div className="mx-auto flex min-h-full w-full max-w-2xl flex-col items-center justify-center-safe gap-4 px-4 py-6 md:gap-6 md:px-8">
          <h1 className="text-4xl font-bold" style={{ fontFamily: 'var(--app-font-display)' }}>
            {t("session-complete", { defaultValue: "Session Complete!" })} <PartyPopper className="h-8 w-8 inline" />
          </h1>

          {/* Final Standings */}
          {sessionResults?.standings && sessionResults.standings.length > 0 && (
            <section className="app-glass w-full rounded-app px-4 py-4">
              <h2 className="mb-3 text-lg font-semibold text-app-accent">{t("final-standings", { defaultValue: "Final Standings" })}</h2>
              <div className="space-y-2">
                {sessionResults.standings.map((s) => (
                  <div key={s.userId} className="flex items-center justify-between rounded-app-sm bg-app-bg px-4 py-2">
                    <div className="flex items-center gap-3">
                      <span className="text-xl font-bold" style={{ color: s.rank === 1 ? 'var(--app-warning)' : s.rank === 2 ? 'var(--site-podium-silver)' : s.rank === 3 ? 'var(--site-podium-bronze)' : 'var(--app-text-muted)' }}>
                        #{s.rank}
                      </span>
                      <span className="font-semibold">{s.userName}</span>
                    </div>
                    <div className="flex items-center gap-4 text-sm">
                      <span className="text-app-text-muted">{s.wins} win{s.wins !== 1 ? 's' : ''}</span>
                      <span className="font-bold text-app-accent">{s.totalScore} {t("pts", { defaultValue: "pts" })}</span>
                    </div>
                  </div>
                ))}
              </div>
            </section>
          )}

          {/* Match History */}
          {sessionResults?.matchHistory && sessionResults.matchHistory.length > 0 && (
            <section className="app-glass w-full rounded-app px-4 py-4">
              <h2 className="mb-3 text-lg font-semibold text-app-accent">{t("match-history", { defaultValue: "Match History" })}</h2>
              <div className="space-y-2">
                {sessionResults.matchHistory.map((m) => (
                  <div key={m.matchId} className="flex items-center justify-between rounded-app-sm bg-app-bg px-4 py-2 text-sm">
                    <div>
                      <span className="font-semibold">{m.minigameDisplayName}</span>
                      <span className="ml-2 text-app-text-muted">· {t("player-count", { defaultValue_one: "{{count}} player", defaultValue: "{{count}} players", count: m.playerCount })}</span>
                    </div>
                    <span className="text-app-success flex items-center gap-1"><Trophy className="h-3.5 w-3.5" /> {m.winnerUserName ?? 'N/A'}</span>
                  </div>
                ))}
              </div>
            </section>
          )}

          <button
            onClick={() => {
              // Tell the hub too, or it holds the seat until the lobby
              // disbands and Create/Join say "already in a lobby".
              emit(C2S.LOBBY_LEAVE, { lobbyId });
              useRMHboxStore.getState().leaveLobby();
              navigate({ to: '/rmhbox' });
            }}
            className="rounded-app-sm bg-app-accent px-8 py-3 font-semibold text-app-accent-fg transition-colors hover:bg-app-accent-hover"
          >
            {t("back-to-lobby", { defaultValue: "Back to Lobby" })}
          </button>
        </div>
      )}
      </div>
    </div>
  );
}

export const Route = createFileRoute('/rmhbox/$lobbyId')({
  head: () => noindexHead('RMH Box Lobby'),
  component: LobbyPage,
});

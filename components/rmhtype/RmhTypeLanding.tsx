/**
 * RMH Type Landing Page
 *
 * Mode selection and leaderboards for all difficulties.
 */

import {
  useEffect,
  useState,
} from 'react';
import { useTranslation } from 'react-i18next';
import {
  Keyboard,
  Users,
  User,
  Trophy,
} from 'lucide-react';
import {
  connectToRmhType,
  getSocket,
  disconnectFromRmhType,
  emit,
} from '@/lib/rmhtype/socket';
import { useRmhTypeStore } from '@/lib/rmhtype/store';
import {
  C2S,
  S2C,
} from '@/lib/rmhtype/events';
import { toast } from '@/lib/shared/app-toast';
import RmhTypeHeader from '@/components/rmhtype/RmhTypeHeader';
import type { Difficulty } from '@/lib/rmhtype/types';
import {
  Link,
  useRouter,
} from '@tanstack/react-router';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { LessonsEntry } from '@/components/rmhtype/lessons/LessonsEntry';
import { ProgressEntry } from '@/components/rmhtype/progress/ProgressEntry';
import { DailyEntry } from '@/components/rmhtype/daily/DailyEntry';
import { Skeleton } from '@/components/ui/skeleton';

interface LeaderboardEntry {
  rank: number;
  userId: string;
  userName: string;
  avatarUrl:
    | string
    | null;
  bestWpm: number;
  bestWpmAccuracy: number;
  leaderboardScore: number;
  avgWpm: number;
  bestAccuracy: number;
  avgAccuracy: number;
  totalGamesPlayed: number;
  totalWins: number;
  bestStreak: number;
}

const DIFFICULTIES: Difficulty[] =
  [
    'easy',
    'medium',
    'hard',
  ];

function LeaderboardTable({
  entries,
  loading,
}: {
  entries: LeaderboardEntry[];
  loading: boolean;
}) {
  const {
    t,
  } =
    useTranslation(
      'c-rmhtype',
    );
  const arrival =
    useArrival(
      !loading,
    );
  // The column headings are static: they render while the board loads, over ten rows of the loaded row's height
  // (a 20px avatar line in `py-2.5`), instead of one "Loading..." line where a table will be.
  const head = (
        <thead>
          <tr className="text-app-text-muted border-b border-app-border">
            <th className="text-start py-2 pe-3 font-medium">
              {t(
                'col-rank',
                {
                  defaultValue:
                    '#',
                },
              )}
            </th>
            <th className="text-start py-2 pe-3 font-medium">
              {t(
                'col-player',
                {
                  defaultValue:
                    'Player',
                },
              )}
            </th>
            <th className="text-end py-2 pe-3 font-medium">
              {t(
                'col-score',
                {
                  defaultValue:
                    'Score',
                },
              )}
            </th>
            <th className="text-end py-2 pe-3 font-medium">
              {t(
                'col-best-wpm',
                {
                  defaultValue:
                    'Best WPM',
                },
              )}
            </th>
            <th className="text-end py-2 pe-3 font-medium">
              {t(
                'col-accuracy',
                {
                  defaultValue:
                    'Accuracy',
                },
              )}
            </th>
            <th className="text-end py-2 font-medium">
              {t(
                'col-games',
                {
                  defaultValue:
                    'Games',
                },
              )}
            </th>
          </tr>
        </thead>
  );
  if (loading) {
    return (
      <div
        className="overflow-x-auto"
        role="status"
        aria-label={t('loading', { defaultValue: 'Loading...' })}
      >
        <table className="w-full text-sm">
          {head}
          <tbody aria-hidden>
            {Array.from({ length: 10 }, (_, i) => (
              <tr key={i} className="border-b border-app-border/50 last:border-b-0">
                <td className="py-2.5 pe-3">
                  <span className="flex h-5 items-center">
                    <Skeleton className="h-3 w-5" />
                  </span>
                </td>
                <td className="py-2.5 pe-3">
                  <span className="flex h-5 items-center gap-2">
                    <Skeleton className="size-5 rounded-full" />
                    <Skeleton className={i % 2 ? 'h-3 w-20' : 'h-3 w-28'} />
                  </span>
                </td>
                {[0, 1, 2, 3].map((c) => (
                  <td key={c} className={c < 3 ? 'py-2.5 pe-3' : 'py-2.5'}>
                    <span className="flex h-5 items-center justify-end">
                      <Skeleton className="h-3 w-10" />
                    </span>
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    );
  }
  if (
    entries.length ===
    0
  ) {
    return (
      <p
        className={cn(
          'text-sm text-app-text-muted text-center py-4',
          arrival,
        )}
      >
        {t(
          'no-scores-yet',
          {
            defaultValue:
              'No scores yet. Be the first!',
          },
        )}
      </p>
    );
  }
  return (
    <div
      className={cn(
        'overflow-x-auto',
        arrival,
      )}
    >
      <table className="w-full text-sm">
        {head}
        <tbody>
          {entries.map(
            (
              entry,
            ) => (
              <tr
                key={
                  entry.userId
                }
                className="border-b border-app-border/50 last:border-b-0"
              >
                <td className="py-2.5 pe-3 font-mono text-app-text-muted">
                  {entry.rank <=
                  3
                    ? [
                        '🥇',
                        '🥈',
                        '🥉',
                      ][
                        entry.rank -
                          1
                      ]
                    : entry.rank}
                </td>
                <td className="py-2.5 pe-3 flex items-center gap-2">
                  {entry.avatarUrl ? (
                    <img
                      src={
                        entry.avatarUrl
                      }
                      alt=""
                      className="h-5 w-5 rounded-full"
                    />
                  ) : (
                    <div className="h-5 w-5 rounded-full bg-app-accent/20" />
                  )}
                  <span className="truncate max-w-35">
                    {
                      entry.userName
                    }
                  </span>
                </td>
                <td className="py-2.5 pe-3 text-end font-mono font-semibold text-app-accent">
                  {entry.leaderboardScore.toFixed(
                    1,
                  )}
                </td>
                <td className="py-2.5 pe-3 text-end font-mono text-app-text-muted">
                  {entry.bestWpm.toFixed(
                    1,
                  )}
                </td>
                <td className="py-2.5 pe-3 text-end font-mono text-app-text-muted">
                  {entry.bestWpmAccuracy.toFixed(
                    1,
                  )}
                  %
                </td>
                <td className="py-2.5 text-end font-mono text-app-text-muted">
                  {
                    entry.totalGamesPlayed
                  }
                </td>
              </tr>
            ),
          )}
        </tbody>
      </table>
    </div>
  );
}

export default function RmhTypeLanding() {
  const {
    t,
  } =
    useTranslation(
      'c-rmhtype',
    );
  const router =
    useRouter();
  const connectionStatus =
    useRmhTypeStore(
      (
        s,
      ) =>
        s.connectionStatus,
    );

  const [
    leaderboards,
    setLeaderboards,
  ] =
    useState<
      Record<
        Difficulty,
        LeaderboardEntry[]
      >
    >(
      {
        easy: [],
        medium:
          [],
        hard: [],
      },
    );
  const [
    loadingStates,
    setLoadingStates,
  ] =
    useState<
      Record<
        Difficulty,
        boolean
      >
    >(
      {
        easy: true,
        medium: true,
        hard: true,
      },
    );

  useEffect(() => {
    let mounted = true;

    async function connect() {
      try {
        const socket =
          await connectToRmhType();

        const existingRoom =
          useRmhTypeStore.getState()
            .room;
        if (
          existingRoom &&
          mounted
        ) {
          router.navigate(
            {
              to: `/rmhtype/${existingRoom.roomCode}`,
            },
          );
          return;
        }

        socket.on(
          S2C.LEADERBOARD_DATA,
          (data: {
            leaderboard: LeaderboardEntry[];
            difficulty?: string;
          }) => {
            if (
              !mounted ||
              !data.difficulty
            )
              return;
            const diff =
              data.difficulty as Difficulty;
            if (
              !DIFFICULTIES.includes(
                diff,
              )
            )
              return;
            setLeaderboards(
              (
                prev,
              ) => ({
                ...prev,
                [diff]:
                  data.leaderboard,
              }),
            );
            setLoadingStates(
              (
                prev,
              ) => ({
                ...prev,
                [diff]: false,
              }),
            );
          },
        );
      } catch (err) {
        if (
          mounted
        ) {
          toast.error(
            err instanceof
              Error
              ? err.message
              : t(
                  'connection-failed',
                  {
                    defaultValue:
                      'Connection failed',
                  },
                ),
          );
          setLoadingStates(
            {
              easy: false,
              medium: false,
              hard: false,
            },
          );
        }
      }
    }

    connect();

    return () => {
      mounted = false;
    };
  }, [
    router,
  ]);

  // Fetch all 3 leaderboards when connected
  useEffect(() => {
    if (
      connectionStatus !==
      'connected'
    )
      return;
    for (const d of DIFFICULTIES) {
      emit(
        C2S.LEADERBOARD_FETCH,
        {
          limit: 20,
          difficulty:
            d,
        },
      );
    }
  }, [
    connectionStatus,
  ]);

  useEffect(() => {
    return () => {
      const socket =
        getSocket();
      if (
        socket &&
        !socket.connected &&
        !socket.active
      ) {
        disconnectFromRmhType();
      }
    };
  }, []);

  return (
    <div className="app-page">
      <RmhTypeHeader
        backLabel={t(
          'apps',
          {
            defaultValue:
              'Apps',
          },
        )}
        backHref="/apps"
      />

      <div className="flex-1 p-4 md:p-8">
        <div className="max-w-4xl mx-auto space-y-8">
          {/* Mode Selection */}
          <div className="text-center py-8">
            <div className="inline-flex items-center gap-2 mb-4">
              <Keyboard className="h-8 w-8 text-app-accent" />
              <h2
                className="wash-hl text-3xl font-bold"
                style={{
                  fontFamily:
                    'var(--app-font-display)',
                }}
              >
                RMH
                Type
              </h2>
            </div>
            <p className="text-app-text-muted max-w-md mx-auto">
              {t(
                'hero-subtitle',
                {
                  defaultValue:
                    'Test your typing speed solo or race against friends in real-time.',
                },
              )}
            </p>
          </div>

          <div className="grid md:grid-cols-2 gap-6">
            <Link
              to="/rmhtype/solo"
              className="rounded-app surface-card p-6 text-left transition-colors hover:border-app-accent hover:bg-app-surface-hover"
            >
              <User className="h-8 w-8 mb-4 text-app-accent" />
              <h3 className="text-xl font-semibold mb-2">
                {t(
                  'solo-title',
                  {
                    defaultValue:
                      'Solo Practice',
                  },
                )}
              </h3>
              <p className="text-sm text-app-text-muted">
                {t(
                  'solo-desc',
                  {
                    defaultValue:
                      'Practice typing at your own pace. Track your WPM and accuracy, and compete on the leaderboard.',
                  },
                )}
              </p>
            </Link>

            <Link
              to="/rmhtype/multiplayer"
              className="rounded-app surface-card p-6 text-left transition-colors hover:border-app-accent hover:bg-app-surface-hover"
            >
              <Users className="h-8 w-8 mb-4 text-app-accent" />
              <h3 className="text-xl font-semibold mb-2">
                {t(
                  'multiplayer-title',
                  {
                    defaultValue:
                      'Multiplayer Race',
                  },
                )}
              </h3>
              <p className="text-sm text-app-text-muted">
                {t(
                  'multiplayer-desc',
                  {
                    defaultValue:
                      'Create a room or join a friend. Race on the same passage and see who types fastest.',
                  },
                )}
              </p>
            </Link>

            <DailyEntry />

            <LessonsEntry />

            <ProgressEntry />
          </div>

          {/* Leaderboards — all 3 difficulties */}
          <div className="space-y-6">
            <div className="flex items-center gap-2">
              <Trophy className="h-5 w-5 text-app-accent" />
              <h3 className="text-lg font-semibold">
                {t(
                  'leaderboards-title',
                  {
                    defaultValue:
                      'Leaderboards',
                  },
                )}
              </h3>
              <span className="text-xs text-app-text-muted ml-auto">
                {t(
                  'leaderboards-ranked-by',
                  {
                    defaultValue:
                      'Ranked by WPM × Accuracy',
                  },
                )}
              </span>
            </div>

            {DIFFICULTIES.map(
              (
                d,
              ) => (
                <div
                  key={
                    d
                  }
                  className="rounded-app app-glass p-6"
                >
                  <h4 className="text-sm font-semibold capitalize mb-3 flex items-center gap-2">
                    <span
                      className={`inline-block w-2 h-2 rounded-full ${
                        d ===
                        'easy'
                          ? 'bg-app-success'
                          : d ===
                              'medium'
                            ? 'bg-app-warning'
                            : 'bg-app-danger'
                      }`}
                    />
                    {
                      d
                    }
                  </h4>
                  <LeaderboardTable
                    entries={
                      leaderboards[
                        d
                      ]
                    }
                    loading={
                      loadingStates[
                        d
                      ]
                    }
                  />
                </div>
              ),
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

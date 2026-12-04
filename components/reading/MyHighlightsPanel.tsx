/** L1 — "My highlights": every highlight and note, newest first, across all documents. */

import {
  useInfiniteQuery,
  useQueryClient,
} from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import {
  Globe,
  Highlighter,
  Layers,
  Lock,
  Trash2,
} from 'lucide-react';
import { toast } from '@/lib/toast';
import { useSession } from '@/components/Providers';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { IconButton } from '@/components/ui/icon-button';
import { HighlightRowsSkeleton } from './HighlightRowsSkeleton';
import {
  ARRIVE,
  useArrival,
  useArrivingKeys,
} from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { SignedOutPrompt } from '@/components/ui/signed-out-prompt';
import { apiJson } from '@/lib/reading/client';
import { CardDecksLine, useMakeCard } from './MakeCardKit';
import type {
  MyHighlightRow,
  MyHighlightsPage,
} from '@/lib/reading/schema';

type Row =
  MyHighlightRow;

export default function MyHighlightsPanel() {
  const {
    t,
  } =
    useTranslation(
      'f-reading',
    );
  const {
    data: session,
  } =
    useSession();
  const qc =
    useQueryClient();
  const q =
    useInfiniteQuery(
      {
        queryKey:
          [
            'reading-my-highlights',
          ],
        enabled:
          !!session,
        retry: false,
        initialPageParam:
          null as
            | string
            | null,
        queryFn:
          ({
            pageParam,
          }) =>
            apiJson<MyHighlightsPage>(
              `/api/reading/highlights${pageParam ? `?cursor=${pageParam}` : ''}`,
            ),
        getNextPageParam:
          (
            last,
          ) =>
            last.nextCursor,
      },
    );
  const items: Row[] =
    q.data?.pages.flatMap(
      (
        p,
      ) =>
        p.items,
    ) ??
    [];
  const arrival =
    useArrival(
      !q.isPending,
    );
  const isNew =
    useArrivingKeys(
      items.map(
        (
          row,
        ) =>
          row.id,
      ),
    );

  const makeCard = useMakeCard(() => {
    void qc.invalidateQueries({ queryKey: ['reading-my-highlights'] });
    void qc.invalidateQueries({ queryKey: ['reading-notebook'] });
  });

  if (
    !session
  ) {
    return (
      <SignedOutPrompt
        icon={
          Highlighter
        }
        title={t(
          'highlights-signed-out-title',
          {
            defaultValue:
              'Sign in to see your highlights',
          },
        )}
        callbackURL="/library?view=reading"
      />
    );
  }
  if (
    q.isPending
  )
    return (
      <div aria-busy="true">
        <HighlightRowsSkeleton />
      </div>
    );

  if (
    items.length ===
    0
  ) {
    return (
      <EmptyState
        className={
          arrival
        }
        icon={
          Highlighter
        }
        title={t(
          'no-highlights',
          {
            defaultValue:
              'No highlights yet',
          },
        )}
        description={t(
          'no-highlights-hint',
          {
            defaultValue:
              'Select text in a blog post, news article or library book to highlight it or add a note.',
          },
        )}
      />
    );
  }

  async function remove(
    row: Row,
  ) {
    try {
      await apiJson(
        `/api/reading/highlights/${row.id}`,
        {
          method:
            'DELETE',
        },
      );
      void qc.invalidateQueries(
        {
          queryKey:
            [
              'reading-my-highlights',
            ],
        },
      );
      void qc.invalidateQueries(
        {
          queryKey:
            [
              'reading-doc',
              row.kind,
              row.key,
            ],
        },
      );
    } catch {
      toast.error(
        t(
          'highlight-failed',
          {
            defaultValue:
              'Could not save that. Try again.',
          },
        ),
      );
    }
  }

  const kindLabel =
    (
      k: Row['kind'],
    ) =>
      k ===
      'blog'
        ? t(
            'kind-blog',
            {
              defaultValue:
                'Blog',
            },
          )
        : k ===
            'news'
          ? t(
              'kind-news',
              {
                defaultValue:
                  'News',
              },
            )
          : t(
              'kind-library',
              {
                defaultValue:
                  'Library',
              },
            );

  return (
    <div
      className={cn(
        'space-y-3',
        arrival,
      )}
    >
      <ul>
        {items.map(
          (
            row,
          ) => (
            <li
              key={
                row.id
              }
              className={cn(
                'rule-row py-5',
                isNew(
                  row.id,
                ) &&
                  ARRIVE,
              )}
            >
              <div className="flex items-start gap-3">
                <div className="min-w-0 flex-1 space-y-1">
                  <p className="text-xs font-semiboldr text-site-text-muted">
                    {kindLabel(
                      row.kind,
                    )}
                  </p>
                  <Link
                    to={
                      row.href
                    }
                    className="font-medium text-site-text hover:underline"
                  >
                    {
                      row.title
                    }
                  </Link>
                  <blockquote className="border-s-4 border-site-accent ps-3 text-site-text">
                    “
                    {
                      row.exact
                    }
                    ”
                  </blockquote>
                  {row.note ? (
                    <p className="text-sm text-site-text-muted">
                      {
                        row.note
                      }
                    </p>
                  ) : null}
                  {row.cardDecks.length > 0 ? (
                    <p className="t-meta">
                      <CardDecksLine decks={row.cardDecks} />
                    </p>
                  ) : null}
                </div>
                <span className="mt-1 text-site-text-muted">
                  {row.isPublic ? (
                    <Globe
                      className="size-4"
                      aria-hidden
                    />
                  ) : (
                    <Lock
                      className="size-4"
                      aria-hidden
                    />
                  )}
                  <span className="sr-only">
                    {row.isPublic
                      ? t(
                          'public',
                          {
                            defaultValue:
                              'Public',
                          },
                        )
                      : t(
                          'private',
                          {
                            defaultValue:
                              'Private',
                          },
                        )}
                  </span>
                </span>
                <IconButton
                  label={t('make-card', {
                    ns: 'highlight-cards',
                    defaultValue: 'Make a card',
                  })}
                  icon={Layers}
                  onClick={(e) =>
                    makeCard.start(
                      [
                        {
                          id: row.id,
                          exact: row.exact,
                          note: row.note,
                          title: row.title,
                        },
                      ],
                      e.currentTarget,
                    )
                  }
                />
                <IconButton
                  label={t(
                    'remove-highlight',
                    {
                      defaultValue:
                        'Remove highlight',
                    },
                  )}
                  onClick={() =>
                    void remove(
                      row,
                    )
                  }
                >
                  <Trash2
                    aria-hidden
                  />
                </IconButton>
              </div>
            </li>
          ),
        )}
      </ul>
      {makeCard.view}
      {q.hasNextPage ? (
        <div className="flex justify-center">
          <Button
            variant="default"
            size="sm"
            loading={
              q.isFetchingNextPage
            }
            onClick={() =>
              void q.fetchNextPage()
            }
          >
            {t(
              'load-more',
              {
                defaultValue:
                  'Load more',
              },
            )}
          </Button>
        </div>
      ) : null}
    </div>
  );
}

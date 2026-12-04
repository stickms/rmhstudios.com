import { useMemo } from 'react';
import {
  Link,
  getRouteApi,
} from '@tanstack/react-router';
import { ChevronDown } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { listCuratedBuilds } from '@/lib/builds/curated';
import {
  filterRail,
  groupRail,
} from '@/lib/games/library';
import { CAPSULE_SIZES, TitleArt } from './TitleArt';
import { capsuleTilt } from './tilt';
import { FriendActivity } from './FriendActivity';
import { Skeleton } from '@/components/ui/skeleton';

const layoutApi =
  getRouteApi(
    '/games/_library',
  );
const indexApi = getRouteApi('/games/_library/');

const SHELF_SIZE = 8;

/**
 * Home, as Steam's Library opens: a "Recent Games" shelf of cover art, then "All
 * Games" as a grid of the whole catalog.
 */
export function LibraryHomePage() {
  const { recentIds, signedIn } = layoutApi.useLoaderData();
  const { kind = 'all' } = layoutApi.useSearch();
  const { friends, friendsAt } = indexApi.useLoaderData();
  return (
    <LibraryHomeView
      recentIds={recentIds}
      signedIn={signedIn}
      kind={kind}
      friends={friends}
      friendsAt={friendsAt}
    />
  );
}

/**
 * The page itself, from plain props, so the library's pending state (./LibraryPending.tsx) can draw the real page
 * (the catalog is local) while only the member's own shelves wait.
 */
export function LibraryHomeView({
  recentIds,
  signedIn,
  kind,
  friends,
  friendsAt,
  recentsPending = false,
}: {
  recentIds: string[];
  signedIn: boolean;
  kind: 'all' | 'game' | 'app';
  friends?: React.ComponentProps<typeof FriendActivity>['initial'];
  friendsAt?: number;
  /** The member's recents are still on their way: hold the "Recent Games" shelf's place with still capsules. */
  recentsPending?: boolean;
}) {
  const {
    t,
  } =
    useTranslation(
      'games-hub',
    );

  const {
    recent,
    all,
  } =
    useMemo(() => {
      const filtered =
        filterRail(
          listCuratedBuilds(),
          {
            kind,
            search:
              '',
          },
        );
      const {
        recent:
          r,
        rest,
      } =
        groupRail(
          filtered,
          recentIds,
        );
      return {
        recent:
          r.slice(
            0,
            SHELF_SIZE,
          ),
        all: [
          ...r,
          ...rest,
        ].sort(
          (
            a,
            b,
          ) =>
            a.title.localeCompare(
              b.title,
            ),
        ),
      };
    }, [
      kind,
      recentIds,
    ]);

  return (
    <div>
      <h1 className="stm-sr">
        {t(
          'steam-home-title',
          {
            defaultValue:
              'Games and apps',
          },
        )}
      </h1>

      {recentsPending ? (
        <section aria-labelledby="stm-recent" aria-busy="true">
          <h2 id="stm-recent" className="stm-shelf-head">
            {t('steam-recent-games', { defaultValue: 'Recent Games' })}
            <ChevronDown aria-hidden size={14} />
          </h2>
          <CapsulesSkeleton count={SHELF_SIZE} />
        </section>
      ) : recent.length >
      0 ? (
        <section aria-labelledby="stm-recent">
          <h2
            id="stm-recent"
            className="stm-shelf-head"
          >
            {t(
              'steam-recent-games',
              {
                defaultValue:
                  'Recent Games',
              },
            )}
            <ChevronDown
              aria-hidden
              size={
                14
              }
            />
          </h2>
          <Capsules
            items={
              recent
            }
          />
        </section>
      ) : null}

      <FriendActivity signedIn={signedIn} initial={friends} initialAt={friendsAt} />

      <section aria-labelledby="stm-all">
        <h2
          id="stm-all"
          className="stm-shelf-head"
        >
          {kind ===
          'app'
            ? t(
                'steam-all-apps',
                {
                  defaultValue:
                    'All Apps',
                },
              )
            : kind ===
                'game'
              ? t(
                  'steam-all-games',
                  {
                    defaultValue:
                      'All Games',
                  },
                )
              : t(
                  'steam-all-titles',
                  {
                    defaultValue:
                      'All Games & Apps',
                  },
                )}
          <span className="stm-count">
            (
            {
              all.length
            }
            )
          </span>
          <span
            className="stm-count"
            style={{
              marginInlineStart:
                'auto',
            }}
          >
            {t(
              'steam-sort-az',
              {
                defaultValue:
                  'Sorted A to Z',
              },
            )}
          </span>
        </h2>
        <Capsules
          items={
            all
          }
        />
      </section>
    </div>
  );
}

/** The shelf's grid with still covers in it: the same `.stm-capsules` grid, 2:3 art and a name line under each. */
function CapsulesSkeleton({ count }: { count: number }) {
  return (
    <ul className="stm-capsules" aria-hidden>
      {Array.from({ length: count }, (_, i) => (
        <li key={i}>
          <div className="stm-capsule">
            {/* The art box's own empty ground (`--stm-raised`), at the cover's 2:3. */}
            <div className="stm-art" />
            <span className="stm-capsule-name">
              <Skeleton className="inline-block h-[0.8em] w-3/4 align-middle" />
            </span>
          </div>
        </li>
      ))}
    </ul>
  );
}

function Capsules({
  items,
}: {
  items: ReturnType<
    typeof listCuratedBuilds
  >;
}) {
  return (
    <ul className="stm-capsules">
      {items.map(
        (
          b,
        ) => (
          <li
            key={
              b.id
            }
          >
            <Link
              to="/games/$gameId"
              params={{
                gameId:
                  b.id,
              }}
              className="stm-capsule"
              {...capsuleTilt}
            >
              <TitleArt
                build={
                  b
                }
                width={
                  240
                }
                height={
                  360
                } sizes={CAPSULE_SIZES}
              />
              <span className="stm-capsule-name">
                {
                  b.title
                }
              </span>
            </Link>
          </li>
        ),
      )}
    </ul>
  );
}

import { useRefusalText } from '@/components/errors/useRefusalText';
import { useState } from 'react';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { RelativeTime } from '@/components/ui/RelativeTime';
import { Select } from '@/components/ui/select';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { api, apiQuery, errorField } from '@/lib/contract/client';
import { formatRelativeTime } from '@/lib/i18n/relative-time';
import { toast } from '@/lib/toast';
import { cn } from '@/lib/utils';
import {
  ignoreAliasMissApi,
  listAliasMissesApi,
  mapAliasMissApi,
  type AliasMissDto,
  type SchoolOptionDto,
} from '@features/medschools/medschools.contract';

/**
 * The alias tab of /admin/medschools: source names the scrapers could not match to a school. An admin maps each one to a
 * school (it becomes an alias) or ignores it. The page (`AdminMedSchoolsPage`) and the /admin layout gate admins.
 */
export function AliasMissesPanel() {
  const { t } = useTranslation('medschools');
  const query = useQuery(apiQuery(listAliasMissesApi));
  const arrival = useArrival(!!query.data);

  return (
    <>
      {query.isPending ? (
        // The description is chrome; the rows are MissRow's shape: three lines beside a school picker and two buttons.
        <>
          <p className="t-body m-0 max-w-prose text-site-text-muted">
            {t('description', {
              defaultValue: 'Names a source reported that match no school yet. Map each to a school, or ignore it.',
            })}
          </p>
          <div role="status" aria-label={t('misses-loading', { defaultValue: 'Loading alias misses' })}>
            <ul aria-hidden className="border-t border-site-border">
              {[0, 1, 2].map((i) => (
                <li
                  key={i}
                  className="flex min-w-0 flex-col gap-3 border-b border-site-border py-3 sm:flex-row sm:items-center"
                >
                  <div className="min-w-0 flex-1">
                    <SkeletonText variant="t-meta" widths={['6rem']} />
                    <SkeletonText variant="t-body" widths={['55%']} />
                    <SkeletonText variant="t-meta" widths={['9rem']} />
                  </div>
                  <div className="flex min-w-0 flex-col gap-2 sm:w-64">
                    <Skeleton className="h-9 w-full pointer-coarse:h-11" />
                    <div className="flex gap-2">
                      <Skeleton className="h-9 w-16 pointer-coarse:h-11" />
                      <Skeleton className="h-9 w-16 pointer-coarse:h-11" />
                    </div>
                  </div>
                </li>
              ))}
            </ul>
          </div>
        </>
      ) : query.isError ? (
        <EmptyState
          title={t('load-failed', {
            defaultValue: 'Could not load the alias misses',
          })}
          action={
            <Button onClick={() => void query.refetch()}>
              {t('retry', {
                defaultValue: 'Try again',
              })}
            </Button>
          }
        />
      ) : query.data.misses.length === 0 ? (
        <EmptyState
          title={t('empty', {
            defaultValue: 'Nothing to map',
          })}
          description={t('empty-hint', {
            defaultValue: 'Every source name has a school or has been ignored.',
          })}
        />
      ) : (
        <>
          <p className="t-body m-0 max-w-prose text-site-text-muted">
            {t('description', {
              defaultValue: 'Names a source reported that match no school yet. Map each to a school, or ignore it.',
            })}
          </p>
          <ul className={cn('border-t border-site-border', arrival)}>
            {query.data.misses.map((miss) => (
              <MissRow key={miss.id} miss={miss} schools={query.data.schools} />
            ))}
          </ul>
        </>
      )}
    </>
  );
}

function MissRow({ miss, schools }: { miss: AliasMissDto; schools: SchoolOptionDto[] }) {
  const { t, i18n } = useTranslation('medschools');
  const refusalText = useRefusalText();
  const queryClient = useQueryClient();
  const [schoolId, setSchoolId] = useState('');

  const conflictMessage = (e: unknown): string => {
    switch (errorField<string>(e, 'code')) {
      case 'CONFLICT_RETRY':
        return t('conflict-retry', {
          defaultValue: 'Another change landed first. Try again.',
        });
      case 'ALREADY_MAPPED':
        return t('already-mapped', {
          defaultValue: 'This name is already mapped to a school.',
        });
      case 'KEY_MAPPED_ELSEWHERE':
        return t('key-mapped-elsewhere', {
          defaultValue: 'This name already belongs to another school.',
        });
      case 'SCHOOL_INACTIVE':
        return t('school-inactive', {
          defaultValue: 'That school is inactive and cannot be mapped to.',
        });
      case 'SCHOOL_ALREADY_HAS_KEY':
        return t('school-has-key', {
          defaultValue: 'That school already has a key from this source.',
        });
      default:
        return (
          refusalText.maybe(e) ??
          t('action-failed', {
            defaultValue: 'Could not save the change',
          })
        );
    }
  };

  const refresh = () =>
    queryClient.invalidateQueries({
      queryKey: [listAliasMissesApi.path],
    });

  const map = useMutation({
    mutationFn: () =>
      api(mapAliasMissApi, {
        body: {
          missId: miss.id,
          schoolId,
        },
      }),
    onSuccess: () => {
      toast.success(
        t('mapped', {
          defaultValue: 'Mapped',
        }),
      );
      void refresh();
    },
    onError: (e) => {
      toast.error(conflictMessage(e));
      // A stale row (already mapped or gone) is fixed by reloading the list.
      void refresh();
    },
  });

  const ignore = useMutation({
    mutationFn: () =>
      api(ignoreAliasMissApi, {
        body: {
          missId: miss.id,
        },
      }),
    onSuccess: () => {
      toast.success(
        t('ignored', {
          defaultValue: 'Ignored',
        }),
      );
      void refresh();
    },
    onError: (e) => {
      toast.error(conflictMessage(e));
      void refresh();
    },
  });

  const busy = map.isPending || ignore.isPending;

  return (
    <li className="flex min-w-0 flex-col gap-3 border-b border-site-border py-3 sm:flex-row sm:items-center">
      <div className="min-w-0 flex-1">
        <p className="t-meta">{miss.source}</p>
        <p className="t-body break-words text-site-text">{miss.sourceKey}</p>
        <p className="t-meta">
          {t('seen', {
            defaultValue_one: 'Seen {{count}} time',
            defaultValue_other: 'Seen {{count}} times',
            count: miss.seenCount,
          })}
          {' · '}
          <RelativeTime date={miss.lastSeenAt} format={(at, now) => formatRelativeTime(at, i18n.language, now)} />
        </p>
      </div>
      <div className="flex min-w-0 flex-col gap-2 sm:w-64">
        <Select
          value={schoolId}
          onChange={(e) => setSchoolId(e.target.value)}
          aria-label={t('school-for', {
            defaultValue: 'School for {{name}}',
            name: miss.sourceKey,
          })}
          containerClassName="w-full"
        >
          <option value="">
            {t('pick-school', {
              defaultValue: 'Choose a school',
            })}
          </option>
          {schools.map((s) => (
            <option key={s.id} value={s.id}>
              {s.name}
              {' ('}
              {s.state}
              {')'}
            </option>
          ))}
        </Select>
        <div className="flex gap-2">
          <Button
            size="sm"
            aria-label={t('map-key', {
              defaultValue: 'Map {{name}}',
              name: miss.sourceKey,
            })}
            disabled={!schoolId || busy}
            loading={map.isPending}
            onClick={() => map.mutate()}
          >
            {t('map', {
              defaultValue: 'Map',
            })}
          </Button>
          <Button
            size="sm"
            aria-label={t('ignore-key', {
              defaultValue: 'Ignore {{name}}',
              name: miss.sourceKey,
            })}
            disabled={busy}
            loading={ignore.isPending}
            onClick={() => ignore.mutate()}
          >
            {t('ignore', {
              defaultValue: 'Ignore',
            })}
          </Button>
        </div>
      </div>
    </li>
  );
}

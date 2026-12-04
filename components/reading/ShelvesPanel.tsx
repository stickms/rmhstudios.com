/**
 * L7 — a member's want-to-read / reading / read shelves, each public or private
 * (private by default). Moving a book to Read stamps its finish date, which is
 * what the L3 challenge counts.
 */

import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { BookMarked, Globe, Lock } from 'lucide-react';
import { toast } from '@/lib/toast';
import { useSession } from '@/components/Providers';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { Select } from '@/components/ui/select';
import { Skeleton } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { SignedOutPrompt } from '@/components/ui/signed-out-prompt';
import { Switch } from '@/components/ui/switch';
import { useShelfLabels } from './useShelfLabels';
import { useMyShelves, useShelfMutations } from '@/lib/reading/client';
import {
  SHELVES,
  shelfSchema,
  type ShelfEntryView,
  type ShelfId,
  type ShelfPrefs,
} from '@/lib/reading/schema';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';

const PREF_KEY: Record<ShelfId, keyof ShelfPrefs> = {
  want: 'wantPublic',
  reading: 'readingPublic',
  read: 'readPublic',
};

export default function ShelvesPanel() { const fmt = useLocaleFormat(); 
  const { t } = useTranslation('f-reading');
  const { data: session } = useSession();
  const labels = useShelfLabels();
  const { data, isPending } = useMyShelves(!!session);
  const { set, remove, prefs } = useShelfMutations();
  const arrival = useArrival(!isPending);

  if (!session) {
    return (
      <SignedOutPrompt
        icon={BookMarked}
        title={t('shelves-signed-out', { defaultValue: 'Sign in to keep shelves' })}
        callbackURL="/library?view=reading&tab=shelves"
      />
    );
  }
  if (isPending) {
    // Every shelf's own section with its real name; its count, visibility switch and books wait (two rows each, at
    // the row's size: title, the shelf picker and Remove).
    return (
      <div className="space-y-[var(--site-section-gap)]" aria-busy="true">
        {SHELVES.map((shelf) => (
          <section key={shelf} className="py-5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2 className="text-lg font-semibold text-site-text">{labels[shelf]}</h2>
              <Skeleton aria-hidden className="h-4 w-36" />
            </div>
            <ul aria-hidden className="mt-3 divide-y divide-site-border">
              {[0, 1].map((i) => (
                <li key={i} className="flex flex-wrap items-center gap-3 py-2">
                  <span className="flex min-w-0 flex-1 items-center">
                    <Skeleton className={i ? 'h-4 w-40' : 'h-4 w-56'} />
                  </span>
                  <Skeleton className="h-9 w-40" />
                  <Skeleton className="h-7 w-16 pointer-coarse:h-11" />
                </li>
              ))}
            </ul>
          </section>
        ))}
      </div>
    );
  }
  const entries = data?.entries ?? [];

  if (entries.length === 0) {
    return (
      <EmptyState
        className={arrival}
        icon={BookMarked}
        title={t('shelves-empty', { defaultValue: 'Your shelves are empty' })}
        description={t('shelves-empty-hint', {
          defaultValue: 'Open a book in the library and use its Shelf menu to add it here.',
        })}
        action={
          <Link to="/library">
            <Button variant="default" size="sm">
              {t('open-library', { defaultValue: 'Open the library' })}
            </Button>
          </Link>
        }
      />
    );
  }

  async function move(e: ShelfEntryView, shelf: ShelfId) {
    try {
      await set.mutateAsync({ slug: e.slug, title: e.title, shelf, pages: e.pages });
    } catch {
      toast.error(t('shelf-failed', { defaultValue: 'Could not update the shelf.' }));
    }
  }

  return (
    <div className={cn('space-y-[var(--site-section-gap)]', arrival)}>
      {SHELVES.map((shelf) => {
        const items = entries.filter((e) => e.shelf === shelf);
        const isPublic = data?.prefs[PREF_KEY[shelf]] ?? false;
        const switchId = `rf-shelf-pub-${shelf}`;
        return (
          <section
            key={shelf}
            className="py-5"
            aria-labelledby={`rf-shelf-${shelf}`}
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2
                id={`rf-shelf-${shelf}`}
                className="text-lg font-semibold text-site-text"
              >
                {labels[shelf]} <span className="text-site-text-muted">({items.length})</span>
              </h2>
              <label
                htmlFor={switchId}
                className="flex items-center gap-2 text-sm text-site-text-muted"
              >
                {isPublic ? (
                  <Globe className="size-4" aria-hidden />
                ) : (
                  <Lock className="size-4" aria-hidden />
                )}
                {isPublic
                  ? t('shelf-public', { defaultValue: 'Public on your profile' })
                  : t('shelf-private', { defaultValue: 'Private' })}
                <Switch
                  id={switchId}
                  checked={isPublic}
                  onCheckedChange={(v) => prefs.mutate({ [PREF_KEY[shelf]]: v })}
                  aria-label={t('shelf-public-toggle', {
                    shelf: labels[shelf],
                    defaultValue: 'Show the {{shelf}} shelf on your profile',
                  })}
                />
              </label>
            </div>
            {items.length === 0 ? (
              <p className="mt-2 text-sm text-site-text-muted">
                {t('shelf-none', { defaultValue: 'Nothing here yet.' })}
              </p>
            ) : (
              <ul className="mt-3 divide-y divide-site-border">
                {items.map((e) => (
                  <li key={e.slug} className="flex flex-wrap items-center gap-3 py-2">
                    <Link
                      to="/library/$slug"
                      params={{ slug: e.slug }}
                      className="min-w-0 flex-1 truncate font-medium text-site-text hover:underline"
                    >
                      {e.title}
                    </Link>
                    {e.finishedAt ? (
                      <time dateTime={e.finishedAt} className="text-sm text-site-text-muted">
                        {fmt.date(new Date(e.finishedAt))}
                      </time>
                    ) : null}
                    <Select
                      controlSize="sm"
                      className="w-40"
                      aria-label={t('move-shelf', {
                        title: e.title,
                        defaultValue: 'Move {{title}} to another shelf',
                      })}
                      value={e.shelf}
                      onChange={(ev) => {
                        const parsed = shelfSchema.safeParse(ev.target.value);
                        if (parsed.success) void move(e, parsed.data);
                      }}
                    >
                      {SHELVES.map((s) => (
                        <option key={s} value={s}>
                          {labels[s]}
                        </option>
                      ))}
                    </Select>
                    <Button
                      type="button"
                      variant="ghost"
                      size="xs"
                      onClick={() => remove.mutate(e.slug)}
                    >
                      {t('remove-from-shelf', { defaultValue: 'Remove' })}
                    </Button>
                  </li>
                ))}
              </ul>
            )}
          </section>
        );
      })}
    </div>
  );
}

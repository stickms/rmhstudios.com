import { useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { ListPlus, Check } from 'lucide-react';

import { cn } from '@/lib/utils';
import { Button } from '@/components/ui/button';
import { Sheet, SheetContent, SheetHeader, SheetTitle } from '@/components/ui/sheet';
import type { ListView } from '@/lib/lists/constants';
import { api } from '@/lib/contract/client';
import { addListMemberApi, getUserListsApi, removeListMemberApi } from '@/lib/lists/lists.contract';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useArrival } from '@/components/ui/arrive';

type ListRow = ListView & {
  containsTarget?: boolean;
};

/**
 * AddToListSheet (§3) — add/remove a target account from the caller's lists.
 * Loads membership state lazily on open.
 */
export function AddToListSheet({
  targetUserId,
  open: openProp,
  onOpenChange,
}: {
  targetUserId: string;
  /** Controlled: the host opens the sheet from its own control (the profile's "…" menu) and no trigger is drawn. */
  open?: boolean;
  onOpenChange?: (open: boolean) => void;
}) {
  const { t } = useTranslation('c-lists');
  const refusalText = useRefusalText();
  const controlled = openProp !== undefined;
  const [ownOpen, setOwnOpen] = useState(false);
  const open = controlled ? openProp : ownOpen;
  const setOpen = (next: boolean) => {
    if (!controlled) setOwnOpen(next);
    onOpenChange?.(next);
  };
  const [lists, setLists] = useState<ListRow[] | null>(null);
  const [pending, setPending] = useState<string | null>(null);
  const arrival = useArrival(lists !== null);

  async function load() {
    setOpen(true);
    await fetchLists();
  }

  const fetching = useRef(false);
  async function fetchLists() {
    if (lists || fetching.current) return;
    fetching.current = true;
    try {
      const data = await api(getUserListsApi, {
        query: {
          member: targetUserId,
        },
      });
      setLists(data.lists);
    } catch {
      toast.error(
        t('load-error', {
          defaultValue: "Couldn't load your lists",
        }),
      );
    } finally {
      fetching.current = false;
    }
  }

  async function toggle(list: ListRow) {
    const adding = !list.containsTarget;
    setPending(list.id);
    try {
      const input = {
        params: {
          id: list.id,
        },
        body: {
          userId: targetUserId,
        },
      };
      if (adding) await api(addListMemberApi, input);
      else await api(removeListMemberApi, input);
      setLists(
        (prev) =>
          prev?.map((l) =>
            l.id === list.id
              ? {
                  ...l,
                  containsTarget: adding,
                  memberCount: l.memberCount + (adding ? 1 : -1),
                }
              : l,
          ) ?? null,
      );
    } catch (e) {
      // A refused add (they left, a block, a ban, an erased account) is one sentence for every reason.
      toast.error(
        refusalText.maybe(e) ||
          t('error-add-to-list-sheet', {
            defaultValue: "Couldn't update the list",
          }),
      );
    } finally {
      setPending(null);
    }
  }

  return (
    <>
      {controlled ? null : (
        <Button variant="default" size="sm" onClick={load}>
          <ListPlus className="h-4 w-4" aria-hidden />
          {t('add-to-list', {
            defaultValue: 'Add to list',
          })}
        </Button>
      )}

      <Sheet open={open} onOpenChange={setOpen}>
        <SheetContent>
          <SheetHeader>
            <SheetTitle>
              {t('add-to-list', {
                defaultValue: 'Add to list',
              })}
            </SheetTitle>
          </SheetHeader>

          {lists === null ? (
            <p
              // A controlled sheet is opened by its host (the profile's "…"), not by `load`: the loading line mounting
              // is the moment it opened, so the lists are fetched then (once; `fetchLists` skips a second call).
              ref={(el) => {
                if (el && controlled) void fetchLists();
              }}
              className="py-6 text-center text-sm text-site-text-muted"
            >
              {t('loading', {
                defaultValue: 'Loading…',
              })}
            </p>
          ) : lists.length === 0 ? (
            <p className={cn('py-6 text-center text-sm text-site-text-muted', arrival)}>
              {t('no-lists', {
                defaultValue: 'Create a list first from the Lists page.',
              })}
            </p>
          ) : (
            <ul className={cn('divide-y divide-site-border', arrival)}>
              {lists.map((l) => (
                <li key={l.id}>
                  <button
                    type="button"
                    onClick={() => toggle(l)}
                    disabled={pending === l.id}
                    aria-pressed={!!l.containsTarget}
                    className="flex w-full items-center justify-between gap-3 py-3 text-start"
                  >
                    <span className="min-w-0">
                      <span className="block truncate text-sm font-medium text-site-text">{l.name}</span>
                      <span className="block text-xs text-site-text-muted">{l.memberCount}</span>
                    </span>
                    <span
                      className={cn(
                        'flex h-6 w-6 items-center justify-center rounded-full border',
                        l.containsTarget
                          ? 'border-site-accent bg-site-accent text-site-accent-fg'
                          : 'border-site-border',
                      )}
                      aria-hidden
                    >
                      {l.containsTarget ? <Check className="h-3.5 w-3.5" /> : null}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          )}
        </SheetContent>
      </Sheet>
    </>
  );
}

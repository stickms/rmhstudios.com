/**
 * s17-10 — the host's (or a co-host's) invitations to a member event: who was invited (rows on rules, Remove), and a
 * member search to invite more. An invite makes an invite-only event visible to its invitee and puts it on their
 * calendar. State changes are announced in a polite live region. Names are member text: `dir="auto"` blocks.
 */
import { useId, useState, type KeyboardEvent } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Handle } from '@/components/ui/handle';
import { ListRow } from '@/components/ui/list-row';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { useArrival } from '@/components/ui/arrive';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useMemberSearch } from '@/hooks/useMemberSearch';
import { api, apiQuery } from '@/lib/contract/client';
import { MAX_EVENT_INVITES, inviteeLabel, type EventInviteDTO } from '@/lib/events/invites';
import { inviteApi, listInvitesApi, uninviteApi } from '@/lib/events/invites.contract';

interface InvitePanelProps {
  eventId: string;
  /** The host's own id, so the search does not suggest them. */
  hostId: string;
}

export function InvitePanel({ eventId, hostId }: InvitePanelProps) {
  const { t } = useTranslation('game-nights');
  const refusalText = useRefusalText();
  const queryClient = useQueryClient();
  const inputId = useId();
  const listId = useId();
  const [busy, setBusy] = useState(false);
  const [announcement, setAnnouncement] = useState('');
  const [text, setText] = useState('');
  const [active, setActive] = useState(0);
  const options = apiQuery(listInvitesApi, { params: { id: eventId } });
  const query = useQuery({ ...options, retry: false });
  const entries = query.data?.invites ?? null;
  const arrival = useArrival(entries != null);
  const { results, dismiss } = useMemberSearch(text, [hostId, ...(entries ?? []).map((i) => i.id)]);

  const publish = (next: EventInviteDTO[]) =>
    queryClient.setQueryData(options.queryKey, { invites: next, max: MAX_EVENT_INVITES });

  const nameOf = (p: Pick<EventInviteDTO, 'name' | 'handle'>) =>
    inviteeLabel(p) ?? t('someone', { defaultValue: 'A member' });

  const pick = async (user: { id: string; name: string | null; handle: string | null }) => {
    if (busy || !entries) return;
    setBusy(true);
    try {
      const { invite, created } = await api(inviteApi, { params: { id: eventId }, body: { userId: user.id } });
      publish([invite, ...entries.filter((i) => i.id !== invite.id)]);
      setAnnouncement(
        created
          ? t('invited-announce', { name: nameOf(user), defaultValue: 'Invitation sent to {{name}}.' })
          : t('already-announce', { name: nameOf(user), defaultValue: '{{name}} was already invited.' }),
      );
      setText('');
    } catch (e) {
      toast.error(refusalText.maybe(e) ?? t('invite-error', { defaultValue: 'Could not send the invitation.' }));
    } finally {
      setBusy(false);
    }
  };

  const remove = async (entry: EventInviteDTO) => {
    if (busy || !entries) return;
    setBusy(true);
    try {
      await api(uninviteApi, { params: { id: eventId }, query: { userId: entry.id } });
      publish(entries.filter((i) => i.id !== entry.id));
      setAnnouncement(t('removed-announce', { name: nameOf(entry), defaultValue: '{{name}} was removed.' }));
    } catch (e) {
      toast.error(refusalText.maybe(e) ?? t('remove-error', { defaultValue: 'Could not remove the invitation.' }));
    } finally {
      setBusy(false);
    }
  };

  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'Escape') {
      dismiss();
      return;
    }
    if (results.length === 0) return;
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      setActive((i) => (i + 1) % results.length);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      setActive((i) => (i - 1 + results.length) % results.length);
    } else if (e.key === 'Enter') {
      e.preventDefault();
      const chosen = results[active];
      if (chosen) void pick(chosen);
    }
  };

  const optionId = (i: number) => `${listId}-${i}`;
  const open = results.length > 0;

  return (
    <section
      aria-label={t('invites-heading', { defaultValue: 'Invitations' })}
      className="flex flex-col gap-3 border-t border-site-border pt-3"
    >
      <div className="flex items-baseline justify-between gap-3">
        <h4 className="t-heading">{t('invites-heading', { defaultValue: 'Invitations' })}</h4>
        {entries && (
          <p className="t-meta">
            {t('invites-used', { used: entries.length, max: MAX_EVENT_INVITES, defaultValue: '{{used}} of {{max}}' })}
          </p>
        )}
      </div>
      {query.isError ? (
        <p role="alert" className="t-body text-site-danger">
          {t('invites-load-error', { defaultValue: 'Could not load the invitations.' })}
        </p>
      ) : !entries ? (
        // One invitation row in the row's shape (avatar, name line, Remove).
        <ul aria-busy="true">
          <li aria-hidden className="flex items-center gap-3 border-b border-site-border py-2">
            <Skeleton className="size-6 shrink-0 rounded-full" />
            <div className="min-w-0 flex-1">
              <SkeletonText variant="t-body" widths={['9rem']} />
            </div>
            <div className="flex h-9 shrink-0 items-center pointer-coarse:h-11">
              <Skeleton className="h-3.5 w-14" />
            </div>
          </li>
        </ul>
      ) : (
        <div className={arrival}>
          {entries.length === 0 ? (
            <p className="t-body text-site-text-muted">
              {t('invites-empty', {
                defaultValue:
                  'No one is invited yet. People you invite get a notice and see this event on their calendar.',
              })}
            </p>
          ) : (
            <ul>
              {entries.map((entry) => (
                <li
                  key={entry.id}
                  className="flex flex-wrap items-center gap-x-3 gap-y-1 border-b border-site-border py-2"
                >
                  <UserAvatar src={entry.image} alt="" size={24} />
                  <p dir="auto" className="t-body min-w-0 flex-1 truncate text-site-text">
                    {nameOf(entry)}
                  </p>
                  <Button
                    size="sm"
                    variant="ghost"
                    disabled={busy}
                    aria-label={t('remove-aria', {
                      name: nameOf(entry),
                      defaultValue: 'Remove the invitation to {{name}}',
                    })}
                    onClick={() => void remove(entry)}
                  >
                    {t('remove', { defaultValue: 'Remove' })}
                  </Button>
                </li>
              ))}
            </ul>
          )}
          {entries.length < MAX_EVENT_INVITES ? (
            <div className="flex flex-col gap-1 pt-3">
              <label htmlFor={inputId} className="t-label">
                {t('invite-label', { defaultValue: 'Invite a member' })}
              </label>
              <Input
                id={inputId}
                dir="auto"
                role="combobox"
                aria-expanded={open}
                aria-controls={listId}
                aria-autocomplete="list"
                aria-activedescendant={open ? optionId(active) : undefined}
                autoComplete="off"
                placeholder={t('invite-placeholder', { defaultValue: 'Search by name or handle' })}
                value={text}
                disabled={busy}
                onChange={(e) => {
                  setText(e.target.value);
                  setActive(0);
                }}
                onKeyDown={onKeyDown}
              />
              <ul
                id={listId}
                role="listbox"
                aria-label={t('results', { defaultValue: 'Matching members' })}
                hidden={!open}
              >
                {results.map((u, i) => (
                  <li key={u.id} role="presentation" className="border-b border-site-border">
                    <ListRow
                      role="option"
                      id={optionId(i)}
                      tabIndex={-1}
                      aria-selected={i === active}
                      className={i === active ? 'bg-site-bg-subtle' : undefined}
                      onMouseEnter={() => setActive(i)}
                      onMouseDown={(e) => e.preventDefault()}
                      onClick={() => void pick(u)}
                    >
                      <UserAvatar src={u.image} alt="" size={24} />
                      <span dir="auto" className="t-body min-w-0 flex-1 truncate text-site-text">
                        {u.name ?? u.handle}
                      </span>
                      {u.handle && (
                        <span className="t-meta truncate">
                          <Handle handle={u.handle} />
                        </span>
                      )}
                    </ListRow>
                  </li>
                ))}
              </ul>
              <p className="t-meta">
                {t('invite-hint', {
                  defaultValue:
                    'You can invite members who follow you and whom you follow, and members of this community.',
                })}
              </p>
            </div>
          ) : (
            <p className="t-meta pt-3">
              {t('invites-full', {
                max: MAX_EVENT_INVITES,
                defaultValue: 'That is the most people an event can invite ({{max}}).',
              })}
            </p>
          )}
        </div>
      )}
      <p role="status" aria-live="polite" className="sr-only">
        {announcement}
      </p>
    </section>
  );
}

import { useId, useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Link2, UserMinus } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { FieldError } from '@/components/toolbox/ToolFrame';
import { Button } from '@/components/ui/button';
import { Radio } from '@/components/ui/checkbox';
import { CopyButton } from '@/components/ui/copy-button';
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from '@/components/ui/dialog';
import { Handle } from '@/components/ui/handle';
import { IconButton } from '@/components/ui/icon-button';
import { ListRow } from '@/components/ui/list-row';
import { SearchField } from '@/components/ui/search-field';
import { Select } from '@/components/ui/select';
import { UserAvatar } from '@/components/ui/UserAvatar';
import { useDebouncedCallback } from '@/hooks/useDebouncedCallback';
import { api, apiQuery } from '@/lib/contract/client';
import { searchUsersApi } from '@/lib/discovery/explore.contract';
import { HttpError } from '@/lib/http';
import { bingoPath } from '@/lib/toolbox/bingo';
import {
  BINGO_VISIBILITIES,
  bingoPeopleApi,
  inviteToBingoSetApi,
  leaveBingoSetApi,
  setBingoVisibilityApi,
  type BingoPerson,
  type BingoVisibility,
} from '@/lib/toolbox/bingo-sets.contract';
import type { ResolvedUser } from '@/lib/user-display';
import { setName, visibilityLabels } from './bingo-labels';

const nameOf = (user: ResolvedUser) => user.name || user.handle || user.username || '';

function Person({ user }: { user: ResolvedUser }) {
  return (
    <>
      <UserAvatar src={user.image} alt="" size={32} fallbackName={nameOf(user)} />
      <span className="flex min-w-0 flex-1 flex-col text-start">
        <bdi className="t-body truncate">{nameOf(user)}</bdi>
        {user.handle && (
          <span className="text-sm text-site-text-muted truncate">
            <Handle handle={user.handle} />
          </span>
        )}
      </span>
    </>
  );
}

function RoleSelect({
  editor,
  onChange,
  label,
  disabled,
}: {
  editor: boolean;
  onChange: (editor: boolean) => void;
  label: string;
  disabled?: boolean;
}) {
  const { t } = useTranslation('toolbox');
  return (
    <Select
      aria-label={label}
      controlSize="sm"
      containerClassName="w-32 shrink-0"
      value={editor ? 'edit' : 'view'}
      disabled={disabled}
      onChange={(e) => onChange(e.target.value === 'edit')}
    >
      <option value="edit">{t('bingo-can-edit', { defaultValue: 'Can edit' })}</option>
      <option value="view">{t('bingo-can-view', { defaultValue: 'Can view' })}</option>
    </Select>
  );
}

/** Who can open a set and what they may do: its people, its visibility and its links. An editor reads it; the owner sets it. */
export function BingoShareDialog({
  id,
  title,
  visibility,
  isOwner,
  cards,
  index,
  onChanged,
  onClose,
}: {
  id: string;
  title: string;
  visibility: BingoVisibility;
  /** An editor may look, and copy a link. */
  isOwner: boolean;
  /** How many cards there are to link to, and the one on the page. None from the library. */
  cards: number;
  index: number;
  /** The set's people or visibility changed. */
  onChanged: () => unknown;
  onClose: () => void;
}) {
  const { t } = useTranslation('toolbox');
  const queryClient = useQueryClient();
  const groupId = useId();
  const levels = visibilityLabels(t);
  const people = useQuery({ ...apiQuery(bingoPeopleApi, { params: { id } }), staleTime: 0 });
  const [level, setLevel] = useState(visibility);
  const [term, setTerm] = useState('');
  const [found, setFound] = useState<ResolvedUser[] | null>(null);
  const [editor, setEditor] = useState(true);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const search = useDebouncedCallback(async (q: string) => {
    try {
      setFound((await api(searchUsersApi, { query: { q } })).users);
    } catch {
      setError(t('bingo-people-search-failed', { defaultValue: 'The search did not answer. Try again shortly.' }));
    }
  }, 250);
  const onTerm = (next: string) => {
    setTerm(next);
    setError(null);
    const q = next.trim().replace(/^@/, '');
    if (q) search(q);
    else {
      search.cancel();
      setFound(null);
    }
  };

  /** One change at a time, and what went wrong with it. */
  const run = async (act: () => Promise<unknown>) => {
    setBusy(true);
    setError(null);
    try {
      await act();
      void onChanged();
    } catch (failure) {
      const status = failure instanceof HttpError ? failure.status : 0;
      setError(
        status === 403
          ? t('bingo-invite-refused', { defaultValue: 'This person cannot be invited.' })
          : status === 409
            ? t('bingo-invite-full', { defaultValue: 'This set is shared with as many people as it can be.' })
            : t('bingo-share-failed', { defaultValue: 'That did not go through. Try again shortly.' }),
      );
    } finally {
      setBusy(false);
    }
  };
  const show = (next: BingoPerson[]) =>
    queryClient.setQueryData(apiQuery(bingoPeopleApi, { params: { id } }).queryKey, { people: next });

  const invite = (user: ResolvedUser, asEditor: boolean) =>
    run(async () => {
      show((await api(inviteToBingoSetApi, { params: { id }, body: { userId: user.id, editor: asEditor } })).people);
      // The server opens a private set to the viewer it was just given.
      if (!asEditor && level === 'PRIVATE') setLevel('INVITED');
      onTerm('');
    });
  const remove = (user: ResolvedUser) =>
    run(async () => {
      await api(leaveBingoSetApi, { params: { id }, body: { userId: user.id } });
      show(list.filter((person) => person.user.id !== user.id));
    });
  const choose = (next: BingoVisibility) =>
    run(async () => {
      const before = level;
      setLevel(next);
      try {
        await api(setBingoVisibilityApi, { params: { id }, body: { visibility: next } });
      } catch (failure) {
        setLevel(before);
        throw failure;
      }
    });

  const list = people.data?.people ?? [];
  const invited = new Set(list.map((person) => person.user.id));
  const results = found?.filter((user) => !invited.has(user.id));
  const link = (card?: number) => `${window.location.origin}${bingoPath(id, card)}`;
  const roleLabel = (name: string) => t('bingo-role-of', { defaultValue: 'What {{name}} can do', name });

  return (
    <Dialog open onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="flex max-h-[85dvh] flex-col gap-6 overflow-y-auto sm:max-w-lg">
        <DialogHeader>
          <DialogTitle>
            {t('bingo-share-title', { defaultValue: 'Share "{{name}}"', name: setName(t, title) })}
          </DialogTitle>
          <DialogDescription>
            {isOwner
              ? t('bingo-share-owner', { defaultValue: 'Invited people are told, and can open the set right away.' })
              : t('bingo-share-editor', { defaultValue: 'Only its owner can change who has this set.' })}
          </DialogDescription>
        </DialogHeader>

        <section className="flex flex-col gap-3" aria-label={t('bingo-people', { defaultValue: 'People' })}>
          {isOwner && (
            <>
              <div className="flex flex-wrap items-center gap-2">
                <SearchField
                  value={term}
                  onValueChange={onTerm}
                  aria-label={t('bingo-invite', { defaultValue: 'Invite by name or handle' })}
                  placeholder={t('bingo-invite', { defaultValue: 'Invite by name or handle' })}
                  autoComplete="off"
                  containerClassName="min-w-48 flex-1"
                />
                <RoleSelect
                  editor={editor}
                  onChange={setEditor}
                  label={t('bingo-invite-role', { defaultValue: 'What they can do' })}
                />
              </div>
              {term.trim() && results && (
                <ul className="divide-y divide-site-border" aria-live="polite">
                  {results.map((user) => (
                    <li key={user.id}>
                      <ListRow className="items-center gap-3" disabled={busy} onClick={() => void invite(user, editor)}>
                        <Person user={user} />
                        <span className="text-sm font-medium">{t('bingo-invite-go', { defaultValue: 'Invite' })}</span>
                      </ListRow>
                    </li>
                  ))}
                  {results.length === 0 && (
                    <li className="text-sm text-site-text-muted py-2">
                      {found?.length
                        ? t('bingo-invite-already', { defaultValue: 'They are on this set already.' })
                        : t('bingo-invite-none', { defaultValue: 'No member has that name.' })}
                    </li>
                  )}
                </ul>
              )}
            </>
          )}
          {error && <FieldError>{error}</FieldError>}
          {people.isError && (
            <FieldError>{t('bingo-people-failed', { defaultValue: 'The people could not be loaded.' })}</FieldError>
          )}
          {list.length > 0 && (
            <ul className="divide-y divide-site-border">
              {list.map(({ user, editor: canEdit }) => (
                <li key={user.id} className="flex items-center gap-3 py-2">
                  <Person user={user} />
                  {isOwner ? (
                    <>
                      <RoleSelect
                        editor={canEdit}
                        disabled={busy}
                        onChange={(next) => void invite(user, next)}
                        label={roleLabel(nameOf(user))}
                      />
                      <IconButton
                        icon={UserMinus}
                        label={t('bingo-remove-person', { defaultValue: 'Remove {{name}}', name: nameOf(user) })}
                        disabled={busy}
                        onClick={() => void remove(user)}
                      />
                    </>
                  ) : (
                    <span className="text-sm text-site-text-muted">
                      {canEdit
                        ? t('bingo-can-edit', { defaultValue: 'Can edit' })
                        : t('bingo-can-view', { defaultValue: 'Can view' })}
                    </span>
                  )}
                </li>
              ))}
            </ul>
          )}
        </section>

        <section className="flex flex-col gap-1" role="radiogroup" aria-labelledby={groupId}>
          <h3 id={groupId} className="text-sm font-semibold">
            {t('bingo-who', { defaultValue: 'Who can open it' })}
          </h3>
          {BINGO_VISIBILITIES.map((value) => {
            const { icon: Icon, label, hint } = levels[value];
            return (
              <label key={value} className="flex min-h-11 cursor-pointer items-center gap-3 py-1.5">
                <Radio
                  name={groupId}
                  checked={level === value}
                  disabled={!isOwner || busy}
                  onChange={() => void choose(value)}
                />
                <Icon aria-hidden className="size-4 shrink-0" />
                <span className="flex min-w-0 flex-col">
                  <span className="text-sm font-medium">{label}</span>
                  <span className="text-sm text-site-text-muted">{hint}</span>
                </span>
              </label>
            );
          })}
        </section>

        <div className="flex flex-wrap gap-2 border-t border-site-border pt-5">
          <CopyButton variant="primary" size="default" icon={Link2} value={link()}>
            {t('bingo-copy-link', { defaultValue: 'Copy link' })}
          </CopyButton>
          {cards > 0 && (
            <CopyButton variant="default" size="default" icon={Link2} value={link(index)}>
              {t('bingo-copy-card-link', { defaultValue: 'Copy link to card {{n}}', n: index + 1 })}
            </CopyButton>
          )}
          <Button variant="ghost" className="ms-auto" onClick={onClose}>
            {t('bingo-done', { defaultValue: 'Done' })}
          </Button>
        </div>
      </DialogContent>
    </Dialog>
  );
}

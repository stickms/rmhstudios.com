import { useRefusalText } from '@/components/errors/useRefusalText';
import { useEffect, useState, useCallback, useRef } from 'react';
import { Link, useNavigate } from '@tanstack/react-router';
import { UserPlus, Users, X } from 'lucide-react';
import { Button } from '@/components/ui/button';
import { useArrival } from '@/components/ui/arrive';
import { SkeletonText } from '@/components/ui/skeleton';
import { LoadingStatus } from '@/components/ui/skeletons/LoadingStatus';
import { useSession } from '@/components/Providers';
import { EmptyState } from '@/components/ui/empty-state';
import { Input } from '@/components/ui/input';
import { HandleInput } from './HandleInput';
import { ColumnHeader } from './ColumnHeader';
import { useTranslation } from 'react-i18next';
import { useRefusedToast } from './group-chat/useRefusedToast';
import { SearchField } from '@/components/ui/search-field';
import { ChatFolderBar } from '@/components/chat-plus/ChatFolderBar';
import { api } from '@/lib/contract/client';
import {
  createGroupChatApi,
  listGroupChatsApi,
  type GroupRow,
} from '@/lib/group-chat/group-chat.contract';

/** Name and last-message widths for the placeholder rows: ragged, like real group names over their previews. */
const GROUP_ROW_SKELETON_WIDTHS: [string, string][] = [
  ['45%', '75%'],
  ['30%', '60%'],
  ['50%', '80%'],
  ['35%', '55%'],
  ['40%', '70%'],
  ['28%', '65%'],
];

export function GroupChatsColumn({
  embedded = false,
  initialData,
}: {
  embedded?: boolean;
  /** Group list prefetched by the route loader; `null`when signed out. */
  initialData?: { groups: GroupRow[]; signedIn: boolean } | null;
} = {}) {
  const { t } = useTranslation('feed');
  const refusalText = useRefusalText();
  const refusedToast = useRefusedToast();
  const navigate = useNavigate();
  const { data: session, isPending: sessionPending } = useSession();
  const seeded = useRef(initialData !== undefined && initialData !== null);
  const [groups, setGroups] = useState<GroupRow[]>(initialData?.groups ?? []);
  const [signedIn, setSignedIn] = useState(initialData?.signedIn ?? false);
  const [loading, setLoading] = useState(!initialData);
  const [showForm, setShowForm] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [name, setName] = useState('');
  const [members, setMembers] = useState('');
  const [query, setQuery] = useState('');
  // M1: 'all' | 'unread' | a folder id — filtered server-side.
  const [folder, setFolder] = useState('all');
  const folderRef = useRef(folder);
  folderRef.current = folder;
  // Steel M9: a list fetched here replaces its skeleton rows; the loader's is there on first paint.
  const arrival = useArrival(!loading);

  const load = useCallback(async () => {
    const query =
      folderRef.current === 'all'
        ? {}
        : folderRef.current === 'unread'
          ? { filter: 'unread' as const }
          : { folder: folderRef.current };
    try {
      const data = await api(listGroupChatsApi, { query });
      setGroups(data.groups ?? []);
      setSignedIn(!!data.signedIn);
    } catch {
      // keep the list we already have
    }
  }, []);

  useEffect(() => {
    if (seeded.current) return;
    let active = true;
    (async () => {
      try {
        await load();
      } finally {
        if (active) setLoading(false);
      }
    })();
    return () => {
      active = false;
    };
  }, [load]);

  // Switching folder tabs refetches that folder's list.
  const firstFolderRun = useRef(true);
  useEffect(() => {
    if (firstFolderRun.current) {
      firstFolderRun.current = false;
      return;
    }
    void load();
  }, [folder, load]);

  async function create() {
    setBusy(true);
    setError(null);
    try {
      const memberList = members
        .split(/[\s,]+/)
        .map((m) => m.trim().replace(/^@/, ''))
        .filter(Boolean);
      const data = await api(createGroupChatApi, {
        body: { name: name.trim(), members: memberList },
      });
      refusedToast(data.refused);
      navigate({ to: `/groups/${data.id}` as string });
    } catch (e) {
      setError(refusalText.maybe(e) ?? t('could-not-create', { defaultValue: 'Could not create' }));
    } finally {
      setBusy(false);
    }
  }

  // The signed-out branch returns before the main header, so it needs its own — otherwise a signed-out visitor on
  // /groups has no mobile drawer button at all. Skipped when embedded: the host page (InboxColumn) already renders a
  // header carrying that button.
  const gateHeader = embedded ? null : (
    <ColumnHeader icon={Users} title={t('group-chats', { defaultValue: 'Group chats' })} />
  );

  // A visitor the session already knows is signed out gets the sign-in prompt at once; the list request would only
  // say the same thing after a round trip behind a placeholder.
  const knownSignedOut = loading && !sessionPending && !session;

  if (knownSignedOut || (!loading && !signedIn)) {
    return (
      <>
        {gateHeader}
        <EmptyState
          className={arrival}
          title={t('sign-in-to-use-group-chats', { defaultValue: 'Sign in to use group chats' })}
          action={
            <Button asChild variant="default">
              <Link to="/login" search={{ callbackURL: '/groups' }}>
                {t('sign-in', { defaultValue: 'Sign in' })}
              </Link>
            </Button>
          }
        />
      </>
    );
  }

  const q = query.trim().toLowerCase();
  const visibleGroups = q ? groups.filter((g) => g.name.toLowerCase().includes(q)) : groups;

  return (
    <div>
      {!embedded && (
        <h1 className="t-title pb-3">{t('group-chats', { defaultValue: 'Group chats' })}</h1>
      )}
      {/* Search and the labelled New action share one row at every width (page-consistency, "The New action"). */}
      <div className="flex items-center gap-2 pb-3">
        <SearchField
          containerClassName="min-w-0 flex-1"
          value={query}
          onValueChange={setQuery}
          placeholder={t('search-groups-placeholder', { defaultValue: 'Search groups…' })}
          aria-label={t('search-groups', { defaultValue: 'Search groups' })}
        />
        <Button variant="default" size="sm" className="shrink-0" aria-expanded={showForm} onClick={() => setShowForm((v) => !v)}>
          <UserPlus aria-hidden /> {t('new-group', { defaultValue: 'New group' })}
        </Button>
      </div>
      <ChatFolderBar value={folder} onChange={setFolder} />

      {showForm && (
        <div className="border-b border-site-border pb-4">
          <div className="flex items-center justify-between">
            <h2 className="t-heading">{t('new-group', { defaultValue: 'New group' })}</h2>
            <Button
              variant="ghost"
              size="icon"
              onClick={() => setShowForm(false)}
              aria-label={t('close', { defaultValue: 'Close' })}
            >
              <X className="h-4 w-4" />
            </Button>
          </div>
          <div className="mt-3 space-y-2">
            <Input aria-label={t('field-group-name', { defaultValue: 'Group name' })}
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder={t('group-name-placeholder', { defaultValue: 'Group name' })}
              maxLength={60}
            />
            <HandleInput aria-label={t('field-group-members', { defaultValue: 'Members, by handle' })}
              value={members}
              onChange={setMembers}
              multiple
              placeholder={t('members-placeholder', {
                defaultValue: 'Members by @handle, comma-separated',
              })}
              className="surface-field border w-full rounded-site-sm px-3 py-2 text-sm text-site-text outline-none focus:border-site-accent"
            />
            {error && <p className="text-xs text-site-danger">{error}</p>}
            <div className="flex justify-end">
              <Button
                variant="default"
                loading={busy}
                disabled={name.trim().length < 1 || !members.trim()}
                onClick={create}
              >
                {t('create-group', { defaultValue: 'Create group' })}
              </Button>
            </div>
          </div>
        </div>
      )}

      {/* The search field, New group and the folder tabs above are real from the first frame (the inbox's Groups tab has
          no loader data, so this wait is on every visit there); only the rows wait, drawn in the rows' own classes. */}
      {loading ? (
        <div aria-busy="true">
          <LoadingStatus label={t('loading-groups', { defaultValue: 'Loading group chats…' })} />
          {GROUP_ROW_SKELETON_WIDTHS.map((w, i) => (
            <div key={i} className="rule-row py-3.5" aria-hidden>
              <SkeletonText variant="t-body" widths={[w[0]]} />
              <SkeletonText variant="t-body" widths={[w[1]]} />
            </div>
          ))}
        </div>
      ) : groups.length === 0 ? (
        <EmptyState
          className={arrival}
          description={t('no-group-chats-yet', { defaultValue: 'No group chats yet.' })}
        />
      ) : visibleGroups.length === 0 ? (
        <EmptyState
          className={arrival}
          description={t('no-groups-match', { defaultValue: 'No groups match your search.' })}
        />
      ) : (
        <div className={arrival}>
          {visibleGroups.map((g) => (
            <div key={g.id} className="rule-row row-hover py-3.5">
              <Link
                to={`/groups/${g.id}` as string}
                className="block after:absolute after:inset-x-0 after:-inset-y-px after:content-['']"
              >
                <p
                  className={`t-body truncate text-site-text ${g.unread ? 'font-semibold' : 'font-medium'}`}
                >
                  {g.name}
                </p>
                <p
                  className={`t-body truncate ${g.unread ? 'font-semibold text-site-text' : 'text-site-text-muted'}`}
                >
                  {g.lastMessage ??
                    t('member-count', { count: g.memberCount, defaultValue_one: '{{count}} member', defaultValue: '{{count}} members' })}
                </p>
              </Link>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

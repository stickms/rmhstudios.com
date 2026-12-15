/**
 * Admin controls for the RMH Stack: add a member by Steam profile, and on each card rename, sync now or remove.
 * The endpoints refuse anyone who is not an admin; these controls only render for one.
 */
import { useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { api } from '@/lib/contract/client';
import { toast } from '@/lib/shared/app-toast';
import { useRefusalText } from '@/components/errors/useRefusalText';
import {
  deadlockAddMemberApi,
  deadlockRemoveMemberApi,
  deadlockSyncMemberApi,
  deadlockUpdateMemberApi,
} from '@features/deadlock/engine/deadlock.contract';
import type { StackMemberCard } from '@features/deadlock/engine/types';
import { useDlFormat } from './format';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { usePrompt } from '@/components/ui/prompt-dialog';

function useRefresh() {
  const qc = useQueryClient();
  return () => qc.invalidateQueries({ queryKey: ['deadlock'] });
}

export function AddMemberPanel() {
  const { t } = useTranslation('deadlock');
  const refusal = useRefusalText();
  const refresh = useRefresh();
  const [account, setAccount] = useState('');
  const [name, setName] = useState('');
  const [busy, setBusy] = useState(false);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    if (!account.trim()) return;
    setBusy(true);
    try {
      const res = await api(deadlockAddMemberApi, {
        body: { account: account.trim(), ...(name.trim() ? { displayName: name.trim() } : {}) },
        timeoutMs: 120_000,
      });
      toast.success(t('admin-added', { defaultValue: 'Added to the stack with {{n}} games.', n: res.added }));
      setAccount('');
      setName('');
      await refresh();
    } catch (err) {
      toast.error(refusal(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="dl-section dl-panel dl-admin" aria-labelledby="dl-admin">
      <h2 className="dl-h2" id="dl-admin">
        {t('admin-title', { defaultValue: 'Muster a new warrior' })}
        <small>{t('admin-only', { defaultValue: 'Admins only' })}</small>
      </h2>
      <form className="dl-form-row" onSubmit={submit}>
        <div className="dl-field" style={{ flexGrow: 2 }}>
          <label className="dl-label" htmlFor="dl-add-account">
            {t('admin-account', { defaultValue: 'Steam profile or ID' })}
          </label>
          <input
            id="dl-add-account"
            className="dl-input"
            value={account}
            onChange={(e) => setAccount(e.target.value)}
            placeholder={t('admin-account-ph', { defaultValue: 'steamcommunity.com/profiles/… or 76561198…' })}
            autoComplete="off"
            spellCheck={false}
            required
          />
        </div>
        <div className="dl-field">
          <label className="dl-label" htmlFor="dl-add-name">
            {t('admin-name', { defaultValue: 'Display name (optional)' })}
          </label>
          <input
            id="dl-add-name"
            className="dl-input"
            value={name}
            maxLength={48}
            onChange={(e) => setName(e.target.value)}
            autoComplete="off"
          />
        </div>
        <button type="submit" className="dl-btn dl-btn--brass" disabled={busy}>
          {busy
            ? t('admin-adding', { defaultValue: 'Reading history' })
            : t('admin-add', { defaultValue: 'Add to stack' })}
        </button>
      </form>
      <p className="dl-muted" style={{ fontSize: 13, marginBottom: 0 }}>
        {t('admin-help', {
          defaultValue:
            'Their full match history is read now and every 15 minutes after. Taking someone off keeps their stored games, so adding them back picks up where it left off.',
        })}
      </p>
    </section>
  );
}

export function MemberAdmin({ member }: { member: StackMemberCard }) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const refusal = useRefusalText();
  const refresh = useRefresh();
  const confirm = useConfirm();
  const prompt = usePrompt();
  const [busy, setBusy] = useState<null | 'sync' | 'rename' | 'remove'>(null);
  const id = member.identity;
  const params = { accountId: String(id.accountId) };

  async function run(kind: 'sync' | 'rename' | 'remove') {
    if (
      kind === 'remove' &&
      !(await confirm({
        title: t('admin-remove-confirm', { defaultValue: 'Take {{name}} off the stack?', name: id.name }),
        description: t('admin-remove-detail', {
          defaultValue: 'Their stored games are kept, so adding them back picks up where it left off.',
        }),
        confirmLabel: t('admin-remove-go', { defaultValue: 'Take off' }),
        danger: true,
      }))
    )
      return;
    let displayName: string | null = null;
    if (kind === 'rename') {
      const next = await prompt({
        title: t('admin-rename-title', { defaultValue: 'Rename {{name}}', name: id.name }),
        label: t('admin-rename-prompt', { defaultValue: 'Display name (empty uses the Steam name)' }),
        initialValue: id.name,
        confirmLabel: t('admin-rename-go', { defaultValue: 'Save' }),
      });
      if (next === null) return;
      displayName = next.trim() || null;
    }
    setBusy(kind);
    try {
      if (kind === 'sync') {
        const res = await api(deadlockSyncMemberApi, { params, timeoutMs: 120_000 });
        toast.success(t('admin-synced', { defaultValue: '{{n}} new games.', n: res.added }));
      } else if (kind === 'rename') {
        await api(deadlockUpdateMemberApi, { params, body: { displayName } });
      } else {
        await api(deadlockRemoveMemberApi, { params });
        toast.success(t('admin-removed', { defaultValue: 'Taken off the stack.' }));
      }
      await refresh();
    } catch (err) {
      toast.error(refusal(err));
    } finally {
      setBusy(null);
    }
  }

  return (
    <div className="dl-row-admin">
      <button
        type="button"
        className="dl-btn dl-btn--quiet dl-btn--sm"
        disabled={busy !== null}
        onClick={() => run('sync')}
      >
        {busy === 'sync' ? t('admin-syncing', { defaultValue: 'Syncing' }) : t('admin-sync', { defaultValue: 'Sync' })}
      </button>
      <button
        type="button"
        className="dl-btn dl-btn--quiet dl-btn--sm"
        disabled={busy !== null}
        onClick={() => run('rename')}
      >
        {t('admin-rename', { defaultValue: 'Rename' })}
      </button>
      <button
        type="button"
        className="dl-btn dl-btn--quiet dl-btn--sm dl-btn--danger"
        disabled={busy !== null}
        onClick={() => run('remove')}
      >
        {t('admin-remove', { defaultValue: 'Remove' })}
      </button>
      <span className="dl-muted" style={{ fontSize: 12, alignSelf: 'center' }}>
        {id.lastSyncError
          ? t('admin-sync-error', { defaultValue: 'Last sync failed' })
          : id.lastSyncedAt
            ? t('admin-sync-at', { defaultValue: 'Synced {{when}}', when: f.relative(id.lastSyncedAt) })
            : t('admin-sync-never', { defaultValue: 'Not synced yet' })}
      </span>
    </div>
  );
}

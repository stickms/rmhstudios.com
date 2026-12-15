/**
 * Admin controls on the stack page (`/deadlock/stack`): add a member by any Steam id or link, edit each member's
 * profile (display name, callsign, bio), move them up or down, sync them now or take them off, and set how much each
 * kind of game counts toward impact. The endpoints refuse anyone who is not an admin; these controls only render for
 * one.
 */
import { useId, useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { api } from '@/lib/contract/client';
import { toast } from '@/lib/shared/app-toast';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useConfirm } from '@/components/ui/confirm-dialog';
import {
  deadlockAddMemberApi,
  deadlockRemoveMemberApi,
  deadlockSettingsApi,
  deadlockSyncMemberApi,
  deadlockUpdateMemberApi,
  type MemberProfilePatch,
} from '@features/deadlock/engine/deadlock.contract';
import {
  DEFAULT_MODE_WEIGHTS,
  IMPACT_MODES,
  MAX_MODE_WEIGHT,
  type ImpactMode,
  type ModeWeights,
} from '@features/deadlock/engine/impact';
import type { StackMemberCard } from '@features/deadlock/engine/types';
import { useDlFormat } from './format';

/** The longest each profile field may be; the endpoint holds the same limits. */
export const PROFILE_LIMITS = { displayName: 48, nickname: 32, bio: 240 } as const;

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
            aria-describedby="dl-add-help"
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
            maxLength={PROFILE_LIMITS.displayName}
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
      <p className="dl-muted dl-admin__help" id="dl-add-help">
        {t('admin-help-ids', {
          defaultValue:
            'Any Steam link or ID works: a profile link, a custom URL or just its name, a SteamID64, [U:1:…], STEAM_1:…, a friend code or an s.team invite link.',
        })}{' '}
        {t('admin-help', {
          defaultValue:
            'Their full match history is read now and every 15 minutes after. Taking someone off keeps their stored games, so adding them back picks up where it left off.',
        })}
      </p>
    </section>
  );
}

/** One member's profile as an editable form, with their order, sync and remove controls. */
export function MemberEditor({
  member,
  position,
  count,
  onMove,
  moving,
}: {
  member: StackMemberCard;
  position: number;
  count: number;
  onMove: (accountId: number, by: -1 | 1) => void;
  moving: boolean;
}) {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const refusal = useRefusalText();
  const refresh = useRefresh();
  const confirm = useConfirm();
  const uid = useId();
  const id = member.identity;
  const saved = {
    displayName: id.displayName ?? '',
    nickname: id.nickname ?? '',
    bio: id.bio ?? '',
  };
  const [form, setForm] = useState(saved);
  const [busy, setBusy] = useState<null | 'save' | 'sync' | 'remove'>(null);
  const params = { accountId: String(id.accountId) };
  const changed = (Object.keys(saved) as (keyof typeof saved)[]).filter((k) => form[k].trim() !== saved[k]);

  async function save(e: React.FormEvent) {
    e.preventDefault();
    if (!changed.length) return;
    const body: MemberProfilePatch = {};
    for (const k of changed) body[k] = form[k].trim() || null;
    setBusy('save');
    try {
      await api(deadlockUpdateMemberApi, { params, body });
      toast.success(t('admin-saved', { defaultValue: 'Profile saved.' }));
      await refresh();
    } catch (err) {
      toast.error(refusal(err));
    } finally {
      setBusy(null);
    }
  }

  async function sync() {
    setBusy('sync');
    try {
      const res = await api(deadlockSyncMemberApi, { params, timeoutMs: 120_000 });
      toast.success(t('admin-synced', { defaultValue: '{{n}} new games.', n: res.added }));
      await refresh();
    } catch (err) {
      toast.error(refusal(err));
    } finally {
      setBusy(null);
    }
  }

  async function remove() {
    const ok = await confirm({
      title: t('admin-remove-confirm', { defaultValue: 'Take {{name}} off the stack?', name: id.name }),
      description: t('admin-remove-detail', {
        defaultValue: 'Their stored games are kept, so adding them back picks up where it left off.',
      }),
      confirmLabel: t('admin-remove-go', { defaultValue: 'Take off' }),
      danger: true,
    });
    if (!ok) return;
    setBusy('remove');
    try {
      await api(deadlockRemoveMemberApi, { params });
      toast.success(t('admin-removed', { defaultValue: 'Taken off the stack.' }));
      await refresh();
    } catch (err) {
      toast.error(refusal(err));
      setBusy(null);
    }
  }

  const field = (k: keyof typeof saved) => ({
    className: 'dl-input',
    value: form[k],
    maxLength: PROFILE_LIMITS[k],
    onChange: (e: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) =>
      setForm((v) => ({ ...v, [k]: e.target.value })),
    autoComplete: 'off',
  });

  return (
    <form
      className="dl-editor"
      onSubmit={save}
      aria-label={t('admin-edit-label', { defaultValue: 'Edit {{name}}', name: id.name })}
    >
      <div className="dl-editor__fields">
        <div className="dl-field">
          <label className="dl-label" htmlFor={`${uid}-displayName`}>
            {t('admin-field-name', { defaultValue: 'Display name' })}
          </label>
          <input {...field('displayName')} id={`${uid}-displayName`} aria-describedby={`${uid}-displayName-help`} />
          <span className="dl-muted dl-editor__count" id={`${uid}-displayName-help`}>
            {id.personaName
              ? t('admin-field-name-help', {
                  defaultValue: 'Empty shows their Steam name, {{name}}.',
                  name: id.personaName,
                })
              : t('admin-field-name-help-none', { defaultValue: 'Empty shows their Steam name.' })}
          </span>
        </div>
        <div className="dl-field">
          <label className="dl-label" htmlFor={`${uid}-nickname`}>
            {t('admin-field-callsign', { defaultValue: 'Callsign' })}
          </label>
          <input {...field('nickname')} id={`${uid}-nickname`} aria-describedby={`${uid}-nickname-help`} />
          <span className="dl-muted dl-editor__count" id={`${uid}-nickname-help`}>
            {t('admin-field-callsign-help', { defaultValue: 'Shown under the name, like “The Hammer”.' })}
          </span>
        </div>
        <div className="dl-field dl-editor__bio">
          <label className="dl-label" htmlFor={`${uid}-bio`}>
            {t('admin-field-bio', { defaultValue: 'Bio' })}
          </label>
          <textarea {...field('bio')} id={`${uid}-bio`} className="dl-input dl-textarea" rows={2} />
          <span className="dl-muted dl-editor__count" aria-live="polite">
            {t('admin-field-left', {
              defaultValue: '{{n}} characters left',
              n: PROFILE_LIMITS.bio - form.bio.length,
            })}
          </span>
        </div>
      </div>
      <div className="dl-row-admin">
        <button type="submit" className="dl-btn dl-btn--brass dl-btn--sm" disabled={busy !== null || !changed.length}>
          {busy === 'save' ? t('admin-saving', { defaultValue: 'Saving' }) : t('admin-save', { defaultValue: 'Save' })}
        </button>
        {changed.length > 0 && busy === null && (
          <button type="button" className="dl-btn dl-btn--quiet dl-btn--sm" onClick={() => setForm(saved)}>
            {t('admin-undo', { defaultValue: 'Undo changes' })}
          </button>
        )}
        <button
          type="button"
          className="dl-btn dl-btn--quiet dl-btn--sm"
          disabled={moving || position === 0}
          onClick={() => onMove(id.accountId, -1)}
        >
          <span aria-hidden="true">↑ </span>
          {t('admin-move-up', { defaultValue: 'Move up' })}
        </button>
        <button
          type="button"
          className="dl-btn dl-btn--quiet dl-btn--sm"
          disabled={moving || position === count - 1}
          onClick={() => onMove(id.accountId, 1)}
        >
          <span aria-hidden="true">↓ </span>
          {t('admin-move-down', { defaultValue: 'Move down' })}
        </button>
        <button type="button" className="dl-btn dl-btn--quiet dl-btn--sm" disabled={busy !== null} onClick={sync}>
          {busy === 'sync'
            ? t('admin-syncing', { defaultValue: 'Syncing' })
            : t('admin-sync', { defaultValue: 'Sync' })}
        </button>
        <button
          type="button"
          className="dl-btn dl-btn--quiet dl-btn--sm dl-btn--danger"
          disabled={busy !== null}
          onClick={remove}
        >
          {t('admin-remove', { defaultValue: 'Remove' })}
        </button>
        <span className="dl-muted dl-editor__sync">
          {id.lastSyncError
            ? t('admin-sync-error', { defaultValue: 'Last sync failed' })
            : id.lastSyncedAt
              ? t('admin-sync-at', { defaultValue: 'Synced {{when}}', when: f.relative(id.lastSyncedAt) })
              : t('admin-sync-never', { defaultValue: 'Not synced yet' })}
        </span>
      </div>
    </form>
  );
}

/** How much ranked, unranked and Street Brawl games count toward impact. */
export function WeightsPanel({ weights }: { weights: ModeWeights }) {
  const { t } = useTranslation('deadlock');
  const refusal = useRefusalText();
  const refresh = useRefresh();
  const uid = useId();
  const [form, setForm] = useState<Record<ImpactMode, string>>({
    ranked: String(weights.ranked),
    unranked: String(weights.unranked),
    brawl: String(weights.brawl),
  });
  const [busy, setBusy] = useState(false);
  const labels: Record<ImpactMode, { name: string; help: string }> = {
    ranked: {
      name: t('weight-ranked', { defaultValue: 'Ranked' }),
      help: t('weight-ranked-help', { defaultValue: 'Ranked and placement games.' }),
    },
    unranked: {
      name: t('weight-unranked', { defaultValue: 'Unranked' }),
      help: t('weight-unranked-help', { defaultValue: 'Matchmade 6v6 games that do not move rank.' }),
    },
    brawl: {
      name: t('weight-brawl', { defaultValue: 'Street Brawl' }),
      help: t('weight-brawl-help', {
        defaultValue: 'The short 4v4 mode. Its figures run high, so it is judged apart.',
      }),
    },
  };
  const parsed = Object.fromEntries(IMPACT_MODES.map((m) => [m, Number(form[m])])) as ModeWeights;
  const valid = IMPACT_MODES.every((m) => form[m].trim() !== '' && parsed[m] >= 0 && parsed[m] <= MAX_MODE_WEIGHT);
  const dirty = IMPACT_MODES.some((m) => parsed[m] !== weights[m]);

  async function save(e: React.FormEvent) {
    e.preventDefault();
    if (!valid) return;
    setBusy(true);
    try {
      await api(deadlockSettingsApi, { body: { weights: parsed } });
      toast.success(t('weights-saved', { defaultValue: 'Impact weights saved.' }));
      await refresh();
    } catch (err) {
      toast.error(refusal(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <section className="dl-section dl-panel dl-admin" aria-labelledby={`${uid}-title`}>
      <h2 className="dl-h2" id={`${uid}-title`}>
        {t('weights-title', { defaultValue: 'How games count toward impact' })}
        <small>{t('admin-only', { defaultValue: 'Admins only' })}</small>
      </h2>
      <p className="dl-muted dl-admin__help dl-admin__help--lead">
        {t('weights-help', {
          defaultValue:
            'Each kind of game is scored on its own, against the others who played it, then the scores are blended by games played times these weights. 1 counts in full, 0.5 half, 0 leaves the kind out; up to {{max}}.',
          max: MAX_MODE_WEIGHT,
        })}
      </p>
      <form className="dl-weights" onSubmit={save}>
        <div className="dl-editor__fields">
          {IMPACT_MODES.map((m) => (
            <div className="dl-field" key={m}>
              <label className="dl-label" htmlFor={`${uid}-${m}`}>
                {labels[m].name}
              </label>
              <input
                id={`${uid}-${m}`}
                name={`weight-${m}`}
                className="dl-input"
                type="number"
                inputMode="decimal"
                min={0}
                max={MAX_MODE_WEIGHT}
                step={0.05}
                value={form[m]}
                onChange={(e) => setForm((v) => ({ ...v, [m]: e.target.value }))}
                aria-describedby={`${uid}-${m}-help`}
                required
              />
              <span className="dl-muted dl-editor__count" id={`${uid}-${m}-help`}>
                {labels[m].help}
              </span>
            </div>
          ))}
        </div>
        <div className="dl-row-admin">
          <button type="submit" className="dl-btn dl-btn--brass" disabled={busy || !valid || !dirty}>
            {busy ? t('admin-saving', { defaultValue: 'Saving' }) : t('weights-save', { defaultValue: 'Save weights' })}
          </button>
          <button
            type="button"
            className="dl-btn dl-btn--quiet"
            disabled={busy}
            onClick={() =>
              setForm({
                ranked: String(DEFAULT_MODE_WEIGHTS.ranked),
                unranked: String(DEFAULT_MODE_WEIGHTS.unranked),
                brawl: String(DEFAULT_MODE_WEIGHTS.brawl),
              })
            }
          >
            {t('weights-defaults', { defaultValue: 'Use the defaults' })}
          </button>
        </div>
      </form>
    </section>
  );
}

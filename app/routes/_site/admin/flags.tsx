import { api } from '@/lib/contract/client';
import { deleteAdminFlagApi, upsertAdminFlagApi } from '@/lib/admin/admin-ops.contract';
import { createFileRoute } from '@tanstack/react-router';
import { useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { prefetchRouteQuery } from '@/lib/route/route-query';
import { adminFlagsQuery } from '@/lib/admin/admin-ops.queries';
import { Trash2 } from 'lucide-react';
import { toast } from '@/lib/toast';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { AdminBody } from '@/components/admin/AdminBody';
import { FlagTargeting } from '@/components/admin/FlagTargeting';
import { Button } from '@/components/ui/button';
import { IconButton } from '@/components/ui/icon-button';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { EmptyState } from '@/components/ui/empty-state';
import { Input } from '@/components/ui/input';
import { AdminRowsSkeleton } from '@/components/admin/AdminRowsSkeleton';
import { Switch } from '@/components/ui/switch';
import { clampRollout, isValidFlagKey } from '@/lib/flags/key';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';

export const Route = createFileRoute('/_site/admin/flags')({
  head: () => ({ meta: [{ title: 'Feature Flags | RMH Studios' }] }),
  loader: ({ context }) => prefetchRouteQuery(context.queryClient, adminFlagsQuery()),
  component: FlagsPage,
});

interface Flag {
  key: string;
  enabled: boolean;
  rolloutPercent: number;
  description: string;
}

async function saveFlag(flag: Flag): Promise<Flag | null> {
  try {
    const data = await api(upsertAdminFlagApi, {
      body: {
        key: flag.key,
        enabled: flag.enabled,
        rolloutPercent: flag.rolloutPercent,
        description: flag.description,
      },
    });
    return data.flag;
  } catch {
    return null;
  }
}

function FlagsPage() {
  const { t } = useTranslation('admin');
  const confirm = useConfirm();
  const queryClient = useQueryClient();
  const query = adminFlagsQuery();
  const { data, isError } = useQuery(query);
  // A failed read shows an empty list rather than the spinner.
  const flags: Flag[] | null = data?.flags ?? (isError ? [] : null);
  const arrival = useArrival(flags !== null);
  const setFlags = (update: (cur: Flag[] | null) => Flag[]) =>
    queryClient.setQueryData(query.queryKey, (old) => ({
      ...old,
      flags: update(old?.flags ?? null),
    }));
  const [newKey, setNewKey] = useState('');
  const [newDescription, setNewDescription] = useState('');
  const [busy, setBusy] = useState(false);

  const load = () => queryClient.invalidateQueries({ queryKey: query.queryKey });

  const failed = () =>
    toast.error(t('flags-save-failed', { defaultValue: 'Could not save the flag.' }));

  async function update(next: Flag) {
    setBusy(true);
    try {
      const saved = await saveFlag(next);
      if (!saved) return failed();
      setFlags((cur) => (cur ?? []).map((f) => (f.key === saved.key ? saved : f)));
    } finally {
      setBusy(false);
    }
  }

  async function create() {
    setBusy(true);
    try {
      const saved = await saveFlag({
        key: newKey,
        enabled: false,
        rolloutPercent: 100,
        description: newDescription.trim(),
      });
      if (!saved) return failed();
      setNewKey('');
      setNewDescription('');
      await load();
    } finally {
      setBusy(false);
    }
  }

  async function remove(flag: Flag) {
    const ok = await confirm({
      title: t('flags-delete-title', { defaultValue: 'Delete this flag?' }),
      description: t('flags-delete-description', {
        defaultValue: 'Anything that checks it will treat it as off.',
      }),
      confirmLabel: t('flags-delete', { defaultValue: 'Delete' }),
      danger: true,
    });
    if (!ok) return;
    setBusy(true);
    try {
      try {
        await api(deleteAdminFlagApi, { body: { key: flag.key } });
      } catch {
        return failed();
      }
      setFlags((cur) => (cur ?? []).filter((f) => f.key !== flag.key));
    } finally {
      setBusy(false);
    }
  }

  const keyTaken = (flags ?? []).some((f) => f.key === newKey);
  const keyValid = isValidFlagKey(newKey);

  return (
    <PageLayout title={t('flags-title', { defaultValue: 'Feature flags' })} wide backTo="/admin">
      <AdminBody width="narrow">
        <div className="grid gap-2 sm:grid-cols-[1fr_1fr_auto]">
          <div>
            <Input
              value={newKey}
              onChange={(e) => setNewKey(e.target.value.trim().toLowerCase())}
              placeholder={t('flags-key-placeholder', { defaultValue: 'flag.key' })}
              aria-label={t('flags-key-placeholder', { defaultValue: 'flag.key' })}
              aria-invalid={newKey !== '' && !keyValid}
            />
            {newKey !== '' && !keyValid ? (
              <p className="t-body mt-1 text-site-danger">
                {t('flags-key-invalid', {
                  defaultValue:
                    'Lowercase letters, digits, dots, dashes or underscores, starting with a letter.',
                })}
              </p>
            ) : null}
          </div>
          <Input
            value={newDescription}
            onChange={(e) => setNewDescription(e.target.value)}
            maxLength={280}
            placeholder={t('flags-description-placeholder', { defaultValue: 'What does it gate?' })}
            aria-label={t('flags-description-placeholder', { defaultValue: 'What does it gate?' })}
          />
          <Button variant="default" onClick={create} disabled={busy || !keyValid || keyTaken}>
            {t('flags-create', { defaultValue: 'Create flag' })}
          </Button>
        </div>

        {flags === null ? (
          <AdminRowsSkeleton
            label={t('flags-loading', { defaultValue: 'Loading flags' })}
            rows={6}
            lines={['t-body', 't-body']}
            widths={['30%', '60%']}
            lineClassName="mt-1"
            trailing
            listClassName="divide-y divide-site-border border-t border-site-border"
            rowClassName="py-3"
          />
        ) : flags.length === 0 ? (
          <EmptyState
            className={arrival}
            description={t('flags-empty', { defaultValue: 'No flags yet.' })}
          />
        ) : (
          <ul className={cn('divide-y divide-site-border border-t border-site-border', arrival)}>
            {flags.map((f) => (
              <FlagRow
                key={f.key}
                flag={f}
                busy={busy}
                onChange={update}
                onDelete={() => remove(f)}
              />
            ))}
          </ul>
        )}
      </AdminBody>
    </PageLayout>
  );
}

function FlagRow({
  flag,
  busy,
  onChange,
  onDelete,
}: {
  flag: Flag;
  busy: boolean;
  onChange: (next: Flag) => void;
  onDelete: () => void;
}) {
  const { t } = useTranslation('admin');
  const [rollout, setRollout] = useState(String(flag.rolloutPercent));

  // Commit the rollout box on blur / Enter, and only when it actually changed.
  function commitRollout() {
    const next = clampRollout(rollout);
    setRollout(String(next));
    if (next !== flag.rolloutPercent) onChange({ ...flag, rolloutPercent: next });
  }

  return (
    <li className="flex flex-wrap items-center gap-x-3 gap-y-2 py-3">
      <div className="min-w-0 basis-full sm:flex-1 sm:basis-0">
        <code className="t-body block break-all font-mono font-medium text-site-text">
          {flag.key}
        </code>
        {flag.description ? (
          <p className="t-body mt-1 text-site-text-muted">{flag.description}</p>
        ) : null}
      </div>
      <label className="t-body me-auto flex items-center gap-2 text-site-text-muted sm:me-0">
        {t('flags-rollout', { defaultValue: 'Rollout %' })}
        <Input
          type="number"
          min={0}
          max={100}
          value={rollout}
          onChange={(e) => setRollout(e.target.value)}
          onBlur={commitRollout}
          onKeyDown={(e) => {
            if (e.key === 'Enter') e.currentTarget.blur();
          }}
          disabled={busy}
          className="w-20"
        />
      </label>
      <Switch
        checked={flag.enabled}
        disabled={busy}
        onCheckedChange={(enabled) => onChange({ ...flag, enabled })}
        aria-label={t('flags-enabled', { defaultValue: 'Enabled' })}
      />
      <IconButton
        icon={Trash2}
        onClick={onDelete}
        disabled={busy}
        label={t('flags-delete', { defaultValue: 'Delete' })}
      />
      <FlagTargeting flagKey={flag.key} />
    </li>
  );
}

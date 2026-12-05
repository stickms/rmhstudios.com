import { useRefusalText } from '@/components/errors/useRefusalText';
import { useState } from 'react';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { toast } from '@/lib/toast';
import {
  KeyRound,
  Plus,
  Trash2,
  ShieldCheck,
  RefreshCw,
  X,
  BookOpen,
  Activity,
  Settings2,
} from 'lucide-react';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { Button } from '@/components/ui/button';
import { Badge } from '@/components/ui/badge';
import { IconButton } from '@/components/ui/icon-button';
import { Input } from '@/components/ui/input';
import { Select } from '@/components/ui/select';
import { CopyButton } from '@/components/ui/copy-button';
import { Notice } from '@/components/ui/rules';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { WILDCARD_SCOPES, DEFAULT_SCOPES, scopesByGroup } from '@/lib/api/scopes';
import { DEVELOPER_DOCS_URL } from '@/lib/docs-site';
import { KeyUsage } from '@/components/developer/KeyUsage';
import { KeySuspendedLine } from '@/components/developer/KeySuspendedLine';
import { TestKeyCreator } from '@/components/developer/TestKeyCreator';
import {
  KeyRefusalLine,
  KeyRestrictionFields,
  KeyRestrictionsPanel,
  restrictionsDraft,
} from '@/components/developer/KeyRestrictions';
import { api } from '@/lib/contract/client';
import {
  createDeveloperKeyApi,
  revokeDeveloperKeyApi,
  updateDeveloperKeyApi,
  type DeveloperKeyListRow,
} from '@/lib/developer/keys.contract';
import { developerKeysQuery } from '@/lib/developer/developer.queries';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { Checkbox } from '@/components/ui/checkbox';

const EXPIRY_OPTIONS = [
  { key: 'keys-expiry-never', label: 'Never', days: 0 },
  { key: 'keys-expiry-30', label: '30 days', days: 30 },
  { key: 'keys-expiry-90', label: '90 days', days: 90 },
  { key: 'keys-expiry-365', label: '1 year', days: 365 },
];

export function KeysManager() { const fmt = useLocaleFormat(); 
  const { t } = useTranslation('f-devplatform');
  const { t: tr } = useTranslation('key-restrictions');
  const refusalText = useRefusalText();
  const confirm = useConfirm();
  const queryClient = useQueryClient();
  const query = developerKeysQuery();
  // A failed read leaves the previous list in place (or an empty one).
  const { data, isPending: loading } = useQuery(query);
  const keys: DeveloperKeyListRow[] = data?.keys ?? [];
  const maxLimit = data?.maxRateLimitPerMinute ?? 120;
  const hasAccess = !!data?.hasApiAccess;
  const arrival = useArrival(!loading);
  const [creating, setCreating] = useState(false);
  const [name, setName] = useState('');
  const [scopes, setScopes] = useState<string[]>([...DEFAULT_SCOPES]);
  /** Which key's usage panel is expanded, if any. */
  const [usageFor, setUsageFor] = useState<string | null>(null);
  /** Which key's restrictions panel is expanded, if any. */
  const [restrictionsFor, setRestrictionsFor] = useState<string | null>(null);
  const [cidrText, setCidrText] = useState('');
  const [limitText, setLimitText] = useState('');
  const [expiryDays, setExpiryDays] = useState(0);
  const [newKey, setNewKey] = useState<string | null>(null);

  const draft = restrictionsDraft(cidrText, limitText, maxLimit);

  const load = () => queryClient.invalidateQueries({ queryKey: query.queryKey });

  function toggleScope(id: string) {
    setScopes((cur) => (cur.includes(id) ? cur.filter((s) => s !== id) : [...cur, id]));
  }

  async function create() {
    if (!name.trim() || !draft.valid) return;
    setCreating(true);
    try {
      const data = await api(createDeveloperKeyApi, {
        body: {
          name: name.trim(),
          scopes,
          expiresInDays: expiryDays || undefined,
          allowedCidrs: draft.allowedCidrs,
          rateLimitPerMinute: draft.rateLimitPerMinute,
        },
      });
      setNewKey(data.key);
      setName('');
      setCidrText('');
      setLimitText('');
      await load();
    } catch (e) {
      toast.error(
        refusalText.maybe(e) || t('keys-create-failed', { defaultValue: 'Could not create key' }),
      );
    } finally {
      setCreating(false);
    }
  }

  async function rotate(id: string) {
    const confirmed = await confirm({
      title: t('keys-rotate-title', { defaultValue: 'Rotate this key?' }),
      description: t('keys-rotate-body', {
        defaultValue: 'The current secret stops working immediately and a new one is issued.',
      }),
      confirmLabel: t('keys-rotate-confirm', { defaultValue: 'Rotate' }),
    });
    if (!confirmed) return;
    const data = await api(updateDeveloperKeyApi, { params: { id }, body: { rotate: true } }).catch(
      () => null,
    );
    if (data?.key) {
      setNewKey(data.key);
      await load();
    }
  }

  async function revoke(id: string) {
    const confirmed = await confirm({
      title: t('keys-revoke-title', { defaultValue: 'Revoke this key?' }),
      description: t('keys-revoke-body', {
        defaultValue: 'Apps using it will stop working immediately.',
      }),
      confirmLabel: t('keys-revoke-confirm', { defaultValue: 'Revoke' }),
      danger: true,
    });
    if (!confirmed) return;
    const revoked = await api(revokeDeveloperKeyApi, { params: { id } }).then(
      () => true,
      () => false,
    );
    if (revoked) {
      queryClient.setQueryData(query.queryKey, (old) =>
        old ? { ...old, keys: old.keys.filter((x) => x.id !== id) } : old,
      );
    }
  }

  if (loading) return <KeysManagerSkeleton />;

  if (!hasAccess) {
    return (
      <section className={cn('py-6 text-center', arrival)}>
        <ShieldCheck className="mx-auto mb-2 size-7 text-site-accent" aria-hidden />
        <p className="font-semibold text-site-text">
          {t('keys-subscription-title', { defaultValue: 'A subscription is required' })}
        </p>
        <p className="mx-auto mt-1 max-w-sm text-sm text-site-text-muted">
          {t('keys-subscription-body', {
            defaultValue:
              'The developer API needs an active Pro plan or higher. Your access is checked on every request, so it stays in sync with your subscription.',
          })}
        </p>
        <Button asChild variant="default" size="sm" className="mt-3">
          <Link to="/store" search={{ tab: 'membership' }}>
            {t('keys-view-plans', { defaultValue: 'View plans' })}
          </Link>
        </Button>
      </section>
    );
  }

  return (
    <section className={cn('space-y-3', arrival)}>
      <h2 className="site-section-label flex items-center gap-2">
        <KeyRound className="size-4 text-site-accent" aria-hidden />
        {t('keys-title', { defaultValue: 'Your API keys' })}
      </h2>

      {newKey && (
        <Notice tone="success">
          <div className="space-y-2">
          <div className="flex items-center justify-between gap-2">
            <p className="text-xs font-semibold text-site-accent">
              {t('keys-copy-now', { defaultValue: "Copy your key now — it won't be shown again." })}
            </p>
            <IconButton
              icon={X}
              size="icon-xs"
              label={t('keys-dismiss', { defaultValue: 'Dismiss' })}
              onClick={() => setNewKey(null)}
            />
          </div>
          <div className="flex items-center gap-2">
            <code className="surface-field min-w-0 flex-1 truncate rounded-site-sm px-3 py-2 text-xs text-site-text">
              {newKey}
            </code>
            <CopyButton
              value={newKey}
              variant="default"
              size="icon-sm"
              label={t('keys-copy-key', { defaultValue: 'Copy API key' })}
            />
          </div>
          </div>
        </Notice>
      )}

      {/* Create form */}
      <div className="space-y-3 py-3">
        <Input
          value={name}
          onChange={(e) => setName(e.target.value)}
          aria-label={t('keys-name-label', { defaultValue: 'Key name' })}
          placeholder={t('keys-name-placeholder', { defaultValue: 'Key name (e.g. "My bot")' })}
          maxLength={100}
        />

        <div className="space-y-2">
          <p className="text-xs font-semibold text-site-text">
            {t('keys-scopes', { defaultValue: 'Scopes' })}
          </p>
          <div className="grid grid-cols-1 gap-x-4 gap-y-3 sm:grid-cols-2">
            {scopesByGroup().map((g) => (
              <div key={g.group}>
                <p className="text-xs font-semibold text-site-text-muted">{g.group}</p>
                {g.scopes.map((s) => (
                  <label
                    key={s.id}
                    className="flex min-h-8 items-center gap-2 text-xs text-site-text-muted"
                  >
                    <Checkbox checked={scopes.includes(s.id)}
                      onChange={() => toggleScope(s.id)}
                    />
                    <code className="text-site-text">{s.id}</code>
                  </label>
                ))}
                {g.scopes.some((s) => s.explicit) && (
                  <p className="t-meta">
                    {t('keys-scope-explicit', {
                      defaultValue: 'Not included in “All”: choose it on its own',
                    })}
                  </p>
                )}
              </div>
            ))}
          </div>
          <div className="flex gap-3 text-xs">
            <Button variant="ghost" size="sm" onClick={() => setScopes([...WILDCARD_SCOPES])}>
              {t('keys-select-all', { defaultValue: 'Select all' })}
            </Button>
            <Button variant="ghost" size="sm" onClick={() => setScopes([...DEFAULT_SCOPES])}>
              {t('keys-read-only', { defaultValue: 'Read-only' })}
            </Button>
            <Button variant="ghost" size="sm" onClick={() => setScopes([])}>
              {t('keys-clear', { defaultValue: 'Clear' })}
            </Button>
          </div>
        </div>

        <KeyRestrictionFields
          idPrefix="new-key"
          cidrText={cidrText}
          onCidrText={setCidrText}
          limitText={limitText}
          onLimitText={setLimitText}
          maxLimit={maxLimit}
        />

        <div className="flex flex-wrap items-center gap-2">
          <label htmlFor="api-key-expiry" className="text-xs text-site-text-muted">
            {t('keys-expires', { defaultValue: 'Expires' })}
          </label>
          <Select
            id="api-key-expiry"
            controlSize="sm"
            value={expiryDays}
            onChange={(e) => setExpiryDays(Number(e.target.value))}
          >
            {EXPIRY_OPTIONS.map((o) => (
              <option key={o.days} value={o.days}>
                {t(o.key, { defaultValue: o.label })}
              </option>
            ))}
          </Select>
          <div className="flex-1" />
          <Button
            size="sm"
            variant="default"
            loading={creating}
            disabled={!name.trim() || !draft.valid}
            onClick={create}
          >
            <Plus aria-hidden /> {t('keys-create', { defaultValue: 'Create key' })}
          </Button>
        </div>
      </div>

      <TestKeyCreator
        onCreated={(plaintext) => {
          setNewKey(plaintext);
          void load();
        }}
      />

      {keys.length === 0 ? (
        <p className="border-b border-site-border py-6 text-center text-sm text-site-text-muted">
          {t('keys-empty', { defaultValue: 'No keys yet. Create one to get started.' })}
        </p>
      ) : (
        <div>
          {keys.map((k) => {
            const expired = k.expiresAt && new Date(k.expiresAt).getTime() < Date.now();
            return (
              <div key={k.id} className="rule-row py-3">
                <div className="flex items-center gap-3">
                  <KeyRound className="size-4 shrink-0 text-site-text-muted" aria-hidden />
                  <div className="min-w-0 flex-1">
                    <p className="flex items-center gap-2 text-sm font-semibold text-site-text">
                      <span className="truncate">{k.name}</span>
                      {k.allowedCidrs.length > 0 && (
                        <Badge variant="default" className="shrink-0 font-normal">
                          {tr('restricted', { defaultValue: 'Restricted' })}
                        </Badge>
                      )}
                    </p>
                    <p className="font-mono text-xs text-site-text-muted">
                      {k.prefix}…{k.lastFour ?? ''} ·{' '}
                      {k.lastUsedAt
                        ? t('keys-last-used', {
                            defaultValue: 'last used {{date}}',
                            date: fmt.date(new Date(k.lastUsedAt)),
                          })
                        : t('keys-never-used', { defaultValue: 'never used' })}
                      {k.expiresAt && (
                        <span className={expired ? 'text-site-danger' : ''}>
                          {' '}
                          ·{' '}
                          {expired
                            ? t('keys-expired', { defaultValue: 'expired' })
                            : t('keys-expires-on', {
                                defaultValue: 'expires {{date}}',
                                date: fmt.date(new Date(k.expiresAt)),
                              })}
                        </span>
                      )}
                    </p>
                  </div>
                  <div className="flex items-center gap-1">
                    <IconButton
                      icon={Activity}
                      label={
                        usageFor === k.id
                          ? t('keys-hide-usage', { defaultValue: 'Hide usage' })
                          : t('keys-show-usage', { defaultValue: 'Show usage' })
                      }
                      aria-expanded={usageFor === k.id}
                      onClick={() => setUsageFor((cur) => (cur === k.id ? null : k.id))}
                    />
                    <IconButton
                      icon={Settings2}
                      label={
                        restrictionsFor === k.id
                          ? tr('hide-restrictions', { defaultValue: 'Hide restrictions' })
                          : tr('show-restrictions', { defaultValue: 'Restrictions' })
                      }
                      aria-expanded={restrictionsFor === k.id}
                      onClick={() => setRestrictionsFor((cur) => (cur === k.id ? null : k.id))}
                    />
                    <IconButton
                      icon={RefreshCw}
                      label={t('keys-rotate', { defaultValue: 'Rotate key' })}
                      onClick={() => rotate(k.id)}
                    />
                    <IconButton
                      icon={Trash2}
                      label={t('keys-revoke', { defaultValue: 'Revoke key' })}
                      className="hover:text-site-danger"
                      onClick={() => revoke(k.id)}
                    />
                  </div>
                </div>
                <KeyRefusalLine refusals={k.refusals} />
                <KeySuspendedLine suspendedAt={k.suspendedAt} reason={k.suspendReason} />
                {usageFor === k.id && <KeyUsage keyId={k.id} />}
                {restrictionsFor === k.id && (
                  <KeyRestrictionsPanel keyRow={k} maxLimit={maxLimit} onSaved={load} />
                )}
                {k.scopes.length > 0 && (
                  <div className="mt-2 flex flex-wrap gap-1">
                    {k.scopes.map((s) => (
                      <Badge key={s} variant="default" className="font-mono font-normal">
                        {s}
                      </Badge>
                    ))}
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}

      <p className="flex items-center gap-2 text-xs text-site-text-muted">
        <BookOpen className="size-3.5" aria-hidden />
        <span>
          {t('keys-docs-lead', { defaultValue: 'New here?' })}{' '}
          <a
            href={DEVELOPER_DOCS_URL}
            target="_blank"
            rel="noreferrer"
            className="text-site-accent hover:underline"
          >
            {t('keys-docs-link', { defaultValue: 'Read the API documentation' })}
          </a>
        </span>
      </p>
    </section>
  );
}

/**
 * The keys section before access and keys are known (and the page's placeholder while the session resolves, so the two
 * waits are one): the heading, the create form at its size (the name field, every scope group's rows, the restriction
 * fields, the expiry row) and three key rows. It used to be two spinners in a row.
 */
export function KeysManagerSkeleton() {
  const { t } = useTranslation('f-devplatform');
  return (
    <section className="space-y-3" aria-busy="true">
      <h2 className="site-section-label flex items-center gap-2">
        <KeyRound className="size-4 text-site-accent" aria-hidden />
        {t('keys-title', { defaultValue: 'Your API keys' })}
      </h2>
      <div aria-hidden className="space-y-3 py-3">
        <Skeleton className="h-10 w-full" />
        <div className="space-y-2">
          <p className="text-xs font-semibold text-site-text">{t('keys-scopes', { defaultValue: 'Scopes' })}</p>
          <div className="grid grid-cols-1 gap-x-4 gap-y-3 sm:grid-cols-2">
            {scopesByGroup().map((g) => (
              <div key={g.group}>
                <p className="text-xs font-semibold text-site-text-muted">{g.group}</p>
                {g.scopes.map((s) => (
                  <div key={s.id} className="flex min-h-8 items-center gap-2">
                    <Skeleton className="size-4 shrink-0" />
                    <Skeleton className="h-3 w-28" />
                  </div>
                ))}
              </div>
            ))}
          </div>
        </div>
        <div className="space-y-4">
          <div className="space-y-1.5">
            <SkeletonText variant="t-label" widths={['8rem']} />
            <SkeletonText variant="t-meta" widths={['16rem']} />
            <Skeleton className="h-28 w-full" />
          </div>
          <div className="space-y-1.5">
            <SkeletonText variant="t-label" widths={['8rem']} />
            <Skeleton className="h-10 w-full" />
          </div>
        </div>
        <div className="flex items-center gap-2">
          <Skeleton className="h-9 w-40" />
          <div className="flex-1" />
          <Skeleton className="h-9 w-28 pointer-coarse:h-11" />
        </div>
      </div>
      <div aria-hidden>
        {[0, 1, 2].map((i) => (
          <div key={i} className="rule-row py-3">
            <div className="flex items-center gap-3">
              <KeyRound className="size-4 shrink-0 text-site-text-muted" aria-hidden />
              <div className="min-w-0 flex-1">
                <div className="flex h-5 items-center">
                  <Skeleton className={i % 2 ? 'h-3.5 w-28' : 'h-3.5 w-40'} />
                </div>
                <div className="flex h-4 items-center">
                  <Skeleton className="h-3 w-48" />
                </div>
              </div>
              <Skeleton className="size-9 shrink-0 pointer-coarse:size-11" />
            </div>
          </div>
        ))}
      </div>
    </section>
  );
}

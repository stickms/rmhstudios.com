/**
 * `/deadlock/b/$slug`: one member build. Its phases, ability order and notes; who made it and what it was copied from;
 * and every way out: save it, copy it into your own builds, copy its link, its share code, its text or its in-game id.
 * The owner edits it, changes who can see it or deletes it here; anyone else signed in may report it.
 */
import { lazy, Suspense, useState } from 'react';
import { Link, useNavigate } from '@tanstack/react-router';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { api } from '@/lib/contract/client';
import { toast } from '@/lib/shared/app-toast';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { useSession } from '@/components/session/session-context';
import {
  deadlockDeleteBuildApi,
  deadlockForkBuildApi,
  deadlockSaveBuildApi,
  deadlockUpdateBuildApi,
} from '@features/deadlock/engine/deadlock.contract';
import {
  BUILD_VISIBILITIES,
  buildToText,
  encodeShareCode,
  type BuildVisibility,
  type MemberBuild,
} from '@features/deadlock/engine/build';
import { memberBuildQuery } from './queries';
import { ErrorPanel, Loading } from './parts';
import { HeroIcon, useHeroName } from './assets';
import { AbilitySteps, PhaseList, Updated, copyText, useBuildTextNames, useVisibilityNames } from './member-builds';

// The dialog carries the report schema (zod), so it loads only when someone opens it.
const ReportDialog = lazy(() =>
  import('@/components/moderation/ReportDialog').then((m) => ({ default: m.ReportDialog })),
);

export function BuildView({ slug }: { slug: string }) {
  const { t } = useTranslation('deadlock');
  const q = useQuery(memberBuildQuery(slug));
  if (q.isPending) return <Loading rows={3} />;
  if (q.isError) {
    const status = (q.error as { status?: number }).status;
    if (status === 404) {
      return (
        <div className="dl-panel dl-empty">
          <h1 className="dl-title">{t('mb-gone-title', { defaultValue: 'No build here' })}</h1>
          <p>
            {t('mb-gone-body', {
              defaultValue: 'The build was deleted, or its owner keeps it to themselves.',
            })}
          </p>
          <Link className="dl-btn" to="/deadlock/builds" search={{ source: 'members' }}>
            {t('mb-gone-browse', { defaultValue: 'Browse member builds' })}
          </Link>
        </div>
      );
    }
    return <ErrorPanel error={q.error} onRetry={() => void q.refetch()} />;
  }
  return <BuildBody build={q.data} />;
}

function BuildBody({ build }: { build: MemberBuild }) {
  const { t } = useTranslation('deadlock');
  const heroName = useHeroName();
  const vis = useVisibilityNames();
  const { data: session } = useSession();
  const signedIn = Boolean(session?.user);
  const names = useBuildTextNames(build.heroId);
  const qc = useQueryClient();
  const navigate = useNavigate();
  const confirm = useConfirm();
  const refusal = useRefusalText();
  const [busy, setBusy] = useState<string | null>(null);
  const [reporting, setReporting] = useState(false);

  const link = typeof window !== 'undefined' ? `${window.location.origin}/deadlock/b/${build.slug}` : '';
  const owner = build.owner.handle || build.owner.id;
  const refresh = () => qc.invalidateQueries({ queryKey: ['deadlock', 'member-builds'] });

  async function run<T>(key: string, fn: () => Promise<T>): Promise<T | null> {
    setBusy(key);
    try {
      return await fn();
    } catch (err) {
      toast.error(refusal(err));
      return null;
    } finally {
      setBusy(null);
    }
  }

  async function toggleSave() {
    const out = await run('save', () => api(deadlockSaveBuildApi, { params: { slug: build.slug } }));
    if (!out) return;
    toast.success(
      out.saved
        ? t('mb-saved', { defaultValue: 'Saved to your builds' })
        : t('mb-unsaved', { defaultValue: 'Taken off your saved builds' }),
    );
    void refresh();
  }

  async function fork() {
    const out = await run('fork', () => api(deadlockForkBuildApi, { params: { slug: build.slug } }));
    if (!out) return;
    toast.success(t('mb-forked', { defaultValue: 'Copied into your builds. It is private until you share it.' }));
    void refresh();
    void navigate({ to: '/deadlock/editor', search: { build: out.slug } });
  }

  async function setVisibility(visibility: BuildVisibility) {
    const out = await run('vis', () =>
      api(deadlockUpdateBuildApi, { params: { slug: build.slug }, body: { visibility } }),
    );
    if (!out) return;
    toast.success(t('mb-vis-changed', { defaultValue: 'Now visible to: {{who}}', who: vis[visibility] }));
    void refresh();
  }

  async function remove() {
    const ok = await confirm({
      title: t('mb-delete-confirm', { defaultValue: 'Delete {{name}}?', name: build.name }),
      description: t('mb-delete-body', {
        defaultValue: 'The build and its link go for good. Copies other members made stay theirs.',
      }),
      confirmLabel: t('mb-delete-go', { defaultValue: 'Delete' }),
      danger: true,
    });
    if (!ok) return;
    const out = await run('delete', () => api(deadlockDeleteBuildApi, { params: { slug: build.slug } }));
    if (!out) return;
    toast.success(t('mb-deleted', { defaultValue: 'Build deleted' }));
    void refresh();
    void navigate({ to: '/deadlock/my-builds' });
  }

  const shared = build.visibility !== 'PRIVATE' && !build.removed;

  return (
    <article className="dl-mbview">
      <header className="dl-mbview__head">
        <HeroIcon heroId={build.heroId} size="lg" />
        <div className="dl-build__who">
          <h1 className="dl-title dl-mbview__title">{build.name}</h1>
          <p className="dl-build__meta">
            <Link to="/deadlock/heroes/$heroId" params={{ heroId: String(build.heroId) }}>
              {heroName(build.heroId)}
            </Link>
            <span>
              {t('mb-by-prefix', { defaultValue: 'by' })} <a href={`/u/${owner}`}>{build.owner.name}</a>
            </span>
            <span>
              {t('mb-saves', {
                defaultValue_one: '{{count}} save',
                defaultValue: '{{count}} saves',
                count: build.saveCount,
              })}
            </span>
            {build.forkCount > 0 && (
              <span>
                {t('mb-forks', {
                  defaultValue_one: '{{count}} copy',
                  defaultValue: '{{count}} copies',
                  count: build.forkCount,
                })}
              </span>
            )}
            <Updated at={build.updatedAt} />
            {build.mine && <span>{vis[build.visibility]}</span>}
          </p>
          {build.forkOf && (
            <p className="dl-build__meta">
              <span>
                {t('mb-fork-of', { defaultValue: 'Copied from' })}{' '}
                <Link to="/deadlock/b/$slug" params={{ slug: build.forkOf.slug }}>
                  {build.forkOf.name}
                </Link>
              </span>
            </p>
          )}
          {build.gameBuildId !== null && (
            <p className="dl-build__meta">
              <span>
                {t('mb-from-game', {
                  defaultValue: 'Imported from the game, build {{id}}',
                  id: build.gameBuildId,
                })}
              </span>
            </p>
          )}
        </div>
      </header>

      {build.removed && (
        <p className="dl-panel dl-mbview__removed" role="status">
          {t('mb-removed', {
            defaultValue:
              'A moderator removed this build. Only you can see it now, and it can no longer be shared or changed.',
          })}
        </p>
      )}

      <div className="dl-mbview__actions" role="group" aria-label={t('mb-actions', { defaultValue: 'Build actions' })}>
        {build.mine && !build.removed && (
          <Link className="dl-btn dl-btn--brass" to="/deadlock/editor" search={{ build: build.slug }}>
            {t('mb-edit', { defaultValue: 'Edit' })}
          </Link>
        )}
        {signedIn && !build.mine && (
          <button
            type="button"
            className="dl-btn dl-btn--brass"
            aria-pressed={build.saved}
            disabled={busy === 'save'}
            onClick={() => void toggleSave()}
          >
            {build.saved ? t('mb-saved-button', { defaultValue: 'Saved' }) : t('mb-save', { defaultValue: 'Save' })}
          </button>
        )}
        {signedIn && !build.removed && (
          <button type="button" className="dl-btn" disabled={busy === 'fork'} onClick={() => void fork()}>
            {t('mb-fork', { defaultValue: 'Copy to my builds' })}
          </button>
        )}
        {shared && (
          <button
            type="button"
            className="dl-btn"
            onClick={() =>
              void copyText(
                link,
                t('mb-link-copied', { defaultValue: 'Link copied' }),
                t('mb-copy-failed', { defaultValue: 'Could not copy. Select the text and copy it by hand.' }),
              )
            }
          >
            {t('mb-copy-link', { defaultValue: 'Copy link' })}
          </button>
        )}
        <button
          type="button"
          className="dl-btn"
          onClick={() =>
            void copyText(
              encodeShareCode(build),
              t('mb-code-copied', { defaultValue: 'Share code copied. Paste it into Import on My builds.' }),
              t('mb-copy-failed', { defaultValue: 'Could not copy. Select the text and copy it by hand.' }),
            )
          }
        >
          {t('mb-copy-code', { defaultValue: 'Copy share code' })}
        </button>
        <button
          type="button"
          className="dl-btn"
          onClick={() =>
            void copyText(
              buildToText(build, names, shared ? link : undefined),
              t('mb-text-copied', { defaultValue: 'Build copied as text' }),
              t('mb-copy-failed', { defaultValue: 'Could not copy. Select the text and copy it by hand.' }),
            )
          }
        >
          {t('mb-copy-text', { defaultValue: 'Copy as text' })}
        </button>
        {build.gameBuildId !== null && (
          <button
            type="button"
            className="dl-btn"
            onClick={() =>
              void copyText(
                String(build.gameBuildId),
                t('build-copied', { defaultValue: 'Build id copied' }),
                t('build-copy-failed', { defaultValue: 'Could not copy. The id is {{id}}.', id: build.gameBuildId }),
              )
            }
          >
            {t('mb-copy-game-id', { defaultValue: 'Copy in-game id' })}
          </button>
        )}
      </div>

      {build.description && <p className="dl-mbview__desc">{build.description}</p>}

      <section className="dl-section dl-mbview__section" aria-labelledby="dl-mb-items">
        <h2 className="dl-h2" id="dl-mb-items">
          {t('mb-items-title', { defaultValue: 'Items' })}
        </h2>
        <PhaseList phases={build.phases} />
      </section>

      {build.abilityOrder.length > 0 && (
        <section className="dl-section dl-mbview__section" aria-labelledby="dl-mb-abilities">
          <h2 className="dl-h2" id="dl-mb-abilities">
            {t('mb-text-abilities', { defaultValue: 'Ability order' })}
          </h2>
          <AbilitySteps heroId={build.heroId} order={build.abilityOrder} />
        </section>
      )}

      <p className="dl-mbview__help dl-muted">
        {t('mb-export-help', {
          defaultValue:
            'Valve lets no site write builds into the game. To play this one, open the game’s build editor and add the items in this order, or share the code with a friend who uses this site.',
        })}
      </p>

      {(build.mine || signedIn) && (
        <footer className="dl-mbview__owner">
          {build.mine && !build.removed && (
            <div className="dl-field dl-mbview__vis">
              <label className="dl-label" htmlFor="dl-mb-vis">
                {t('mb-vis-label', { defaultValue: 'Who can see it' })}
              </label>
              <select
                id="dl-mb-vis"
                name="visibility"
                className="dl-select"
                value={build.visibility}
                disabled={busy === 'vis'}
                onChange={(e) => void setVisibility(e.target.value as BuildVisibility)}
              >
                {BUILD_VISIBILITIES.map((v) => (
                  <option key={v} value={v}>
                    {vis[v]}
                  </option>
                ))}
              </select>
            </div>
          )}
          {build.mine && (
            <button
              type="button"
              className="dl-btn dl-btn--quiet dl-btn--danger"
              disabled={busy === 'delete'}
              onClick={() => void remove()}
            >
              {t('mb-delete', { defaultValue: 'Delete build' })}
            </button>
          )}
          {signedIn && !build.mine && (
            <button type="button" className="dl-btn dl-btn--quiet" onClick={() => setReporting(true)}>
              {t('mb-report', { defaultValue: 'Report build' })}
            </button>
          )}
        </footer>
      )}
      {reporting && (
        <Suspense fallback={null}>
          <ReportDialog open onOpenChange={setReporting} entityType="deadlock-build" entityId={build.id} />
        </Suspense>
      )}
    </article>
  );
}

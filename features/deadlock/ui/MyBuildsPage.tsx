/**
 * `/deadlock/my-builds`: a member's own builds and the ones they saved, the import box (an in-game build id, a share
 * code or a link to a build here) and, when a Steam sign-in is linked, the builds they published in the game, each one
 * press from becoming a copy here.
 */
import { useState } from 'react';
import { Link, useNavigate } from '@tanstack/react-router';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { api } from '@/lib/contract/client';
import { toast } from '@/lib/shared/app-toast';
import { useRefusalText } from '@/components/errors/useRefusalText';
import { useSession } from '@/components/session/session-context';
import { deadlockImportBuildApi } from '@features/deadlock/engine/deadlock.contract';
import { gameBuildsQuery, myBuildsQuery } from './queries';
import { ErrorPanel, Loading } from './parts';
import { HeroIcon, useHeroName } from './assets';
import { useDlFormat } from './format';
import { MemberBuildRow, SignInPanel } from './member-builds';

export function MyBuildsPage() {
  const { t } = useTranslation('deadlock');
  const { data: session, isPending } = useSession();
  return (
    <>
      <h1 className="dl-title">{t('my-title', { defaultValue: 'My builds' })}</h1>
      <p className="dl-lede">
        {t('my-lede', {
          defaultValue:
            'Builds you made, copied or imported, and the ones you saved. Share one by link or code, or keep it to yourself.',
        })}
      </p>
      {isPending ? (
        <Loading rows={2} />
      ) : !session?.user ? (
        <SignInPanel
          title={t('my-signin-title', { defaultValue: 'Sign in to keep builds' })}
          body={t('my-signin-body', {
            defaultValue: 'Your builds and saves are kept on your RMH account.',
          })}
          back="/deadlock/my-builds"
        />
      ) : (
        <MyBuilds />
      )}
    </>
  );
}

function MyBuilds() {
  const { t } = useTranslation('deadlock');
  const q = useQuery(myBuildsQuery());
  return (
    <>
      <div className="dl-form-row dl-my__top">
        <Link className="dl-btn dl-btn--brass" to="/deadlock/editor">
          {t('my-new', { defaultValue: 'New build' })}
        </Link>
        <Link className="dl-btn" to="/deadlock/ask">
          {t('my-ask', { defaultValue: 'Ask the advisor for one' })}
        </Link>
      </div>
      <ImportBox />
      {q.isPending ? (
        <Loading rows={3} />
      ) : q.isError ? (
        <ErrorPanel error={q.error} onRetry={() => void q.refetch()} />
      ) : (
        <>
          <section className="dl-section" aria-labelledby="dl-my-mine">
            <h2 className="dl-h2" id="dl-my-mine">
              {t('my-mine', { defaultValue: 'Your builds' })}
              <small>
                {t('my-mine-count', {
                  defaultValue_one: '{{count}} build',
                  defaultValue: '{{count}} builds',
                  count: q.data.mine.length,
                })}
              </small>
            </h2>
            {q.data.mine.length === 0 ? (
              <div className="dl-panel dl-empty">
                <h3>{t('my-mine-none', { defaultValue: 'No builds yet' })}</h3>
                <p>
                  {t('my-mine-none-hint', {
                    defaultValue: 'Make one, import one from the game, or copy one you like from another member.',
                  })}
                </p>
              </div>
            ) : (
              <ul className="dl-mblist">
                {q.data.mine.map((b) => (
                  <MemberBuildRow key={b.slug} build={b} showOwner={false} />
                ))}
              </ul>
            )}
          </section>
          <section className="dl-section" aria-labelledby="dl-my-saved">
            <h2 className="dl-h2" id="dl-my-saved">
              {t('my-saved', { defaultValue: 'Saved builds' })}
            </h2>
            {q.data.saved.length === 0 ? (
              <p className="dl-muted">
                {t('my-saved-none', { defaultValue: 'Builds you save from other members show here.' })}{' '}
                <Link to="/deadlock/builds" search={{ source: 'members' }}>
                  {t('my-saved-browse', { defaultValue: 'Browse member builds' })}
                </Link>
              </p>
            ) : (
              <ul className="dl-mblist">
                {q.data.saved.map((b) => (
                  <MemberBuildRow key={b.slug} build={b} />
                ))}
              </ul>
            )}
          </section>
          <GameBuilds linked={q.data.accountId !== null} />
        </>
      )}
    </>
  );
}

function useImport() {
  const { t } = useTranslation('deadlock');
  const refusal = useRefusalText();
  const qc = useQueryClient();
  const navigate = useNavigate();
  return async (input: string): Promise<boolean> => {
    try {
      const build = await api(deadlockImportBuildApi, { body: { input }, timeoutMs: 45_000 });
      toast.success(
        t('my-imported', { defaultValue: 'Imported as {{name}}. It is private until you share it.', name: build.name }),
      );
      void qc.invalidateQueries({ queryKey: ['deadlock', 'member-builds'] });
      void navigate({ to: '/deadlock/b/$slug', params: { slug: build.slug } });
      return true;
    } catch (err) {
      toast.error(refusal(err));
      return false;
    }
  };
}

function ImportBox() {
  const { t } = useTranslation('deadlock');
  const run = useImport();
  const [text, setText] = useState('');
  const [busy, setBusy] = useState(false);
  return (
    <form
      className="dl-panel dl-my__import"
      onSubmit={(e) => {
        e.preventDefault();
        if (!text.trim()) return;
        setBusy(true);
        void run(text.trim()).then((ok) => {
          setBusy(false);
          if (ok) setText('');
        });
      }}
    >
      <div className="dl-field">
        <label className="dl-label" htmlFor="dl-my-import">
          {t('my-import', { defaultValue: 'Import a build' })}
        </label>
        <textarea
          id="dl-my-import"
          name="input"
          className="dl-input dl-textarea"
          rows={2}
          value={text}
          maxLength={24_100}
          autoComplete="off"
          spellCheck={false}
          placeholder={t('my-import-hint', { defaultValue: 'In-game build id, share code or build link' })}
          onChange={(e) => setText(e.target.value)}
        />
      </div>
      <p className="dl-muted dl-my__help">
        {t('my-import-help', {
          defaultValue:
            'In the game, a build’s id is on its page in the build browser. A share code starts with DLB1 and comes from Copy share code on any build here.',
        })}
      </p>
      <button type="submit" className="dl-btn dl-btn--brass" disabled={busy || !text.trim()}>
        {busy ? t('my-importing', { defaultValue: 'Importing' }) : t('my-import-go', { defaultValue: 'Import' })}
      </button>
    </form>
  );
}

function GameBuilds({ linked }: { linked: boolean }) {
  const { t } = useTranslation('deadlock');
  return (
    <section className="dl-section" aria-labelledby="dl-my-game">
      <h2 className="dl-h2" id="dl-my-game">
        {t('my-game', { defaultValue: 'Your builds in the game' })}
      </h2>
      {linked ? (
        <GameBuildList />
      ) : (
        <p className="dl-muted">
          {t('my-game-link', {
            defaultValue:
              'Link your Steam account to your RMH account, and the builds you published in the game show here.',
          })}{' '}
          <a href="/settings/security">{t('my-game-link-go', { defaultValue: 'Sign-in methods' })}</a>
        </p>
      )}
    </section>
  );
}

function GameBuildList() {
  const { t } = useTranslation('deadlock');
  const f = useDlFormat();
  const heroName = useHeroName();
  const q = useQuery(gameBuildsQuery());
  const run = useImport();
  const [busy, setBusy] = useState<number | null>(null);
  if (q.isPending) return <Loading rows={2} />;
  if (q.isError) return <ErrorPanel error={q.error} onRetry={() => void q.refetch()} />;
  if (q.data.builds.length === 0) {
    return (
      <p className="dl-muted">
        {t('my-game-none', {
          defaultValue: 'You have no published builds in the game. Builds you keep private there cannot be read.',
        })}
      </p>
    );
  }
  return (
    <ul className="dl-mblist">
      {q.data.builds.map((b) => (
        <li key={b.buildId} className="dl-panel dl-mbrow">
          <HeroIcon heroId={b.heroId} />
          <div className="dl-mbrow__body">
            <h3 className="dl-mbrow__name">{b.name}</h3>
            <p className="dl-build__meta">
              <span>{heroName(b.heroId)}</span>
              <span>{t('build-id', { defaultValue: 'ID {{id}}', id: b.buildId })}</span>
              <span>{t('build-updated', { defaultValue: 'Updated {{when}}', when: f.relative(b.updatedAt) })}</span>
            </p>
          </div>
          <button
            type="button"
            className="dl-btn dl-btn--sm"
            disabled={busy === b.buildId}
            onClick={() => {
              setBusy(b.buildId);
              void run(String(b.buildId)).then(() => setBusy(null));
            }}
            aria-label={t('my-game-import', { defaultValue: 'Import {{name}}', name: b.name })}
          >
            {t('my-import-go', { defaultValue: 'Import' })}
          </button>
        </li>
      ))}
    </ul>
  );
}

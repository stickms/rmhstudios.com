/**
 * Submit Build Route
 */

import { createFileRoute, Link, useLocation } from '@tanstack/react-router';
import { useState, useEffect } from 'react';
import { Terminal, AlertCircle } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { BuildForm } from '@/components/user-builds';
import { Button } from '@/components/ui/button';
import type { Build } from '@/lib/user-builds-types';
import { PageLayout } from '@/components/feed/PageLayout';
import { SignedOutPrompt } from '@/components/ui/signed-out-prompt';
import { EmptyState } from '@/components/ui/empty-state';
import { api } from '@/lib/contract/client';
import { getUserBuildApi } from '@/lib/user-builds.contract';
import { ArrivalSuspense, useArrival } from '@/components/ui/arrive';

export const Route = createFileRoute('/_site/create_/builds/submit')({
  // `noindex`: an authoring form, and `Disallow`ed in robots.txt.
  head: () => ({
    meta: [{ title: 'Submit a build | RMH Studios' }, { name: 'robots', content: 'noindex' }],
  }),
  component: SubmitBuildPage,
});

function SubmitBuildContent() {
  const { t } = useTranslation('user-builds');
  const location = useLocation();
  const searchParams = new URLSearchParams(location.searchStr);
  const editId = searchParams.get('edit');
  const { data: session, isPending } = useSession();

  const [build, setBuild] = useState<Build | null>(null);
  const [loadingBuild, setLoadingBuild] = useState(false);
  const [fetchError, setFetchError] = useState<string | null>(null);
  const arrival = useArrival(!(isPending || loadingBuild || (editId && !build && !fetchError)));

  useEffect(() => {
    if (!editId || !session) return;
    setLoadingBuild(true);
    setFetchError(null);
    api(getUserBuildApi, { params: { id: editId } })
      .catch(() => {
        throw new Error('Build not found');
      })
      .then((data) => {
        if (!data.isOwner) throw new Error('You do not have permission to edit this build');
        setBuild(data);
      })
      .catch((e) => setFetchError(e.message))
      .finally(() => setLoadingBuild(false));
  }, [editId, session]);

  // A new build needs no data, so the form renders while the session resolves; an edit renders its header and the
  // same form disabled until the build arrives. Both used to be a spinner under the bare title.
  const pending = isPending || loadingBuild || Boolean(editId && !build && !fetchError);

  if (!isPending && !session) {
    return (
      <PageLayout
        title={t('submit-a-build', { defaultValue: 'Submit a Build' })}
        backTo="/create/builds"
        wide
      >
        <SignedOutPrompt
          className={arrival}
          icon={Terminal}
          callbackURL="/create/builds/submit"
          title={t('sign-in-required', { defaultValue: 'Sign In Required' })}
          description={t('sign-in-to-submit', {
            defaultValue: 'You need to sign in to submit a build.',
          })}
          actionLabel={t('sign-in', { defaultValue: 'Sign In' })}
        />
      </PageLayout>
    );
  }

  if (fetchError) {
    return (
      <PageLayout
        title={t('submit-a-build', { defaultValue: 'Submit a Build' })}
        backTo="/create/builds"
        wide
      >
        <EmptyState
          className={arrival}
          icon={AlertCircle}
          title={t('error-loading-build', { defaultValue: 'Error Loading Build' })}
          description={fetchError}
          action={
            <Link to="/create/builds/manage">
              <Button variant="default">
                {t('back-to-my-builds', { defaultValue: 'Back to My Builds' })}
              </Button>
            </Link>
          }
        />
      </PageLayout>
    );
  }

  const isEditing = Boolean(editId);

  // `PageLayout`, like every other route under `_site`. This used to be a
  // hand-rolled `min-h-screen bg-site-bg pt-20 pb-12` root with its own `<h1>`
  // and its own back link — which meant an OPAQUE slab painted over the shell's
  // ring backdrop, a second full viewport of dead scroll under a shell that
  // already guarantees one, no `pb-dock` (so the last row sat under the floating
  // chrome), and no page-enter animation. Four things the frame does for free.
  return (
    <PageLayout
      title={
        isEditing
          ? t('edit-build', { defaultValue: 'Edit Build' })
          : t('submit-a-build', { defaultValue: 'Submit a Build' })
      }
      description={
        isEditing
          ? t('update-build-details', { defaultValue: 'Update your build details below.' })
          : t('share-project-with-community', {
              defaultValue: 'Share your project with the community.',
            })
      }
      backTo={isEditing ? '/create/builds/manage' : '/create/builds'}
      backLabel={
        isEditing
          ? t('back-to-my-builds', { defaultValue: 'Back to My Builds' })
          : t('back-to-builds', { defaultValue: 'Back to Builds' })
      }
      wide
    >
      <div className="space-y-[var(--site-section-gap)] pt-4 pb-12">
        <fieldset
          disabled={pending}
          aria-busy={pending || undefined}
          className="m-0 min-w-0 border-0 p-0 py-5 sm:py-6"
        >
          <BuildForm key={build?.id ?? 'new'} build={build ?? undefined} />
        </fieldset>
        {!isEditing && (
          <div className="space-y-2 py-3">
            <h2 className="site-section-label">
              {t('prefer-the-cli', { defaultValue: 'Prefer the CLI?' })}
            </h2>
            <p className="text-sm text-site-text-muted">
              {t('cli-description', {
                defaultValue:
                  'You can also publish builds directly from the terminal with rmhcode.',
              })}
            </p>
            <code className="surface-field block rounded-site-sm px-3 py-2 font-mono text-sm text-site-accent">
              rmhcode push-build
            </code>
          </div>
        )}
      </div>
    </PageLayout>
  );
}

/** The Suspense fallback keeps the page's header (it used to be a spinner outside `PageLayout`, title and all). */
function SubmitBuildFallback() {
  const { t } = useTranslation('user-builds');
  return (
    <PageLayout
      title={t('submit-a-build', { defaultValue: 'Submit a Build' })}
      description={t('share-project-with-community', {
        defaultValue: 'Share your project with the community.',
      })}
      backTo="/create/builds"
      backLabel={t('back-to-builds', { defaultValue: 'Back to Builds' })}
      wide
    >
      {null}
    </PageLayout>
  );
}

function SubmitBuildPage() {
  return (
    <ArrivalSuspense fallback={<SubmitBuildFallback />}>
      <SubmitBuildContent />
    </ArrivalSuspense>
  );
}

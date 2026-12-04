/**
 * Manage Builds Route
 */

import { createFileRoute, Link } from '@tanstack/react-router';
import { useState, useEffect } from 'react';
import { Boxes, Plus, Edit, Trash2, Eye, ChartColumn } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import { EmptyState } from '@/components/ui/empty-state';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import type { Build } from '@/lib/user-builds-types';
import { useTranslation } from 'react-i18next';
import { PageLayout } from '@/components/feed/PageLayout';
import { SignedOutPrompt } from '@/components/ui/signed-out-prompt';
import { api } from '@/lib/contract/client';
import { deleteUserBuildApi, listUserBuildsApi } from '@/lib/user-builds.contract';
import { ArrivalSuspense, useArrival } from '@/components/ui/arrive';

export const Route = createFileRoute('/_site/create_/builds/manage')({
  // `noindex`: one account's own builds (and `Disallow`ed in robots.txt).
  head: () => ({
    meta: [{ title: 'Manage builds | RMH Studios' }, { name: 'robots', content: 'noindex' }],
  }),
  component: ManageBuildsPage,
});

function ManageContent() {
  const { t } = useTranslation('user-builds');
  const confirm = useConfirm();
  const { data: session, isPending } = useSession();

  const [builds, setBuilds] = useState<Build[]>([]);
  const [loading, setLoading] = useState(true);
  const [deleting, setDeleting] = useState<string | null>(null);
  const sessionArrival = useArrival(!isPending);
  const arrival = useArrival(!loading);

  useEffect(() => {
    if (!session?.user?.id) return;
    (async () => {
      try {
        const data = await api(listUserBuildsApi, { query: { userId: session.user.id } });
        setBuilds(data.items);
      } catch (error) {
        console.error('Error fetching builds:', error);
      } finally {
        setLoading(false);
      }
    })();
  }, [session?.user?.id]);

  const handleDelete = async (build: Build) => {
    if (
      !(await confirm({
        title: t('delete-confirm', {
          title: build.title,
          defaultValue: `Delete "{{title}}"? This cannot be undone.`,
        }),
        danger: true,
      }))
    )
      return;
    setDeleting(build.id);
    try {
      await api(deleteUserBuildApi, { params: { id: build.id } });
      setBuilds((prev) => prev.filter((b) => b.id !== build.id));
    } catch (error) {
      console.error('Error deleting build:', error);
    } finally {
      setDeleting(null);
    }
  };

  // While the session resolves, the page is its signed-in self (header, description, "New Build") over build rows in
  // their shape. It used to drop the description and the button, then grow the header when the session landed.
  if (isPending) {
    return (
      <ManageFrame>
        <div className="px-4 pt-4 pb-12">
          <BuildRowsSkeleton />
        </div>
      </ManageFrame>
    );
  }

  if (!session) {
    return (
      <PageLayout title={t('my-builds', { defaultValue: 'My Builds' })} backTo="/create/builds" wide>
        <SignedOutPrompt
          className={sessionArrival}
          icon={Boxes}
          callbackURL="/create/builds/manage"
          title={t('sign-in-required', { defaultValue: 'Sign In Required' })}
          description={t('sign-in-to-manage', {
            defaultValue: 'You need to sign in to manage your builds.',
          })}
          actionLabel={t('sign-in', { defaultValue: 'Sign In' })}
        />
      </PageLayout>
    );
  }

  return (
    // The hand-rolled `<h1>` + subtitle + action row becomes the frame's own
    // title/description/headerRight, so this page's header is the same object as
    // every other route's instead of a lookalike at a different size.
    <ManageFrame>
      <div className="px-4 pt-4 pb-12">
        {loading ? (
          <BuildRowsSkeleton />
        ) : builds.length === 0 ? (
          <EmptyState
            className={arrival}
            icon={Boxes}
            title={t('no-builds-yet', { defaultValue: 'No builds yet' })}
            description={t('no-builds-description', {
              defaultValue: 'Create your first build and share it with the community.',
            })}
            action={
              <Button asChild variant="default">
                <Link to="/create/builds/submit">
                  <Plus aria-hidden /> {t('create-build', { defaultValue: 'Create Build' })}
                </Link>
              </Button>
            }
          />
        ) : (
          <div className={arrival}>
            {builds.map((build) => (
              <div
                key={build.id}
                className="rule-row flex items-center gap-3 py-3"
              >
                {build.thumbnailUrl ? (
                  <img
                    src={build.thumbnailUrl}
                    alt={build.title}
                    className="h-14 w-20 shrink-0 rounded-site-sm object-cover"
                  />
                ) : (
                  <div className="flex h-14 w-20 shrink-0 items-center justify-center rounded-site-sm bg-site-bg-subtle text-lg font-semibold text-site-accent">
                    {build.title[0]?.toUpperCase()}
                  </div>
                )}
                <div className="min-w-0 flex-1">
                  <Link to={`/builds/${build.slug}` as string}>
                    <h3 className="truncate font-semibold text-site-text transition-colors hover:text-site-accent">
                      {build.title}
                    </h3>
                  </Link>
                  <p className="truncate text-sm text-site-text-muted">{build.description}</p>
                  <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-site-text-muted">
                    <Badge
                      variant={
                        build.visibility === 'PUBLIC'
                          ? 'success'
                          : build.visibility === 'UNLISTED'
                            ? 'warning'
                            : 'default'
                      }
                      icon={false}
                    >
                      {build.visibility}
                    </Badge>
                    <span>
                      {t('like-count', { count: build.likeCount, defaultValue_one: '{{count}} like', defaultValue: '{{count}} likes' })}
                    </span>
                    <span>
                      {t('view-count', { count: build.viewCount, defaultValue_one: '{{count}} view', defaultValue: '{{count}} views' })}
                    </span>
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <Button asChild variant="ghost" size="icon">
                    <Link
                      to={`/builds/${build.slug}` as string}
                      aria-label={t('view', { defaultValue: 'View' })}
                      title={t('view', { defaultValue: 'View' })}
                    >
                      <Eye aria-hidden />
                    </Link>
                  </Button>
                  <Button asChild variant="ghost" size="icon">
                    <Link
                      to="/create/builds/$slug/insights"
                      params={{ slug: build.slug }}
                      aria-label={t('link', { ns: 'build-insights', defaultValue: 'Insights' })}
                      title={t('link', { ns: 'build-insights', defaultValue: 'Insights' })}
                    >
                      <ChartColumn aria-hidden />
                    </Link>
                  </Button>
                  <Button asChild variant="ghost" size="icon">
                    <Link
                      to="/create/builds/submit"
                      search={{ edit: build.id }}
                      aria-label={t('edit', { defaultValue: 'Edit' })}
                      title={t('edit', { defaultValue: 'Edit' })}
                    >
                      <Edit aria-hidden />
                    </Link>
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon"
                    onClick={() => handleDelete(build)}
                    loading={deleting === build.id}
                    loadingText={<></>}
                    className="text-site-danger hover:text-site-danger"
                    aria-label={t('delete', { defaultValue: 'Delete' })}
                    title={t('delete', { defaultValue: 'Delete' })}
                  >
                    <Trash2 aria-hidden />
                  </Button>
                </div>
              </div>
            ))}
          </div>
        )}
      </div>
    </ManageFrame>
  );
}

/** The page's header, the same in every state that is not signed out. */
function ManageFrame({ children }: { children?: React.ReactNode }) {
  const { t } = useTranslation('user-builds');
  return (
    <PageLayout
      title={t('my-builds', { defaultValue: 'My Builds' })}
      description={t('manage-subtitle', { defaultValue: 'Manage your published and draft builds' })}
      backTo="/create/builds"
      wide
      headerRight={
        <Button asChild variant="default">
          <Link to="/create/builds/submit">
            <Plus aria-hidden /> {t('new-build', { defaultValue: 'New Build' })}
          </Link>
        </Button>
      }
    >
      {children}
    </PageLayout>
  );
}

/** Three build rows before the list lands: the thumbnail, title, description and meta lines, the four action slots. */
function BuildRowsSkeleton() {
  return (
    <div aria-busy="true">
      {[0, 1, 2].map((i) => (
        <div key={i} aria-hidden className="rule-row flex items-center gap-3 py-3">
          <Skeleton className="h-14 w-20 shrink-0 rounded-site-sm" />
          <div className="min-w-0 flex-1">
            <SkeletonText variant="t-body" widths={[i % 2 ? '9rem' : '12rem']} />
            <div className="flex h-5 items-center">
              <Skeleton className="h-3.5 w-3/5" />
            </div>
            <div className="mt-1 flex h-5 items-center">
              <Skeleton className="h-3 w-32" />
            </div>
          </div>
          <div className="flex items-center gap-2">
            {[0, 1, 2, 3].map((j) => (
              <Skeleton key={j} className="size-9 pointer-coarse:size-11" />
            ))}
          </div>
        </div>
      ))}
    </div>
  );
}

function ManageBuildsPage() {
  return (
    <ArrivalSuspense
      fallback={
        <ManageFrame>
          <div className="px-4 pt-4 pb-12">
            <BuildRowsSkeleton />
          </div>
        </ManageFrame>
      }
    >
      <ManageContent />
    </ArrivalSuspense>
  );
}

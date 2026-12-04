/**
 * Admin → Library Albums. List + create albums; each links to its manager where
 * media is bulk-uploaded. Admin-gated by the parent /_site/admin route.
 */

import { useRefusalText } from '@/components/errors/useRefusalText';
import { useEffect, useState } from 'react';
import { createFileRoute, Link, useNavigate } from '@tanstack/react-router';
import { Images, Plus, Video } from 'lucide-react';
import { toast } from '@/lib/toast';
import { useTranslation } from 'react-i18next';
import { AdminBody } from '@/components/admin/AdminBody';
import { PageLayout } from '@/components/feed/PageLayout';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { EmptyState } from '@/components/ui/empty-state';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { api } from '@/lib/contract/client';
import { adminAlbumCreate, adminAlbumsList } from '@/lib/admin/albums.contract';
import { orFallback } from '@/lib/errors/settle';

export const Route = createFileRoute('/_site/admin/albums/')({
  head: () => ({ meta: [{ title: 'Library Albums | Admin' }] }),
  component: AdminAlbumsPage,
});

type AdminSlide = { id: string; type: string; position: number; thumb: string; src: string };
type AdminAlbum = {
  id: string;
  slug: string;
  title: string;
  description: string;
  position: number;
  slides: AdminSlide[];
};

function AdminAlbumsPage() {
  const { t } = useTranslation('admin');
  const refusalText = useRefusalText();
  const navigate = useNavigate();
  const [albums, setAlbums] = useState<AdminAlbum[]>([]);
  const [loading, setLoading] = useState(true);
  const [title, setTitle] = useState('');
  const [creating, setCreating] = useState(false);
  const arrival = useArrival(!loading);

  useEffect(() => {
    let active = true;
    (async () => {
      const data = await orFallback(api(adminAlbumsList), null, { source: 'route:admin-albums' });
      if (active && data?.albums) setAlbums(data.albums as AdminAlbum[]);
      if (active) setLoading(false);
    })();
    return () => {
      active = false;
    };
  }, []);

  async function createAlbum(e: React.FormEvent) {
    e.preventDefault();
    const trimmed = title.trim();
    if (!trimmed) return;
    setCreating(true);
    try {
      const data = await api(adminAlbumCreate, { body: { title: trimmed } }).catch((e: unknown) => {
        throw new Error(
          refusalText.maybe(e) || t('album-create-failed', { defaultValue: 'Failed to create album' }),
        );
      });
      toast.success(
        t('album-created', {
          title: data.album.title,
          defaultValue: 'Created "{{title}}". Now upload media.',
        }),
      );
      // Straight to the manager so the admin can upload all images afterwards.
      navigate({ to: '/admin/albums/$id', params: { id: data.album.id } });
    } catch (err) {
      toast.error(
        err instanceof Error
          ? err.message
          : t('album-create-failed', { defaultValue: 'Failed to create album' }),
      );
    } finally {
      setCreating(false);
    }
  }

  return (
    <PageLayout
      title={t('albums-title', { defaultValue: 'Library Albums' })}
      backTo="/admin"
      description={t('albums-intro', {
        defaultValue:
          'Create an album, then bulk-upload photos and videos. Images are compressed to WebP and videos transcoded before being stored in object storage.',
      })}
      backLabel={t('back-to-admin', { defaultValue: 'Back to admin' })}
      wide
    >
      <AdminBody>
        {/* Create — a singular action panel gets the L2 glass pane. */}
        <form onSubmit={createAlbum} className="flex flex-col gap-2 sm:flex-row sm:items-center">
          <Input aria-label={t('field-new-album-title', { defaultValue: 'New album title' })}
            type="text"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder={t('album-title-placeholder', { defaultValue: 'New album title…' })}
            maxLength={120}
            className="sm:flex-1"
          />
          <Button type="submit" loading={creating} disabled={!title.trim()} className="shrink-0">
            <Plus aria-hidden="true" /> {t('create-album', { defaultValue: 'Create album' })}
          </Button>
        </form>

        {loading ? (
          // Six cards (whole rows at two and three columns), each the real card's cover and its three caption lines.
          <div
            className="grid grid-cols-2 gap-3 sm:grid-cols-3"
            role="status"
            aria-label={t('albums-loading', { defaultValue: 'Loading albums' })}
          >
            {Array.from({ length: 6 }, (_, i) => (
              <div key={i} aria-hidden className="flex min-w-0 flex-col">
                <Skeleton className="aspect-4/3 w-full rounded-site" />
                <div className="flex flex-col gap-1 py-2">
                  <SkeletonText variant="t-body" widths={['70%']} />
                  <SkeletonText variant="t-meta" widths={['85%']} />
                  <SkeletonText variant="t-meta" widths={['40%']} />
                </div>
              </div>
            ))}
          </div>
        ) : albums.length === 0 ? (
          <EmptyState
            className={arrival}
            icon={Images}
            title={t('albums-empty', { defaultValue: 'No albums yet' })}
            description={t('albums-empty-hint', {
              defaultValue: 'Create one above to get started.',
            })}
          />
        ) : (
          <div className={cn('grid grid-cols-2 gap-3 sm:grid-cols-3', arrival)}>
            {albums.map((album) => {
              const cover = album.slides[0]?.thumb;
              const images = album.slides.filter((s) => s.type === 'image').length;
              const videos = album.slides.length - images;
              return (
                <Link
                  key={album.id}
                  to="/admin/albums/$id"
                  params={{ id: album.id }}
                  className="group flex min-w-0 flex-col"
                >
                  <div className="aspect-4/3 w-full overflow-hidden rounded-site border border-site-border bg-site-bg-subtle">
                    {cover ? (
                      <img
                        src={cover}
                        alt=""
                        loading="lazy"
                        className="h-full w-full object-cover"
                      />
                    ) : (
                      <div className="flex h-full w-full items-center justify-center text-site-text-muted">
                        <Images className="size-8" aria-hidden="true" />
                      </div>
                    )}
                  </div>
                  <div className="flex flex-col gap-1 py-2">
                    <span className="t-body truncate font-semibold text-site-text group-hover:underline">
                      {album.title}
                    </span>
                    <span className="truncate font-mono t-meta">/library/albums/{album.slug}</span>
                    <span className="flex items-center gap-3 t-meta">
                      <span className="inline-flex items-center gap-1.5">
                        <Images className="size-3" aria-hidden="true" /> {images}
                      </span>
                      <span className="inline-flex items-center gap-1.5">
                        <Video className="size-3" aria-hidden="true" /> {videos}
                      </span>
                    </span>
                  </div>
                </Link>
              );
            })}
          </div>
        )}
      </AdminBody>
    </PageLayout>
  );
}

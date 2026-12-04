/**
 * Admin → manage one album: edit meta, bulk-upload media (many files at once,
 * with per-item progress + retry), reorder slides, delete slides, delete the
 * album. Admin-gated by the parent /_site/admin route.
 */

import { useRefusalText } from '@/components/errors/useRefusalText';
import { useEffect, useMemo, useState } from 'react';
import { createFileRoute, useNavigate } from '@tanstack/react-router';
import { Play, Trash2 } from 'lucide-react';
import { toast } from '@/lib/toast';
import { useTranslation } from 'react-i18next';
import { AdminBody } from '@/components/admin/AdminBody';
import { PageLayout } from '@/components/feed/PageLayout';
import { AlbumUploader, type AdminSlide } from '@/components/library/AlbumUploader';
import { useConfirm } from '@/components/ui/confirm-dialog';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Textarea } from '@/components/ui/textarea';
import { EmptyState } from '@/components/ui/empty-state';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';
import { api } from '@/lib/contract/client';
import {
  adminAlbumDelete,
  adminAlbumPatch,
  adminAlbumReorder,
  adminAlbumsList,
} from '@/lib/admin/albums.contract';
import { deleteAdminAlbumSlideApi } from '@/lib/admin/admin-ops.contract';
import { useArrival } from '@/components/ui/arrive';
import { orFallback } from '@/lib/errors/settle';

export const Route = createFileRoute('/_site/admin/albums/$id')({
  head: () => ({ meta: [{ title: 'Manage Album | Admin' }] }),
  component: ManageAlbumPage,
});

type AdminAlbum = {
  id: string;
  slug: string;
  title: string;
  description: string;
  position: number;
  slides: AdminSlide[];
};

function ManageAlbumPage() {
  const { t } = useTranslation('admin');
  const refusalText = useRefusalText();
  const { id } = Route.useParams();
  const navigate = useNavigate();
  const confirm = useConfirm();

  const [album, setAlbum] = useState<AdminAlbum | null>(null);
  const [loading, setLoading] = useState(true);
  const arrival = useArrival(!loading);
  const [title, setTitle] = useState('');
  const [description, setDescription] = useState('');
  const [saving, setSaving] = useState(false);
  const [dragIndex, setDragIndex] = useState<number | null>(null);

  async function load() {
    const data = await orFallback(api(adminAlbumsList), null, { source: 'route:admin-album' });
    if (data) {
      const found = (data.albums as AdminAlbum[] | undefined)?.find((a) => a.id === id) ?? null;
      setAlbum(found);
      if (found) {
        setTitle(found.title);
        setDescription(found.description);
      }
    }
    setLoading(false);
  }

  useEffect(() => {
    void load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [id]);

  const slides = album?.slides ?? [];
  const dirty = useMemo(
    () => album != null && (title.trim() !== album.title || description !== album.description),
    [album, title, description],
  );

  async function saveMeta() {
    if (!album || !title.trim()) return;
    setSaving(true);
    try {
      const data = await api(adminAlbumPatch, {
        params: { id: album.id },
        body: { title: title.trim(), description },
      }).catch((e: unknown) => {
        throw new Error(refusalText.maybe(e) || t('album-save-failed', { defaultValue: 'Save failed' }));
      });
      setAlbum((prev) =>
        prev ? { ...prev, title: data.album.title, description: data.album.description } : prev,
      );
      toast.success(t('album-saved', { defaultValue: 'Saved.' }));
    } catch (err) {
      toast.error(
        err instanceof Error
          ? err.message
          : t('album-save-failed', { defaultValue: 'Save failed' }),
      );
    } finally {
      setSaving(false);
    }
  }

  // Append freshly-uploaded slides as the uploader finishes each one.
  function onUploaded(created: AdminSlide[]) {
    setAlbum((prev) => (prev ? { ...prev, slides: [...prev.slides, ...created] } : prev));
  }

  async function deleteSlide(slideId: string) {
    if (!album) return;
    const prev = album.slides;
    setAlbum({ ...album, slides: prev.filter((s) => s.id !== slideId) });
    const ok = await api(deleteAdminAlbumSlideApi, { params: { id: album.id, slideId } }).then(
      () => true,
      () => false,
    );
    if (!ok) {
      setAlbum((a) => (a ? { ...a, slides: prev } : a));
      toast.error(t('slide-delete-failed', { defaultValue: 'Failed to delete slide.' }));
    }
  }

  async function persistOrder(next: AdminSlide[]) {
    if (!album) return;
    setAlbum({ ...album, slides: next });
    const ok = await api(adminAlbumReorder, {
      params: { id: album.id },
      body: { ids: next.map((s) => s.id) },
    }).then(
      () => true,
      () => false,
    );
    if (!ok) {
      toast.error(t('order-save-failed', { defaultValue: 'Failed to save order.' }));
      void load();
    }
  }

  function onDrop(targetIndex: number) {
    if (dragIndex === null || dragIndex === targetIndex) return;
    const next = [...slides];
    const [moved] = next.splice(dragIndex, 1);
    next.splice(targetIndex, 0, moved);
    setDragIndex(null);
    void persistOrder(next);
  }

  async function deleteAlbum() {
    if (!album) return;
    if (
      !(await confirm({
        title: t('album-delete-confirm', {
          title: album.title,
          defaultValue: 'Delete album "{{title}}"?',
        }),
        description: t('album-delete-desc', {
          count: album.slides.length,
          defaultValue_one: 'The 1 item will be removed. This cannot be undone.',
          defaultValue: 'All {{count}} items will be removed. This cannot be undone.',
        }),
        danger: true,
      }))
    )
      return;
    const ok = await api(adminAlbumDelete, { params: { id: album.id } }).then(
      () => true,
      () => false,
    );
    if (ok) {
      toast.success(t('album-deleted', { defaultValue: 'Album deleted.' }));
      navigate({ to: '/admin/albums' });
    } else {
      toast.error(t('album-delete-failed', { defaultValue: 'Failed to delete album.' }));
    }
  }

  if (!loading && !album) {
    return (
      <PageLayout
        title={t('manage-album', { defaultValue: 'Manage Album' })}
        backTo="/admin/albums"
        backLabel={t('back-to-albums', { defaultValue: 'All albums' })}
        wide
      >
        <AdminBody width="narrow" className={arrival}>
          <EmptyState title={t('album-not-found', { defaultValue: 'Album not found.' })} />
        </AdminBody>
      </PageLayout>
    );
  }

  // While the album loads the form is its real self, disabled: the fields, the uploader (the album id is in the URL)
  // and the delete action. Only the slug and the slides wait.
  return (
    <PageLayout
      title={album?.title ?? t('manage-album', { defaultValue: 'Manage Album' })}
      backTo="/admin/albums"
      backLabel={t('back-to-albums', { defaultValue: 'All albums' })}
      wide
    >
      <AdminBody width="narrow">
        {/* Album details: fields on the page gutter. */}
        <div className="relative flex flex-col gap-3">
          <Input aria-label={t('album-title-label', { defaultValue: 'Album title' })}
            type="text"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            maxLength={120}
            disabled={!album}
            placeholder={t('album-title-label', { defaultValue: 'Album title' })}
            className="font-semibold"
          />
          <Textarea aria-label={t('field-album-description', { defaultValue: 'Album description' })}
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            placeholder={t('album-description-placeholder', {
              defaultValue: 'Description (shown on the card + share preview)…',
            })}
            rows={2}
            maxLength={2000}
            disabled={!album}
          />
          <div className="flex flex-wrap items-center gap-3">
            <Button
              onClick={saveMeta}
              loading={saving}
              disabled={!dirty || !title.trim()}
              size="sm"
            >
              {t('save-details', { defaultValue: 'Save details' })}
            </Button>
            {album ? (
              <span className={`t-meta min-w-0 break-all ${arrival ?? ''}`}>/library/albums/{album.slug}</span>
            ) : (
              <SkeletonText variant="t-meta" widths={['12rem']} />
            )}
          </div>
        </div>

        <AlbumUploader albumId={album?.id ?? id} onUploaded={onUploaded} />

        {!album ? (
          <div
            className="flex flex-col gap-3"
            role="status"
            aria-label={t('album-loading', { defaultValue: 'Loading the album' })}
          >
            <SkeletonText variant="t-body" widths={['12rem']} />
            <div aria-hidden className="grid grid-cols-3 gap-2 sm:grid-cols-4 md:grid-cols-5">
              {Array.from({ length: 10 }, (_, i) => (
                <Skeleton key={i} className="aspect-square w-full" />
              ))}
            </div>
          </div>
        ) : null}

        {slides.length > 0 && (
          <div className="flex flex-col gap-3">
            <p className="t-body text-site-text-muted">
              {t('slides-count-reorder', {
                count: slides.length,
                defaultValue_one: '{{count}} item · drag to reorder',
                defaultValue: '{{count}} items · drag to reorder',
              })}
            </p>
            <div className={`grid grid-cols-3 gap-2 sm:grid-cols-4 md:grid-cols-5 ${arrival ?? ''}`}>
              {slides.map((slide, index) => (
                <div
                  key={slide.id}
                  className={`group relative aspect-square overflow-hidden rounded-site-sm ${
                    dragIndex === index ? 'opacity-50 ring-2 ring-site-accent' : ''
                  }`}
                  draggable
                  onDragStart={() => setDragIndex(index)}
                  onDragOver={(e) => e.preventDefault()}
                  onDrop={() => onDrop(index)}
                  onDragEnd={() => setDragIndex(null)}
                >
                  <img
                    src={slide.thumb}
                    alt=""
                    loading="lazy"
                    draggable={false}
                    className="h-full w-full cursor-grab object-cover active:cursor-grabbing"
                  />
                  {slide.type === 'video' && (
                    <span className="absolute left-2 top-2 flex size-5 items-center justify-center rounded-full bg-site-media-scrim-strong text-site-media-ink">
                      <Play className="size-3" aria-hidden="true" />
                    </span>
                  )}
                  <button
                    type="button"
                    onClick={() => deleteSlide(slide.id)}
                    aria-label={t('delete-slide', {
                      type: slide.type,
                      index: index + 1,
                      defaultValue: 'Delete {{type}} {{index}}',
                    })}
                    // Always visible on touch (no hover); softens in on hover on pointer devices.
                    className="absolute right-2 top-2 flex size-7 items-center justify-center rounded-full bg-site-media-scrim-strong text-site-media-ink transition-colors hover:bg-site-danger sm:opacity-70 sm:group-hover:opacity-100"
                  >
                    <Trash2 className="size-3" aria-hidden="true" />
                  </button>
                </div>
              ))}
            </div>
          </div>
        )}

        {/* Danger zone */}
        <div className="flex justify-end border-t border-site-border pt-4 first:border-t-0 first:pt-0">
          <Button variant="danger" onClick={deleteAlbum} disabled={!album}>
            <Trash2 aria-hidden="true" /> {t('delete-album', { defaultValue: 'Delete album' })}
          </Button>
        </div>
      </AdminBody>
    </PageLayout>
  );
}

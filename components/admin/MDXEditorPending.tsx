import { createPortal } from 'react-dom';
import { useTranslation } from 'react-i18next';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';

/**
 * While the blog editor's chunk loads (`/admin/blog/new` and `/admin/blog/$slug/edit`): the editor's own frame, so the
 * page is the editor from the first frame and only its fields wait. It used to be a 32px spinner centred in the shell,
 * which the full-screen editor then replaced wholesale.
 *
 * The same portalled takeover as `MDXEditor` (see the comment there for why it portals): the 4rem chrome bar with the
 * real title, then the Metadata pane beside the preview pane. Nothing here is interactive; the controls are blocks of
 * their size. Kept free of the editor's imports so the fallback costs nothing to load.
 */
export function MDXEditorPending({ title }: { title?: string }) {
  const { t } = useTranslation('c-admin');
  if (typeof document === 'undefined') return null;
  return createPortal(
    <div
      role="status"
      aria-label={t('editor-loading', { defaultValue: 'Opening the editor' })}
      className="fixed inset-0 z-50 flex flex-col overflow-hidden bg-site-bg"
    >
      <div className="surface-chrome flex h-16 w-full shrink-0 items-center justify-between gap-3 px-4 lg:px-6">
        <div className="flex min-w-0 items-center gap-3">
          <Skeleton aria-hidden className="h-9 w-28 pointer-coarse:h-11" />
          <div className="hidden h-4 w-px bg-site-border md:block" aria-hidden />
          <span className="t-body hidden max-w-48 truncate font-semibold text-site-text sm:inline md:max-w-xs">
            {title ??
              t('new-blog-post', {
                defaultValue: 'New Blog Post',
              })}
          </span>
        </div>
        <div aria-hidden className="flex shrink-0 items-center gap-2">
          <Skeleton className="h-9 w-24 pointer-coarse:h-11" />
          <Skeleton className="h-9 w-24 pointer-coarse:h-11" />
        </div>
      </div>
      <div aria-hidden className="flex min-h-0 w-full flex-1">
        <div className="flex min-h-0 flex-1 flex-col gap-4 p-4 lg:p-6">
          <h2 className="t-heading text-site-text">
            {t('metadata', {
              defaultValue: 'Metadata',
            })}
          </h2>
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            {Array.from({ length: 4 }, (_, i) => (
              <div key={i} className="space-y-2">
                <SkeletonText variant="t-label" widths={['5rem']} />
                <Skeleton className="h-10 w-full" />
              </div>
            ))}
          </div>
          <div className="space-y-2">
            <SkeletonText variant="t-label" widths={['6rem']} />
            <Skeleton className="h-24 w-full" />
          </div>
        </div>
        <div className="hidden min-h-0 flex-1 border-s border-site-border p-4 lg:block lg:p-6">
          <SkeletonText variant="t-heading" widths={['50%']} />
          <SkeletonText variant="t-body" lines={4} widths={['95%', '90%', '92%', '60%']} className="mt-4" />
        </div>
      </div>
    </div>,
    document.body,
  );
}

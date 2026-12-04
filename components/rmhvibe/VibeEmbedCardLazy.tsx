import { lazy } from 'react';
import { useTranslation } from 'react-i18next';
import { ArrivalSuspense } from '@/components/ui/arrive';
import { Skeleton, SkeletonText } from '@/components/ui/skeleton';

// The card, its client module and its runner load only for posts that HAVE a
// vibe — the feed card is in the client entry, so a normal post pays nothing.
const VibeEmbedCard = lazy(() =>
  import('./VibeEmbedCard').then((m) => ({
    default: m.VibeEmbedCard,
  })),
);

/**
 * The card's own frame while its chunk loads and until the vibe's details arrive: the bordered picture box at the
 * poster's 16:10, then the title line beside the Run and Open controls' sizes. The post used to grow by the whole
 * card when it landed (`fallback={null}`, then an empty div until fetched). Lives here, in the entry-side module, so
 * the fallback costs nothing to show; `VibeEmbedCard` draws the same frame while it fetches.
 */
export function VibeEmbedPlaceholder() {
  const { t } = useTranslation('c-rmhvibe');
  return (
    <div
      role="status"
      aria-label={t('vibe-embed-loading', { defaultValue: 'Loading the vibe' })}
      className="mt-3 flex flex-col gap-2"
    >
      <div
        aria-hidden
        className="aspect-[16/10] w-full rounded-site border border-site-border bg-site-bg-subtle"
      />
      <div aria-hidden className="flex items-center justify-between gap-3">
        <SkeletonText variant="t-body" widths={['10rem']} className="min-w-0 flex-1" />
        <div className="flex shrink-0 items-center gap-3">
          <Skeleton className="h-7 w-16 pointer-coarse:h-11" />
          <SkeletonText variant="t-body" widths={['2.5rem']} />
        </div>
      </div>
    </div>
  );
}

export function VibeEmbedCardLazy({ postId }: { postId: string }) {
  return (
    <ArrivalSuspense fallback={<VibeEmbedPlaceholder />}>
      <VibeEmbedCard postId={postId} />
    </ArrivalSuspense>
  );
}

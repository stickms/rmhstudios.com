import { lazy, memo, Suspense, useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { EyeOff } from 'lucide-react';
import { BlurImage } from '@/components/ui/BlurImage';
import { GifEmbed } from '@/components/feed/GifEmbedLazy';
import { AltChip } from '@/components/feed/AltChip';
import { liquidVTName, runLiquidOpen } from '@/lib/view-transition';
import { cn } from '@/lib/utils';

/** Tiles rendered inline; anything past this is summarised as "+N" on the last one. */
const MAX_TILES = 4;

/** The full-screen viewer is its own chunk, fetched as a picture is opened. */
const loadViewer = () => import('./PostImageGrid');
const Lightbox = lazy(() => loadViewer().then((m) => ({ default: m.Lightbox })));

interface FeedMediaProps {
  imageUrls?: string[];
  /** Per-image alt text, aligned by index with `imageUrls` (may be shorter). */
  imageAlts?: string[];
  gifUrl?: string;
  /** The GIF's description (sprint 06 #15); absent = undescribed, announced as "GIF". */
  gifAlt?: string;
  /** Author-flagged sensitive media: covered until the post itself is opened. */
  sensitive?: boolean;
  /** The feed's first post: its picture is above the fold, so it loads eagerly at high priority (LCP). */
  priority?: boolean;
  /** The first picture's `view-transition-name`, so it morphs into the post page's picture (`postMediaVTName`). */
  heroName?: string;
  /** Wrap the GIF in a link to its source. Off in the home row, which is itself one link (no anchor in an anchor). */
  linkGif?: boolean;
  /** The block's gutter above it; `mt-4` (16px) under a post's text, so the words and the picture read as two things (owner, 2026-12-15). */
  className?: string;
}

/**
 * Post media wherever a post is listed, at ONE height (owner, 2026-12-14: "enforce a constant image height in the feed
 * ... images can be clicked to full-screen modal it"; and "profile posts on a profile page dont adhere to media height
 * restrictions"). The home row (FeedRow) and the post card (RMHarkCard: profile, thread, community, tag, series, related
 * and explore lists) both draw their pictures here, so there is one set of rules (feed/media.css) and no second copy.
 * Every picture block is `--feed-media-h` tall, whatever the pictures' shapes and whether they have loaded: the frame
 * is drawn from the first paint with a still skeleton in each tile, the pictures fill their tiles (cover) and fade in
 * over it, and nothing below the row ever moves. One picture fills the frame; two sit side by side; three are one tall
 * and two stacked; four are a 2×2.
 *
 * Each tile is a button above the row's stretch link (`.lq-post__hit`) or the card's own click: it opens the full-screen
 * viewer at that picture (the post page's `Lightbox`, a separate chunk) and the rest of the row still opens the post.
 *
 * Sensitive media is not blurred (R1, B2: no filter on the site tier) and is not fetched either: the frame holds a solid
 * cover with a static label, at the same height, and the picture never loads until the post is opened. The card wraps
 * this in `SensitiveMedia` instead, whose press-to-reveal cover takes the same frame.
 */
export const FeedMedia = memo(function FeedMedia({
  imageUrls,
  imageAlts,
  gifUrl,
  gifAlt,
  sensitive,
  priority = false,
  heroName,
  linkGif = false,
  className = 'mt-4',
}: FeedMediaProps) {
  const { t } = useTranslation('feed');
  const [open, setOpen] = useState<number | null>(null);
  const vtBase = useId();
  const vtName = (i: number) => liquidVTName('img', `${vtBase}-${i}`);

  const urls = imageUrls ?? [];
  if (urls.length === 0 && !gifUrl) return null;

  const tiles = urls.slice(0, MAX_TILES);
  const overflow = urls.length - tiles.length;

  if (sensitive) {
    return (
      <div className={cn('feed-media__frame feed-media__frame--cover', className)}>
        <EyeOff className="size-4" aria-hidden />
        {t('sensitive-content', { defaultValue: 'Sensitive content' })}
      </div>
    );
  }

  return (
    <div className={className || undefined}>
      {gifUrl && (
        <GifEmbed
          url={gifUrl}
          gifAlt={gifAlt ?? null}
          linked={linkGif}
          className="feed-media__frame feed-media__gif"
        />
      )}
      {tiles.length > 0 && (
        <div className="feed-media__frame feed-media__grid" data-count={tiles.length}>
          {tiles.map((url, i) => {
            const alt = imageAlts?.[i]?.trim() || undefined;
            const more = i === tiles.length - 1 && overflow > 0;
            return (
              // ui-handrolled-ok: the whole picture is the button (an image tile); no primitive wraps media
              <button
                key={url}
                type="button"
                className="feed-media__tile"
                style={heroName && i === 0 ? { viewTransitionName: heroName } : undefined}
                aria-label={
                  alt
                    ? t('open-image-described', { alt, defaultValue: 'Open image: {{alt}}' })
                    : t('open-image', { defaultValue: 'Open image' })
                }
                onClick={(e) => {
                  // The tile sits over the row's link to the post: the picture opens here, not the post.
                  e.preventDefault();
                  e.stopPropagation();
                  runLiquidOpen(e.currentTarget, vtName(i), () => setOpen(i), loadViewer);
                }}
              >
                <BlurImage
                  src={url}
                  alt={alt ?? ''}
                  fit="cover"
                  priority={priority && i === 0}
                  width={tiles.length === 1 ? 800 : 400}
                  // Two pixels to the point are all an eye tells apart: a phone of three asks for a third of the bytes.
                  sizes={
                    tiles.length === 1
                      ? '(max-width: 34rem) and (min-resolution: 3dppx) 67vw, (max-width: 34rem) 100vw, 544px'
                      : '(max-width: 34rem) and (min-resolution: 3dppx) 34vw, (max-width: 34rem) 50vw, 272px'
                  }
                  className="absolute inset-0"
                  imgClassName="h-full w-full"
                />
                <AltChip alt={imageAlts?.[i]} />
                {more && (
                  <span className="feed-media__more" aria-hidden>
                    +{overflow}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      )}
      {open !== null && (
        <Suspense>
          <Lightbox
            urls={urls}
            alts={imageAlts}
            index={open}
            vtName={vtName(open)}
            onIndexChange={setOpen}
            onClose={() => setOpen(null)}
          />
        </Suspense>
      )}
    </div>
  );
});

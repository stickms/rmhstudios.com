import { useState, useEffect } from 'react';
import { ArrowUpRight, Globe } from 'lucide-react';
import { useNearViewport } from '@/hooks/useNearViewport';
import { ArchivedCopyLabel } from '@/components/posts-plus/ArchivedCopyLabel';
import { api } from '@/lib/contract/client';
import { ogOembedApi } from '@/lib/unfurl/oembed.contract';
import { hostOf } from '@/lib/unfurl/parse';
import { tidyLinkTitle, titleFromUrl } from '@/lib/unfurl/title';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
import { useSafeHref } from '@/components/safety/SafeLink';
import { LinkPreviewSkeleton } from './LinkPreviewSkeleton';

interface OgData {
  title: string | null;
  description: string | null;
  /** Same-origin image-proxy path. */
  image: string | null;
  /** The site's icon, same-origin: the picture when there is no image. */
  icon?: string | null;
  siteName: string;
  // X11: set when the original is gone and the card points at its Wayback snapshot.
  archivedUrl?: string;
  archivedAt?: string | null;
}

const ogCache = new Map<string, OgData | null>();

interface LinkPreviewProps {
  url: string;
  className?: string;
  /**
   * Called when the link cannot be drawn as a card at all (not an http(s) URL), so the post keeps its link in the text.
   * A page that could not be READ still gets a card (its host and a title from its path), so the row never changes
   * height when the answer lands.
   */
  onUnavailable?: () => void;
}

/**
 * The card under a post for its first link (Meniscus, spec decision 7): a pool on the 20px media curve, the only common
 * region inside a post. Words lead: the host (in the body face at the meta size, not mono), the title without the site's
 * name repeated, one line of deck. The page's own `og:image` is a 72px squircle at the inline end, never a full-width
 * marketing picture over the words; a page without one ends in the 44px arrow droplet, never a stand-in thumbnail.
 * Hover deepens the pool.
 */
export function LinkPreview({ url, className = '', onUnavailable }: LinkPreviewProps) {
  // Don't fetch the OG data until the card nears the viewport — a first feed
  // page with many links would otherwise fan out N `/api/oembed` requests during
  // hydration (each one a server-side external fetch). Already-cached URLs skip
  // the observer entirely.
  const { ref, visible } = useNearViewport<HTMLElement>('400px 0px', ogCache.has(url));
  const [data, setData] = useState<OgData | null>(() => ogCache.get(url) ?? null);
  const [loading, setLoading] = useState(() => !ogCache.has(url));
  const [imgError, setImgError] = useState(false);
  const [iconError, setIconError] = useState(false);
  // Steel M9: the card replaces its placeholder block; a cached URL is there on first paint.
  const arrival = useArrival(!loading);

  useEffect(() => {
    if (!visible) return;
    if (ogCache.has(url)) {
      setData(ogCache.get(url) ?? null);
      setLoading(false);
      return;
    }

    setLoading(true);
    let cancelled = false;

    // No retry: a preview is decoration, and the post hides its link while the card is pending. The default GET retry
    // honours a 5xx's Retry-After (up to 60 s), which left a blank box and no link for a minute whenever the origin
    // site refuses our fetch (axios.com answers 403, which /api/oembed reports as 502).
    api(ogOembedApi, { query: { type: 'og', url }, retries: 0 })
      .then((result) => {
        if (cancelled) return;
        ogCache.set(url, result);
        setData(result);
        setLoading(false);
      })
      .catch(() => {
        if (!cancelled) {
          ogCache.set(url, null);
          setData(null);
          setLoading(false);
        }
      });

    return () => {
      cancelled = true;
    };
  }, [visible, url]);

  // The card is a second link to the same destination: it goes through the same denylist / new-domain
  // check as the post's text link, or a flagged site would still be one click away.
  const safeHref = useSafeHref(data?.archivedUrl ?? url);

  const urlHost = hostOf(url);
  useEffect(() => {
    if (!urlHost) onUnavailable?.();
  }, [urlHost, onUnavailable]);

  if (loading) {
    // The ref lives on the placeholder so the observer has a target to watch while the preview is still deferred; it
    // is the compact card's own frame, so most cards land without moving the row.
    return <LinkPreviewSkeleton ref={ref} className={className} />;
  }

  if (!urlHost) return null;

  // A page we could not read (it refused us, it is all script, it has no title) is still a card: the host, its icon
  // from Google's favicon service through our proxy, and a title from the URL's own path.
  const read = !!data && !!(data.title || data.description);
  const host = urlHost || data?.siteName || '';
  const thumb = read && !!data?.image && !imgError;
  const title = read && data?.title ? tidyLinkTitle(data.title, data.siteName, host) : read ? null : titleFromUrl(url);
  const icon = data?.icon ?? `/api/image-proxy?url=${encodeURIComponent(`https://www.google.com/s2/favicons?domain=${urlHost}&sz=64`)}`;
  const description = read ? data?.description : null;

  // One card, Meniscus's link pool: the page's own picture on top when it has one (never a stand-in), then the
  // favicon and host in the muted meta size, the title, one line of description, and a pearl droplet with an arrow
  // at the end, mirrored in RTL.
  return (
    <a
      href={safeHref}
      target="_blank"
      rel="noopener noreferrer"
      onClick={(e) => e.stopPropagation()}
      className={cn('lq-link', className, arrival)}
    >
      <span className="lq-link__text">
        {data?.archivedUrl && <ArchivedCopyLabel archivedAt={data.archivedAt} />}
        <span className="lq-link__host">
          {icon && !iconError ? (
            <img src={icon} alt="" loading="lazy" decoding="async" onError={() => setIconError(true)} />
          ) : (
            <Globe aria-hidden />
          )}
          <bdi>{host}</bdi>
        </span>
        {title && (
          <span dir="auto" className="lq-link__title">
            {title}
          </span>
        )}
        {description && (
          <span dir="auto" className="lq-link__deck">
            {description}
          </span>
        )}
      </span>
      {thumb ? (
        <span className="lq-link__thumb">
          <img
            src={data?.image ?? undefined}
            alt=""
            loading="lazy"
            decoding="async"
            onError={() => setImgError(true)}
          />
        </span>
      ) : (
        <span className="lq-link__go" aria-hidden>
          <ArrowUpRight />
        </span>
      )}
    </a>
  );
}

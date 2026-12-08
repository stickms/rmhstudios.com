import { useState, useEffect } from 'react';
import { ArrowUpRight, Globe } from 'lucide-react';
import { useNearViewport } from '@/hooks/useNearViewport';
import { ArchivedCopyLabel } from '@/components/posts-plus/ArchivedCopyLabel';
import { api } from '@/lib/contract/client';
import { ogOembedApi } from '@/lib/unfurl/oembed.contract';
import { hostOf } from '@/lib/unfurl/parse';
import { useArrival } from '@/components/ui/arrive';
import { cn } from '@/lib/utils';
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
  /** Called once the card turns out to have nothing to show, so the post can keep its link in the text. */
  onUnavailable?: () => void;
}

/**
 * The card under a post for its first link (Meniscus, spec decision 7): a pool on the 20px media curve, the only common
 * region inside a post. A page with an `og:image` shows it on top at 1.91:1 (the Open Graph shape); a page without one
 * is words only, never a stand-in thumbnail. The host is in the body face at the meta size, not mono. Hover deepens the
 * pool.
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

  const empty = !data || (!data.title && !data.description);
  useEffect(() => {
    if (!loading && empty) onUnavailable?.();
  }, [loading, empty, onUnavailable]);

  if (loading) {
    // The ref lives on the placeholder so the observer has a target to watch while the preview is still deferred; it
    // is the compact card's own frame, so most cards land without moving the row.
    return <LinkPreviewSkeleton ref={ref} className={className} />;
  }

  if (!data || empty) return null;

  const host = hostOf(url) || data.siteName;
  const large = !!data.image && !imgError;
  const href = data.archivedUrl ?? url;

  // One card, Meniscus's link pool: the page's own picture on top when it has one (never a stand-in), then the
  // favicon and host in the muted meta size, the title, one line of description, and a pearl droplet with an arrow
  // at the end, mirrored in RTL.
  return (
    <a
      href={href}
      target="_blank"
      rel="noopener noreferrer"
      onClick={(e) => e.stopPropagation()}
      className={cn('lq-link', large && 'lq-link--large', className, arrival)}
    >
      {large ? (
        <span className="lq-link__image">
          <img
            src={data.image ?? undefined}
            alt=""
            loading="lazy"
            decoding="async"
            onError={() => setImgError(true)}
          />
        </span>
      ) : null}
      <span className="lq-link__text">
        {data.archivedUrl && <ArchivedCopyLabel archivedAt={data.archivedAt} />}
        <span className="lq-link__host">
          {data.icon && !iconError ? (
            <img src={data.icon} alt="" loading="lazy" decoding="async" onError={() => setIconError(true)} />
          ) : (
            <Globe aria-hidden />
          )}
          <bdi>{host}</bdi>
        </span>
        {data.title && (
          <span dir="auto" className="lq-link__title">
            {data.title}
          </span>
        )}
        {data.description && (
          <span dir="auto" className="lq-link__deck">
            {data.description}
          </span>
        )}
      </span>
      <span className="lq-link__go" aria-hidden>
        <ArrowUpRight />
      </span>
    </a>
  );
}

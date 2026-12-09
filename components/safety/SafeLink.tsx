import { useEffect, useState } from 'react';
import { hostOfUrl, outHref, type LinkRisk } from '@/lib/safety/link-risk';
import { api } from '@/lib/contract/client';
import { linksCheckApi } from '@/lib/safety/safety.contract';

// Module-level batcher: every link on a page asks once, in one request.
const known = new Map<string, LinkRisk>();
const waiting = new Map<string, Array<(r: LinkRisk) => void>>();
let timer: ReturnType<typeof setTimeout> | null = null;

function flush() {
  timer = null;
  const hosts = [...waiting.keys()].slice(0, 20);
  const batch = new Map(hosts.map((h) => [h, waiting.get(h)!]));
  hosts.forEach((h) => waiting.delete(h));
  api(linksCheckApi, {
    body: {
      hosts,
    },
  })
    .catch(
      (): {
        risk: Record<string, LinkRisk>;
      } => ({
        risk: {},
      }),
    )
    .then((d) => {
      for (const [h, cbs] of batch) {
        const risk = d.risk?.[h] ?? 'ok';
        known.set(h, risk);
        cbs.forEach((cb) => cb(risk));
      }
    });
  if (waiting.size > 0) timer = setTimeout(flush, 30);
}

function lookup(host: string, cb: (r: LinkRisk) => void) {
  const hit = known.get(host);
  if (hit) return cb(hit);
  const list = waiting.get(host) ?? [];
  list.push(cb);
  waiting.set(host, list);
  if (!timer) timer = setTimeout(flush, 30);
}

/**
 * The href to render for an external destination in user content: the destination itself once its
 * host is classified as fine, otherwise the /out interstitial. A web address whose host cannot be
 * classified at all (`hostOfUrl` gives null) always goes through /out: failing open there let a
 * denylisted domain be linked directly through a host label `normalizeHost` did not recognise.
 */
export function useSafeHref(href: string): string {
  const host = hostOfUrl(href);
  // Keyed by host, so a classification that lands for a previous href never applies to this one.
  const [checked, setChecked] = useState<{ host: string; risk: LinkRisk } | null>(null);
  useEffect(() => {
    if (host) lookup(host, (risk) => setChecked({ host, risk }));
  }, [host]);
  const risk: LinkRisk = checked && checked.host === host ? checked.risk : 'ok';
  return host !== null && risk === 'ok' ? href : outHref(href);
}

/**
 * An external link in user content. Renders the plain destination first (no
 * layout change, works without JS); once the host is classified, a denylisted
 * or newly seen domain is routed through the /out interstitial instead. A
 * destination whose host cannot be classified goes through /out from the start.
 */
export function SafeLink({
  href,
  className,
  children,
}: {
  href: string;
  className?: string;
  children: React.ReactNode;
}) {
  const safeHref = useSafeHref(href);
  return (
    <a
      href={safeHref}
      target="_blank"
      rel="noopener noreferrer"
      onClick={(e) => e.stopPropagation()}
      className={className}
    >
      {children}
    </a>
  );
}

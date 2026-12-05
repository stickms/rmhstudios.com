/**
 * Explore's index: the landing view of `/explore` with nothing typed. Every kind of place on the site is a hub, and
 * what is in it hangs off it as leaves: games and apps with their art, people with their faces, communities, trending
 * tags, books, writing and the posts people are talking about. It draws as one node graph in the site's own ink, with a
 * numbered index of the hubs beside it.
 *
 * The server lays the graph out (`lib/explore-index.ts`), so this is markup and links only: no state and no effect. One
 * canvas draws the starbursts in depth on top of that (a ref callback loads the flyover's canvas stage). Pointing at or focusing a hub, a leaf or an index row lights its cluster and dims the rest, all in CSS
 * (`explore-index.css`). Every node is a real link in reading order (a hub, then its leaves), so the keyboard and a
 * screen reader get the same index as a list.
 */
import type { CSSProperties, ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { flyCanvas } from '@/components/flyover/canvas/ref';
import {
  TALL_H,
  WIDE_H,
  dustPath,
  spokePath,
  tiePath,
  type ExploreIndexModel,
  type HubId,
  type IndexHub,
  type Point,
} from '@/lib/explore-index';
import './explore-index.css';

type NodeStyle = CSSProperties & Record<'--x' | '--y' | '--tx' | '--ty', number>;

const place = (wide: Point, tall: Point): NodeStyle => ({
  '--x': wide.x,
  '--y': wide.y,
  '--tx': tall.x,
  '--ty': tall.y,
});

/** An internal path renders as a router link; anything else (an off-site entry) as a plain anchor. */
function NodeLink({
  href,
  children,
  ...rest
}: {
  href: string;
  className: string;
  style?: CSSProperties;
  children: ReactNode;
  'data-flip-wide'?: string;
  'data-flip-tall'?: string;
}) {
  // A router link takes its query as `search`, not inside `to` (as `PageLayout`'s back link does).
  const q = href.indexOf('?');
  return href.startsWith('/') ? (
    <Link
      to={(q < 0 ? href : href.slice(0, q)) as string}
      search={q < 0 ? undefined : (Object.fromEntries(new URLSearchParams(href.slice(q + 1))) as never)}
      {...rest}
    >
      {children}
    </Link>
  ) : (
    <a href={href} rel="noopener" {...rest}>
      {children}
    </a>
  );
}

function useHubLabels(): Record<HubId, string> {
  const { t } = useTranslation('site');
  return {
    games: t('explore-index-games', { defaultValue: 'Games' }),
    apps: t('explore-index-apps', { defaultValue: 'Apps' }),
    people: t('explore-index-people', { defaultValue: 'People' }),
    communities: t('explore-index-communities', { defaultValue: 'Communities' }),
    tags: t('explore-index-tags', { defaultValue: 'Trending' }),
    library: t('explore-index-library', { defaultValue: 'Library' }),
    writing: t('explore-index-writing', { defaultValue: 'Writing' }),
    posts: t('explore-index-posts', { defaultValue: 'Posts' }),
  };
}

/** A hub's lines in one layout: its dust (spokes to dots, decoration only) under its spokes to its leaves. */
function Lines({ hub, layout }: { hub: IndexHub; layout: 'wide' | 'tall' }) {
  const dust = dustPath(hub, layout);
  return (
    <svg
      className={`xi-lines xi-lines--${layout}`}
      viewBox={`0 0 1000 ${layout === 'wide' ? WIDE_H : TALL_H}`}
      preserveAspectRatio="none"
      aria-hidden
    >
      <path className="xi-dust" d={dust.lines} />
      <path className="xi-dust__dots" d={dust.dots} />
      <path d={spokePath(hub, layout)} />
    </svg>
  );
}

function Cluster({ hub, label }: { hub: IndexHub; label: string }) {
  return (
    <div className="xi-cluster" data-hub={hub.id}>
      <Lines hub={hub} layout="wide" />
      <Lines hub={hub} layout="tall" />
      <NodeLink href={hub.href} className="xi-node xi-hub" style={place(hub.wide, hub.tall)}>
        <span className="xi-hub__mark" aria-hidden />
        <span className="xi-hub__label">
          {label}
          <span className="xi-hub__count">{hub.count}</span>
        </span>
      </NodeLink>
      {hub.leaves.map((leaf) => (
        <NodeLink
          key={leaf.key}
          href={leaf.href}
          className="xi-node xi-leaf"
          style={place(leaf.wide, leaf.tall)}
          data-flip-wide={leaf.wide.x > 640 ? '' : undefined}
          data-flip-tall={leaf.tall.x > 560 ? '' : undefined}
        >
          {leaf.image ? (
            <img
              className={leaf.round ? 'xi-leaf__pic xi-leaf__pic--round' : 'xi-leaf__pic'}
              src={leaf.image}
              alt=""
              width={22}
              height={22}
              loading="lazy"
              decoding="async"
            />
          ) : (
            <span className="xi-leaf__dot" aria-hidden />
          )}
          <span className="xi-leaf__label">{leaf.title}</span>
        </NodeLink>
      ))}
    </div>
  );
}

export function ExploreIndex({ model }: { model: ExploreIndexModel }) {
  const { t } = useTranslation('site');
  const labels = useHubLabels();
  if (model.hubs.length === 0) return null;
  return (
    <section className="xi" aria-labelledby="explore-index-title" data-fly="index">
      <h2 id="explore-index-title" className="sr-only">
        {t('explore-index-title', { defaultValue: 'Everything on RMH Studios' })}
      </h2>
      {/* The page's name again, set up the side of the index on a wide screen like the title of Shopify's index. The
          page's own <h1> stays the heading; this copy is decoration and is hidden below the wide layout. */}
      <p className="xi-title" aria-hidden="true">
        {t('explore-title', { defaultValue: 'Explore' })}
      </p>
      <ol className="xi-index">
        {model.hubs.map((hub, i) => (
          <li key={hub.id} data-hub={hub.id}>
            <NodeLink href={hub.href} className="xi-index__row">
              <span>{labels[hub.id]}</span>
              <span className="xi-index__num">{String(i + 1).padStart(2, '0')}</span>
            </NodeLink>
          </li>
        ))}
      </ol>
      <nav className="xi-map" aria-label={t('explore-index-map', { defaultValue: 'Map of the site' })}>
        {/* The hubs' starbursts in depth, turning with the scroll (components/flyover/canvas/stage.ts). Until it draws,
            and without script, the SVG dust in each cluster stands in. */}
        <canvas className="xi-canvas" data-fly-canvas="dust" ref={flyCanvas} aria-hidden="true" />
        <svg className="xi-ties xi-lines--wide" viewBox={`0 0 1000 ${WIDE_H}`} preserveAspectRatio="none" aria-hidden>
          <path d={tiePath(model, 'wide')} />
        </svg>
        <svg className="xi-ties xi-lines--tall" viewBox={`0 0 1000 ${TALL_H}`} preserveAspectRatio="none" aria-hidden>
          <path d={tiePath(model, 'tall')} />
        </svg>
        {model.hubs.map((hub) => (
          <Cluster key={hub.id} hub={hub} label={labels[hub.id]} />
        ))}
      </nav>
    </section>
  );
}

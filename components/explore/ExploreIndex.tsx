/**
 * Explore's hero: the landing view of `/explore` with nothing typed, laid out like the base page of
 * shopify.com/editions (fall 2026). The page's name runs up the side, a numbered index of the hubs and the stat cards
 * stand beside it in the theme's ink, and the site's map fills the rest on the edition's navy panel (the `--xw-*`
 * palette in `explore-index.css`, the one place a fixed colour is allowed). Every kind of place on the site is a hub,
 * and what is in it hangs off it as leaves: games and apps with their art, people with their faces, communities,
 * trending tags, books, writing and the posts people are talking about.
 *
 * The server lays the graph out (`lib/explore-index.ts`), so this is markup and links only: no state and no effect. The
 * panel's canvas (`data-xw-canvas="hero"`) is drawn by a ref callback whose stage loads off the critical path
 * (`./web`); until it has drawn, and always without script, the SVG is the web. Pointing at or focusing a hub, a leaf
 * or an index row lights its cluster and dims the rest, all in CSS. With a mouse, and where motion is on, a hub or leaf
 * can be dragged (the stage in `./web`): the web follows it on springs and settles back to this layout. Every node is a
 * real link in reading order (a hub, then its leaves), so the keyboard and a screen reader get the same index as a
 * list. The numbered index is the page's contents: each row jumps to its hub's section (`ExploreSections`), which
 * follows the hero.
 */
import type { CSSProperties, ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { formatCount } from '@/lib/utils';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import {
  HUB_IDS,
  TALL_H,
  WIDE_H,
  dustPath,
  spokePath,
  tiePath,
  type ExploreIndexModel,
  type ExploreStat,
  type HubId,
  type IndexHub,
  type Point,
} from '@/lib/explore-index';
import { webCanvas } from './web/ref';
import './explore-index.css';

type NodeStyle = CSSProperties & Record<'--x' | '--y' | '--tx' | '--ty', number>;

const place = (wide: Point, tall: Point): NodeStyle => ({
  '--x': wide.x,
  '--y': wide.y,
  '--tx': tall.x,
  '--ty': tall.y,
});

/** An internal path renders as a router link; anything else (an off-site entry) as a plain anchor. */
export function NodeLink({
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
  'aria-describedby'?: string;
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

export function useHubLabels(): Record<HubId, string> {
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

/**
 * A hub's lines in one layout: its dust (spokes to dots, decoration only) under its spokes to its leaves. The map shows
 * the whole space; a section of Explore (`ExploreSections`) passes its own class and a view box around the hub, and
 * draws the cluster's marks over the lines (`children`).
 */
export function Lines({
  hub,
  layout,
  className = `xi-lines xi-lines--${layout}`,
  viewBox = `0 0 1000 ${layout === 'wide' ? WIDE_H : TALL_H}`,
  fit = 'meet',
  children,
}: {
  hub: IndexHub;
  layout: 'wide' | 'tall';
  className?: string;
  viewBox?: string;
  fit?: 'meet' | 'slice';
  children?: ReactNode;
}) {
  const dust = dustPath(hub, layout);
  return (
    <svg className={className} viewBox={viewBox} preserveAspectRatio={`xMidYMid ${fit}`} aria-hidden>
      <path className="xi-dust" d={dust.lines} />
      <path className="xi-dust__dots" d={dust.dots} />
      <path d={spokePath(hub, layout)} />
      {children}
    </svg>
  );
}

/** Where a hub's section starts on the page (`ExploreSections`): the target of its row in the index and the rail. */
export const sectionId = (hub: HubId): string => `explore-${hub}`;

/** The section a location hash (`#explore-games`) names, or `''` when it names none. */
export function sectionFromHash(hash: string): string {
  const id = hash.replace(/^#/, '');
  return HUB_IDS.some((hub) => sectionId(hub) === id) ? id : '';
}

/**
 * The hubs as a numbered list, each row a link to the hub's section further down the page (a plain anchor, so it works
 * without script). The hero shows it as its index box; from 1024px `ExploreSections` shows it again as its rail, where
 * the current section's row is marked (`data-current`). The rail is for the pointer only (`echo`): its links leave the
 * tab order, and the rail is hidden from assistive tech, so the keyboard and a screen reader meet the index once.
 */
export function HubIndex({
  model,
  labels,
  echo = false,
  sectionsHref = '',
}: {
  model: ExploreIndexModel;
  labels: Record<HubId, string>;
  echo?: boolean;
  /** The page the sections are on, when it is not this one (the `~` modal links to `/explore#explore-games`). */
  sectionsHref?: string;
}) {
  return (
    <ol className="xi-index">
      {model.hubs.map((hub, i) => (
        <li key={hub.id} data-hub={hub.id} style={{ '--i': i } as CSSProperties}>
          <a href={`${sectionsHref}#${sectionId(hub.id)}`} className="xi-index__row" tabIndex={echo ? -1 : undefined}>
            <span>{labels[hub.id]}</span>
            <span className="xi-index__num">{String(i + 1).padStart(2, '0')}</span>
          </a>
        </li>
      ))}
    </ol>
  );
}

function Cluster({ hub, label }: { hub: IndexHub; label: string }) {
  return (
    <div className="xi-cluster" data-hub={hub.id}>
      <Lines hub={hub} layout="wide" />
      <Lines hub={hub} layout="tall" />
      <NodeLink
        href={hub.href}
        className="xi-node xi-hub"
        style={place(hub.wide, hub.tall)}
        data-flip-wide={hub.wide.x > 800 ? '' : undefined}
        data-flip-tall={hub.tall.x > 600 ? '' : undefined}
      >
        <span className="xi-hub__mark" aria-hidden />
        <span className="xi-hub__label">
          {label} <sup className="xi-hub__count">{formatCount(hub.total)}</sup>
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
            // The picture sits in a small outlined box, as the edition's thumbnails do.
            <span className="xi-leaf__box" aria-hidden>
              <img
                className={leaf.round ? 'xi-leaf__pic xi-leaf__pic--round' : 'xi-leaf__pic'}
                src={leaf.image}
                alt=""
                width={22}
                height={22}
                loading="lazy"
                decoding="async"
              />
            </span>
          ) : (
            <span className="xi-leaf__dot" aria-hidden />
          )}
          <span className="xi-leaf__label">{leaf.title}</span>
        </NodeLink>
      ))}
    </div>
  );
}

/**
 * The stat cards' captions. Each states the real number it was given (no invented figures), grouped as the reader's
 * language writes it ("1,284"); `count` picks the plural.
 */
function useStatCaption(): (stat: ExploreStat) => string {
  const { t } = useTranslation('site');
  const fmt = useLocaleFormat();
  return ({ id, value }) => {
    const formatted = fmt.number(value);
    return id === 'people'
      ? t('explore-stat-people', {
          count: value,
          formatted,
          defaultValue: '{{formatted}} people on RMH',
          defaultValue_one: '{{formatted}} person on RMH',
        })
      : id === 'posts'
        ? t('explore-stat-posts', {
            count: value,
            formatted,
            defaultValue: '{{formatted}} posts this week',
            defaultValue_one: '{{formatted}} post this week',
          })
        : t('explore-stat-games', {
            count: value,
            formatted,
            defaultValue: '{{formatted}} games and apps',
            defaultValue_one: '{{formatted}} game or app',
          });
  };
}

export function ExploreIndex({
  model,
  sectionsHref,
}: {
  model: ExploreIndexModel;
  /** Where the index's rows lead: this page's sections by default, `/explore`'s from the `~` modal. */
  sectionsHref?: string;
}) {
  const { t } = useTranslation('site');
  const labels = useHubLabels();
  const caption = useStatCaption();
  if (model.hubs.length === 0) return null;
  return (
    <section className="xi" aria-labelledby="explore-index-title" data-fly="index">
      {/* The page's name again, set up the side of the hero on a wide screen like the title of the edition's base page,
          and across the top of it on a phone. The page's own <h1> stays the heading; this copy is decoration. */}
      <p className="xi-title" aria-hidden="true">
        {t('explore-title', { defaultValue: 'Explore' })}
      </p>
      <h2 id="explore-index-title" className="xi-kicker">
        {t('explore-index-title', { defaultValue: 'Everything on RMH Studios' })}
      </h2>
      <HubIndex model={model} labels={labels} sectionsHref={sectionsHref} />
      <nav className="xi-map" aria-label={t('explore-index-map', { defaultValue: 'Map of the site' })}>
        {/* Where the web is drawn in the edition's colours (./web). Until it has drawn, and always without script, it is
            an empty, transparent box and the SVG below is the web; once drawn, the map is marked `data-drawn` and the
            SVG is hidden. */}
        <canvas className="xi-canvas" data-xw-canvas="hero" aria-hidden="true" ref={webCanvas(model, 'hero')} />
        <svg className="xi-ties xi-lines--wide" viewBox={`0 0 1000 ${WIDE_H}`} preserveAspectRatio="xMidYMid meet" aria-hidden>
          <path d={tiePath(model, 'wide')} />
        </svg>
        <svg className="xi-ties xi-lines--tall" viewBox={`0 0 1000 ${TALL_H}`} preserveAspectRatio="xMidYMid meet" aria-hidden>
          <path d={tiePath(model, 'tall')} />
        </svg>
        {model.hubs.map((hub) => (
          <Cluster key={hub.id} hub={hub} label={labels[hub.id]} />
        ))}
      </nav>
      {/* The real numbers only: a card for each one the loader knows (lib/explore-stats.server.ts). The caption says
          the number; the large copy of it is for the eye. */}
      {model.stats.length > 0 && (
        <ul className="xi-stats">
          {model.stats.map((stat) => (
            <li key={stat.id} className="xi-stat" data-stat={stat.id}>
              <p className="xi-stat__caption">{caption(stat)}</p>
              <p className="xi-stat__value" aria-hidden="true">
                {formatCount(stat.value)}
              </p>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

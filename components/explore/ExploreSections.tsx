/**
 * Explore's sections: what follows the hero (`ExploreIndex`) on the landing view, one section per hub in the index's
 * order, as the base page of shopify.com/editions (fall 2026) continues below its web. Each section opens on a window
 * onto the web, close on that hub's cluster; then the hub's name in giant outlined type and its things as cards: art
 * tiles for games and apps, people with Follow, communities, trending tags, books, writing and the posts people are
 * talking about. The rows are Explore's own (`components/feed/explore-rows.tsx`, as `ExploreRecommendations` draws
 * them), set in the theme's Editions panels.
 *
 * The window is the edition's navy panel (`--xw-*`, defined once in `explore-index.css`). In it, by default, is a still
 * drawing of the cluster: the hub's lines (`Lines`) seen at the sections' zoom, with its marks. That is all a phone,
 * iOS, a reader who asked for less motion and a browser without script ever see, and it needs no script. On a wide
 * window with motion on, one canvas in a sticky layer behind the sections (`data-xw-canvas="sections"`, drawn by
 * `./web`) flies its camera from hub to hub as each section arrives; once it has drawn, the stills hide and the windows
 * turn clear so the canvas shows through them.
 *
 * From 1024px the hero's numbered index is repeated under "Explore" in the site's sidebar (`ExploreSidebarIndex`), its
 * rows links to the sections for the pointer (the hero's index is the keyboard's and the screen reader's copy);
 * `trackSections` (`./rail`) marks the current one. Each section is a landmark named by its real
 * `h2`; the giant title is decoration (`aria-hidden`), as the hero's vertical title is.
 */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { formatCount } from '@/lib/utils';
import { SECTION_ZOOM, type ExploreIndexModel, type IndexHub } from '@/lib/explore-index';
import { RMHarkCard } from '@/components/feed/RMHarkCard';
import { BookRow, CommunityRow, PersonRow, TrendingTag, WritingRow } from '@/components/feed/explore-rows';
import type {
  DiscoveryBlogPost,
  DiscoveryData,
  DiscoveryOfficialBuild,
  DiscoveryUserBuild,
} from '@/components/feed/ExploreRecommendations';
import { HubIndex, Lines, NodeLink, sectionId, useHubLabels } from './ExploreIndex';
import { SidebarLocal, SidebarLocalRoom } from '@/components/shell/sidebar-slot';
import { trackSections } from './rail';
import { webCanvas } from './web/ref';
import './explore-sections.css';

/** The span of the wide space a still drawing shows across its width: the sections' zoom, as the canvas's camera. */
const SPAN = 1000 / SECTION_ZOOM;

/**
 * A hub's cluster, still, as the window shows it once the camera has arrived: the hub's lines (`Lines`) in a view box
 * centred on it, with the hub's square, a dot for each leaf with no picture and an outlined box for each one with a
 * picture, in the web's units. The box is `SPAN` wide and twice as tall, and `slice` fills the window with it, so on any
 * window up to twice as tall as wide the span fits the width, as the canvas's camera fits it (`projection`).
 */
function Still({ hub }: { hub: IndexHub }) {
  const { x, y } = hub.wide;
  return (
    <Lines
      hub={hub}
      layout="wide"
      className="xi-lines xs-still"
      viewBox={`${x - SPAN / 2} ${y - SPAN} ${SPAN} ${2 * SPAN}`}
      fit="slice"
    >
      {hub.leaves.map((leaf) =>
        leaf.image ? (
          <rect
            key={leaf.key}
            className="xs-still__box"
            x={leaf.wide.x - 3.5}
            y={leaf.wide.y - 3.5}
            width={7}
            height={7}
          />
        ) : (
          <circle key={leaf.key} className="xs-still__dot" cx={leaf.wide.x} cy={leaf.wide.y} r={1.6} />
        ),
      )}
      <rect className="xs-still__hub" x={x - 2.5} y={y - 2.5} width={5} height={5} />
    </Lines>
  );
}

/** A game, an app or a build: its art in an outlined box, its name under it. */
function ArtTile({ href, title, image, meta }: { href: string; title: string; image?: string | null; meta?: string }) {
  return (
    <NodeLink href={href} className="xs-art">
      <span className="xs-art__box" aria-hidden>
        {image ? (
          <img className="xs-art__pic" src={image} alt="" width={160} height={160} loading="lazy" decoding="async" />
        ) : null}
      </span>
      <span className="xs-art__title" dir="auto">
        {title}
      </span>
      {meta ? <span className="xs-art__meta">{meta}</span> : null}
    </NodeLink>
  );
}

interface SectionsData {
  /** Every game and app the web already shows (their links), so a build that is one of them is not shown twice. */
  catalog: ReadonlySet<string>;
  discovery?: DiscoveryData | null;
  officialBuilds: DiscoveryOfficialBuild[];
  userBuilds: DiscoveryUserBuild[];
  blogPosts: DiscoveryBlogPost[];
}

/** A section's things, as cards. Where the discovery payload is missing, the hub's own leaves stand in as plain links. */
function Cards({ hub, data }: { hub: IndexHub; data: SectionsData }) {
  const { t } = useTranslation('site');
  const { catalog, discovery: d, officialBuilds, userBuilds, blogPosts } = data;
  const leaves = (
    <ul className="xs-cards">
      {hub.leaves.map((leaf) => (
        <li key={leaf.key} className="xs-card">
          <NodeLink href={leaf.href} className="xs-card__link">
            <span dir="auto">{leaf.title}</span>
          </NodeLink>
        </li>
      ))}
    </ul>
  );
  const list = <T,>(items: T[], key: (item: T) => string, row: (item: T) => ReactNode) =>
    items.length === 0 ? (
      leaves
    ) : (
      <ul className="xs-cards">
        {items.map((item) => (
          <li key={key(item)} className="xs-card">
            {row(item)}
          </li>
        ))}
      </ul>
    );

  switch (hub.id) {
    case 'games':
    case 'apps': {
      // The catalog's art (the hub's leaves), then, under Apps, the builds the column also has: the official ones not
      // already shown, and the community's.
      const official = hub.id === 'apps' ? officialBuilds.filter((b) => !catalog.has(b.href)) : [];
      const community = hub.id === 'apps' ? userBuilds : [];
      return (
        <ul className="xs-cards xs-cards--art">
          {hub.leaves.map((leaf) => (
            <li key={leaf.key}>
              <ArtTile href={leaf.href} title={leaf.title} image={leaf.image} />
            </li>
          ))}
          {official.map((b) => (
            <li key={`official:${b.id}`}>
              <ArtTile
                href={b.href}
                title={b.title}
                image={b.thumbnailUrl}
                meta={b.status || t('explore-section-official-build', { defaultValue: 'Official build' })}
              />
            </li>
          ))}
          {community.map((b) => (
            <li key={`build:${b.id}`}>
              <ArtTile
                href={`/builds/${b.slug}`}
                title={b.title}
                image={b.thumbnailUrl}
                meta={t('explore-section-community-build', { defaultValue: 'Community build' })}
              />
            </li>
          ))}
        </ul>
      );
    }
    case 'people':
      return list(
        d?.suggestedUsers ?? [],
        (u) => u.id,
        (u) => <PersonRow user={u} />,
      );
    case 'communities':
      return list(
        d?.communities ?? [],
        (c) => c.id,
        (c) => <CommunityRow community={c} />,
      );
    case 'tags':
      return list(
        d?.trendingTags ?? [],
        (tag) => tag.tag,
        (tag) => <TrendingTag tag={tag} />,
      );
    case 'library':
      return list(
        d?.libraryDocs ?? [],
        (doc) => doc.id,
        (doc) => <BookRow doc={doc} />,
      );
    case 'writing':
      return list(
        blogPosts,
        (p) => p.slug,
        (p) => <WritingRow post={p} />,
      );
    case 'posts':
      return d && d.hotPosts.length > 0 ? (
        <div className="xs-posts">
          {d.hotPosts.map((item) => (
            <RMHarkCard key={item.id} item={item} />
          ))}
        </div>
      ) : (
        leaves
      );
  }
}

export function ExploreSections({
  model,
  discovery,
  officialBuilds = [],
  userBuilds = [],
  blogPosts = [],
}: {
  model: ExploreIndexModel;
  discovery?: DiscoveryData | null;
  officialBuilds?: DiscoveryOfficialBuild[];
  userBuilds?: DiscoveryUserBuild[];
  blogPosts?: DiscoveryBlogPost[];
}) {
  const { t } = useTranslation('site');
  const labels = useHubLabels();
  if (model.hubs.length === 0) return null;
  const catalog = new Set(
    model.hubs.flatMap((hub) => (hub.id === 'games' || hub.id === 'apps' ? hub.leaves.map((leaf) => leaf.href) : [])),
  );
  const data = { catalog, discovery, officialBuilds, userBuilds, blogPosts };
  return (
    <div className="xs" ref={trackSections}>
      <div className="xs-body">
        {/* The web, sticky behind the sections, flown hub to hub by the page's scroll on a wide window (./web). Never
            shown without script, on a phone, on iOS or with motion off: the windows' stills are the web there. */}
        <div className="xs-stage" aria-hidden="true">
          <canvas className="xs-canvas" data-xw-canvas="sections" ref={webCanvas(model, 'sections')} />
        </div>
        {model.hubs.map((hub, i) => {
          const nameId = `${sectionId(hub.id)}-name`;
          return (
            <section
              key={hub.id}
              id={sectionId(hub.id)}
              className="xs-section"
              data-hub={hub.id}
              data-xs-section=""
              aria-labelledby={nameId}
            >
              <div className="xs-window" aria-hidden="true">
                <Still hub={hub} />
              </div>
              <div className="xs-band">
                <p className="xs-title" aria-hidden="true">
                  {labels[hub.id]}
                </p>
                <div className="xs-head">
                  <span className="xs-head__num" aria-hidden="true">
                    {String(i + 1).padStart(2, '0')}
                  </span>
                  <h2 id={nameId} className="xs-head__name">
                    {labels[hub.id]} <sup className="xs-head__count">{formatCount(hub.total)}</sup>
                  </h2>
                  <NodeLink href={hub.href} className="xs-head__all" aria-describedby={nameId}>
                    {t('explore-section-see-all', { defaultValue: 'See all' })}
                  </NodeLink>
                </div>
                <Cards hub={hub} data={data} />
              </div>
            </section>
          );
        })}
      </div>
    </div>
  );
}

/**
 * Explore's index again, under "Explore" in the site's sidebar (owner, 2026-12-06: one index beside the page, not a
 * second rail beside the sidebar), on every view of Explore: on the landing view its rows jump to the sections, on any
 * other they lead back to them (`sectionsHref`). It is for the pointer: the hero's index and the sections' headings are
 * the keyboard's and the screen reader's way through, so this copy is out of both. Its room is reserved in the server's
 * HTML (`SidebarLocalRoom`), so the sidebar's words do not move when the portal fills on the client.
 */
export function ExploreSidebarIndex({ model, sectionsHref = '' }: { model: ExploreIndexModel; sectionsHref?: string }) {
  const labels = useHubLabels();
  if (model.hubs.length === 0) return null;
  return (
    <>
      <SidebarLocalRoom rows={model.hubs.length} />
      <SidebarLocal section="explore">
        <div className="xs-rail" aria-hidden="true">
          <HubIndex model={model} labels={labels} echo sectionsHref={sectionsHref} />
        </div>
      </SidebarLocal>
    </>
  );
}

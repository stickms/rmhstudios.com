/**
 * Explore's sections: what follows the hero (`ExploreIndex`) on the landing view, one section per hub in the index's
 * order. Meniscus (docs/design-language.md section 11, "Explore"): each section is its name as a title with its size
 * and a "See all" pill, then its things. Games and apps are a sideways row of 4:5 pool tiles, each holding its art as a
 * concentric square (the releases row); people, communities, tags, books and writing are Explore's own rows
 * (`components/feed/explore-rows.tsx`); the posts people are talking about are feed rows. The map is the hero's alone:
 * the per-section windows onto it and the camera that flew between them were the Editions look and are gone.
 *
 * From 1024px the index is under "Explore" in the site's sidebar (`ExploreSidebarIndex`) instead of in the hero, its rows
 * links to the sections; `trackSections` (`./rail`) marks the current one. Each section is a landmark named by its real
 * `h2`.
 */
import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { formatCount } from '@/lib/utils';
import type { ExploreIndexModel, HubId, IndexHub } from '@/lib/explore-index';
import { RMHarkCard } from '@/components/feed/RMHarkCard';
import { BookRow, CommunityRow, PersonRow, TrendingTag, WritingRow } from '@/components/feed/explore-rows';
import type {
  DiscoveryBlogPost,
  DiscoveryData,
  DiscoveryOfficialBuild,
  DiscoveryUserBuild,
} from '@/components/feed/ExploreRecommendations';
import { HubIndex, NodeLink, sectionId, useHubLabels } from './ExploreIndex';
import { SidebarLocal, SidebarLocalRoom } from '@/components/shell/sidebar-slot';
import { trackSections } from './rail';
import { ArtRowArrows } from './ArtRowArrows';
import './explore-sections.css';

/** A game, an app or a build: a pool tile at 4:5, its art a concentric square inside it, its name under the art. */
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
        <ul className="xs-cards xs-cards--art" id={`${sectionId(hub.id)}-row`}>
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
  only,
}: {
  model: ExploreIndexModel;
  discovery?: DiscoveryData | null;
  officialBuilds?: DiscoveryOfficialBuild[];
  userBuilds?: DiscoveryUserBuild[];
  blogPosts?: DiscoveryBlogPost[];
  /**
   * Show this hub's section alone (`/explore?section=`, from the index, the sidebar or the map's hub): its things as a
   * grid that wraps rather than a row that scrolls, and it is the current section from the start.
   */
  only?: HubId;
}) {
  const { t } = useTranslation('site');
  const labels = useHubLabels();
  const hubs = only ? model.hubs.filter((hub) => hub.id === only) : model.hubs;
  if (hubs.length === 0) return null;
  const catalog = new Set(
    model.hubs.flatMap((hub) => (hub.id === 'games' || hub.id === 'apps' ? hub.leaves.map((leaf) => leaf.href) : [])),
  );
  const data = { catalog, discovery, officialBuilds, userBuilds, blogPosts };
  return (
    <div
      className="xs"
      ref={only ? undefined : trackSections}
      data-only={only ? '' : undefined}
      data-current={only || undefined}
    >
      <div className="xs-body">
        {hubs.map((hub) => {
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
              <div className="xs-band">
                <div className="xs-head">
                  <h2 id={nameId} className="xs-head__name">
                    {labels[hub.id]} <span className="xs-head__count">{formatCount(hub.total)}</span>
                  </h2>
                  {!only && (hub.id === 'games' || hub.id === 'apps') ? (
                    <ArtRowArrows rowId={`${sectionId(hub.id)}-row`} />
                  ) : null}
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
 * Explore's index under "Explore" in the site's sidebar (owner, 2026-12-06: one index beside the page, not a second rail
 * beside the sidebar), on every view of Explore. Each row shows its hub's section on its own (`?section=`, owner
 * 2026-12-18: the rows filter the page); the one shown is marked (`current`), and on the full landing view the section
 * crossing the middle of the window is (`trackSections`). From 1024px it is the page's index (the hero's pills are not
 * drawn there), so it is a real list in the tab order. Its room is reserved in the server's HTML (`SidebarLocalRoom`), so
 * the sidebar's words do not move when the portal fills on the client.
 */
export function ExploreSidebarIndex({ model, current }: { model: ExploreIndexModel; current?: HubId | '' }) {
  const labels = useHubLabels();
  if (model.hubs.length === 0) return null;
  return (
    <>
      <SidebarLocalRoom rows={model.hubs.length} />
      <SidebarLocal section="explore">
        {/* From 1024px this is the page's index (the hero's pills are not drawn there), so it is a real list in the tab
            order, its current row marked with aria-current (rail.ts). */}
        <div className="xs-rail">
          <HubIndex model={model} labels={labels} current={current} />
        </div>
      </SidebarLocal>
    </>
  );
}

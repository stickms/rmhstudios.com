import { useMemo, useRef } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Search } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { currentSection, type SectionId } from './sections';
import { ShellAccount } from './ShellAccount';
import { usePathname, useRenderedPathname } from './shell-router-state';
import { useSectionLabels } from './use-section-labels';
import { useInboxCount } from './use-inbox-count';
import { localSlotKey, placeSlotKey, useSidebarSlotRef } from './sidebar-slot';
import { StemMore } from './StemMore';
import { useStemFit } from './use-stem-fit';
import { useStemGlide } from './use-stem-glide';
import {
  ADMIN_PLACE,
  SIDEBAR_WORD_NAV_IDS,
  isNavLeafActive,
  sidebarSegments,
  type NavLeaf,
  type ResolvedSegment,
} from '@/lib/sidebar-nav';
import { useLayoutStore } from '@/stores/layoutStore';
import { useLayoutPrefs } from '@/components/shell/use-layout-prefs';
import { useRiskSurfacesHidden } from '@/hooks/useRiskSurfacesHidden';
import { isRiskSurfacePath } from '@/lib/economy/risk-surfaces';

/**
 * The desktop STEM (Meniscus, 2026-12-08), top to bottom: the studio's mark and name, the places in groups, each an icon
 * and a word on one left edge, and at the foot the BULB where the globe sits. By default the first group is the four
 * section words (Feed, Inbox, Explore, Create) and the rest are the places in three (play and read; buy and trade; what
 * the studio builds). The viewer can rearrange all of it in Settings → Layout (owner, 2026-12-18: "entirely
 * customizable"): name, add and order the groups, move any place into any group, hide any place
 * (`sidebarSegments`, lib/sidebar-nav.ts). The current place is a pearl
 * droplet. When the places outgrow the room above the bulb, the globe moves to the margin and they take its room; what
 * still does not fit goes into a "More" row, a whole link at a time, except Feed and the place on screen
 * (use-stem-fit.ts). Only a page's own index scrolls, and only when it is taller than the room those two leave it.
 *
 * Wherever the margin is not displayed (1024 to 1279, and a page with no margin), the brand row carries what the margin
 * would: search and the account (ShellAccount: the avatar opens the menu whose first item is "You", or "Sign in").
 * The studio's name gives them its room there, and stays the link's accessible name. They cost the places no height.
 *
 * It is plain markup with links, so it is complete with scripting off (B1). Below 1024px it is not displayed
 * (site-shell.css) and the phone bar and the globe navigate.
 */
export function Sidebar() {
  const { t } = useTranslation('feed');
  const pathname = usePathname();
  const { data: session } = useSession();
  const current = currentSection(pathname);
  const labels = useSectionLabels();
  const inbox = useInboxCount(Boolean(session));
  // Under the place on screen: that page's own index (Explore's sections, the Toolbox's pinned tools), portalled in
  // (./sidebar-slot). The rendered pathname, not the URL: the page that fills the slot stays mounted until the next one
  // has loaded.
  const renderedPath = useRenderedPathname();
  const localKey = localSlotKey(renderedPath, currentSection(renderedPath));
  const setLocalSlot = useSidebarSlotRef(localKey);

  const isAdmin = Boolean(
    (
      session?.user as
        | {
            isAdmin?: boolean;
          }
        | undefined
    )?.isAdmin,
  );
  const signedIn = Boolean(session);
  // A self-excluded member does not see the coin games listed (W8).
  const riskHidden = useRiskSurfacesHidden();
  // The places, in the viewer's saved arrangement (Settings → Layout). For a member the root loader sends it with the
  // page, so the server render and the first paint already draw it (owner, 2026-12-18: the sidebar shifted on reload);
  // the store takes over once it has read this device and the account. Signed out, the store reads this device's copy
  // after load.
  const seed = useLayoutPrefs();
  const hydrated = useLayoutStore((s) => s.hydrated);
  const stored = useLayoutStore((s) => s.sidebar);
  const arrangement = hydrated || !seed ? stored : seed.sidebar;
  const placesOrder = arrangement.order;
  const placesHidden = arrangement.hidden;
  // The optional places the viewer added (the Toolbox; lib/sidebar-nav.ts SIDEBAR_PINNABLE).
  const placesPinned = arrangement.pinned;
  // The viewer's own groups (owner, 2026-12-18: the sidebar is entirely customizable), absent for the default ones.
  const placesSegments = arrangement.segments;
  const groups = useMemo(() => {
    // A section word is always shown (signed out, Inbox leads to sign-in); a place that needs an account is not.
    const shown = (leaf: NavLeaf) =>
      (!leaf.requiresAuth || signedIn || SIDEBAR_WORD_NAV_IDS.has(leaf.id)) &&
      (!leaf.requiresAdmin || isAdmin) &&
      !(riskHidden && isRiskSurfacePath(leaf.href));
    const out: ResolvedSegment[] = sidebarSegments({
      order: placesOrder,
      hidden: placesHidden,
      pinned: placesPinned,
      segments: placesSegments,
    })
      .map((segment) => ({ ...segment, items: segment.items.filter(shown) }))
      .filter((segment) => segment.items.length > 0);
    // Admin is never arranged: it closes the last group, for an admin.
    if (isAdmin) {
      if (out.length === 0) out.push({ id: 'admin', name: '', items: [] });
      const last = out[out.length - 1]!;
      out[out.length - 1] = { ...last, items: [...last.items, ADMIN_PLACE] };
    }
    return out;
  }, [placesOrder, placesHidden, placesPinned, placesSegments, signedIn, isAdmin, riskHidden]);
  const [lead, ...others] = groups;

  // The lists show as many places as the window's height leaves room for, with no scrollbar (owner, 2026-11-12). Feed and
  // the place on screen, with its page's index, always stay (./use-stem-fit.ts).
  const innerRef = useRef<HTMLDivElement | null>(null);
  useStemGlide(innerRef);
  useStemFit(innerRef, [groups, pathname, renderedPath]);

  /** A place's word: a section word says the section's own. */
  const wordFor = (leaf: NavLeaf): string => {
    const word = SIDEBAR_WORD_NAV_IDS.has(leaf.id) ? currentSection(leaf.href) : null;
    return word ? labels[word] : t(leaf.tKey, { defaultValue: leaf.label });
  };
  const more = <StemMore key="more" places={groups.flatMap((group) => group.items)} wordFor={wordFor} />;

  /**
   * One group's rows: its head (the hairline, and its name when the viewer named it), then its places. A section word (Feed, Inbox,
   * Explore, Create, Games) is lit for its whole section and says the section's own word; the place whose page is on
   * screen carries that page's own index under it (./sidebar-slot). `broken` draws the hairline.
   */
  const renderGroup = (group: ResolvedSegment, broken: boolean) => {
    const rows = group.items.map((leaf) => {
      const section: SectionId | null = currentSection(leaf.href);
      const word = SIDEBAR_WORD_NAV_IDS.has(leaf.id) ? section : null;
      const active = word ? current === word : isNavLeafActive(pathname, leaf);
      const count = leaf.badge === 'inbox' ? inbox : 0;
      const Icon = leaf.icon;
      const slotKey = placeSlotKey(leaf.href, section);
      const body = (
        <>
          <Icon aria-hidden />
          <span className="site-sidebar__label">{wordFor(leaf)}</span>
          {count > 0 && (
            <span className="site-sidebar__count lq-badge">
              <span aria-hidden>{count > 99 ? '99+' : count}</span>
              <span className="sr-only">
                {t('shell-unread-count', {
                  count,
                  defaultValue_one: '{{count}} unread',
                  defaultValue_other: '{{count}} unread',
                })}
              </span>
            </span>
          )}
        </>
      );
      return (
        <li key={leaf.id} data-place={leaf.id}>
          {leaf.external ? (
            <a href={leaf.href} className="site-sidebar__link">
              {body}
            </a>
          ) : (
            <Link to={leaf.href} className="site-sidebar__link" aria-current={active ? 'page' : undefined}>
              {body}
            </Link>
          )}
          {slotKey !== null && slotKey === localKey && <div ref={setLocalSlot} className="site-sidebar__local" />}
        </li>
      );
    });
    if (!broken && !group.name) return rows;
    // The group's head is a row of its own, so the hairline stays while any of its places do.
    return [
      <li
        key={`head:${group.id}`}
        className="site-sidebar__group"
        data-break={broken ? '' : undefined}
        aria-hidden={group.name ? undefined : true}
      >
        {group.name && (
          <span className="site-sidebar__group-name" dir="auto">
            {group.name}
          </span>
        )}
      </li>,
      ...rows,
    ];
  };

  return (
    <aside className="site-sidebar">
      <div ref={innerRef} className="site-sidebar__inner">
        {/* The sheet the stem is drawn on; it ends under the last row while the globe is away (use-stem-fit.ts). */}
        <div className="site-sidebar__surface" aria-hidden />
        <div className="site-sidebar__brand">
          <Link
            to="/"
            className="lq-brand"
            aria-label={t('shell-home-aria', {
              defaultValue: 'RMH Studios front page',
            })}
          >
            <span className="lq-mark" aria-hidden />
            <span className="site-sidebar__brand-name">
              {t('shell-brand', {
                defaultValue: 'RMH Studios',
              })}
            </span>
          </Link>
          <div className="site-sidebar__tools">
            <Link
              to="/explore"
              search={{ q: '', tab: 'top' }}
              className="lq-act"
              aria-label={t('shell-search', { defaultValue: 'Search' })}
              title={t('shell-search', { defaultValue: 'Search' })}
            >
              <Search aria-hidden />
            </Link>
            <ShellAccount />
          </div>
        </div>

        {lead && (
          <nav
            className="site-sidebar__sections"
            aria-label={t('shell-sections-label', {
              defaultValue: 'Sections',
            })}
          >
            <ul className="site-sidebar__list">
              {renderGroup(lead, false)}
              {others.length === 0 && more}
            </ul>
          </nav>
        )}

        {others.length > 0 && (
          <nav
            className="site-sidebar__more"
            aria-label={t('shell-sections-more', {
              defaultValue: 'More places',
            })}
          >
            <ul className="site-sidebar__list">
              {others.flatMap((group) => renderGroup(group, true))}
              {more}
            </ul>
          </nav>
        )}

        {/* The globe itself is GlobeNav's (one element for phone and desktop); this is the bulb it sits in. */}
        <div className="site-sidebar__globe-space" aria-hidden />
      </div>
    </aside>
  );
}

import { useMemo } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { Search } from 'lucide-react';
import { useSession } from '@/components/Providers';
import { currentSection } from './sections';
import { ShellAccount } from './ShellAccount';
import { usePathname } from './shell-router-state';
import { useSectionLabels } from './use-section-labels';
import { useInboxCount } from './use-inbox-count';
import { still } from '@/lib/planet/globe/still';
import { MOST, column, standStyle, wide, type Row } from '@/lib/planet/globe/tree';
import {
  ADMIN_PLACE,
  SIDEBAR_WORD_NAV_IDS,
  isNavLeafActive,
  sidebarSegments,
  type NavLeaf,
  type ResolvedSegment,
} from '@/lib/sidebar-nav';
import { useSidebarArrangement } from '@/components/shell/use-layout-prefs';
import { useRiskSurfacesHidden } from '@/hooks/useRiskSurfacesHidden';
import { isRiskSurfacePath } from '@/lib/economy/risk-surfaces';

/**
 * The desktop sidebar: the studio's mark and name, then every place as a name on the tree in the globe
 * (docs/design/navigation.md), in groups. By default the first group is the four section words (Feed, Inbox, Explore,
 * Create) and the rest are the places in three (play and read; buy and trade; what the studio builds). The viewer can
 * rearrange all of it in Settings → Layout (owner, 2026-12-18: "entirely customizable"): name, add and order the groups,
 * move any place into any group, hide any place (`sidebarSegments`, lib/sidebar-nav.ts).
 *
 * Each row says where it stands and how large it is (`--y`, `--h`, `--s`; lib/planet/globe/tree.ts), so the names are at their limbs
 * without any script, whatever their number. lib/planet (started by GlobeNav) moves them under a hand.
 *
 * Wherever the margin is not displayed (1024 to 1279, and a page with no margin), the brand row carries what the margin
 * would: search and the account (ShellAccount: the avatar opens the menu whose first item is "You", or "Sign in").
 * The studio's name gives them its room there, and stays the link's accessible name.
 *
 * It is plain markup with links, so it is complete with scripting off (B1). Below 1024px it is not displayed
 * (site-shell.css): the phone's globe navigates.
 */
export function Sidebar() {
  const { t } = useTranslation('feed');
  const pathname = usePathname();
  const { data: session } = useSession();
  const current = currentSection(pathname);
  const labels = useSectionLabels();
  const inbox = useInboxCount(Boolean(session));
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
  const arrangement = useSidebarArrangement();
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

  /** A place's word: a section word says the section's own. */
  const wordFor = (leaf: NavLeaf): string => {
    const word = SIDEBAR_WORD_NAV_IDS.has(leaf.id) ? currentSection(leaf.href) : null;
    return word ? labels[word] : t(leaf.tKey, { defaultValue: leaf.label });
  };
  const isHere = (leaf: NavLeaf): boolean => {
    const word = SIDEBAR_WORD_NAV_IDS.has(leaf.id) ? currentSection(leaf.href) : null;
    return word ? current === word : isNavLeafActive(pathname, leaf);
  };
  // Where each row stands on the globe, top to bottom (lib/planet moves them from there).
  const places = groups.flatMap((group) => group.items);
  const items = groups.flatMap((group, i): Row[] => [
    ...(i > 0 || group.name ? [{ room: group.name ? 0.8 : 0.42 }] : []),
    ...group.items.map((leaf) => ({ room: 1, wide: wide(wordFor(leaf)) })),
  ]);
  const at = places.findIndex(isHere);
  const rows = items.flatMap((item, i) => (item.wide === undefined ? [] : [i]));
  const laid = column(items, rows[at] ?? null);
  const stands = laid.map((stand, i) => standStyle('column', stand, i));
  // The tree they stand on, before the light is there: the server draws it, and in the browser it stays as it came.
  const tree = import.meta.env.SSR
    ? still(
        'column',
        rows.slice(0, MOST).map((row) => laid[row]!.knot),
        at < 0 ? null : at,
      )
    : '';
  const starts = groups.map((_, i) =>
    groups.slice(0, i).reduce((sum, group, n) => sum + group.items.length + (n > 0 || group.name ? 1 : 0), 0),
  );

  /**
   * One group's rows: its head (the room over it, and its name when the viewer named it), then its places. A section word
   * (Feed, Inbox, Explore, Create) is lit for its whole section and says the section's own word.
   */
  const renderGroup = (group: ResolvedSegment, order: number) => {
    const broken = order > 0;
    const headed = broken || Boolean(group.name);
    const from = starts[order]!;
    const rows = group.items.map((leaf, i) => {
      const active = isHere(leaf);
      const count = leaf.badge === 'inbox' ? inbox : 0;
      const body = (
        <>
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
        <li key={leaf.id} data-place={leaf.id} style={stands[from + (headed ? 1 : 0) + i]}>
          {leaf.external ? (
            <a href={leaf.href} className="site-sidebar__link">
              {body}
            </a>
          ) : (
            <Link to={leaf.href} className="site-sidebar__link" aria-current={active ? 'page' : undefined}>
              {body}
            </Link>
          )}
        </li>
      );
    });
    if (!headed) return rows;
    // The group's head is a row of its own, so its room stays while any of its places do.
    return [
      <li
        key={`head:${group.id}`}
        className="site-sidebar__group"
        style={stands[from]}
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
      <div className="site-sidebar__inner">
        <div
          className="globe-nav__still"
          aria-hidden
          suppressHydrationWarning
          dangerouslySetInnerHTML={{ __html: tree }}
        />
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
            <ul className="site-sidebar__list">{renderGroup(lead, 0)}</ul>
          </nav>
        )}

        {others.length > 0 && (
          <nav
            className="site-sidebar__more"
            aria-label={t('shell-sections-more', {
              defaultValue: 'More places',
            })}
          >
            <ul className="site-sidebar__list">{others.flatMap((group, i) => renderGroup(group, i + 1))}</ul>
          </nav>
        )}
      </div>
    </aside>
  );
}

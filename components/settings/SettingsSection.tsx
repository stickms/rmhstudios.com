import './settings.css';
import { useEffect, useRef } from 'react';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { registerTakeoverRail } from '@/components/shell/margin-takeover';
import { Spine } from '@/components/ui/spine';
import { SETTINGS_DESTINATIONS, type SettingsGroup } from '@/lib/settings-nav';
import { cn } from '@/lib/utils';
import { settingsNavText } from './settings-nav-labels';

/**
 * The one section grammar every `/settings/*` page shares (Meniscus, docs/design-language.md section 11, Settings).
 *
 * A settings page reads in the shell's one column, at the same start and end as the feed (site-shell.css, "ONE FRAME
 * FOR EVERY PAGE"). The list of every settings page ({@link SettingsNav}, the current page its pearl droplet) stands
 * in the frame's end track: from 1280px it is the margin's (a takeover, components/shell/margin-takeover.ts, with the
 * account above it), and from 1024 to 1279px, where that track is empty, this copy stands there. The hub is that list,
 * so it has no second copy and keeps the default margin. On a phone the list is the Settings hub itself, so a page
 * shows its groups alone under its Back pill.
 *
 * Each {@link SettingsSection} is a group: a quiet heading, an optional one-line explanation, and its rows poured into
 * one pool. Each setting inside is a 56px row (name, optional one-line explanation, control at the end) on a hairline
 * from the text column; the panels that fill a section own those rows.
 *
 * - `title` is the group's heading. Omit it when the page title already names the section; keep `description`.
 * - `action` is the section's one control, set at the end of the heading row (a Switch, a "New" button).
 * - `tone="danger"` is for irreversible actions: the heading is read in the danger colour (never colour alone: the
 *   words say what the section does).
 */
export function SettingsPageBody({ children, className }: { children: React.ReactNode; className?: string }) {
  // The settings pages keep the feed's frame and its margin. From 1280px the list of pages is the margin's (a takeover,
  // components/shell/margin-takeover.ts); from 1024 to 1279px, where the end track is empty, this copy stands there.
  // The hub is that list, so it has no second copy and keeps the default margin.
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const hub = isSettingsHub(pathname);
  return (
    <>
      {hub ? null : <SettingsNav />}
      <Spine className={cn('settings-page', className)}>{children}</Spine>
    </>
  );
}

const NAV_GROUPS: SettingsGroup[][] = [['personalization'], ['content', 'account']];

function isSettingsHub(pathname: string) {
  return pathname === '/settings' || pathname === '/settings/';
}

/**
 * Every settings page as one list, the index's language (icon and word, the current page a pearl droplet): in the
 * frame's empty end track beside the groups from 1024 to 1279px, in the margin from 1280px (SettingsMarginRail). Hidden
 * on a phone (the hub is the list there); not rendered on the hub.
 */
export function SettingsNav() {
  const { t } = useTranslation('feed');
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const { data: session } = useSession();
  const signedIn = !!session?.user;
  const text = settingsNavText(t);
  const visible = SETTINGS_DESTINATIONS.filter((d) => signedIn || !d.requiresAuth);
  const navRef = useRef<HTMLElement>(null);
  // The list is taller than the margin's notes (or the end track's own scroller) on a short window, so the current page
  // can sit below the fold. Bring its row into view whenever the page changes, inside whichever box scrolls it.
  useEffect(() => {
    const row = navRef.current?.querySelector<HTMLElement>('.site-sidebar__link[aria-current="page"]');
    if (row) revealInScroller(row);
  }, [pathname, signedIn]);
  return (
    <nav ref={navRef} className="settings-nav" aria-label={t('settings-nav-label', { defaultValue: 'Settings pages' })}>
      <div className="settings-nav__pool">
        {/* Exact, so the home link is not a second `aria-current="page"` on every settings page. */}
        <Link to="/settings" activeOptions={{ exact: true }} className="settings-nav__home">
          {t('settings-title', { defaultValue: 'Settings' })}
        </Link>
        <ul className="site-sidebar__list">
          {NAV_GROUPS.flatMap((groups, g) =>
            visible
              .filter((d) => groups.includes(d.group))
              .map((d, i) => {
                const Icon = d.icon;
                const active = pathname === d.to || pathname.startsWith(`${d.to}/`);
                return (
                  <li key={d.id} data-break={g > 0 && i === 0 ? '' : undefined}>
                    <Link to={d.to} className="site-sidebar__link" aria-current={active ? 'page' : undefined}>
                      <Icon aria-hidden />
                      <span className="site-sidebar__label">{text[d.id]?.label ?? d.label}</span>
                    </Link>
                  </li>
                );
              }),
          )}
        </ul>
      </div>
    </nav>
  );
}

// Every settings page imports this module, so the margin's takeover (components/shell/margin-takeover.ts) has the list
// before the server renders and before the client hydrates, and draws it without suspending.
registerTakeoverRail('/settings', SettingsNav);

/**
 * Scroll the nearest box that scrolls `row` (never the window) so the row stands whole in it, in the middle when it was
 * out of sight; a row already in sight does not move. Instant, so it is still under reduced motion.
 */
function revealInScroller(row: HTMLElement) {
  // The copy that is not displayed at this width has no box.
  if (!row.getClientRects().length) return;
  for (let box = row.parentElement; box && box !== document.body; box = box.parentElement) {
    const overflow = getComputedStyle(box).overflowY;
    if ((overflow !== 'auto' && overflow !== 'scroll') || box.scrollHeight <= box.clientHeight) continue;
    const r = row.getBoundingClientRect();
    const b = box.getBoundingClientRect();
    if (r.top >= b.top && r.bottom <= b.bottom) return;
    box.scrollTop += r.top - b.top - (b.height - r.height) / 2;
    return;
  }
}

export function SettingsSection({
  id,
  title,
  titleId,
  description,
  descriptionId,
  action,
  tone = 'default',
  className,
  bodyClassName,
  children,
}: {
  id?: string;
  /** Omit when the page title already names the section; keep `description`. */
  title?: React.ReactNode;
  /** Set when a control inside (or in `action`) is labelled by the title. */
  titleId?: string;
  description?: React.ReactNode;
  /** Set when a control inside (or in `action`) is described by the text. */
  descriptionId?: string;
  /** End-aligned header control, typically a `Switch`. */
  action?: React.ReactNode;
  /** `danger` is for irreversible actions (delete account). */
  tone?: 'default' | 'danger';
  className?: string;
  bodyClassName?: string;
  children?: React.ReactNode;
}) {
  return (
    <section id={id} data-tone={tone === 'danger' ? 'danger' : undefined} className={cn('settings-group', className)}>
      <div className="settings-group__head">
        <div className="min-w-0 flex-1">
          {title ? (
            <h2 id={titleId} className="spine-station t-label settings-group__title">
              {title}
            </h2>
          ) : null}
          {description ? (
            <p id={descriptionId} className="settings-group__lede t-body">
              {description}
            </p>
          ) : null}
        </div>
        {action ? <div className="shrink-0">{action}</div> : null}
      </div>
      {children ? <div className={cn('settings-group__body', bodyClassName)}>{children}</div> : null}
    </section>
  );
}

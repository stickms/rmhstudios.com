import './settings.css';
import { Link, useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { NoMargin } from '@/components/shell/NoMargin';
import { Spine } from '@/components/ui/spine';
import { SETTINGS_DESTINATIONS, type SettingsGroup } from '@/lib/settings-nav';
import { cn } from '@/lib/utils';
import { settingsNavText } from './settings-nav-labels';

/**
 * The one section grammar every `/settings/*` page shares (Meniscus, docs/design-language.md section 11, Settings).
 *
 * A settings page reads in the shell's one column, at the same start and end as the feed (site-shell.css, "ONE FRAME
 * FOR EVERY PAGE"). From 1024px the list of every settings page ({@link SettingsNav}, the current page its pearl
 * droplet) stands in the frame's end track, where the margin stands on other pages, so a settings page leaves the
 * margin out. The hub is that list, so it has no second copy of it and keeps the margin. On a phone the list is the
 * Settings hub itself, so a page shows its groups alone under its Back pill.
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
  // A settings page's own list of pages takes the margin's track (L3); the hub, which is that list, keeps the margin.
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const hub = isSettingsHub(pathname);
  return (
    <>
      {hub ? null : <NoMargin />}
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
 * Every settings page as one list, the index's language (icon and word, the current page a pearl droplet), pinned in
 * the frame's end track beside the groups. Hidden on a phone (the hub is the list there); not rendered on the hub.
 */
function SettingsNav() {
  const { t } = useTranslation('feed');
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const { data: session } = useSession();
  const signedIn = !!session?.user;
  const text = settingsNavText(t);
  const visible = SETTINGS_DESTINATIONS.filter((d) => signedIn || !d.requiresAuth);
  return (
    <nav className="settings-nav" aria-label={t('settings-nav-label', { defaultValue: 'Settings pages' })}>
      <div className="settings-nav__pool">
        <Link to="/settings" className="settings-nav__home">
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

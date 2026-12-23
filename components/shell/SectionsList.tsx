/**
 * Every destination as a list (Meniscus: each group a pool of 56px rows, a glyph and a word, with a hairline between rows
 * from the text column): the six sections, the places the sections do not name, the reference
 * pages the margin's foot carries and the account links. It is the body of `/sections` (what the phone globe links to
 * with scripting off) and of the last tab of Explore (owner, 2026-12-02: "All sections" left the sidebar for it), so
 * the two can never list different things. Markup and links only; the page supplies the title and the margin.
 */
import './sections-list.css';
import { Link } from '@tanstack/react-router';
import { Compass, Gamepad2, Home, Inbox, UserRound, Wand2, type LucideIcon } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useSession } from '@/components/Providers';
import { useDeviceSignOut } from '@/components/settings/useDeviceSignOut';
import { FOOT_LINKS } from '@/components/shell/foot-links';
import { SECTIONS, viewerPathFor } from '@/components/shell/sections';
import { useSectionLabels } from '@/components/shell/use-section-labels';
import { SECTION_NAV_IDS, SIDEBAR_NAV, isNavGroup, type NavLeaf } from '@/lib/sidebar-nav';
import { useRiskSurfacesHidden } from '@/hooks/useRiskSurfacesHidden';
import { isRiskSurfacePath } from '@/lib/economy/risk-surfaces';

/** Each section's glyph: the index's own (lib/sidebar-nav.ts), so the list reads as the stem does. Decoration only. */
const SECTION_ICONS: Record<(typeof SECTIONS)[number]['id'], LucideIcon> = {
  front: Home,
  inbox: Inbox,
  explore: Compass,
  create: Wand2,
  games: Gamepad2,
  you: UserRound,
};

const MORE: NavLeaf[] = SIDEBAR_NAV.flatMap((item) => (isNavGroup(item) ? item.children : [item])).filter(
  (leaf) => !SECTION_NAV_IDS.has(leaf.id),
);

export function SectionsList() {
  const { t } = useTranslation('feed');
  const { data: session } = useSession();
  const deviceSignOut = useDeviceSignOut();
  // Clears this device first when the member asked for that (sprint 07, feature 03).
  const signOut = () => {
    void import('@/lib/auth-client').then(({ authClient }) =>
      deviceSignOut.run(() => authClient.signOut({ fetchOptions: { onSuccess: () => window.location.assign('/') } })),
    );
  };
  const labels = useSectionLabels();
  const isAdmin = Boolean((session?.user as { isAdmin?: boolean } | undefined)?.isAdmin);
  const viewerPath = viewerPathFor(session?.user as { id: string; handle?: string | null } | undefined);
  // A self-excluded member does not see the coin games listed; the wallet link goes to the wallet page (W8).
  const riskHidden = useRiskSurfacesHidden();
  const more = MORE.filter(
    (leaf) =>
      !(leaf.requiresAuth && !session) &&
      !(leaf.requiresAdmin && !isAdmin) &&
      !(riskHidden && isRiskSurfacePath(leaf.href)),
  );

  return (
    <>
      {deviceSignOut.dialog}
      <nav aria-label={t('shell-sections-label', { defaultValue: 'Sections' })}>
        <ul className="sections-list sections-list--main">
          {SECTIONS.map((section) => {
            const Icon = SECTION_ICONS[section.id];
            return (
              <li key={section.id}>
                <Link to={section.href(viewerPath)} className="sections-list__row">
                  <Icon aria-hidden />
                  {labels[section.id]}
                </Link>
              </li>
            );
          })}
        </ul>
      </nav>

      <h2 className="sections-list__group">{t('shell-sections-more', { defaultValue: 'More places' })}</h2>
      <ul className="sections-list">
        {more.map((leaf) => (
          <li key={leaf.id}>
            <Link to={leaf.href} className="sections-list__row">
              <leaf.icon aria-hidden />
              {t(leaf.tKey, { defaultValue: leaf.label })}
            </Link>
          </li>
        ))}
      </ul>

      <h2 className="sections-list__group">{t('shell-sections-foot', { defaultValue: 'More pages' })}</h2>
      <ul className="sections-list">
        {FOOT_LINKS.map((link) => (
          <li key={link.to}>
            <Link to={link.to} className="sections-list__row">
              {t(link.tKey, { defaultValue: link.label })}
            </Link>
          </li>
        ))}
      </ul>

      <h2 className="sections-list__group">{t('shell-sections-account', { defaultValue: 'Account' })}</h2>
      <ul className="sections-list">
        {session ? (
          <>
            <li>
              <Link to="/settings" className="sections-list__row">
                {t('settings', { defaultValue: 'Settings' })}
              </Link>
            </li>
            <li>
              <Link to={riskHidden ? '/wallet' : '/predictions'} className="sections-list__row">
                {t('nav-wallet', { defaultValue: 'Wallet' })}
              </Link>
            </li>
            <li>
              {/* ui-handrolled-ok: the button is the row, as the links above are. <Button> set small underlined text in one,
                  and a row on the `li` shared its divider's ::before, which drew the line curved. */}
              <button type="button" className="sections-list__row" onClick={signOut}>
                {t('sign-out', { defaultValue: 'Sign out' })}
              </button>
            </li>
          </>
        ) : (
          <>
            <li>
              <Link to="/login" search={{ callbackURL: undefined }} className="sections-list__row">
                {t('shell-sign-in', { defaultValue: 'Sign in' })}
              </Link>
            </li>
            <li>
              <Link to="/settings" className="sections-list__row">
                {t('settings', { defaultValue: 'Settings' })}
              </Link>
            </li>
          </>
        )}
      </ul>
    </>
  );
}

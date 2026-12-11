/**
 * RMH Deeplink's chrome: the clinic header (the wordmark, the section list and the "Book a chair" pill; the walk gets the
 * wordmark, the Menu and the pill) and the footer, a site map grouped as the header is. The breadcrumb and the page's
 * neighbours are in `Wayfinding.tsx`. Colours come from the `--dlc-*` group (`deeplink.css`). Everything renders complete
 * in server HTML; scripts only add behaviour.
 */
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useClinicCopy } from './clinic/copy';
import { CLINIC_ROOMS, roomAnchor } from './clinic/rooms';
import { NAV_SECTIONS } from '@/lib/deeplink/nav';
import { useNavLabels } from './nav-labels';
import { PrimaryNav, SiteMenu } from './SiteNav';
import { DlLink } from './shared';

/**
 * The header of the walk and of every subpage: the wordmark at the start, the pill at the end. On the walk the wordmark
 * walks back to the lobby and the pill to the last room (`walk`), and the Menu lists every page; on a subpage both are
 * links to the walk and the section list sits between them (the Menu takes its place under 1100px).
 */
export function ClinicHeader({ walk }: { walk?: { toTop: (e: React.MouseEvent) => void; toLast: (e: React.MouseEvent) => void } }) {
  const { t } = useTranslation('c-deeplink');
  const last = CLINIC_ROOMS[CLINIC_ROOMS.length - 1]!;
  return (
    <header className="dlc-top" data-frame={walk ? 'walk' : 'page'}>
      <Link to="/deeplink" className="dlc-brand" onClick={walk?.toTop}>
        <i aria-hidden="true" />
        {t('clinic.brand', { defaultValue: 'RMH Deeplink' })}
      </Link>
      {walk ? null : <PrimaryNav />}
      <div className="dlc-end">
        <SiteMenu always={!!walk} />
        {walk ? (
          <a className="dlc-book" href={`#${roomAnchor(last.id)}`} onClick={walk.toLast}>
            {t('clinic.book', { defaultValue: 'Book a chair' })}
          </a>
        ) : (
          <Link to="/deeplink" hash={roomAnchor(last.id)} className="dlc-book">
            {t('clinic.book', { defaultValue: 'Book a chair' })}
          </Link>
        )}
      </div>
    </header>
  );
}

/** The footer: every page, in the groups the header lists them in, and the clinic's rooms. */
export function Footer() {
  const { t } = useTranslation('c-deeplink');
  const labels = useNavLabels();
  const copy = useClinicCopy();
  const leaves = NAV_SECTIONS.filter((s) => s.items.length === 0 && s.to);
  const groups = NAV_SECTIONS.filter((s) => s.items.length > 0);
  return (
    <footer className="dl-footer">
      <div className="dl-footer-inner">
        <nav className="dl-footer-cols" aria-label={t('footer.nav-label', { defaultValue: 'All pages' })}>
          <div>
            <p className="dl-footer-head">{t('nav.section-clinic', { defaultValue: 'The clinic' })}</p>
            {CLINIC_ROOMS.map((r, i) => (
              <DlLink key={r.id} to="/deeplink" hash={roomAnchor(r.id)}>
                {copy[i]!.name}
              </DlLink>
            ))}
          </div>
          <div>
            <p className="dl-footer-head">{t('footer.work', { defaultValue: 'The work' })}</p>
            {leaves.map((s) => (
              <DlLink key={s.id} to={s.to!}>
                {labels.section(s.id)}
              </DlLink>
            ))}
          </div>
          {groups.map((s) => (
            <div key={s.id}>
              <p className="dl-footer-head">{labels.section(s.id)}</p>
              {s.to ? (
                <DlLink to={s.to}>{s.id === 'capabilities' ? t('cap.all', { defaultValue: 'All six capabilities' }) : t('nav.all-regions', { defaultValue: 'All eight plates' })}</DlLink>
              ) : null}
              {s.items.map((to) => (
                <DlLink key={to} to={to}>
                  {labels.page(to)}
                </DlLink>
              ))}
            </div>
          ))}
          <div>
            <p className="dl-footer-head">{t('footer.elsewhere', { defaultValue: 'Elsewhere' })}</p>
            <DlLink to="/deeplink">{t('footer.front', { defaultValue: 'Front page' })}</DlLink>
            <a href="/">{t('nav.back-2', { defaultValue: 'RMH Studios' })}</a>
          </div>
        </nav>
      </div>
      <div className="dl-footer-bottom">
        <span>{t('footer.copyright', { defaultValue: '© 2026 RMH Deeplink. An RMH Studios venture.' })}</span>
        <span>{t('footer.no-medical', { defaultValue: 'Nothing on this site is medical advice.' })}</span>
      </div>
    </footer>
  );
}

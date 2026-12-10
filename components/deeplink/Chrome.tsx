/**
 * RMH Deeplink's chrome on every page but the walk: the clinic header (the wordmark and the "Book a chair" pill, as on the
 * walk), the strip that names the room a page belongs to and leads back to it, and the footer with every page. Colours
 * come from the `--dlc-*` group (`deeplink.css`). Everything renders complete in server HTML; scripts only add behaviour.
 */
import type { ReactNode } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useClinicCopy } from './clinic/copy';
import { CLINIC_ROOMS, roomAnchor } from './clinic/rooms';
import type { ClinicRoom } from './clinic/rooms';
import { DlLink } from './shared';
import type { DlTo } from './shared';

/**
 * The header of the walk and of every subpage: the wordmark at the start, the pill at the end. On the walk the wordmark
 * walks back to the lobby and the pill to the last room (`walk`); on a subpage both are links to the walk.
 */
export function ClinicHeader({ walk }: { walk?: { toTop: (e: React.MouseEvent) => void; toLast: (e: React.MouseEvent) => void } }) {
  const { t } = useTranslation('c-deeplink');
  const brand: ReactNode = (
    <>
      <i aria-hidden="true" />
      {t('clinic.brand', { defaultValue: 'RMH Deeplink' })}
    </>
  );
  const last = CLINIC_ROOMS[CLINIC_ROOMS.length - 1]!;
  return (
    <header className="dlc-top" data-frame={walk ? 'walk' : 'page'}>
      <Link to="/deeplink" className="dlc-brand" onClick={walk?.toTop}>
        {brand}
      </Link>
      {walk ? (
        <a className="dlc-book" href={`#${roomAnchor(last.id)}`} onClick={walk.toLast}>
          {t('clinic.book', { defaultValue: 'Book a chair' })}
        </a>
      ) : (
        <Link to="/deeplink" hash={roomAnchor(last.id)} className="dlc-book">
          {t('clinic.book', { defaultValue: 'Book a chair' })}
        </Link>
      )}
    </header>
  );
}

/** Under the header of a subpage: the room the page belongs to, and the way back to it on the walk. */
export function RoomStrip({ room }: { room: ClinicRoom }) {
  const { t } = useTranslation('c-deeplink');
  const copy = useClinicCopy();
  const i = CLINIC_ROOMS.findIndex((r) => r.id === room.id);
  const name = copy[i]!.name;
  return (
    <nav className="dl-room" aria-label={t('clinic.room-nav', { defaultValue: 'Room' })}>
      <Link to="/deeplink" hash={roomAnchor(room.id)} className="dl-room-back">
        <span aria-hidden="true" className="dl-room-arrow" />
        {t('clinic.back-to-room', { defaultValue: 'Back to the {{room}}', room: name })}
      </Link>
      <span className="dl-room-no" aria-hidden="true">
        {String(i + 1).padStart(2, '0')} / {name}
      </span>
    </nav>
  );
}

interface NavItem {
  to: DlTo;
  label: string;
}

function useNav(): NavItem[] {
  const { t } = useTranslation('c-deeplink');
  return [
    { to: '/deeplink/co-scientist', label: t('nav.co-scientist', { defaultValue: 'The co-scientist' }) },
    { to: '/deeplink/capabilities', label: t('nav.capabilities', { defaultValue: 'Capabilities' }) },
    { to: '/deeplink/atlas', label: t('nav.atlas', { defaultValue: 'Atlas' }) },
    { to: '/deeplink/instrument', label: t('nav.instrument', { defaultValue: 'Instrument' }) },
    { to: '/deeplink/methods', label: t('nav.methods', { defaultValue: 'Methods' }) },
    { to: '/deeplink/open-problems', label: t('nav.open-problems', { defaultValue: 'Open problems' }) },
    { to: '/deeplink/bibliography', label: t('nav.bibliography', { defaultValue: 'Bibliography' }) },
    { to: '/deeplink/glossary', label: t('nav.glossary', { defaultValue: 'Glossary' }) },
    { to: '/deeplink/ethics', label: t('nav.ethics', { defaultValue: 'Ethics and neuro-rights' }) },
    { to: '/deeplink/charter', label: t('nav.charter', { defaultValue: 'Charter' }) },
  ];
}

export function Footer() {
  const { t } = useTranslation('c-deeplink');
  const items = useNav();
  const work = items.slice(0, 5);
  const record = items.slice(5);
  return (
    <footer className="dl-footer">
      <div className="dl-footer-inner">
        <nav className="dl-footer-cols" aria-label={t('footer.nav-label', { defaultValue: 'All pages' })}>
          <div>
            <p className="dl-footer-head">{t('footer.work', { defaultValue: 'The work' })}</p>
            {work.map((item) => (
              <DlLink key={item.to} to={item.to}>
                {item.label}
              </DlLink>
            ))}
          </div>
          <div>
            <p className="dl-footer-head">{t('footer.record', { defaultValue: 'The record' })}</p>
            {record.map((item) => (
              <DlLink key={item.to} to={item.to}>
                {item.label}
              </DlLink>
            ))}
          </div>
          <div>
            <p className="dl-footer-head">{t('footer.elsewhere', { defaultValue: 'Elsewhere' })}</p>
            <DlLink to="/deeplink">{t('footer.front', { defaultValue: 'Front page' })}</DlLink>
            <DlLink to="/deeplink/overview">{t('footer.overview', { defaultValue: 'Overview' })}</DlLink>
            <a href="/">{t('nav.back', { defaultValue: '← RMH Studios' })}</a>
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

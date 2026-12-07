/**
 * RMH Ladder's own site shell: everything under /rmhladder renders inside `.lx-root` (the Carceri palette, its
 * fonts and ornament), with its own header, menu overlay, footer, confirmation dialog, and — on the working app
 * pages — the app frame (page title cartouche and the reader's tabs). It uses nothing from the main site's chrome
 * and ignores the site's Day and Night editions: the ladder is always printed on its own paper.
 *
 * `children` stands in for the page when the route's error or not-found page renders.
 */
import { useEffect, useRef, useState } from 'react';
import type { ReactNode } from 'react';
import { Link, Outlet, useRouterState } from '@tanstack/react-router';
import { Menu, X } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { ConfirmProvider } from '../ui/confirm-dialog';
import { AppFrame, deskLabel } from './AppFrame';
import { ADMIN_NAV, PERSONAL_NAV, PUBLIC_NAV, isFrontPath, type FrontPage } from './nav';
import { StairRule } from './ornament';

export interface LadderViewer {
  isAuthenticated: boolean;
  isAdmin: boolean;
}

/** The emblem: a stair climbing through an arch to a keystone. */
/**
 * A link to one of the ladder's addresses given as a path string. The three public front pages share the
 * `/rmhladder/$page` route; every other address is its own route.
 */
export function SiteLink({
  to,
  className,
  children,
  ...rest
}: {
  to: string;
  className?: string;
  children: ReactNode;
  'aria-current'?: 'page';
}) {
  const front = /^\/rmhladder\/(how-it-works|rungs|faq)$/.exec(to);
  if (front) {
    return (
      <Link to="/rmhladder/$page" params={{ page: front[1] as FrontPage }} className={className} {...rest}>
        {children}
      </Link>
    );
  }
  return (
    <Link to={to as '/rmhladder/jobs'} className={className} {...rest}>
      {children}
    </Link>
  );
}

export function Emblem({ className = '' }: { className?: string }) {
  return (
    <svg className={`lx-emblem ${className}`} viewBox="0 0 40 40" aria-hidden focusable="false">
      <path d="M5 38V18a15 15 0 0 1 30 0v20" />
      <path d="M10 38V19a10 10 0 0 1 20 0v19" />
      <path d="M12 36h5v-4h4v-4h4v-4h4" />
      <path d="M17 3h6l-1 5h-4z" />
      <path d="M2 38h36" />
    </svg>
  );
}

function useFrontLinks() {
  const { t } = useTranslation('c-rmhladder');
  return [
    { to: '/rmhladder/how-it-works', label: t('nav.how', { defaultValue: 'How it works' }) },
    { to: '/rmhladder/rungs', label: t('nav.rungs', { defaultValue: 'The rungs' }) },
    { to: '/rmhladder/faq', label: t('nav.faq', { defaultValue: 'Questions' }) },
    { to: '/rmhladder/jobs', label: t('nav.jobs', { defaultValue: 'Browse jobs' }) },
  ] as const;
}

function Header({ viewer, pathname }: { viewer: LadderViewer; pathname: string }) {
  const { t } = useTranslation('c-rmhladder');
  const links = useFrontLinks();
  const [open, setOpen] = useState(false);
  const menuRef = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const el = menuRef.current;
    if (!el) return;
    if (open && !el.open && typeof el.showModal === 'function') el.showModal();
    if (!open && el.open) el.close();
  }, [open]);
  // A navigation from inside the menu closes it.
  useEffect(() => setOpen(false), [pathname]);

  const isCurrent = (to: string) => pathname === to || pathname.startsWith(`${to}/`);

  return (
    <header className="lx-header">
      <div className="lx-header__inner">
        <Link to="/rmhladder" className="lx-brand">
          <Emblem />
          <span className="lx-brand__name">{t('brand', { defaultValue: 'RMH Ladder' })}</span>
        </Link>
        <nav className="lx-header__nav" aria-label={t('nav.label', { defaultValue: 'RMH Ladder' })}>
          {links.map((l) => (
            <SiteLink
              key={l.to}
              to={l.to}
              className="lx-header__link"
              aria-current={isCurrent(l.to) ? 'page' : undefined}
            >
              {l.label}
            </SiteLink>
          ))}
        </nav>
        <div className="lx-header__end">
          {viewer.isAuthenticated ? (
            <Link to="/rmhladder/pipeline" className="lx-btn lx-header__cta" data-variant="primary" data-size="sm">
              {t('nav.desk', { defaultValue: 'Your pipeline' })}
            </Link>
          ) : (
            <Link
              to="/login"
              search={{ callbackURL: pathname }}
              className="lx-btn lx-header__cta"
              data-variant="primary"
              data-size="sm"
            >
              {t('nav.signIn', { defaultValue: 'Sign in' })}
            </Link>
          )}
          <button
            type="button"
            className="lx-header__menu"
            aria-haspopup="dialog"
            aria-expanded={open}
            onClick={() => setOpen(true)}
          >
            <Menu aria-hidden />
            <span className="sr-only">{t('nav.menu', { defaultValue: 'Menu' })}</span>
          </button>
        </div>
      </div>
      <dialog
        ref={menuRef}
        className="lx-menu"
        aria-label={t('nav.menu', { defaultValue: 'Menu' })}
        onCancel={(e) => {
          e.preventDefault();
          setOpen(false);
        }}
      >
        <div className="lx-menu__inner">
          <div className="lx-menu__head">
            <span className="lx-brand">
              <Emblem />
              <span className="lx-brand__name">{t('brand', { defaultValue: 'RMH Ladder' })}</span>
            </span>
            <button type="button" className="lx-header__menu" onClick={() => setOpen(false)}>
              <X aria-hidden />
              <span className="sr-only">{t('nav.close', { defaultValue: 'Close the menu' })}</span>
            </button>
          </div>
          <MenuLinks viewer={viewer} isCurrent={isCurrent} />
        </div>
      </dialog>
    </header>
  );
}

function MenuLinks({ viewer, isCurrent }: { viewer: LadderViewer; isCurrent: (to: string) => boolean }) {
  const { t } = useTranslation('c-rmhladder');
  const front = useFrontLinks();
  const desk = viewer.isAuthenticated ? [...PERSONAL_NAV, ...(viewer.isAdmin ? ADMIN_NAV : [])] : [];
  return (
    <nav className="lx-menu__nav" aria-label={t('nav.menu', { defaultValue: 'Menu' })}>
      <p className="lx-menu__group">{t('nav.groupFront', { defaultValue: 'The ladder' })}</p>
      <ul>
        <li>
          <Link to="/rmhladder" className="lx-menu__link">
            {t('nav.home', { defaultValue: 'The front page' })}
          </Link>
        </li>
        {front.map((l) => (
          <li key={l.to}>
            <SiteLink to={l.to} className="lx-menu__link" aria-current={isCurrent(l.to) ? 'page' : undefined}>
              {l.label}
            </SiteLink>
          </li>
        ))}
      </ul>
      {desk.length > 0 ? (
        <>
          <p className="lx-menu__group">{t('nav.groupDesk', { defaultValue: 'Your desk' })}</p>
          <ul className="lx-menu__desk">
            {[...PUBLIC_NAV, ...desk].map((l) => (
              <li key={l.to}>
                <Link
                  to={l.to}
                  className="lx-menu__link lx-menu__link--small"
                  aria-current={isCurrent(l.to) ? 'page' : undefined}
                >
                  <l.icon aria-hidden />
                  <DeskLabel label={l.label} />
                </Link>
              </li>
            ))}
          </ul>
        </>
      ) : null}
    </nav>
  );
}

function DeskLabel({ label }: { label: string }) {
  const { t } = useTranslation(['site', 'ladder-offers', 'ladder-insights']);
  return <>{deskLabel(t, label)}</>;
}

function Footer() {
  const { t } = useTranslation('c-rmhladder');
  const front = useFrontLinks();
  return (
    <footer className="lx-footer">
      <StairRule />
      <div className="lx-footer__inner">
        <div className="lx-footer__brand">
          <span className="lx-brand">
            <Emblem />
            <span className="lx-brand__name">{t('brand', { defaultValue: 'RMH Ladder' })}</span>
          </span>
          <p className="lx-footer__motto">
            {t('footer.motto', { defaultValue: 'Every rung verified. Every stair climbed on purpose.' })}
          </p>
        </div>
        <nav className="lx-footer__col" aria-label={t('footer.frontLabel', { defaultValue: 'The ladder' })}>
          <p className="lx-footer__head">{t('nav.groupFront', { defaultValue: 'The ladder' })}</p>
          <ul>
            {front.map((l) => (
              <li key={l.to}>
                <SiteLink to={l.to}>{l.label}</SiteLink>
              </li>
            ))}
          </ul>
        </nav>
        <nav className="lx-footer__col" aria-label={t('footer.deskLabel', { defaultValue: 'Your desk' })}>
          <p className="lx-footer__head">{t('nav.groupDesk', { defaultValue: 'Your desk' })}</p>
          <ul>
            <li>
              <Link to="/rmhladder/pipeline">{t('footer.pipeline', { defaultValue: 'Pipeline' })}</Link>
            </li>
            <li>
              <Link to="/rmhladder/resume">{t('footer.resume', { defaultValue: 'Resume review' })}</Link>
            </li>
            <li>
              <Link to="/rmhladder/offers">{t('footer.offers', { defaultValue: 'Compare offers' })}</Link>
            </li>
            <li>
              <Link to="/rmhladder/alerts">{t('footer.alerts', { defaultValue: 'Alerts' })}</Link>
            </li>
          </ul>
        </nav>
        <div className="lx-footer__note">
          <p>
            {t('footer.note', {
              defaultValue:
                'RMH Ladder reads public job boards and never applies on your behalf. A posting is listed only while its own page still shows it.',
            })}
          </p>
          <p className="lx-footer__small">
            <a href="/">{t('footer.studios', { defaultValue: '← RMH Studios' })}</a>
            <span>{t('footer.copyright', { defaultValue: '© 2026 RMH Studios' })}</span>
          </p>
        </div>
      </div>
    </footer>
  );
}

export function LadderLayout({ viewer, children }: { viewer: LadderViewer; children?: ReactNode }) {
  const { t } = useTranslation('c-rmhladder');
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const front = isFrontPath(pathname);
  const page = children ?? <Outlet />;
  return (
    <div className="lx-root" data-surface={front ? 'front' : 'app'}>
      <a className="lx-skip" href="#lx-main">
        {t('skip', { defaultValue: 'Skip to content' })}
      </a>
      <ConfirmProvider>
        <Header viewer={viewer} pathname={pathname} />
        <main id="lx-main" className="lx-main">
          {front || children ? (
            page
          ) : (
            <AppFrame viewer={viewer} pathname={pathname}>
              {page}
            </AppFrame>
          )}
        </main>
        <Footer />
      </ConfirmProvider>
    </div>
  );
}

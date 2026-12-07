/**
 * The fixed bar: the wordmark with the firm's mark, the primary links (the current one underlined and
 * `aria-current="page"`), and the Menu pill. Under 820px only the wordmark and Menu show. The bar keeps its own
 * `view-transition-name`, so it stays put while pages slide.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import { useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { CapLink, isCurrent } from '../ui/CapLink';
import { usePrimaryLinks } from './axes';
import { Mark } from './Mark';
import { Menu } from './Menu';
import { session } from '../tape/prefers';

export function TopBar() {
  const { t } = useTranslation('c-rmh-capital');
  const links = usePrimaryLinks();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const [open, setOpen] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const close = useCallback(() => setOpen(false), []);

  useEffect(() => {
    setOpen(false);
  }, [pathname]);

  useEffect(() => {
    const id = window.setTimeout(() => {
      session.live = true;
    }, 0);
    return () => window.clearTimeout(id);
  }, []);

  return (
    <>
      <header className="rc-top">
        <CapLink
          to="/rmh-capital"
          className="rc-brand"
          aria-label={t('rmh-capital-home', { defaultValue: 'RMH Capital home' })}
        >
          <Mark />
          <span className="rc-brand-word">{t('ax-chrome-wordmark', { defaultValue: 'RMH Capital' })}</span>
        </CapLink>
        <nav className="rc-top-nav" aria-label={t('nav-primary', { defaultValue: 'Primary' })}>
          {links.map((l) => (
            <CapLink key={l.to} to={l.to} className="rc-top-link" aria-current={isCurrent(pathname, l.to)}>
              {l.label}
            </CapLink>
          ))}
        </nav>
        <button
          ref={toggle}
          type="button"
          className="rc-menu-btn"
          aria-haspopup="dialog"
          aria-expanded={open}
          onClick={() => setOpen(true)}
        >
          {t('open-menu-word', { defaultValue: 'Menu' })}
        </button>
      </header>
      {open ? <Menu onClose={close} toggleRef={toggle} /> : null}
    </>
  );
}

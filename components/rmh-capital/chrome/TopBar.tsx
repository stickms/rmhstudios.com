/**
 * The fixed bar: the wordmark with the firm's mark, the primary links (the current one underlined and
 * `aria-current="page"`; on the journey, the chapter under the marker), and the Menu pill. A link to a journey
 * chapter travels the tape there when the journey is on screen (ui/CapLink). Under 820px only the wordmark and Menu show. The bar keeps its own
 * `view-transition-name`, so it stays put while pages slide. It is glass over the tape (`rc-glass rc-glass--bar`,
 * refracting along its foot) and the Menu pill is a line glass control; the panels' grounds run under both. It takes
 * the ground the rail reads (`.rc-rail[data-rc-ground]`): deep once a deep ground fills half the screen. The bar's backdrop filter makes it a containing block for fixed descendants, so
 * the menu is rendered beside it (a sibling in `.rmhc-root`), never inside it.
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import { useRouterState } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { useGlass } from '../glass/useGlass';
import { CapLink } from '../ui/CapLink';
import { useCurrentLink, usePrimaryLinks } from './axes';
import { Mark } from './Mark';
import { Menu } from './Menu';
import { session } from '../tape/prefers';

export function TopBar() {
  const { t } = useTranslation('c-rmh-capital');
  const links = usePrimaryLinks();
  const current = useCurrentLink();
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const [open, setOpen] = useState(false);
  const toggle = useRef<HTMLButtonElement>(null);
  const bar = useRef<HTMLElement>(null);
  useGlass(bar, 'bar-top');
  useGlass(toggle, 'control');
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
      <header ref={bar} className="rc-top rc-glass rc-glass--bar">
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
            <CapLink key={l.to} to={l.to} className="rc-top-link" aria-current={current(l.to)}>
              {l.label}
            </CapLink>
          ))}
        </nav>
        <button
          ref={toggle}
          type="button"
          className="rc-menu-btn rc-glass rc-glass--line"
          aria-haspopup="dialog"
          aria-expanded={open}
          onClick={() => setOpen(true)}
        >
          {t('open-menu-word', { defaultValue: 'Menu' })}
        </button>
      </header>
      {/* A sibling of the bar, not a child: see above. */}
      {open ? <Menu onClose={close} toggleRef={toggle} /> : null}
    </>
  );
}

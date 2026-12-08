/**
 * The menu: a full-screen dialog on the deep tone listing every page as a large row, with what x measures on that
 * page at the row's inline end where it is a quantity ("x US dollars, log scale"; a page whose axis is its own name
 * shows nothing there); on the journey the chapter under the marker is the current row, and a chapter's row closes the
 * menu and travels the tape there. Rendered only while open. Focus moves to the first row and returns to the Menu button; Tab
 * cycles inside; Escape closes; everything behind it is `inert` (set on the client only, so server HTML never
 * carries it). Rows widen on hover (font-stretch); the open is a short GSAP wipe, none under reduced motion.
 */
import { useCallback, useEffect, useRef } from 'react';
import type { RefObject } from 'react';
import { useTranslation } from 'react-i18next';
import { gsap } from '../tape/gsap';
import { prefersReducedMotion } from '../tape/prefers';
import { useGlass } from '../glass/useGlass';
import { CapLink } from '../ui/CapLink';
import { axisIsQuantity, useAllPages, useAxes, useCurrentLink } from './axes';
import { Mark } from './Mark';

const FOCUSABLE = 'a[href], button:not([disabled]), [tabindex]:not([tabindex="-1"])';

export function Menu({ onClose, toggleRef }: { onClose: () => void; toggleRef: RefObject<HTMLButtonElement | null> }) {
  const { t } = useTranslation('c-rmh-capital');
  const pages = useAllPages();
  const axes = useAxes();
  const current = useCurrentLink();
  const ref = useRef<HTMLDivElement>(null);
  const closing = useRef(false);
  const closeBtn = useRef<HTMLButtonElement>(null);
  useGlass(closeBtn, 'control');

  const close = useCallback(() => {
    const el = ref.current;
    if (closing.current) return;
    closing.current = true;
    if (!el || prefersReducedMotion()) return onClose();
    gsap.to(el, { opacity: 0, duration: 0.18, ease: 'power2.in', onComplete: onClose });
  }, [onClose]);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const root = el.closest('.rmhc-root');
    const behind = root ? Array.from(root.children).filter((c): c is HTMLElement => c !== el && c instanceof HTMLElement) : [];
    behind.forEach((b) => b.setAttribute('inert', ''));
    el.querySelector<HTMLElement>('.rc-menu-row')?.focus();

    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.preventDefault();
        close();
        return;
      }
      if (e.key !== 'Tab') return;
      const items = Array.from(el.querySelectorAll<HTMLElement>(FOCUSABLE));
      if (!items.length) return;
      const first = items[0]!;
      const last = items[items.length - 1]!;
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first.focus();
      }
    };
    document.addEventListener('keydown', onKey);

    const ctx = prefersReducedMotion()
      ? null
      : gsap.context(() => {
          gsap.from(el, { clipPath: 'inset(0 0 100% 0)', duration: 0.55, ease: 'power3.inOut' });
          // Both ends are stated and the inline styles cleared at the end: a link's own opacity transition is still
          // running when development's second effect pass starts, and a tween that read its end from the page
          // would settle on that half-faded value and leave the rows invisible.
          gsap.fromTo(
            el.querySelectorAll('.rc-menu-row'),
            { yPercent: 60, opacity: 0 },
            {
              yPercent: 0,
              opacity: 1,
              duration: 0.6,
              ease: 'power3.out',
              stagger: 0.035,
              delay: 0.18,
              clearProps: 'opacity,transform',
            },
          );
        }, el);

    const toggle = toggleRef.current;
    return () => {
      ctx?.revert();
      document.removeEventListener('keydown', onKey);
      behind.forEach((b) => b.removeAttribute('inert'));
      toggle?.focus();
    };
  }, [close, toggleRef]);

  return (
    <div
      ref={ref}
      id="rc-menu"
      className="rc-menu rc-tone-deep"
      role="dialog"
      aria-modal="true"
      aria-label={t('nav-menu-label', { defaultValue: 'Menu' })}
    >
      <div className="rc-menu-bar">
        <span className="rc-brand rc-brand--static">
          <Mark />
          <span className="rc-brand-word">{t('ax-chrome-wordmark', { defaultValue: 'RMH Capital' })}</span>
        </span>
        <button ref={closeBtn} type="button" className="rc-menu-btn rc-glass rc-glass--line" onClick={close}>
          {t('close-menu', { defaultValue: 'Close' })}
        </button>
      </div>
      <nav className="rc-menu-nav" aria-label={t('ax-chrome-menu-pages', { defaultValue: 'Every page' })}>
        <ul className="rc-menu-list">
          {pages.map((p) => (
            <li key={p.to}>
              <CapLink to={p.to} className="rc-menu-row" aria-current={current(p.to)} onClick={onClose}>
                <span className="rc-menu-name">{p.label}</span>
                {axisIsQuantity(p.page) ? (
                  <span className="rc-menu-axis rc-t-axis">
                    <span className="rc-menu-x" aria-hidden="true">
                      x
                    </span>
                    <span>{axes[p.page]}</span>
                  </span>
                ) : null}
              </CapLink>
            </li>
          ))}
        </ul>
      </nav>
      <div className="rc-menu-foot rc-t-small">
        <a href="/rmh-capital-board-book.html">{t('operating-atlas', { defaultValue: 'Operating Atlas' })}</a>
        <a href="/">{t('ax-chrome-back-studios', { defaultValue: 'Back to RMH Studios' })}</a>
      </div>
    </div>
  );
}

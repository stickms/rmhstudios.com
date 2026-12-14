import { useEffect, useState } from 'react';
import { Link } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { FOOT_LINKS } from './foot-links';

/**
 * The reader's local time to the minute, after hydration only (the server cannot know the reader's clock, so the first
 * paint holds a placeholder of the same width). One timeout to the next minute's turn, re-armed each minute, and none
 * while the tab is hidden: nothing ticks that nobody can see (docs/design-sources.md SR3).
 */
function useMinuteClock(locale: string): string | null {
  const [label, setLabel] = useState<string | null>(null);
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const format = new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' });
    const tick = () => {
      clearTimeout(timer);
      if (document.hidden) return;
      const now = new Date();
      setLabel(format.format(now));
      timer = setTimeout(tick, 60_000 - (now.getSeconds() * 1000 + now.getMilliseconds()) + 50);
    };
    tick();
    document.addEventListener('visibilitychange', tick);
    return () => {
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', tick);
    };
  }, [locale]);
  return label;
}

/**
 * The margin's foot: the pages a site has to carry but few people look for, kept off the section list so the sidebar
 * stays about where you are going, in mono capitals over a hairline; then Broadsheet's colophon, the studio's name and
 * the reader's own clock on a 2px ink rule (MONOLOG's footer, components/shell/REFERENCES.md). It sits at the bottom of
 * the margin column, after whatever the page portals in (site-shell.css `.site-margin__foot`). The pages are
 * `FOOT_LINKS`, shared with /sections.
 */
export function MarginFooter() {
  const { t, i18n } = useTranslation('feed');
  const clock = useMinuteClock(i18n?.language || 'en');
  return (
    <>
      <nav
        className="site-margin__foot"
        aria-label={t('shell-margin-foot-label', {
          defaultValue: 'More pages',
        })}
      >
        {FOOT_LINKS.map((link) => (
          <Link key={link.to} to={link.to} className="site-margin__foot-link">
            {t(link.tKey, { defaultValue: link.label })}
          </Link>
        ))}
      </nav>
      <p className="site-margin__colophon">
        <span>{t('shell-colophon', { defaultValue: 'RMH Studios' })}</span>
        <span>
          <span className="sr-only">{t('shell-colophon-time', { defaultValue: 'Your time' })} </span>
          <time suppressHydrationWarning>{clock ?? '--:--'}</time>
        </span>
      </p>
    </>
  );
}

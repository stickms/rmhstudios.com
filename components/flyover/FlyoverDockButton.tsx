import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { flyoverPageOff, onFlyoverPage, toggleFlyoverPage } from '@/lib/flyover/page-toggle';
import { FlyoverIcon, useFlyoverIconAmount } from './FlyoverIcon';
import './flyover-dock.css';

/**
 * The desktop dock's page toggle (docs/flyover.md): a third icon in `MarginActions`' row that switches the
 * flyover on or off for THIS page view, never the stored setting (the Appearance row is that). It is its own chunk
 * (with `flyover-dock.css`, so the site sheet does not grow, B5), loaded only on a page that has a flyover surface and
 * the flyover on (`MarginActions`), so "showing" is simply "not switched off for this page".
 * It shares `.site-margin__top`'s grow-in; the stylesheet adds the drawn-in icon and the clipped-in tooltip. The label
 * names what the press does ("Flat page" while the flyover is showing, "Flyover" while it is not), `aria-pressed`
 * says which state the page is in. Its focus ring is the global K10 ring.
 */
export default function FlyoverDockButton({ past }: { past: boolean }) {
  const { t } = useTranslation('flyover-settings');
  const [showing, setShowing] = useState(() => typeof document !== 'undefined' && !flyoverPageOff());
  const [active, setActive] = useState(false);
  useEffect(() => {
    setShowing(!flyoverPageOff());
    return onFlyoverPage((off) => setShowing(!off));
  }, []);
  const amount = useFlyoverIconAmount(active || showing, null);
  const label = showing
    ? t('setting-dock-flat', { defaultValue: 'Flat page' })
    : t('setting-dock-fly', { defaultValue: 'Flyover' });
  return (
    // ui-handrolled-ok: the dock pairs with MarginActions' back-to-top (same .site-margin__top grow-in, round 44 px)
    <button
      type="button"
      className="site-margin__top fly-dock flex h-11 items-center justify-center rounded-full text-site-text hover:bg-site-bg-subtle"
      data-shown={past || undefined}
      inert={!past}
      aria-pressed={showing}
      aria-label={label}
      onClick={() => toggleFlyoverPage()}
      onPointerEnter={() => setActive(true)}
      onPointerLeave={() => setActive(false)}
      onFocus={() => setActive(true)}
      onBlur={() => setActive(false)}
    >
      <FlyoverIcon amount={amount} size={22} className="shrink-0" />
      <span className="fly-dock__tip surface-overlay t-meta" aria-hidden="true">
        {label}
      </span>
    </button>
  );
}

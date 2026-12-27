import { useCallback, useRef, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Ellipsis } from 'lucide-react';
import { AnchoredMenu } from '@/components/ui/anchored-menu';
import { Button } from '@/components/ui/button';
import { MenuItem } from '@/components/ui/menu';
import type { NavLeaf } from '@/lib/sidebar-nav';

/**
 * The stem's last row while some of its places have given way (use-stem-fit.ts shows it then): a menu of those places,
 * so none is out of reach. Closed in the server's HTML, where the lists clip instead.
 */
export function StemMore({ places, wordFor }: { places: readonly NavLeaf[]; wordFor: (leaf: NavLeaf) => string }) {
  const { t } = useTranslation('feed');
  const rowRef = useRef<HTMLLIElement>(null);
  const buttonRef = useRef<HTMLButtonElement>(null);
  const [rest, setRest] = useState<readonly NavLeaf[] | null>(null);
  const close = useCallback(() => setRest(null), []);
  const label = t('shell-more-places', { defaultValue: 'More' });

  const toggle = () => {
    // Which places gave way is the fit's, on the rows themselves; it is read when the menu opens.
    const gone = new Set(
      Array.from(
        rowRef.current?.closest('.site-sidebar')?.querySelectorAll<HTMLElement>('li[data-place][data-yield]') ?? [],
        (li) => li.dataset.place,
      ),
    );
    setRest((was) => (was ? null : places.filter((leaf) => gone.has(leaf.id))));
  };

  return (
    <li ref={rowRef} className="site-sidebar__overflow" data-yield="" inert>
      <Button
        ref={buttonRef}
        type="button"
        variant="ghost"
        size="icon"
        className="site-sidebar__link"
        aria-haspopup="menu"
        aria-expanded={rest !== null}
        onClick={toggle}
      >
        <Ellipsis aria-hidden />
        <span className="site-sidebar__label">{label}</span>
      </Button>
      <AnchoredMenu open={rest !== null} onClose={close} anchorRef={buttonRef} label={label} side="top" align="start">
        {(rest ?? []).map((leaf) => (
          <MenuItem key={leaf.id} icon={leaf.icon} href={leaf.href} onClick={close}>
            {wordFor(leaf)}
          </MenuItem>
        ))}
      </AnchoredMenu>
    </li>
  );
}

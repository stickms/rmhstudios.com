/**
 * The offices on a phone's "Our offices" stop (FirmChapter.tsx; a desktop's "Who we are" is a stack instead): the globe over
 * the twelve cities, each with its local time. Pointing at a city, focusing it or pressing it turns the globe to its meridian and lights its pin. The cities
 * are buttons, not links: the journey's one link to Contact is the close's.
 */
import { useState } from 'react';
import { Globe } from '../scene/globe/Globe';
import type { OfficeId } from '../scene/globe/globe-math';
import { useClocks, useOffices } from '../ui/offices';

export function FirmOffices({ label }: { label: string }) {
  const offices = useOffices();
  const clock = useClocks();
  const [active, setActive] = useState<OfficeId>('ny');
  return (
    <div className="rc-firm-offices" role="group" aria-label={label}>
      <div className="rc-firm-globe">
        <Globe office={active} className="rc-scene--fill" />
      </div>
      <ul className="rc-firm-cities">
        {offices.map((o) => (
          <li key={o.id}>
            <button
              type="button"
              className="rc-firm-city"
              aria-pressed={o.id === active}
              onClick={() => setActive(o.id)}
              onFocus={() => setActive(o.id)}
              onPointerEnter={(e) => {
                if (e.pointerType === 'mouse') setActive(o.id);
              }}
            >
              <span className="rc-t-name rc-firm-city-name">{o.city}</span>
              <span className="rc-t-figure rc-firm-city-time">{clock(o.zone)}</span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}

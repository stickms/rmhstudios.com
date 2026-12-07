/**
 * The ride card row: seven class pictures (each the ancestor of its body, drawn in the app's two colours), one snap row. The
 * chosen card lifts, carries a tick and a heavier border: state is never the colour alone. Each card is a button that
 * is pressed or not; the chosen class's own line is read out beneath the row.
 */
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { RIDE_CLASSES, type RideClassId } from '@/lib/rideshare/classes';
import { modelSlugFor } from '@/lib/rmh-cars/site';

interface RideClassPickerProps {
  value: RideClassId;
  onChange: (id: RideClassId) => void;
  /** Optional per-class fare label, keyed by ride class id. */
  fareLabels?: Partial<Record<RideClassId, string>>;
}

export function RideClassPicker({ value, onChange, fareLabels }: RideClassPickerProps) {
  const { t } = useTranslation('c-rideshare');
  const fmt = useLocaleFormat();
  const chosen = RIDE_CLASSES.find((c) => c.id === value) ?? RIDE_CLASSES[0]!;
  return (
    <div className="rd-classes">
      <div className="rd-class-row" role="group" aria-label={t('pick-your-ride', { defaultValue: 'Pick your ride' })}>
        {RIDE_CLASSES.map((cls) => {
          const selected = cls.id === value;
          const slug = modelSlugFor(cls.id);
          return (
            <button
              key={cls.id}
              type="button"
              onClick={() => onChange(cls.id)}
              aria-pressed={selected}
              className="rd-class"
              data-on={selected ? 'yes' : 'no'}
            >
              <span className="rd-class-tick" aria-hidden="true">
                {selected ? '✓' : ''}
              </span>
              <span className="rd-class-car" aria-hidden="true">
                {slug ? <img src={`/images/rmh-cars/ride-${slug}.webp`} alt="" width={360} height={216} loading="lazy" decoding="async" /> : null}
              </span>
              <span className="rd-class-name">{cls.name}</span>
              <span className="rd-class-seats">
                {t('class-seat-count', { defaultValue_one: '{{n}} seat', defaultValue_other: '{{n}} seats', count: cls.seats, n: fmt.number(cls.seats) })}
              </span>
              <span className="rd-class-fare">{fareLabels?.[cls.id] ?? t('class-fare-none', { defaultValue: '—' })}</span>
            </button>
          );
        })}
      </div>
      <p className="rd-class-desc" aria-live="polite">
        <strong>{chosen.tagline}.</strong> {chosen.description}
      </p>
    </div>
  );
}

import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { NumberField, LabeledSelect } from '@/components/toolbox/fields';
import { FieldError, ResultRow, ToolFrame, ToolSection, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { tripCost, type DistanceUnit, type EconomyUnit } from '@/lib/toolbox/trip';

export function TripTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const [distance, setDistance] = useState('300');
  const [distanceUnit, setDistanceUnit] = useState<DistanceUnit>('mi');
  const [economy, setEconomy] = useState('28');
  const [economyUnit, setEconomyUnit] = useState<EconomyUnit>('mpg');
  const [price, setPrice] = useState('3.80');
  const [roundTrip, setRoundTrip] = useState(false);
  const [people, setPeople] = useState('1');

  const valid = Number(distance) >= 0 && Number(economy) > 0 && Number(price) >= 0;
  const result = valid
    ? tripCost({ distance: Number(distance), distanceUnit, economy: Number(economy), economyUnit, fuelPrice: Number(price), roundTrip, people: Number(people) || 1 })
    : null;
  const money = (v: number) => new Intl.NumberFormat(locale, { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(v);
  const num = (v: number) => new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(v);

  return (
    <ToolFrame slug="trip">
      <div className="grid gap-4 sm:grid-cols-2">
        <NumberField label={t('trip-distance', { defaultValue: 'Distance' })} value={distance} onChange={setDistance} min={0} />
        <LabeledSelect
          label={t('trip-distance-unit', { defaultValue: 'Distance in' })}
          value={distanceUnit}
          onChange={setDistanceUnit}
          options={[
            { value: 'mi', label: t('trip-miles', { defaultValue: 'Miles' }) },
            { value: 'km', label: t('trip-km', { defaultValue: 'Kilometres' }) },
          ]}
        />
        <NumberField label={t('trip-economy', { defaultValue: 'Fuel economy' })} value={economy} onChange={setEconomy} min={0} invalid={!(Number(economy) > 0)} />
        <LabeledSelect
          label={t('trip-economy-unit', { defaultValue: 'Economy in' })}
          value={economyUnit}
          onChange={setEconomyUnit}
          options={[
            { value: 'mpg', label: t('trip-mpg', { defaultValue: 'Miles per US gallon' }) },
            { value: 'l100', label: t('trip-l100', { defaultValue: 'Litres per 100 km' }) },
            { value: 'kml', label: t('trip-kml', { defaultValue: 'Kilometres per litre' }) },
          ]}
        />
        <NumberField
          label={economyUnit === 'mpg' ? t('trip-price-gallon', { defaultValue: 'Fuel price per US gallon' }) : t('trip-price-litre', { defaultValue: 'Fuel price per litre' })}
          value={price}
          onChange={setPrice}
          min={0}
        />
        <NumberField label={t('trip-people', { defaultValue: 'People sharing the cost' })} value={people} onChange={setPeople} min={1} step="1" />
      </div>
      <ToolSwitch label={t('trip-round', { defaultValue: 'Round trip' })} checked={roundTrip} onCheckedChange={setRoundTrip} />
      {!valid && <FieldError>{t('trip-error', { defaultValue: 'Enter a distance, a fuel economy above zero and a price.' })}</FieldError>}
      {result && (
        <ToolSection title={t('trip-result', { defaultValue: 'Fuel cost' })}>
          <p className="t-title font-mono" aria-live="polite">
            {money(result.cost)}
          </p>
          <div>
            <ResultRow label={t('trip-fuel', { defaultValue: 'Fuel needed' })} value={economyUnit === 'mpg' ? t('trip-gallons', { defaultValue: '{{n}} gallons', n: num(result.gallons) }) : t('trip-litres', { defaultValue: '{{n}} litres', n: num(result.litres) })} />
            <ResultRow label={t('trip-per-person', { defaultValue: 'Per person' })} value={money(result.perPerson)} />
            <ResultRow label={distanceUnit === 'mi' ? t('trip-per-mile', { defaultValue: 'Per mile' }) : t('trip-per-km', { defaultValue: 'Per kilometre' })} value={money(distanceUnit === 'mi' ? result.perMile : result.perKm)} />
          </div>
        </ToolSection>
      )}
    </ToolFrame>
  );
}

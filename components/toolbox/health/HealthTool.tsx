import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Tabs } from '@/components/ui/tabs';
import { NumberField, LabeledSelect } from '@/components/toolbox/fields';
import { FieldError, ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { bmi, bmiCategory, bmr, dailyCalories, healthyRangeKg, inchesToCm, poundsToKg, type Activity, type Sex } from '@/lib/toolbox/health';

type Units = 'metric' | 'imperial';

export function HealthTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const [units, setUnits] = useState<Units>('metric');
  const [weight, setWeight] = useState('70');
  const [height, setHeight] = useState('175');
  const [age, setAge] = useState('30');
  const [sex, setSex] = useState<Sex>('female');
  const [activity, setActivity] = useState<Activity>('light');

  const changeUnits = (next: Units) => {
    if (next === units) return;
    const w = Number(weight);
    const h = Number(height);
    if (Number.isFinite(w) && w > 0) setWeight(String(Math.round((next === 'imperial' ? w / 0.45359237 : poundsToKg(w)) * 10) / 10));
    if (Number.isFinite(h) && h > 0) setHeight(String(Math.round((next === 'imperial' ? h / 2.54 : inchesToCm(h)) * 10) / 10));
    setUnits(next);
  };

  const kg = units === 'metric' ? Number(weight) : poundsToKg(Number(weight));
  const cm = units === 'metric' ? Number(height) : inchesToCm(Number(height));
  const ageYears = Number(age);
  const valid = kg > 0 && kg < 700 && cm > 50 && cm < 275;
  const value = valid ? bmi(kg, cm) : Number.NaN;
  const [low, high] = valid ? healthyRangeKg(cm) : [0, 0];
  const energy = valid && ageYears >= 15 && ageYears <= 120 ? bmr(sex, kg, cm, ageYears) : Number.NaN;
  const tdee = Number.isFinite(energy) ? dailyCalories(energy, activity) : Number.NaN;
  const w = (v: number) => new Intl.NumberFormat(locale, { maximumFractionDigits: 1 }).format(units === 'metric' ? v : v / 0.45359237);
  const kcal = (v: number) => new Intl.NumberFormat(locale, { maximumFractionDigits: 0 }).format(v);
  const wUnit = units === 'metric' ? t('health-kg', { defaultValue: 'kg' }) : t('health-lb', { defaultValue: 'lb' });

  const category = (c: ReturnType<typeof bmiCategory>) => {
    switch (c) {
      case 'underweight':
        return t('health-cat-under', { defaultValue: 'Underweight' });
      case 'normal':
        return t('health-cat-normal', { defaultValue: 'Healthy range' });
      case 'overweight':
        return t('health-cat-over', { defaultValue: 'Overweight' });
      case 'obese':
        return t('health-cat-obese', { defaultValue: 'Obese range' });
    }
  };

  return (
    <ToolFrame slug="health">
      <Tabs
        value={units}
        onChange={(id) => changeUnits(id as Units)}
        aria-label={t('health-units', { defaultValue: 'Units' })}
        tabs={[
          { id: 'metric', label: t('health-metric', { defaultValue: 'Metric (kg, cm)' }) },
          { id: 'imperial', label: t('health-imperial', { defaultValue: 'Imperial (lb, in)' }) },
        ]}
      />
      <div className="grid gap-4 sm:grid-cols-2">
        <NumberField label={units === 'metric' ? t('health-weight-kg', { defaultValue: 'Weight (kg)' }) : t('health-weight-lb', { defaultValue: 'Weight (lb)' })} value={weight} onChange={setWeight} min={0} />
        <NumberField label={units === 'metric' ? t('health-height-cm', { defaultValue: 'Height (cm)' }) : t('health-height-in', { defaultValue: 'Height (inches)' })} value={height} onChange={setHeight} min={0} />
        <NumberField label={t('health-age', { defaultValue: 'Age' })} value={age} onChange={setAge} min={15} max={120} step="1" />
        <LabeledSelect
          label={t('health-sex', { defaultValue: 'For the calorie estimate' })}
          value={sex}
          onChange={setSex}
          options={[
            { value: 'female', label: t('health-female', { defaultValue: 'Female formula' }) },
            { value: 'male', label: t('health-male', { defaultValue: 'Male formula' }) },
          ]}
        />
        <LabeledSelect
          label={t('health-activity', { defaultValue: 'Activity' })}
          value={activity}
          onChange={setActivity}
          options={[
            { value: 'sedentary', label: t('health-act-sedentary', { defaultValue: 'Little or no exercise' }) },
            { value: 'light', label: t('health-act-light', { defaultValue: 'Light, 1 to 3 days a week' }) },
            { value: 'moderate', label: t('health-act-moderate', { defaultValue: 'Moderate, 3 to 5 days a week' }) },
            { value: 'active', label: t('health-act-active', { defaultValue: 'Hard, 6 to 7 days a week' }) },
            { value: 'very-active', label: t('health-act-very', { defaultValue: 'Very hard, physical job or twice a day' }) },
          ]}
        />
      </div>
      {!valid && <FieldError>{t('health-error', { defaultValue: 'Enter a weight and a height in a realistic range.' })}</FieldError>}
      {valid && (
        <>
          <ToolSection title={t('health-bmi', { defaultValue: 'Body mass index' })}>
            <p className="t-title font-mono" aria-live="polite">
              {value.toFixed(1)} <span className="t-body text-site-text-muted">{category(bmiCategory(value))}</span>
            </p>
            <ResultRow
              label={t('health-range', { defaultValue: 'Healthy range at this height' })}
              value={`${w(low)} – ${w(high)} ${wUnit}`}
            />
          </ToolSection>
          {Number.isFinite(tdee) && (
            <ToolSection title={t('health-energy', { defaultValue: 'Daily calories' })}>
              <div>
                <ResultRow label={t('health-bmr', { defaultValue: 'At rest' })} value={kcal(energy)} />
                <ResultRow label={t('health-maintain', { defaultValue: 'To stay the same weight' })} value={kcal(tdee)} />
                <ResultRow label={t('health-lose', { defaultValue: 'To lose about 0.5 kg (1 lb) a week' })} value={kcal(Math.max(tdee - 500, 0))} />
                <ResultRow label={t('health-gain', { defaultValue: 'To gain about 0.5 kg (1 lb) a week' })} value={kcal(tdee + 500)} />
              </div>
            </ToolSection>
          )}
          <p className="t-meta">
            {t('health-note', { defaultValue: 'These are screening estimates for adults, not medical advice. BMI ignores muscle and build; talk to a professional about your own goals.' })}
          </p>
        </>
      )}
    </ToolFrame>
  );
}

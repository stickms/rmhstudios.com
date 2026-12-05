import { useEffect, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { LabeledInput } from '@/components/toolbox/fields';
import { FieldError, ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { ageOn, formatPlainDate, nextBirthday, todayFrom } from '@/lib/toolbox/age';
import { parsePlainDate, toDayNumber } from '@/lib/toolbox/date-calc';

export function AgeTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const [birth, setBirth] = useState('');
  const [on, setOn] = useState('');
  // Today in the visitor's zone is only known in the browser.
  useEffect(() => {
    setOn(formatPlainDate(todayFrom(Date.now(), -new Date().getTimezoneOffset())));
  }, []);

  const b = parsePlainDate(birth);
  const d = parsePlainDate(on);
  const age = b && d ? ageOn(b, d) : null;
  const next = b && d && age ? nextBirthday(b, d) : null;
  const num = (n: number) => new Intl.NumberFormat(locale).format(n);
  const weekdayName = (day: number) => new Intl.DateTimeFormat(locale, { weekday: 'long', timeZone: 'UTC' }).format(new Date(Date.UTC(2023, 0, 1 + day)));
  const longDate = (date: { year: number; month: number; day: number }) =>
    new Intl.DateTimeFormat(locale, { dateStyle: 'full', timeZone: 'UTC' }).format(new Date(toDayNumber(date) * 86_400_000));

  return (
    <ToolFrame slug="age">
      <div className="grid gap-4 sm:grid-cols-2">
        <LabeledInput label={t('age-birth', { defaultValue: 'Date of birth' })} value={birth} onChange={setBirth} type="date" invalid={birth !== '' && !b} />
        <LabeledInput label={t('age-on', { defaultValue: 'Age on' })} value={on} onChange={setOn} type="date" invalid={on !== '' && !d} />
      </div>
      {b && d && !age && <FieldError>{t('age-error-order', { defaultValue: 'The birth date is after the other date.' })}</FieldError>}
      {age && (
        <>
          <ToolSection title={t('age-result', { defaultValue: 'Age' })}>
            <p className="t-title" aria-live="polite">
              {t('age-ymd', { defaultValue: '{{years}} years, {{months}} months, {{days}} days', years: age.years, months: age.months, days: age.days })}
            </p>
            <div>
              <ResultRow label={t('age-months', { defaultValue: 'In months' })} value={num(age.totalMonths)} />
              <ResultRow label={t('age-weeks', { defaultValue: 'In weeks' })} value={num(age.totalWeeks)} />
              <ResultRow label={t('age-days', { defaultValue: 'In days' })} value={num(age.totalDays)} />
              <ResultRow label={t('age-hours', { defaultValue: 'In hours' })} value={num(age.totalDays * 24)} />
              <ResultRow label={t('age-weekday', { defaultValue: 'Born on a' })} mono={false} value={weekdayName(age.bornWeekday)} />
            </div>
          </ToolSection>
          {next && (
            <ToolSection title={t('age-next', { defaultValue: 'Next birthday' })}>
              <div>
                <ResultRow label={t('age-next-date', { defaultValue: 'Date' })} mono={false} value={longDate(next.date)} />
                <ResultRow
                  label={t('age-next-in', { defaultValue: 'In' })}
                  mono={false}
                  value={next.inDays === 0 ? t('age-today', { defaultValue: 'Today' }) : t('age-next-days', { defaultValue_one: '{{count}} day', defaultValue: '{{count}} days', count: next.inDays })}
                />
                <ResultRow label={t('age-turning', { defaultValue: 'Turning' })} value={next.turning} />
              </div>
            </ToolSection>
          )}
        </>
      )}
    </ToolFrame>
  );
}

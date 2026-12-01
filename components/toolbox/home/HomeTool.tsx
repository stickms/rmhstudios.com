import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Tabs } from '@/components/ui/tabs';
import { NumberField } from '@/components/toolbox/fields';
import { FieldError, ResultRow, ToolFrame, ToolSection, ToolSwitch } from '@/components/toolbox/ToolFrame';
import { affordability, payment, rentVsBuy } from '@/lib/toolbox/home';

type Mode = 'afford' | 'rent';

const n = (s: string) => Number(s);

export function HomeTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const money = (v: number) => new Intl.NumberFormat(locale, { maximumFractionDigits: 0 }).format(v);
  const [mode, setMode] = useState<Mode>('afford');
  // Shared between both views.
  const [rate, setRate] = useState('6.5');
  const [years, setYears] = useState('30');
  const [taxPct, setTaxPct] = useState('1.2');
  const [insurance, setInsurance] = useState('150');
  // Affordability.
  const [income, setIncome] = useState('120000');
  const [debts, setDebts] = useState('400');
  const [down, setDown] = useState('60000');
  // Rent vs buy.
  const [price, setPrice] = useState('400000');
  const [downPct, setDownPct] = useState('20');
  const [rent, setRent] = useState('2200');
  const [horizon, setHorizon] = useState('10');
  const [appreciation, setAppreciation] = useState('3');
  const [invest, setInvest] = useState('5');
  const [detail, setDetail] = useState(false);

  const afford = affordability({
    annualIncome: n(income),
    monthlyDebts: n(debts) || 0,
    annualRatePercent: n(rate),
    years: n(years),
    downPayment: n(down) || 0,
    propertyTaxPercent: n(taxPct) || 0,
    insuranceMonthly: n(insurance) || 0,
    frontPercent: 28,
    backPercent: 36,
  });
  const inputsOk = n(rate) >= 0 && n(years) >= 1 && n(income) > 0;

  const horizonYears = Math.min(40, Math.max(1, Math.round(n(horizon))));
  const compare = rentVsBuy({
    price: n(price),
    downPaymentPercent: n(downPct),
    annualRatePercent: n(rate),
    loanYears: n(years),
    propertyTaxPercent: n(taxPct) || 0,
    maintenancePercent: 1,
    insuranceMonthly: n(insurance) || 0,
    closingPercent: 3,
    sellingPercent: 6,
    appreciationPercent: n(appreciation) || 0,
    monthlyRent: n(rent),
    rentIncreasePercent: 3,
    investReturnPercent: n(invest) || 0,
    horizonYears,
  });
  const finalYear = compare.years[compare.years.length - 1];
  const rentOk = n(price) > 0 && n(rent) > 0 && n(rate) >= 0 && n(years) >= 1 && n(downPct) >= 0 && n(downPct) <= 100;

  return (
    <ToolFrame slug="home">
      <Tabs
        value={mode}
        onChange={(id) => setMode(id as Mode)}
        aria-label={t('home-mode', { defaultValue: 'What to work out' })}
        tabs={[
          { id: 'afford', label: t('home-tab-afford', { defaultValue: 'What can I afford' }) },
          { id: 'rent', label: t('home-tab-rent', { defaultValue: 'Rent or buy' }) },
        ]}
      />
      {mode === 'afford' ? (
        <>
          <div className="grid gap-4 sm:grid-cols-2">
            <NumberField label={t('home-income', { defaultValue: 'Yearly income before tax' })} value={income} onChange={setIncome} min={0} />
            <NumberField label={t('home-debts', { defaultValue: 'Other debt payments each month' })} value={debts} onChange={setDebts} min={0} />
            <NumberField label={t('home-down', { defaultValue: 'Down payment' })} value={down} onChange={setDown} min={0} />
            <NumberField label={t('home-rate', { defaultValue: 'Mortgage rate (%)' })} value={rate} onChange={setRate} min={0} />
            <NumberField label={t('home-years', { defaultValue: 'Loan term (years)' })} value={years} onChange={setYears} min={1} />
            <NumberField label={t('home-tax', { defaultValue: 'Property tax (% of price a year)' })} value={taxPct} onChange={setTaxPct} min={0} />
            <NumberField label={t('home-insurance', { defaultValue: 'Insurance and dues each month' })} value={insurance} onChange={setInsurance} min={0} />
          </div>
          {!inputsOk && <FieldError>{t('home-error', { defaultValue: 'Enter an income above zero, a rate of zero or more and a term of at least a year.' })}</FieldError>}
          {inputsOk && (
            <ToolSection title={t('home-afford-result', { defaultValue: 'A home up to' })}>
              <p className="t-title font-mono" aria-live="polite">
                {money(afford.maxPrice)}
              </p>
              <div>
                <ResultRow label={t('home-max-payment', { defaultValue: 'Most you can pay each month' })} value={money(afford.maxPayment)} />
                <ResultRow label={t('home-max-loan', { defaultValue: 'Largest loan' })} value={money(afford.maxLoan)} />
                <ResultRow
                  label={t('home-principal-interest', { defaultValue: 'Loan payment, principal and interest' })}
                  value={money(payment(afford.maxLoan, n(rate), n(years)))}
                />
                <ResultRow
                  label={t('home-limit', { defaultValue: 'Set by' })}
                  mono={false}
                  value={
                    afford.limitedBy === 'front'
                      ? t('home-limit-front', { defaultValue: 'Housing at 28% of income' })
                      : t('home-limit-back', { defaultValue: 'All debt at 36% of income' })
                  }
                />
              </div>
              <p className="t-meta">
                {t('home-afford-note', { defaultValue: 'A common lender rule of thumb. Lenders also weigh credit, savings and the type of loan.' })}
              </p>
            </ToolSection>
          )}
        </>
      ) : (
        <>
          <div className="grid gap-4 sm:grid-cols-2">
            <NumberField label={t('home-price', { defaultValue: 'Home price' })} value={price} onChange={setPrice} min={0} />
            <NumberField label={t('home-down-pct', { defaultValue: 'Down payment (%)' })} value={downPct} onChange={setDownPct} min={0} max={100} />
            <NumberField label={t('home-rent', { defaultValue: 'Rent each month' })} value={rent} onChange={setRent} min={0} />
            <NumberField label={t('home-horizon', { defaultValue: 'How many years you will stay' })} value={horizon} onChange={setHorizon} min={1} max={40} step="1" />
            <NumberField label={t('home-rate', { defaultValue: 'Mortgage rate (%)' })} value={rate} onChange={setRate} min={0} />
            <NumberField label={t('home-years', { defaultValue: 'Loan term (years)' })} value={years} onChange={setYears} min={1} />
          </div>
          <ToolSwitch label={t('home-more', { defaultValue: 'More assumptions' })} checked={detail} onCheckedChange={setDetail} />
          {detail && (
            <div className="grid gap-4 sm:grid-cols-2">
              <NumberField label={t('home-tax', { defaultValue: 'Property tax (% of price a year)' })} value={taxPct} onChange={setTaxPct} min={0} />
              <NumberField label={t('home-insurance', { defaultValue: 'Insurance and dues each month' })} value={insurance} onChange={setInsurance} min={0} />
              <NumberField label={t('home-appreciation', { defaultValue: 'Home value growth a year (%)' })} value={appreciation} onChange={setAppreciation} />
              <NumberField label={t('home-invest', { defaultValue: 'Return on savings a year (%)' })} value={invest} onChange={setInvest} />
            </div>
          )}
          {!rentOk && <FieldError>{t('home-rent-error', { defaultValue: 'Enter a price and a rent above zero, and a down payment from 0 to 100 percent.' })}</FieldError>}
          {rentOk && finalYear && (
            <>
              <ToolSection title={t('home-rent-result', { defaultValue: 'After {{years}} years', years: horizonYears })}>
                <p className="t-title" aria-live="polite">
                  {finalYear.buyNetWorth >= finalYear.rentNetWorth
                    ? t('home-buying-ahead', { defaultValue: 'Buying comes out ahead by {{amount}}', amount: money(finalYear.buyNetWorth - finalYear.rentNetWorth) })
                    : t('home-renting-ahead', { defaultValue: 'Renting comes out ahead by {{amount}}', amount: money(finalYear.rentNetWorth - finalYear.buyNetWorth) })}
                </p>
                <div>
                  <ResultRow label={t('home-buy-worth', { defaultValue: 'Owning leaves you with' })} value={money(finalYear.buyNetWorth)} />
                  <ResultRow label={t('home-rent-worth', { defaultValue: 'Renting leaves you with' })} value={money(finalYear.rentNetWorth)} />
                  <ResultRow label={t('home-own-monthly', { defaultValue: 'Owning costs each month at first' })} value={money(compare.monthlyOwnership)} />
                  <ResultRow
                    label={t('home-breakeven', { defaultValue: 'Buying pulls ahead in' })}
                    mono={false}
                    value={compare.breakEvenYear === null ? t('home-never', { defaultValue: 'Not within {{years}} years', years: horizonYears }) : t('home-year', { defaultValue: 'Year {{year}}', year: compare.breakEvenYear })}
                  />
                </div>
                <p className="t-meta">
                  {t('home-rent-note', { defaultValue: 'Assumes 3% buying costs, 6% selling costs, 1% upkeep a year and 3% rent increases. The renter invests the down payment and any monthly difference.' })}
                </p>
              </ToolSection>
            </>
          )}
        </>
      )}
    </ToolFrame>
  );
}

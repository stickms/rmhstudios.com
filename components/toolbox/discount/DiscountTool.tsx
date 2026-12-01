import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { CopyButton } from '@/components/ui/copy-button';
import { NumberField } from '@/components/toolbox/fields';
import { FieldError, ResultRow, ToolFrame, ToolSection } from '@/components/toolbox/ToolFrame';
import { salePrice, validateSale } from '@/lib/toolbox/discount';

export function DiscountTool() {
  const { t, i18n } = useTranslation('toolbox');
  const locale = i18n.language || 'en';
  const [original, setOriginal] = useState('100');
  const [discount, setDiscount] = useState('25');
  const [extra, setExtra] = useState('0');
  const [tax, setTax] = useState('0');
  const input = {
    original: Number(original),
    discountPercent: Number(discount),
    extraPercent: Number(extra) || 0,
    taxPercent: Number(tax) || 0,
  };
  const status = validateSale(input);
  const result = status === 'ok' ? salePrice(input) : null;
  const money = (n: number) => new Intl.NumberFormat(locale, { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(n);

  return (
    <ToolFrame slug="discount">
      <div className="grid gap-4 sm:grid-cols-2">
        <NumberField label={t('discount-original', { defaultValue: 'Original price' })} value={original} onChange={setOriginal} min={0} invalid={status === 'original'} />
        <NumberField label={t('discount-percent', { defaultValue: 'Discount (%)' })} value={discount} onChange={setDiscount} min={0} max={100} invalid={status === 'discount'} />
        <NumberField
          label={t('discount-extra', { defaultValue: 'Extra discount on top (%)' })}
          value={extra}
          onChange={setExtra}
          min={0}
          max={100}
          invalid={status === 'extra'}
          hint={t('discount-extra-hint', { defaultValue: 'A coupon taken off the already reduced price.' })}
        />
        <NumberField label={t('discount-tax', { defaultValue: 'Sales tax (%)' })} value={tax} onChange={setTax} min={0} max={100} invalid={status === 'tax'} />
      </div>
      {status !== 'ok' && <FieldError>{t('discount-error', { defaultValue: 'Check the highlighted number: prices cannot be negative and percentages run from 0 to 100.' })}</FieldError>}
      {result && (
        <ToolSection title={t('discount-result', { defaultValue: 'You pay' })}>
          <p className="t-title font-mono" aria-live="polite">
            {money(result.total)}
          </p>
          <div>
            <ResultRow label={t('discount-after', { defaultValue: 'Price after discounts' })} value={money(result.afterDiscount)} action={<CopyButton value={result.afterDiscount.toFixed(2)} />} />
            <ResultRow label={t('discount-saved', { defaultValue: 'You save' })} value={`${money(result.savings)} (${result.savingsPercent.toFixed(1)}%)`} />
            <ResultRow label={t('discount-tax-amount', { defaultValue: 'Sales tax' })} value={money(result.tax)} />
            <ResultRow label={t('discount-total', { defaultValue: 'Total' })} value={money(result.total)} action={<CopyButton value={result.total.toFixed(2)} />} />
          </div>
        </ToolSection>
      )}
    </ToolFrame>
  );
}

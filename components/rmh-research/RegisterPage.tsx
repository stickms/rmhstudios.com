/**
 * The parts of /rmh-research/authors that only the document has (the place itself is places/ResearchersPlace.tsx, and
 * PlaceSheet does not render these while the room runs): a field in the placard that finds anyone (it is the search
 * with `kind=authors`), the pick that narrows the measured list to one field, and the order, which the list takes
 * from the r-index alone and so states and does not offer.
 */
import { useNavigate } from '@tanstack/react-router';
import { useTranslation } from 'react-i18next';
import { DOMAINS, fieldsInDomain } from '@/lib/rmh-research/scholar/fields';
import { Pick } from './paper/controls';
import { AskField } from './paper/AskField';
import { Part } from './paper/Sheet';
import { useFieldNames } from './labels';

export function RegisterExtras({ field }: { field: number | undefined }) {
  const { t } = useTranslation('c-rmh-research');
  const navigate = useNavigate();
  const names = useFieldNames();
  const setField = (v: number | undefined) =>
    void navigate({ to: '/rmh-research/authors', search: v && v >= 11 && v <= 36 ? { field: v } : {} });

  return (
    <>
      <div className="pp-rg-find">
        <AskField variant="page" authors hash="r-index" label={t('pp-rg-find', { defaultValue: 'Find a researcher' })} />
      </div>
      <Part label={t('pp-rg-field', { defaultValue: 'Field' })} id="field">
        <Pick
          label={t('pp-rg-field-label', { defaultValue: 'Measured researchers in' })}
          hideLabel
          value={field ?? ''}
          onChange={(e) => setField(Number(e.target.value) || undefined)}
        >
          <option value="">{t('rr-sr-any-field', { defaultValue: 'Any field' })}</option>
          {DOMAINS.map((d) => (
            <optgroup key={d.id} label={names.domain(d.id)}>
              {fieldsInDomain(d.id).map((f) => (
                <option key={f.id} value={f.id}>
                  {names.field(f.id)}
                </option>
              ))}
            </optgroup>
          ))}
        </Pick>
        <p className="pp-note">{t('pp-rg-order', { defaultValue: 'Highest r-index first.' })}</p>
      </Part>
    </>
  );
}

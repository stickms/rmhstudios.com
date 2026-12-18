/**
 * The contents of a report: an `Act` "Contents" on the placard that goes to a part listing the report's own parts,
 * each a link to its part. A report with more than four parts has it (plan 5.14); the three reports share this.
 */
import { useTranslation } from 'react-i18next';
import { Act } from './paper/controls';
import { Row, Rows } from './paper/lists';
import { Part } from './paper/Sheet';
import { useNumber } from './shared';

export const CONTENTS_ID = 'contents';

export interface ContentsItem {
  /** The part's `id`. */
  id: string;
  label: string;
}

/** The placard's act: down to the contents part. */
export function ContentsAct() {
  const { t } = useTranslation('c-rmh-research');
  return <Act href={`#${CONTENTS_ID}`}>{t('pp-contents', { defaultValue: 'Contents' })}</Act>;
}

/** The part itself, numbered in the reader's digits. */
export function ContentsPart({ items }: { items: readonly ContentsItem[] }) {
  const { t } = useTranslation('c-rmh-research');
  const num = useNumber();
  return (
    <Part label={t('pp-contents', { defaultValue: 'Contents' })} id={CONTENTS_ID} wide>
      <Rows ordered numbered>
        {items.map((item, i) => (
          <Row key={item.id} n={num(i + 1)}>
            <Act href={`#${item.id}`}>{item.label}</Act>
          </Row>
        ))}
      </Rows>
    </Part>
  );
}

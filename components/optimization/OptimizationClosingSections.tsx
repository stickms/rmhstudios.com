import { useTranslation } from 'react-i18next';
import { Act, ActLine } from '@/components/rmh-research/paper/controls';
import { Row, Rows } from '@/components/rmh-research/paper/lists';
import { getAdvanced, getOptFaq } from './optimization-data';
import { OpPart } from './OptimizationRuntimeSections';

export function OptimizationClosingSections() {
  const { t } = useTranslation('c-rmh-research');
  return (
    <>
      <OpPart
        id="opt-advanced"
        label={t('pp-opt-note-advanced', { defaultValue: 'Under the hood' })}
        sub={t('pp-opt-sub-advanced', {
          defaultValue: 'A few techniques we built ourselves because nothing off the shelf did quite what we needed.',
        })}
      >
        <Rows>
          {getAdvanced(t).map((a) => (
            <Row key={a.title}>
              <h3 className="pp-opt-h3">{a.title}</h3>
              <p className="pp-opt-text">{a.body}</p>
            </Row>
          ))}
        </Rows>
      </OpPart>

      <OpPart id="opt-faq" label={t('pp-opt-note-faq', { defaultValue: 'Questions, answered' })}>
        <Rows>
          {getOptFaq(t).map((f) => (
            <Row key={f.q}>
              <h3 className="pp-opt-h3">{f.q}</h3>
              <p className="pp-opt-text">{f.a}</p>
            </Row>
          ))}
        </Rows>
      </OpPart>

      <OpPart
        id="opt-close"
        label={t('pp-opt-note-close', { defaultValue: 'Never finished' })}
        sub={t('pp-opt-sub-close', {
          defaultValue:
            'Performance is a habit, not a milestone we passed. We keep profiling, keep trimming, and keep the numbers honest. The bar only moves one way.',
        })}
      >
        <div className="pp-opt-after">
          <ActLine>
            <Act href="/security">{t('pp-opt-close-act', { defaultValue: 'How we keep you secure' })}</Act>
          </ActLine>
        </div>
      </OpPart>
    </>
  );
}

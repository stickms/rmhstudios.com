import { Act, ActLine } from '@/components/rmh-research/paper/controls';
import { Row, Rows } from '@/components/rmh-research/paper/lists';
import { ADVANCED, OPT_FAQ } from './optimization-data';
import { OpPart } from './OptimizationRuntimeSections';

export function OptimizationClosingSections() {
  return (
    <>
      <OpPart
        id="opt-advanced"
        label="Under the hood"
        title="The clever bits."
        sub="A few techniques we built ourselves because nothing off-the-shelf did quite what we needed."
      >
        <Rows>
          {ADVANCED.map((a) => (
            <Row key={a.title}>
              <h3 className="pp-opt-h3">{a.title}</h3>
              <p className="pp-opt-text">{a.body}</p>
            </Row>
          ))}
        </Rows>
      </OpPart>

      <OpPart id="opt-faq" label="Questions, answered" title="The things people ask.">
        <Rows>
          {OPT_FAQ.map((f) => (
            <Row key={f.q}>
              <h3 className="pp-opt-h3">{f.q}</h3>
              <p className="pp-opt-text">{f.a}</p>
            </Row>
          ))}
        </Rows>
      </OpPart>

      <OpPart
        id="opt-close"
        label="Never finished"
        title="The fastest version is the next one."
        sub="Performance isn’t a milestone we passed — it’s a habit. We keep profiling, keep trimming, and keep the numbers honest. The bar only moves one way."
      >
        <div className="pp-opt-after">
          <ActLine>
            <Act href="/security">How we keep you secure</Act>
          </ActLine>
        </div>
      </OpPart>
    </>
  );
}

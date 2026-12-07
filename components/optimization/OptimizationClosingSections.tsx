import { Arrow } from '@/components/rmh-research/shared';
import { ADVANCED, OPT_FAQ } from './optimization-data';
import { OpHead } from './OptimizationRuntimeSections';

export function OptimizationClosingSections() {
  return (
    <>
      <section className="op-sec" aria-labelledby="opt-advanced-title">
        <div className="op-wrap">
          <OpHead id="opt-advanced-title" label="Under the hood" title="The clever bits." sub="A few techniques we built ourselves because nothing off-the-shelf did quite what we needed." />
          <div className="op-adv">
            {ADVANCED.map((a) => (
              <article key={a.title}>
                <h3 className="op-h3">{a.title}</h3>
                <p>{a.body}</p>
              </article>
            ))}
          </div>
        </div>
      </section>

      <section className="op-sec op-sec--inset" aria-labelledby="opt-faq-title">
        <div className="op-wrap">
          <OpHead id="opt-faq-title" label="Questions, answered" title="The things people ask." />
          <div className="op-faq">
            {OPT_FAQ.map((f) => (
              <details className="op-faq-item" key={f.q}>
                <summary className="op-faq-q">
                  <span>{f.q}</span>
                  <i className="op-faq-mark" aria-hidden="true" />
                </summary>
                <p className="op-faq-a">{f.a}</p>
              </details>
            ))}
          </div>
        </div>
      </section>

      <section className="op-close" aria-labelledby="opt-closing-title">
        <div className="op-wrap">
          <p className="kicker op-label">Never finished</p>
          <h2 id="opt-closing-title" className="op-h2">
            The fastest version is the next one.
          </h2>
          <span className="folio-rule" aria-hidden="true" />
          <p className="op-sub">
            Performance isn’t a milestone we passed — it’s a habit. We keep profiling, keep trimming, and keep the numbers honest. The bar only moves one way.
          </p>
          <div className="actions">
            <a className="btn" href="/security">
              How we keep you secure
              <Arrow />
            </a>
          </div>
        </div>
      </section>
    </>
  );
}

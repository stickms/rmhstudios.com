import { roman } from '@/components/rmh-research/ornament';
import { BUILDTIME, RUNTIME } from './optimization-runtime-data';
import { BUILD_SPECS, BUNDLE_SPECS, RENDER_SPECS, type Spec } from './optimization-data';

/** A section's head: Courier label, Playfair title, Spectral lede, under the folio's rule. */
export function OpHead({ id, label, title, sub }: { id: string; label: string; title: string; sub?: string }) {
  return (
    <div className="op-sechead">
      <p className="kicker op-label">{label}</p>
      <h2 id={id} className="op-h2">
        {title}
      </h2>
      {sub ? <p className="op-sub">{sub}</p> : null}
    </div>
  );
}

function Specs({ items }: { items: Spec[] }) {
  return (
    <dl className="op-spec">
      {items.map((s) => (
        <div className="op-spec-row" key={s.term}>
          <dt>{s.term}</dt>
          <dd>{s.desc}</dd>
        </div>
      ))}
    </dl>
  );
}

export function OptimizationRuntimeSections() {
  return (
    <>
      {/* ─── Runtime: the laps ────────────────────────────────────────── */}
      <section id="opt-runtime" className="op-sec" aria-labelledby="opt-runtime-title">
        <div className="op-wrap">
          <OpHead
            id="opt-runtime-title"
            label="At runtime"
            title="Instant, on purpose."
            sub="Perceived speed is engineered. These are the techniques that make the app feel like it’s already one step ahead of you."
          />
          <ol className="op-laps">
            {RUNTIME.map((p, i) => (
              <li key={p.title} className="op-lap">
                <span className="op-lap-no num">{roman(i + 1)}</span>
                <div>
                  <h3 className="op-h3">{p.title}</h3>
                  <p>{p.body}</p>
                </div>
                <span className="op-lap-tag">{p.tag}</span>
              </li>
            ))}
          </ol>
        </div>
      </section>

      <section className="op-sec op-sec--inset" aria-labelledby="opt-render-title">
        <div className="op-wrap">
          <OpHead
            id="opt-render-title"
            label="The rendering pipeline"
            title="Painted before you blink."
            sub="The path from a request to a usable screen is where perceived speed is won or lost. Here’s how ours is wired."
          />
          <Specs items={RENDER_SPECS} />
        </div>
      </section>

      <section className="op-sec" aria-labelledby="opt-bundle-title">
        <div className="op-wrap">
          <OpHead
            id="opt-bundle-title"
            label="The bundle"
            title="Download only what this screen needs."
            sub="The cheapest byte is the one we never send. We stay aggressive about what actually reaches your browser."
          />
          <Specs items={BUNDLE_SPECS} />
        </div>
      </section>

      <section className="op-sec op-sec--inset" aria-labelledby="opt-build-title">
        <div className="op-wrap">
          <OpHead
            id="opt-build-title"
            label="At build & deploy"
            title="Fast to build. Fast to ship."
            sub="Speed isn’t only what users feel — it’s how quickly we can get a fix in front of them. So we profile and tune the pipeline too."
          />
          <ol className="op-laps">
            {BUILDTIME.map((f, i) => (
              <li key={f.title} className="op-lap op-lap--plain">
                <span className="op-lap-no num">{roman(i + 1)}</span>
                <div>
                  <h3 className="op-h3">{f.title}</h3>
                  <p>{f.body}</p>
                </div>
              </li>
            ))}
          </ol>
        </div>
      </section>

      <section className="op-sec" aria-labelledby="opt-buildpipe-title">
        <div className="op-wrap">
          <OpHead
            id="opt-buildpipe-title"
            label="Inside the build"
            title="Forty seconds, measured."
            sub="A fast build is a fast feedback loop. Every stage is understood, profiled, and tuned."
          />
          <Specs items={BUILD_SPECS} />
        </div>
      </section>
    </>
  );
}

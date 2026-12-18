import type { ReactNode } from 'react';
import { Record as DetailList, Row, Rows } from '@/components/rmh-research/paper/lists';
import { Part } from '@/components/rmh-research/paper/Sheet';
import { useNumber } from '@/components/rmh-research/shared';
import { BUILDTIME, RUNTIME } from './optimization-runtime-data';
import { BUILD_SPECS, BUNDLE_SPECS, RENDER_SPECS, type Spec } from './optimization-data';

/** One part of the report: its title in the margin, its kicker as a typed note, its lede, then its content. */
export function OpPart({ id, label, title, sub, children }: { id: string; label?: string; title: string; sub?: string; children?: ReactNode }) {
  return (
    <Part label={title} id={id} wide>
      {label ? <p className="pp-opt-note">{label}</p> : null}
      {sub ? <p className="pp-opt-intro">{sub}</p> : null}
      {children}
    </Part>
  );
}

function Specs({ items }: { items: Spec[] }) {
  return <DetailList rows={items.map((s) => ({ label: s.term, value: <span className="pp-opt-text">{s.desc}</span> }))} />;
}

export function OptimizationRuntimeSections() {
  const num = useNumber();
  return (
    <>
      <OpPart
        id="opt-runtime"
        label="At runtime"
        title="Instant, on purpose."
        sub="Perceived speed is engineered. These are the techniques that make the app feel like it’s already one step ahead of you."
      >
        <Rows ordered numbered>
          {RUNTIME.map((p, i) => (
            <Row key={p.title} n={num(i + 1)}>
              <h3 className="pp-opt-h3">{p.title}</h3>
              <p className="pp-opt-text">{p.body}</p>
              <p className="pp-opt-tag">{p.tag}</p>
            </Row>
          ))}
        </Rows>
      </OpPart>

      <OpPart
        id="opt-render"
        label="The rendering pipeline"
        title="Painted before you blink."
        sub="The path from a request to a usable screen is where perceived speed is won or lost. Here’s how ours is wired."
      >
        <Specs items={RENDER_SPECS} />
      </OpPart>

      <OpPart
        id="opt-bundle"
        label="The bundle"
        title="Download only what this screen needs."
        sub="The cheapest byte is the one we never send. We stay aggressive about what actually reaches your browser."
      >
        <Specs items={BUNDLE_SPECS} />
      </OpPart>

      <OpPart
        id="opt-build"
        label="At build & deploy"
        title="Fast to build. Fast to ship."
        sub="Speed isn’t only what users feel — it’s how quickly we can get a fix in front of them. So we profile and tune the pipeline too."
      >
        <Rows ordered numbered>
          {BUILDTIME.map((f, i) => (
            <Row key={f.title} n={num(i + 1)}>
              <h3 className="pp-opt-h3">{f.title}</h3>
              <p className="pp-opt-text">{f.body}</p>
            </Row>
          ))}
        </Rows>
      </OpPart>

      <OpPart
        id="opt-buildpipe"
        label="Inside the build"
        title="Forty seconds, measured."
        sub="A fast build is a fast feedback loop. Every stage is understood, profiled, and tuned."
      >
        <Specs items={BUILD_SPECS} />
      </OpPart>
    </>
  );
}

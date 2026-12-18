import type { ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import { Record as DetailList, Row, Rows } from '@/components/rmh-research/paper/lists';
import { Part } from '@/components/rmh-research/paper/Sheet';
import { useNumber } from '@/components/rmh-research/shared';
import { getBuildSpecs, getBundleSpecs, getRenderSpecs, type Spec } from './optimization-data';
import { getOptParts } from './optimization-parts';
import { getBuildtime, getRuntime } from './optimization-runtime-data';

/** One part of the report: its title (from `getOptParts`) in the margin, its kicker as a typed note, its lede, then its content. */
export function OpPart({ id, label, sub, children }: { id: string; label?: string; sub?: string; children?: ReactNode }) {
  const { t } = useTranslation('c-rmh-research');
  const title = getOptParts(t).find((p) => p.id === id)?.label ?? '';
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
  const { t } = useTranslation('c-rmh-research');
  const num = useNumber();
  const runtime = getRuntime(t);
  const buildtime = getBuildtime(t);
  return (
    <>
      <OpPart
        id="opt-runtime"
        label={t('pp-opt-note-runtime', { defaultValue: 'At runtime' })}
        sub={t('pp-opt-sub-runtime', {
          defaultValue: 'Perceived speed is engineered. These techniques make the app feel one step ahead of you.',
        })}
      >
        <Rows ordered numbered>
          {runtime.map((p, i) => (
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
        label={t('pp-opt-note-render', { defaultValue: 'The rendering pipeline' })}
        sub={t('pp-opt-sub-render', {
          defaultValue: 'The path from a request to a usable screen is where perceived speed is won or lost. This is how ours is wired.',
        })}
      >
        <Specs items={getRenderSpecs(t)} />
      </OpPart>

      <OpPart
        id="opt-bundle"
        label={t('pp-opt-note-bundle', { defaultValue: 'The bundle' })}
        sub={t('pp-opt-sub-bundle', {
          defaultValue: 'The cheapest byte is the one we never send, so we are strict about what reaches your browser.',
        })}
      >
        <Specs items={getBundleSpecs(t)} />
      </OpPart>

      <OpPart
        id="opt-build"
        label={t('pp-opt-note-build', { defaultValue: 'At build & deploy' })}
        sub={t('pp-opt-sub-build', {
          defaultValue: 'Speed includes how quickly we can get a fix in front of you, so we profile and tune the pipeline too.',
        })}
      >
        <Rows ordered numbered>
          {buildtime.map((f, i) => (
            <Row key={f.title} n={num(i + 1)}>
              <h3 className="pp-opt-h3">{f.title}</h3>
              <p className="pp-opt-text">{f.body}</p>
            </Row>
          ))}
        </Rows>
      </OpPart>

      <OpPart
        id="opt-buildpipe"
        label={t('pp-opt-note-buildpipe', { defaultValue: 'Inside the build' })}
        sub={t('pp-opt-sub-buildpipe', {
          defaultValue: 'A fast build is a fast feedback loop. Every stage is understood, profiled, and tuned.',
        })}
      >
        <Specs items={getBuildSpecs(t)} />
      </OpPart>
    </>
  );
}

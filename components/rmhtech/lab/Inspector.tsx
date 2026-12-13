/**
 * Compose's inspector: edits whatever the diagram has selected. With nothing selected it holds the network: noise,
 * plasticity, the seed, and keyboard paths to every population and connection (adding, selecting, connecting).
 */
import { useEffect, useId, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { useLocaleFormat } from '@/hooks/useLocaleFormat';
import { IZH_TYPES, LIMITS } from '@/lib/adaptive-intelligence/lab/types';
import type { Composition, IzhType, NeuronModel, PopKind, Population, Projection } from '@/lib/adaptive-intelligence/lab/types';
import { Act, Btn, Pick, Range, Seg, Text, Toggle } from './controls';
import type { Selection } from './Diagram';
import { useIzhNames } from './text';
import { useStill } from '../motion/prefers';

export type Update = (fn: (c: Composition) => Composition) => void;

export function Inspector({
  comp,
  sel,
  update,
  onSelect,
  onAdd,
  onConnect,
  weights,
}: {
  comp: Composition;
  sel: Selection;
  update: Update;
  onSelect: (s: Selection) => void;
  onAdd: () => void;
  onConnect: (from: string, to: string) => void;
  /** The selected plastic projection's weight histogram, when the engine has sent one. */
  weights: { proj: string; hist: number[]; max: number; count: number } | null;
}) {
  const still = useStill();
  // The panel unfolds when the selection changes; the old one folds away first, shown but inert (lab.css).
  const key = sel ? `${sel.kind}:${sel.id}` : 'net';
  const [shown, setShown] = useState<{ key: string; sel: Selection }>({ key, sel });
  const [closing, setClosing] = useState(false);
  useEffect(() => {
    if (key === shown.key) return;
    if (still) {
      setShown({ key, sel });
      setClosing(false);
      return;
    }
    setClosing(true);
    const id = window.setTimeout(() => {
      setShown({ key, sel });
      setClosing(false);
    }, 300);
    return () => window.clearTimeout(id);
  }, [key, sel, shown.key, still]);
  const cur = shown.sel;
  const pop = cur?.kind === 'pop' ? comp.populations.find((p) => p.id === cur.id) : undefined;
  const proj = cur?.kind === 'proj' ? comp.projections.find((p) => p.id === cur.id) : undefined;
  return (
    <div className="lb-inspector">
      <div key={shown.key} className="lb-unfold" data-state={closing ? 'closing' : 'open'} inert={closing}>
        {pop ? (
          <PopPanel pop={pop} comp={comp} update={update} onSelect={onSelect} onConnect={onConnect} />
        ) : proj ? (
          <ProjPanel proj={proj} comp={comp} update={update} onSelect={onSelect} weights={weights?.proj === proj.id ? weights : null} />
        ) : (
          <NetworkPanel comp={comp} update={update} onSelect={onSelect} onAdd={onAdd} onConnect={onConnect} />
        )}
      </div>
    </div>
  );
}

function useFmt() {
  const lf = useLocaleFormat();
  return {
    n: (v: number, d = 0) => lf.number(v, { maximumFractionDigits: d, minimumFractionDigits: 0 }),
  };
}

function setPop(update: Update, id: string, patch: Partial<Population>) {
  update((c) => ({ ...c, populations: c.populations.map((p) => (p.id === id ? { ...p, ...patch } : p)) }));
}
function setProj(update: Update, id: string, patch: Partial<Projection>) {
  update((c) => ({ ...c, projections: c.projections.map((p) => (p.id === id ? { ...p, ...patch } : p)) }));
}

function ConnectTo({ comp, from, onConnect }: { comp: Composition; from: string; onConnect: (a: string, b: string) => void }) {
  const { t } = useTranslation('c-rmhtech');
  const [to, setTo] = useState(comp.populations[0]?.id ?? '');
  const target = comp.populations.some((p) => p.id === to) ? to : (comp.populations[0]?.id ?? '');
  return (
    <div className="lb-connect">
      <Pick
        label={t('lab.ins.connect-to', { defaultValue: 'Connect to' })}
        value={target}
        options={comp.populations.map((p) => ({ value: p.id, label: p.name }))}
        onChange={setTo}
      />
      <Btn ghost onClick={() => onConnect(from, target)}>
        {t('lab.ins.connect', { defaultValue: 'Connect' })}
      </Btn>
    </div>
  );
}

function PopPanel({
  pop,
  comp,
  update,
  onSelect,
  onConnect,
}: {
  pop: Population;
  comp: Composition;
  update: Update;
  onSelect: (s: Selection) => void;
  onConnect: (from: string, to: string) => void;
}) {
  const { t } = useTranslation('c-rmhtech');
  const f = useFmt();
  const izh = useIzhNames();
  const headId = useId();
  const others = comp.populations.reduce((a, p) => a + (p.id === pop.id ? 0 : p.size), 0);
  const maxSize = Math.max(1, Math.min(LIMITS.cellsPerPopulation, LIMITS.cells - others));
  const out = comp.projections.filter((p) => p.from === pop.id);
  const nameOf = new Map(comp.populations.map((p) => [p.id, p.name]));
  return (
    <section aria-labelledby={headId} className="lb-panel">
      <div className="lb-panel-head">
        <h3 id={headId} className="lb-panel-title">
          {pop.name}
        </h3>
        <Act onClick={() => onSelect(null)}>{t('lab.ins.done', { defaultValue: 'Done' })}</Act>
      </div>
      <Text label={t('lab.ins.name', { defaultValue: 'Name' })} value={pop.name} maxLength={LIMITS.nameLength} onChange={(name) => setPop(update, pop.id, { name })} />
      <Seg<PopKind>
        legend={t('lab.ins.sign', { defaultValue: 'Sign' })}
        value={pop.kind}
        options={[
          { value: 'exc', label: t('lab.ins.exc', { defaultValue: 'Excitatory' }) },
          { value: 'inh', label: t('lab.ins.inh', { defaultValue: 'Inhibitory' }) },
        ]}
        onChange={(kind) => setPop(update, pop.id, { kind })}
      />
      <Seg<NeuronModel>
        legend={t('lab.ins.model', { defaultValue: 'Cell model' })}
        value={pop.model}
        options={[
          { value: 'lif', label: t('lab.ins.lif', { defaultValue: 'Leaky' }) },
          { value: 'izh', label: t('lab.ins.izh', { defaultValue: 'Izhikevich' }) },
          { value: 'rate', label: t('lab.ins.rate', { defaultValue: 'Rate' }) },
        ]}
        onChange={(model) => setPop(update, pop.id, { model })}
      />
      {pop.model === 'izh' ? (
        <Pick<IzhType>
          label={t('lab.ins.firing', { defaultValue: 'Firing type' })}
          value={pop.izh}
          options={IZH_TYPES.map((k) => ({ value: k.id, label: izh[k.id] }))}
          onChange={(v) => setPop(update, pop.id, { izh: v })}
        />
      ) : null}
      <Range
        label={t('lab.ins.size', { defaultValue: 'Cells' })}
        value={pop.size}
        min={1}
        max={maxSize}
        log
        format={(v) => f.n(v)}
        onChange={(v) => setPop(update, pop.id, { size: Math.max(1, Math.min(maxSize, Math.round(v))) })}
      />
      <Range
        label={t('lab.ins.noise', { defaultValue: 'Membrane noise' })}
        value={pop.noise}
        min={0}
        max={LIMITS.noise}
        step={0.1}
        format={(v) => t('lab.unit.noise', { defaultValue: '{{v}} mV/√ms', v: f.n(v, 1) })}
        onChange={(noise) => setPop(update, pop.id, { noise })}
      />
      <Range
        label={t('lab.ins.drive', { defaultValue: 'Background drive' })}
        value={pop.drive}
        min={1}
        max={LIMITS.drive}
        log
        zero
        format={(v) => t('lab.unit.hz', { defaultValue: '{{v}} Hz', v: f.n(v) })}
        onChange={(drive) => setPop(update, pop.id, { drive })}
      />
      <Range
        label={t('lab.ins.drive-weight', { defaultValue: 'Drive event size' })}
        value={pop.driveWeight}
        min={0}
        max={10}
        step={0.05}
        format={(v) => t('lab.unit.mv', { defaultValue: '{{v}} mV', v: f.n(v, 2) })}
        onChange={(driveWeight) => setPop(update, pop.id, { driveWeight })}
      />
      <fieldset className="lb-group">
        <legend className="lb-label">{t('lab.ins.pulse', { defaultValue: 'Repeating stimulus' })}</legend>
        <Range
          label={t('lab.ins.pulse-rate', { defaultValue: 'Extra input' })}
          value={pop.pulse?.rate ?? 0}
          min={1}
          max={LIMITS.drive}
          log
          zero
          format={(v) => (v > 0 ? t('lab.unit.hz', { defaultValue: '{{v}} Hz', v: f.n(v) }) : t('lab.ins.off', { defaultValue: 'Off' }))}
          onChange={(rate) =>
            setPop(update, pop.id, { pulse: { start: 200, period: 2000, duration: 300, ...pop.pulse, rate } })
          }
        />
        {pop.pulse && pop.pulse.rate > 0 ? (
          <>
            <Range
              label={t('lab.ins.pulse-every', { defaultValue: 'Every' })}
              value={pop.pulse.period}
              min={50}
              max={10_000}
              log
              format={(v) => t('lab.unit.ms', { defaultValue: '{{v}} ms', v: f.n(v) })}
              onChange={(period) => setPop(update, pop.id, { pulse: { ...pop.pulse!, period } })}
            />
            <Range
              label={t('lab.ins.pulse-for', { defaultValue: 'Lasting' })}
              value={pop.pulse.duration}
              min={5}
              max={2000}
              log
              format={(v) => t('lab.unit.ms', { defaultValue: '{{v}} ms', v: f.n(v) })}
              onChange={(duration) => setPop(update, pop.id, { pulse: { ...pop.pulse!, duration } })}
            />
          </>
        ) : null}
      </fieldset>
      <ConnectTo comp={comp} from={pop.id} onConnect={onConnect} />
      {out.length ? (
        <div className="lb-list">
          <p className="lb-label">{t('lab.ins.outputs', { defaultValue: 'Connections out' })}</p>
          <ul>
            {out.map((p) => (
              <li key={p.id}>
                <Act onClick={() => onSelect({ kind: 'proj', id: p.id })}>
                  {t('lab.ins.to', { defaultValue: 'To {{name}}', name: nameOf.get(p.to) })}
                </Act>
              </li>
            ))}
          </ul>
        </div>
      ) : null}
      <p className="lb-danger">
        <Act
          onClick={() => {
            update((c) => ({
              ...c,
              populations: c.populations.filter((p) => p.id !== pop.id),
              projections: c.projections.filter((p) => p.from !== pop.id && p.to !== pop.id),
            }));
            onSelect(null);
          }}
        >
          {t('lab.ins.delete-pop', { defaultValue: 'Delete population' })}
        </Act>
      </p>
    </section>
  );
}

function ProjPanel({
  proj,
  comp,
  update,
  onSelect,
  weights,
}: {
  proj: Projection;
  comp: Composition;
  update: Update;
  onSelect: (s: Selection) => void;
  weights: { hist: number[]; max: number; count: number } | null;
}) {
  const { t } = useTranslation('c-rmhtech');
  const f = useFmt();
  const headId = useId();
  const from = comp.populations.find((p) => p.id === proj.from);
  const to = comp.populations.find((p) => p.id === proj.to);
  const expected = Math.round((from?.size ?? 0) * (to?.size ?? 0) * proj.p);
  const peak = weights ? Math.max(1, ...weights.hist) : 1;
  return (
    <section aria-labelledby={headId} className="lb-panel">
      <div className="lb-panel-head">
        <h3 id={headId} className="lb-panel-title">
          {t('lab.ins.proj-title', { defaultValue: '{{from}} to {{to}}', from: from?.name, to: to?.name })}
        </h3>
        <Act onClick={() => onSelect(null)}>{t('lab.ins.done', { defaultValue: 'Done' })}</Act>
      </div>
      <p className="lb-note">
        {from?.kind === 'inh'
          ? t('lab.ins.proj-inh', { defaultValue: 'Inhibitory, because its source is. About {{n}} synapses.', n: f.n(expected) })
          : t('lab.ins.proj-exc', { defaultValue: 'Excitatory, because its source is. About {{n}} synapses.', n: f.n(expected) })}
      </p>
      <Range
        label={t('lab.ins.p', { defaultValue: 'Connection probability' })}
        value={proj.p}
        min={0.0001}
        max={1}
        log
        format={(v) => f.n(v, 4)}
        onChange={(p) => setProj(update, proj.id, { p })}
      />
      <Range
        label={t('lab.ins.weight', { defaultValue: 'Weight' })}
        value={proj.weight}
        min={0}
        max={20}
        step={0.05}
        format={(v) => t('lab.unit.mv', { defaultValue: '{{v}} mV', v: f.n(v, 2) })}
        onChange={(weight) => setProj(update, proj.id, { weight })}
      />
      <Range
        label={t('lab.ins.delay', { defaultValue: 'Delay' })}
        value={proj.delay}
        min={0.5}
        max={LIMITS.delay}
        step={0.5}
        format={(v) => t('lab.unit.ms', { defaultValue: '{{v}} ms', v: f.n(v, 1) })}
        onChange={(delay) => setProj(update, proj.id, { delay })}
      />
      <Toggle
        label={t('lab.ins.plastic', { defaultValue: 'Timing-based plasticity' })}
        checked={proj.plastic}
        onChange={(plastic) => setProj(update, proj.id, { plastic })}
      />
      {proj.plastic && weights && weights.count > 0 ? (
        <figure className="lb-hist">
          <svg viewBox="0 0 240 60" className="lb-hist-svg" role="img" aria-label={t('lab.ins.hist-alt', { defaultValue: 'How the weights of this connection are spread, from 0 to {{max}} mV.', max: f.n(weights.max, 2) })}>
            {weights.hist.map((h, i) => (
              <rect key={i} x={i * 10 + 1} y={58 - (h / peak) * 56} width={8} height={(h / peak) * 56} className="lb-hist-bar" />
            ))}
          </svg>
          <figcaption className="lb-note">
            {t('lab.ins.hist', { defaultValue: '{{n}} synapses, 0 to {{max}} mV', n: f.n(weights.count), max: f.n(weights.max, 2) })}
          </figcaption>
        </figure>
      ) : null}
      <p className="lb-danger">
        <Act
          onClick={() => {
            update((c) => ({ ...c, projections: c.projections.filter((p) => p.id !== proj.id) }));
            onSelect(null);
          }}
        >
          {t('lab.ins.delete-proj', { defaultValue: 'Delete connection' })}
        </Act>
      </p>
    </section>
  );
}

function NetworkPanel({
  comp,
  update,
  onSelect,
  onAdd,
  onConnect,
}: {
  comp: Composition;
  update: Update;
  onSelect: (s: Selection) => void;
  onAdd: () => void;
  onConnect: (from: string, to: string) => void;
}) {
  const { t } = useTranslation('c-rmhtech');
  const f = useFmt();
  const headId = useId();
  const [from, setFrom] = useState(comp.populations[0]?.id ?? '');
  const source = comp.populations.some((p) => p.id === from) ? from : (comp.populations[0]?.id ?? '');
  const nameOf = new Map(comp.populations.map((p) => [p.id, p.name]));
  const setNoise = (patch: Partial<Composition['noise']>) => update((c) => ({ ...c, noise: { ...c.noise, ...patch } }));
  const setStdp = (patch: Partial<Composition['stdp']>) => update((c) => ({ ...c, stdp: { ...c.stdp, ...patch } }));
  return (
    <section aria-labelledby={headId} className="lb-panel">
      <div className="lb-panel-head">
        <h3 id={headId} className="lb-panel-title">
          {t('lab.ins.network', { defaultValue: 'The whole network' })}
        </h3>
      </div>
      <fieldset className="lb-group">
        <legend className="lb-label">{t('lab.ins.noise-group', { defaultValue: 'Noise' })}</legend>
        <Range
          label={t('lab.ins.failure', { defaultValue: 'Synaptic failure' })}
          value={comp.noise.failure}
          min={0}
          max={0.95}
          step={0.01}
          format={(v) => t('lab.unit.pct', { defaultValue: '{{v}}%', v: f.n(v * 100) })}
          onChange={(failure) => setNoise({ failure })}
        />
        <Range
          label={t('lab.ins.jitter', { defaultValue: 'Arrival jitter' })}
          value={comp.noise.jitter}
          min={0}
          max={LIMITS.jitter}
          step={0.5}
          format={(v) => t('lab.unit.ms-upto', { defaultValue: 'up to {{v}} ms', v: f.n(v, 1) })}
          onChange={(jitter) => setNoise({ jitter })}
        />
      </fieldset>
      <fieldset className="lb-group">
        <legend className="lb-label">{t('lab.ins.stdp-group', { defaultValue: 'Plasticity rule' })}</legend>
        <Range
          label={t('lab.ins.a-plus', { defaultValue: 'Strengthening per pairing' })}
          value={comp.stdp.aPlus}
          min={0}
          max={0.1}
          step={0.001}
          format={(v) => t('lab.unit.pct', { defaultValue: '{{v}}%', v: f.n(v * 100, 1) })}
          onChange={(aPlus) => setStdp({ aPlus })}
        />
        <Range
          label={t('lab.ins.a-minus', { defaultValue: 'Weakening per pairing' })}
          value={comp.stdp.aMinus}
          min={0}
          max={0.1}
          step={0.001}
          format={(v) => t('lab.unit.pct', { defaultValue: '{{v}}%', v: f.n(v * 100, 1) })}
          onChange={(aMinus) => setStdp({ aMinus })}
        />
        <Range
          label={t('lab.ins.tau', { defaultValue: 'Timing window' })}
          value={comp.stdp.tauPlus}
          min={2}
          max={100}
          step={1}
          format={(v) => t('lab.unit.ms', { defaultValue: '{{v}} ms', v: f.n(v) })}
          onChange={(tau) => setStdp({ tauPlus: tau, tauMinus: tau })}
        />
      </fieldset>
      <Range
        label={t('lab.ins.seed', { defaultValue: 'Seed' })}
        value={comp.seed}
        min={1}
        max={9999}
        step={1}
        format={(v) => f.n(v)}
        onChange={(seed) => update((c) => ({ ...c, seed: Math.round(seed) }))}
      />
      <div className="lb-row">
        <Btn ghost onClick={onAdd}>
          {t('lab.ins.add', { defaultValue: 'Add population' })}
        </Btn>
      </div>
      {comp.populations.length ? (
        <div className="lb-connect">
          <Pick
            label={t('lab.ins.connect-from', { defaultValue: 'Connect from' })}
            value={source}
            options={comp.populations.map((p) => ({ value: p.id, label: p.name }))}
            onChange={setFrom}
          />
          <ConnectTo comp={comp} from={source} onConnect={onConnect} />
        </div>
      ) : null}
      <div className="lb-list">
        <p className="lb-label">{t('lab.ins.pops', { defaultValue: 'Populations' })}</p>
        <ul>
          {comp.populations.map((p) => (
            <li key={p.id}>
              <Act onClick={() => onSelect({ kind: 'pop', id: p.id })}>{p.name}</Act>
            </li>
          ))}
        </ul>
      </div>
      {comp.projections.length ? (
        <div className="lb-list">
          <p className="lb-label">{t('lab.ins.projs', { defaultValue: 'Connections' })}</p>
          <ul>
            {comp.projections.map((p) => (
              <li key={p.id}>
                <Act onClick={() => onSelect({ kind: 'proj', id: p.id })}>
                  {t('lab.ins.proj-title', { defaultValue: '{{from}} to {{to}}', from: nameOf.get(p.from), to: nameOf.get(p.to) })}
                </Act>
              </li>
            ))}
          </ul>
        </div>
      ) : null}
    </section>
  );
}

/**
 * The composer's tree: the question drawn as a concept. Each condition hangs from the stroke as a branch, a measured
 * stroke beside it is the works that remain, on one linear scale (Port-Royal's law, that each condition says more and
 * leaves fewer, drawn as you type). A count nobody has read is the uncounted stub with its words, never a length. The
 * field and the years are the reader's pencil (a dotted underline and a caret too), each condition but the first has
 * Drop, and Add a condition lists what can still be added. Counts come from `Composer`, which owns the queries.
 */
import { useId, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import type { Condition } from '@/lib/rmh-research/compose';
import { DOMAINS, fieldsInDomain } from '@/lib/rmh-research/scholar/fields';
import { useFieldNames } from './labels';
import { Branch, formatFigure, Legend, Measure, Tree } from './notation';

/** What a branch shows for its count. */
export type CountCell =
  | { state: 'counted'; n: number }
  | { state: 'counting' }
  | { state: 'stub'; words: string };

export interface TreeEdits {
  setField: (id: number | null) => void;
  setYears: (from: number | null, to: number | null) => void;
  setOa: (on: boolean) => void;
  /** Focus the field and start a negation in it. */
  leaveOut: () => void;
  drop: (c: Condition) => void;
}

interface ConditionTreeProps {
  conditions: readonly Condition[];
  cells: readonly CountCell[];
  /** The count that fills a whole track. */
  base: number;
  /** A worked example, not the reader's question: nothing to edit. */
  example?: boolean;
  edits: TreeEdits;
  /** Explains how the counts were made, once, under the tree. */
  basisNote?: string | null;
  /** Aria label of the list. */
  label: string;
}

function useYearsWords() {
  const { t, i18n } = useTranslation('c-rmh-research');
  return (from: number | null, to: number | null): string => {
    const f = from != null ? formatFigure(from, i18n.language).replace(/[\s,.  ]/g, '') : '';
    const e = to != null ? formatFigure(to, i18n.language).replace(/[\s,.  ]/g, '') : '';
    if (from != null && to != null) {
      return from === to
        ? t('rr-cp-years-in', { defaultValue: 'in {{year}}', year: f })
        : t('rr-cp-years-range', { defaultValue: '{{from}} to {{to}}', from: f, to: e });
    }
    if (from != null) return t('rr-cp-years-since', { defaultValue: 'since {{from}}', from: f });
    return t('rr-cp-years-until', { defaultValue: 'until {{to}}', to: e });
  };
}

/** The years as the words the pencil shows ("2020 to 2026"), for the folded formula as well. */
export { useYearsWords };

function FieldSelect({ value, onChange, id, label }: { value: number | ''; onChange: (id: number | null) => void; id: string; label: string }) {
  const { t } = useTranslation('c-rmh-research');
  const names = useFieldNames();
  return (
    <>
      <label htmlFor={id} className="rr-vh">
        {label}
      </label>
      <select id={id} className="rr-arg cp-arg" value={value} onChange={(e) => onChange(Number(e.target.value) || null)}>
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
      </select>
    </>
  );
}

function YearsEditor({
  from,
  to,
  onApply,
  onCancel,
}: {
  from: number | null;
  to: number | null;
  onApply: (from: number | null, to: number | null) => void;
  onCancel: () => void;
}) {
  const { t } = useTranslation('c-rmh-research');
  const id = useId();
  const [a, setA] = useState(from ? String(from) : '');
  const [b, setB] = useState(to ? String(to) : '');
  const year = (v: string): number | null => {
    const n = Number(v.trim());
    return /^\d{4}$/.test(v.trim()) && n >= 1500 && n <= 2100 ? n : null;
  };
  const apply = () => {
    const f = year(a);
    const e = year(b);
    if (f != null && e != null && f > e) onApply(e, f);
    else onApply(f, e);
  };
  const keys = (e: React.KeyboardEvent) => {
    if (e.key === 'Enter') {
      e.preventDefault();
      apply();
    } else if (e.key === 'Escape') {
      e.stopPropagation();
      onCancel();
    }
  };
  return (
    <span className="cp-years" role="group" aria-label={t('rr-sr-years', { defaultValue: 'Published' })}>
      <span className="cp-years-f">
        <label htmlFor={`${id}-a`}>{t('rr-sr-from', { defaultValue: 'From' })}</label>
        <input id={`${id}-a`} className="rr-input" inputMode="numeric" pattern="[0-9]{4}" maxLength={4} value={a} placeholder="1990" onChange={(e) => setA(e.target.value)} onKeyDown={keys} />
      </span>
      <span className="cp-years-f">
        <label htmlFor={`${id}-b`}>{t('rr-sr-to', { defaultValue: 'To' })}</label>
        <input id={`${id}-b`} className="rr-input" inputMode="numeric" pattern="[0-9]{4}" maxLength={4} value={b} placeholder="2026" onChange={(e) => setB(e.target.value)} onKeyDown={keys} />
      </span>
      <button type="button" className="rr-btn rr-btn--sm" onClick={apply}>
        {t('rr-cp-apply-years', { defaultValue: 'Apply years' })}
      </button>
    </span>
  );
}

export function ConditionTree({ conditions, cells, base, example, edits, basisNote, label }: ConditionTreeProps) {
  const { t, i18n } = useTranslation('c-rmh-research');
  const names = useFieldNames();
  const yearsWords = useYearsWords();
  const fid = useId();
  const [editYears, setEditYears] = useState(false);
  const [adding, setAdding] = useState<null | 'menu' | 'field' | 'years'>(null);
  const fig = (n: number) => formatFigure(n, i18n.language);

  const has = (k: Condition['kind']) => conditions.some((c) => c.kind === k);
  const hasAbout = has('about');
  const dropLabel = (what: string) => t('rr-cp-drop-label', { defaultValue: 'Drop the condition {{what}}', what });

  const row = (c: Condition, i: number): ReactNode => {
    const cell = cells[i] ?? { state: 'counting' as const };
    let what = '';
    let lab: ReactNode = null;
    switch (c.kind) {
      case 'about':
        what = t('rr-cp-about-what', { defaultValue: 'about “{{text}}”', text: c.text });
        lab = (
          <>
            <span className="cp-pre">{t('rr-cp-about', { defaultValue: 'about' })}</span>
            <b className="cp-term">
              “<bdi dir="auto">{c.text}</bdi>”
            </b>
          </>
        );
        break;
      case 'not':
        what = t('rr-cp-not-what', { defaultValue: 'not about “{{text}}”', text: c.text.replace(/^"|"$/g, '') });
        lab = (
          <>
            <span className="cp-pre">{t('rr-cp-about', { defaultValue: 'about' })}</span>
            <b className="cp-term">
              “<bdi dir="auto">{c.text.replace(/^"|"$/g, '')}</bdi>”
            </b>
          </>
        );
        break;
      case 'field': {
        const name = names.field(c.field);
        what = t('rr-cp-field-what', { defaultValue: 'in {{field}}', field: name });
        lab = (
          <>
            <span className="cp-pre">{t('rr-cp-in', { defaultValue: 'in' })}</span>
            {example ? (
              <span className="rr-arg cp-arg cp-arg--static">{name}</span>
            ) : (
              <FieldSelect id={`${fid}-f`} value={c.field} onChange={edits.setField} label={t('rr-cp-field-label', { defaultValue: 'Field' })} />
            )}
          </>
        );
        break;
      }
      case 'years': {
        const words = yearsWords(c.from, c.to);
        what = t('rr-cp-years-what', { defaultValue: 'published {{years}}', years: words });
        lab = (
          <>
            <span className="cp-pre">{t('rr-cp-published', { defaultValue: 'published' })}</span>
            {example ? (
              <span className="rr-arg cp-arg cp-arg--static">{words}</span>
            ) : (
              <button type="button" className="rr-arg cp-arg cp-arg--btn" aria-expanded={editYears} onClick={() => setEditYears((v) => !v)}>
                {words}
                <span className="rr-arg-caret" aria-hidden="true" />
              </button>
            )}
          </>
        );
        break;
      }
      case 'oa':
        what = t('rr-cp-oa', { defaultValue: 'open access' });
        lab = <span className="rr-arg cp-arg cp-arg--static">{what}</span>;
        break;
    }
    const counted = cell.state === 'counted';
    const first = i === 0;
    return (
      <Branch key={`${c.kind}-${i}`} not={c.kind === 'not'} order={i}>
        <div className="cp-cond">
          <span className="cp-lab">{lab}</span>
          <Measure
            className="cp-meas"
            value={cell.state === 'counted' ? cell.n : null}
            base={base}
            label={what}
            showValue={false}
            uncounted={cell.state === 'counting' ? t('rr-cp-counting', { defaultValue: 'counting' }) : cell.state === 'stub' ? cell.words : ''}
          />
          <span className="cp-n">
            {counted ? (
              <>
                {fig(cell.n)}
                <small>{first ? t('rr-cp-works', { defaultValue: 'works' }) : t('rr-cp-remain', { defaultValue: 'remain' })}</small>
              </>
            ) : null}
          </span>
          {!example && !first ? (
            <span className="cp-ops">
              <button type="button" className="cp-drop" aria-label={dropLabel(what)} onClick={() => edits.drop(c)}>
                {t('rr-cp-drop', { defaultValue: 'Drop' })}
              </button>
            </span>
          ) : null}
          {c.kind === 'years' && editYears && !example ? (
            <YearsEditor
              from={c.from}
              to={c.to}
              onApply={(f, e) => {
                setEditYears(false);
                edits.setYears(f, e);
              }}
              onCancel={() => setEditYears(false)}
            />
          ) : null}
        </div>
      </Branch>
    );
  };

  const addable = !example && hasAbout;
  return (
    <div className="cp-drawn">
      <Tree as="ol" lead draw aria-label={label} className="cp-tree-list">
        {conditions.map(row)}
        {adding === 'field' ? (
          <Branch pending order={conditions.length}>
            <div className="cp-cond cp-cond--add">
              <span className="cp-lab">
                <span className="cp-pre">{t('rr-cp-in', { defaultValue: 'in' })}</span>
                <FieldSelect
                  id={`${fid}-add`}
                  value=""
                  label={t('rr-cp-field-label', { defaultValue: 'Field' })}
                  onChange={(v) => {
                    setAdding(null);
                    edits.setField(v);
                  }}
                />
              </span>
            </div>
          </Branch>
        ) : null}
        {adding === 'years' ? (
          <Branch pending order={conditions.length}>
            <div className="cp-cond cp-cond--add">
              <span className="cp-lab">
                <span className="cp-pre">{t('rr-cp-published', { defaultValue: 'published' })}</span>
              </span>
              <YearsEditor
                from={null}
                to={null}
                onApply={(f, e) => {
                  setAdding(null);
                  edits.setYears(f, e);
                }}
                onCancel={() => setAdding(null)}
              />
            </div>
          </Branch>
        ) : null}
        {addable ? (
          <Branch pending order={conditions.length + 1}>
            <div className="cp-cond cp-cond--add">
              <span className="cp-lab">
                <button type="button" className="cp-add" aria-expanded={adding === 'menu'} onClick={() => setAdding(adding === 'menu' ? null : 'menu')}>
                  {t('rr-cp-add', { defaultValue: 'Add a condition' })}
                </button>
                <span className="cp-pre cp-add-hint">{t('rr-cp-add-hint', { defaultValue: 'a field, years, a word to leave out' })}</span>
              </span>
              {adding === 'menu' ? (
                <ul className="cp-add-menu">
                  {!has('field') ? (
                    <li>
                      <button type="button" className="cp-add-opt" onClick={() => setAdding('field')}>
                        {t('rr-cp-add-field', { defaultValue: 'In a field' })}
                      </button>
                    </li>
                  ) : null}
                  {!has('years') ? (
                    <li>
                      <button type="button" className="cp-add-opt" onClick={() => setAdding('years')}>
                        {t('rr-cp-add-years', { defaultValue: 'Published in years' })}
                      </button>
                    </li>
                  ) : null}
                  {!has('oa') ? (
                    <li>
                      <button
                        type="button"
                        className="cp-add-opt"
                        onClick={() => {
                          setAdding(null);
                          edits.setOa(true);
                        }}
                      >
                        {t('rr-cp-add-oa', { defaultValue: 'Open access only' })}
                      </button>
                    </li>
                  ) : null}
                  <li>
                    <button
                      type="button"
                      className="cp-add-opt"
                      onClick={() => {
                        setAdding(null);
                        edits.leaveOut();
                      }}
                    >
                      {t('rr-cp-add-not', { defaultValue: 'A word to leave out' })}
                    </button>
                  </li>
                </ul>
              ) : null}
            </div>
          </Branch>
        ) : null}
      </Tree>
      <div className="cp-foot">
        <p className="cp-cap">
          {example ? <b>{t('rr-cp-example', { defaultValue: 'Example.' })} </b> : null}
          {t('rr-cp-law', { defaultValue: 'Each condition says more and leaves fewer works.' })}
        </p>
        <Legend marks={['counted', 'not', 'uncounted']} className="cp-legend" />
        {basisNote ? <p className="cp-basis">{basisNote}</p> : null}
      </div>
    </div>
  );
}

/**
 * /rmh-research/r-index: the method sheet. What the r-index counts, the rules it follows, and one worked example that
 * the rules in `lib/rmh-research/r-index.ts` compute in the browser on an anonymised set of papers (reading
 * `GRACE_YEARS` and `CARRIED_WEIGHT` from there). A field at the head measures a researcher: a pick opens that
 * researcher's own sheet at its r-index part. `/r-index?id=A…` no longer lands here; the route sends it to the
 * researcher's sheet with a 301.
 */
import { useEffect, useId, useState, type FormEvent, type KeyboardEvent } from 'react';
import { useNavigate } from '@tanstack/react-router';
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { analyseCitations, CARRIED_WEIGHT, classifyCitation, GRACE_YEARS, indexCut, isIndependent, type CitationKind } from '@/lib/rmh-research/r-index';
import { suggestQueryOptions } from '@/lib/rmh-research/scholar.queries';
import type { Paper } from '@/lib/rmh-research/types';
import { Act, Field } from './paper/controls';
import { Bars, Table } from './paper/lists';
import { Part, SheetBody, SheetRecord } from './paper/Sheet';
import { useFig, useFigList } from './fig';

const AUTHOR_ID = /^A\d{4,12}$/;

const p = (id: string, year: number, authors: string[], field: string, refs: string[] = []): Paper => ({ id, year, authors, field, refs });

/**
 * One paper, P0, and the seven papers that cite it, with the papers that cite those. Labels only: the example is
 * about the rules, not about anyone.
 */
const EXAMPLE: Paper[] = [
  p('P0', 2016, ['a', 'b'], 'biology'),
  p('C1', 2018, ['b'], 'biology', ['P0']),
  p('C2', 2018, ['c'], 'biology', ['P0']),
  p('C3', 2017, ['d'], 'biology', ['P0']),
  p('C4', 2019, ['f'], 'physics', ['P0']),
  p('C5', 2026, ['h'], 'biology', ['P0']),
  p('C6', 2019, ['i'], 'economics', ['P0']),
  p('C7', 2020, ['a', 'k'], 'biology', ['P0']),
  p('D1', 2020, ['e'], 'biology', ['C2']),
  p('D2', 2021, ['g'], 'physics', ['C4']),
  p('D3', 2022, ['i'], 'economics', ['C6']),
];

/** The worked example, computed: every citing paper with its verdict, and P0's resonance. */
function workExample() {
  const analysis = analyseCitations(EXAMPLE);
  const root = EXAMPLE[0] as Paper;
  const citing = (analysis.citedBy.get(root.id) ?? []).slice().sort((x, y) => x.id.localeCompare(y.id));
  const rows = citing.map((c) => ({ paper: c, kind: classifyCitation(c, root, analysis) }));
  const res = analysis.resonance.get(root.id) ?? { raw: 0, independent: 0, live: 0, carried: 0, score: 0 };
  const ids = (k: CitationKind) => rows.filter((r) => r.kind === k).map((r) => r.paper.id);
  // Live only by the grace years: never independently cited, but too recent to have been.
  const graced = rows
    .filter((r) => (r.kind === 'live' || r.kind === 'carried') && !(analysis.citedBy.get(r.paper.id) ?? []).some((q) => isIndependent(q, r.paper)))
    .map((r) => r.paper.id);
  return { root, rows, res, self: ids('self'), dead: ids('dead'), carried: ids('carried'), graced };
}

/**
 * The researcher field: a combobox over the type-ahead (people only, 180ms after typing stops). A pick, or an
 * OpenAlex author id typed in, opens that researcher's r-index part; words that match no pick go to the search for
 * researchers. Before hydration it is a plain GET form to the same search.
 */
function MeasureField() {
  const { t } = useTranslation('c-rmh-research');
  const navigate = useNavigate();
  const uid = useId();
  const listId = `${uid}-list`;
  const [value, setValue] = useState('');
  const [settled, setSettled] = useState('');
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);
  useEffect(() => {
    const timer = setTimeout(() => setSettled(value.trim()), 180);
    return () => clearTimeout(timer);
  }, [value]);
  const typed = value.trim();
  const isId = AUTHOR_ID.test(typed);
  const suggest = useQuery({ ...suggestQueryOptions(settled), enabled: open && !isId && settled.length >= 2 });
  const options = (suggest.data?.suggestions ?? []).filter((s) => s.kind === 'author' && AUTHOR_ID.test(s.id)).slice(0, 8);
  const showList = open && !isId && options.length > 0;

  const choose = (id: string) => {
    setOpen(false);
    setActive(-1);
    void navigate({ to: '/rmh-research/authors/$authorId', params: { authorId: id }, hash: 'r-index' });
  };
  const onSubmit = (e: FormEvent) => {
    e.preventDefault();
    const picked = showList ? options[active >= 0 ? active : 0] : undefined;
    if (picked) choose(picked.id);
    else if (isId) choose(typed);
    else if (typed) void navigate({ to: '/rmh-research/search', search: { q: typed.slice(0, 300), kind: 'authors' } });
  };
  const onKeyDown = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'ArrowDown' && options.length) {
      e.preventDefault();
      setOpen(true);
      setActive((a) => (a + 1) % options.length);
    } else if (e.key === 'ArrowUp' && options.length) {
      e.preventDefault();
      setActive((a) => (a <= 0 ? options.length - 1 : a - 1));
    } else if (e.key === 'Escape' && showList) {
      e.stopPropagation();
      setOpen(false);
    }
  };
  return (
    <form className="pp-ri-measure" role="search" action="/rmh-research/search" method="get" onSubmit={onSubmit}>
      <input type="hidden" name="kind" value="authors" />
      <div className="pp-ask-line pp-ri-line">
        <Field
          label={t('pp-rx-measure', { defaultValue: 'Measure a researcher' })}
          name="q"
          dir="auto"
          value={value}
          maxLength={300}
          autoComplete="off"
          spellCheck={false}
          role="combobox"
          aria-expanded={showList}
          aria-controls={listId}
          aria-autocomplete="list"
          aria-activedescendant={showList && active >= 0 ? `${uid}-o${active}` : undefined}
          onChange={(e) => {
            setValue(e.target.value);
            setOpen(true);
            setActive(-1);
          }}
          onFocus={() => setOpen(true)}
          onBlur={() => setTimeout(() => setOpen(false), 120)}
          onKeyDown={onKeyDown}
        />
        <ul id={listId} role="listbox" className="pp-ask-list" hidden={!showList} aria-label={t('rr-suggestions', { defaultValue: 'Suggestions' })}>
          {options.map((o, i) => (
            <li
              key={o.id}
              id={`${uid}-o${i}`}
              role="option"
              aria-selected={i === active}
              onMouseDown={(e) => {
                e.preventDefault();
                choose(o.id);
              }}
              onMouseEnter={() => setActive(i)}
            >
              <span className="pp-ask-kind">{t('rr-find-k-person', { defaultValue: 'Researcher' })}</span>
              <span>
                <bdi dir="auto">{o.label}</bdi>
                {o.hint ? <bdi dir="auto" className="pp-ask-hint">{o.hint}</bdi> : null}
              </span>
            </li>
          ))}
        </ul>
      </div>
      <button type="submit" className="pp-vh">
        {t('rr-nav-search', { defaultValue: 'Search' })}
      </button>
    </form>
  );
}

export default function RIndexPage() {
  const { t } = useTranslation('c-rmh-research');
  const fig = useFig();
  const list = useFigList();
  const ex = workExample();
  const field = (f: string) => {
    switch (f) {
      case 'biology':
        return t('rr-rx-f-bio', { defaultValue: 'Biology' });
      case 'physics':
        return t('rr-rx-f-phys', { defaultValue: 'Physics' });
      default:
        return t('rr-rx-f-econ', { defaultValue: 'Economics' });
    }
  };
  const verdict = (k: CitationKind) => {
    switch (k) {
      case 'self':
        return t('pp-rx-v-self', { defaultValue: 'Not counted: shares an author' });
      case 'dead':
        return t('pp-rx-v-dead', { defaultValue: 'Not counted: never built on' });
      case 'live':
        return t('pp-rx-v-live', { defaultValue: 'Live, counts once' });
      case 'carried':
        return t('pp-rx-v-carried', { defaultValue: 'Carried, counts {{w}} times', w: fig(CARRIED_WEIGHT) });
    }
  };
  const { res, root } = ex;
  const r = indexCut([res.score]);
  const defs = [
    t('rr-rx-def1', { defaultValue: 'A citation of a paper is a work that lists it among its references.' }),
    t('rr-rx-def2', { defaultValue: 'A citation is independent when the citing work shares no author with the cited one.' }),
    t('rr-rx-def3', { defaultValue: 'An independent citation is live when the citing work has itself been independently cited at least once.' }),
    t('rr-rx-def4', { defaultValue: 'A live citation is carried when the citing work belongs to another field.' }),
    t('pp-rx-def5', { defaultValue: 'A paper’s resonance is its number of live citations, each carried one counted at its worth.' }),
  ];
  const steps = [
    t('pp-rx-step1', { defaultValue: '{{p}} is cited by {{n}} works, {{ids}}.', p: root.id, n: fig(res.raw), ids: list(ex.rows.map((x) => x.paper.id)) }),
    t('pp-rx-step2', { defaultValue: '{{ids}} share an author with {{p}}, so {{n}} citations are independent.', ids: list(ex.self), p: root.id, n: fig(res.independent) }),
    t('pp-rx-step3', {
      defaultValue: '{{ids}} were never independently cited and are older than {{g}} years, so they are not live.',
      ids: list(ex.dead),
      g: fig(GRACE_YEARS),
    }),
    t('pp-rx-step4', {
      defaultValue: '{{ids}} is from the last {{g}} years of the record, so it counts as live. That leaves {{n}} live citations.',
      ids: list(ex.graced),
      g: fig(GRACE_YEARS),
      n: fig(res.live),
    }),
    t('pp-rx-step5', {
      defaultValue: '{{ids}} comes from another field, so it is carried and counts {{w}} times.',
      ids: list(ex.carried),
      w: fig(CARRIED_WEIGHT),
    }),
    t('pp-rx-step6', {
      defaultValue:
        'So the resonance of {{p}} is {{live}} live citations with {{carried}} counted {{w}} times, {{score}} in all. A researcher whose only paper is {{p}} has an r-index of {{r}}.',
      p: root.id,
      live: fig(res.live),
      carried: fig(res.carried),
      w: fig(CARRIED_WEIGHT),
      score: fig(res.score),
      r: fig(r),
    }),
  ];

  return (
    <SheetBody>
      <SheetRecord
        kind={t('pp-rx-kind', { defaultValue: 'Method' })}
        title={t('rr-rx-h1', { defaultValue: 'The r-index' })}
        lines={[t('pp-rx-line', { defaultValue: 'It counts the citations that were independent, were built on, and crossed into another field.' })]}
      />
      <div className="pp-rx-find">
        <MeasureField />
      </div>

      <Part label={t('rr-rx-defs-title', { defaultValue: 'Definitions' })} id="definitions">
        <ol className="pp-rx-list pp-prose">
          {defs.map((d, i) => (
            <li key={i}>{d}</li>
          ))}
        </ol>
      </Part>

      <Part label={t('pp-rx-rules', { defaultValue: 'Rules' })} id="rules">
        <div className="pp-prose">
          <ol className="pp-rx-list">
            <li>{t('rr-rx-ax1', { defaultValue: 'Work from the last {{g}} years of the record counts as live.', g: fig(GRACE_YEARS) })}</li>
            <li>{t('rr-rx-ax2', { defaultValue: 'A carried citation is worth {{w}}.', w: fig(CARRIED_WEIGHT) })}</li>
          </ol>
          <p>
            {t('rr-rx-prop', {
              defaultValue: 'A researcher’s r-index is the largest r such that r of their papers each have resonance at least r.',
            })}
          </p>
        </div>
      </Part>

      <Part label={t('pp-rx-example', { defaultValue: 'An example' })} id="example" wide>
        <div className="pp-prose">
          <p>{t('rr-rx-demo-lede', { defaultValue: 'One paper, {{p}}, and the works that cite it. Labels only, no one real.', p: root.id })}</p>
          <ol className="pp-rx-list">
            {steps.map((s, i) => (
              <li key={i}>{s}</li>
            ))}
          </ol>
        </div>
        <Table
          caption={t('rr-rx-demo-fig', { defaultValue: 'The works that cite {{p}}, and what each is worth', p: root.id })}
          columns={[
            { key: 'id', label: t('pp-rx-col-work', { defaultValue: 'Work' }) },
            { key: 'year', label: t('rr-wk-time-year', { defaultValue: 'Year' }), numeric: true },
            { key: 'field', label: t('pp-fields-col-field', { defaultValue: 'Field' }) },
            { key: 'kind', label: t('pp-rx-col-counts', { defaultValue: 'Counts as' }) },
          ]}
          rows={ex.rows.map(({ paper, kind }) => ({ id: paper.id, year: String(paper.year), field: field(paper.field), kind: verdict(kind) }))}
          rowHeader
        />
        <Bars
          layout="across"
          unit={t('rr-unit-citations', { defaultValue: 'citations' })}
          labelHeading={t('pp-ri-col-kind', { defaultValue: 'Kind' })}
          format={fig}
          series={[
            {
              name: t('rr-rx-demo-all', { defaultValue: 'Citations of {{p}}', p: root.id }),
              values: [
                { label: t('pp-rx-bar-all', { defaultValue: 'All citations' }), value: res.raw },
                { label: t('pp-rx-bar-independent', { defaultValue: 'Independent' }), value: res.independent },
                { label: t('pp-rx-bar-live', { defaultValue: 'Live' }), value: res.live },
                { label: t('pp-rx-bar-carried', { defaultValue: 'Carried' }), value: res.carried },
                { label: t('pp-rx-bar-score', { defaultValue: 'Resonance' }), value: res.score },
              ],
            },
          ]}
          caption={t('pp-rx-bars-caption', { defaultValue: 'Citations of {{p}}, sieved by the definitions. Each bar is a count of works, and resonance counts each carried one {{w}} times.', p: root.id, w: fig(CARRIED_WEIGHT) })}
        />
      </Part>

      <Part label={t('pp-rx-practice', { defaultValue: 'In practice' })} id="practice">
        <div className="pp-prose">
          <p>
            {t('rr-rx-scholium', {
              defaultValue:
                'Over h it buys three things. Citing yourself, or a ring of friends citing each other, adds nothing. A pile of citations from work nobody built on adds nothing. Reaching another field counts more.',
            })}
          </p>
          <p>
            {t('rr-rx-live-1', {
              defaultValue:
                'For each paper, OpenAlex counts the citing papers that share none of its authors, split by the citing paper’s field. It adds two counts, citing papers that have themselves been cited and recent ones still in their grace years. Papers are read most cited first, and the run stops when no remaining paper could raise r.',
            })}
          </p>
          <p>
            {t('rr-rx-live-2', {
              defaultValue:
                'One rule is looser than in the example. A citing paper counts as built on when anyone has cited it, since OpenAlex cannot cheaply tell whether that later citation was independent too. Results are kept for 30 days.',
            })}
          </p>
        </div>
        <p>
          <Act to="/rmh-research/authors">{t('rr-rx-register', { defaultValue: 'Everyone measured so far' })}</Act>
        </p>
      </Part>
    </SheetBody>
  );
}

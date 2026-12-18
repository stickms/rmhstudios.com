/**
 * /rmh-research/sources: the open indexes behind the site and everything on these sheets that someone else made, as one
 * sheet. The OpenAlex allowance today, every source with what it gives, its licence, its terms and whether it is
 * answering, the two notices the terms ask for, what the site does not use; then, from `#credits` (where `/credits`
 * lands), the faces, the code and the pictures, and what the site draws itself. Drawn on the paper kit (plan 5.13).
 */
import { useQuery } from '@tanstack/react-query';
import { useTranslation } from 'react-i18next';
import { sourcesQueryOptions } from '@/lib/rmh-research/scholar.queries';
import { SOURCE_IDS, SOURCES, type BudgetLevel, type SourceId, type SourceInfo } from '@/lib/rmh-research/scholar/sources';
import type { SourceStatus } from '@/lib/rmh-research/scholar/types';
import { CODE, FACES } from './credits-data';
import { Act, Stamp } from './paper/controls';
import { Failed, Loading, Row, Rows, Table } from './paper/lists';
import { Part, SheetBody, SheetRecord } from './paper/Sheet';
import { RequiredCredits } from './SourceCredits';
import { useLocalTime } from './shared';

function useGives(): Record<SourceId, string> {
  const { t } = useTranslation('c-rmh-research');
  return {
    openalex: t('rr-gives-openalex', { defaultValue: 'Papers, researchers, fields, citation counts and open copies.' }),
    crossref: t('rr-gives-crossref-notices', {
      defaultValue: 'DOI records for papers, books and datasets, with the retraction and correction notices Retraction Watch records.',
    }),
    pubmed: t('rr-gives-pubmed', { defaultValue: 'Biomedical papers and abstracts.' }),
    europepmc: t('rr-gives-europepmc', { defaultValue: 'Life-science papers and preprints.' }),
    arxiv: t('rr-gives-arxiv', { defaultValue: 'Preprints in physics, mathematics, computing and more.' }),
    datacite: t('rr-gives-datacite', { defaultValue: 'Datasets and software.' }),
    opencitations: t('rr-gives-opencitations', { defaultValue: 'Citation counts for papers OpenAlex lacks.' }),
    ror: t('rr-gives-ror', { defaultValue: 'Institution records.' }),
    wikidata: t('rr-gives-wikidata', { defaultValue: 'Facts about researchers.' }),
  };
}

function useLicences(): Record<SourceInfo['licence'], string> {
  const { t } = useTranslation('c-rmh-research');
  return {
    cc0: t('rr-lic-cc0', { defaultValue: 'CC0' }),
    nlm: t('rr-lic-nlm', { defaultValue: 'NLM terms' }),
    ebi: t('rr-lic-ebi', { defaultValue: 'EMBL-EBI terms' }),
    facts: t('rr-lic-facts', { defaultValue: 'Open metadata' }),
  };
}

function useLevels(): Record<Exclude<BudgetLevel, 'normal'>, string> {
  const { t } = useTranslation('c-rmh-research');
  return {
    frugal: t('rr-level-frugal', { defaultValue: 'Under half left. OpenAlex search rests until tomorrow.' }),
    reserve: t('rr-level-reserve', { defaultValue: 'Under a quarter left. Citing papers load on request and r-index runs wait.' }),
    resting: t('rr-level-resting', { defaultValue: 'Used up for today. Lists show their last copy or the ten most cited.' }),
  };
}

/** Today's state of one source in words: answering, or resting until a time. Empty before the state is known. */
function Today({ status }: { status: SourceStatus | undefined }) {
  const { t } = useTranslation('c-rmh-research');
  const local = useLocalTime();
  if (!status) return null;
  if (status.state === 'resting') {
    return <span suppressHydrationWarning>{t('rr-sources-resting', { defaultValue: 'Resting until {{time}}', time: local(status.until) })}</span>;
  }
  return <span>{t('rr-sources-ok', { defaultValue: 'Answering' })}</span>;
}

function useFaceRoles(): Record<string, string> {
  const { t } = useTranslation('c-rmh-research');
  return {
    Literata: t('pp-face-literata', { defaultValue: 'Sets every word.' }),
    'IBM Plex Mono': t('pp-face-plex-mono', { defaultValue: 'Sets identifiers, counts, dates and labels.' }),
    'Noto Naskh Arabic': t('pp-face-naskh', { defaultValue: 'Sets Arabic text.' }),
  };
}

export default function SourcesPage() {
  const { t } = useTranslation('c-rmh-research');
  const local = useLocalTime();
  const gives = useGives();
  const licences = useLicences();
  const levels = useLevels();
  const roles = useFaceRoles();
  const state = useQuery(sourcesQueryOptions());
  const byId = new Map((state.data?.sources ?? []).map((s) => [s.id, s]));
  const level = state.data?.level;
  const resting = level === 'resting';

  const rows = SOURCE_IDS.map((id) => {
    const s = SOURCES[id];
    return {
      source: (
        <a className="pp-act" href={s.home} target="_blank" rel="noopener">
          {s.name}
        </a>
      ),
      gives: gives[id],
      licence: licences[s.licence],
      terms: (
        <a className="pp-act" href={s.terms} target="_blank" rel="noopener">
          {new URL(s.terms).host}
        </a>
      ),
      today: <Today status={state.data ? (byId.get(id) ?? { id, state: 'ok', until: null, lastOkAt: null }) : undefined} />,
    };
  });

  return (
    <SheetBody>
      <SheetRecord
        kind={t('pp-about-kind', { defaultValue: 'About' })}
        title={t('pp-sources-title', { defaultValue: 'Sources and credits' })}
        lines={[
          t('pp-sources-line', {
            defaultValue: 'Every paper, researcher and count here comes from open indexes. Each is named beside its data.',
          }),
        ]}
        actions={<Act href="#credits">{t('pp-sources-to-credits', { defaultValue: 'Faces, code and pictures' })}</Act>}
      />

      {/* Nothing is said while every source runs freely: the table's Today column already shows it. */}
      {level !== 'normal' ? (
      <Part label={t('rr-sources-today', { defaultValue: 'Today' })} id="today">
        {state.isError ? (
          <Failed onRetry={() => void state.refetch()}>
            {t('pp-sources-failed', { defaultValue: 'The state of the sources did not load.' })}
          </Failed>
        ) : !level ? (
          <Loading lines={3} />
        ) : (
          <>
            <p>{levels[level as Exclude<BudgetLevel, 'normal'>]}</p>
            {resting ? (
              <p>
                <Stamp tone="alert">{t('pp-sources-resting-stamp', { defaultValue: 'Resting' })}</Stamp>{' '}
                {state.data?.levelUntil ? (
                  <span suppressHydrationWarning>
                    {t('rr-sources-resting', { defaultValue: 'Resting until {{time}}', time: local(state.data.levelUntil) })}
                  </span>
                ) : null}
              </p>
            ) : null}
          </>
        )}
      </Part>
      ) : null}

      <Part label={t('rr-foot-sources', { defaultValue: 'Sources' })} id="sources" wide>
        <Table
          caption={t('pp-sources-caption', {
            defaultValue: 'The open indexes behind the site: what each gives, its licence, its terms and whether it is answering today.',
          })}
          columns={[
            { key: 'source', label: t('pp-sources-col-source', { defaultValue: 'Source' }) },
            { key: 'gives', label: t('rr-sources-gives', { defaultValue: 'Gives' }) },
            { key: 'licence', label: t('rr-sources-licence', { defaultValue: 'Licence' }) },
            { key: 'terms', label: t('rr-sources-terms', { defaultValue: 'Terms' }) },
            { key: 'today', label: t('rr-sources-today', { defaultValue: 'Today' }) },
          ]}
          rows={rows}
          rowHeader
          className="pp-sources-table"
        />
      </Part>

      <Part label={t('pp-sources-notices', { defaultValue: 'Notices' })} id="notices">
        <div className="pp-prose">
          <RequiredCredits ncbi arxiv />
        </div>
      </Part>

      <Part label={t('pp-sources-unused', { defaultValue: 'Not used' })} id="not-used">
        <p>
          {t('pp-sources-unused-text', {
            defaultValue:
              'This site does not use Unpaywall, Semantic Scholar, the ORCID API, CORE or NASA ADS, and it never scrapes Google Scholar. Their terms, or their need for an account, rule them out.',
          })}
        </p>
        <p>
          {t('pp-sources-copies', {
            defaultValue: 'A free copy is fetched, kept and served here only under CC BY, CC BY-SA, CC BY-ND, CC0 or public domain.',
          })}
        </p>
      </Part>

      <Part label={t('rr-cr-faces', { defaultValue: 'Faces' })} id="credits">
        <Rows>
          {FACES.map((f) => (
            <Row key={f.family}>
              <p className="pp-paper-title">
                <a href={f.source.url} target="_blank" rel="noopener">
                  <bdi>{f.family}</bdi>
                </a>
              </p>
              <p>{roles[f.family]}</p>
              <p className="pp-paper-authors">
                <bdi>{f.authors}</bdi>, <bdi>{f.version}</bdi>.{' '}
                <a className="pp-act" href={f.licence.url} target="_blank" rel="noopener">
                  {t('rr-cr-ofl', { defaultValue: 'SIL Open Font License 1.1' })}
                </a>
                {f.reservedNames.length > 0 ? (
                  <> {t('rr-cr-reserved', { defaultValue: 'Reserved names: {{names}}.', names: f.reservedNames.join(', ') })}</>
                ) : null}
              </p>
            </Row>
          ))}
        </Rows>
      </Part>

      <Part label={t('rr-cr-code', { defaultValue: 'Code' })} id="code">
        <Rows>
          {CODE.map((c) => (
            <Row key={c.name}>
              <p className="pp-paper-title">
                <a href={c.source.url} target="_blank" rel="noopener">
                  {c.name}
                </a>
              </p>
              <p>
                {c.name === 'pdf.js'
                  ? t('rr-cr-pdfjs', {
                      defaultValue:
                        'Mozilla. It draws the pages in the reader, and the reader’s text layer follows its rules. Apache License 2.0.',
                    })
                  : t('pp-cr-three-home', { defaultValue: 'The three.js authors. It draws the Home page. MIT License.' })}
              </p>
            </Row>
          ))}
        </Rows>
      </Part>

      <Part label={t('pp-sources-pictures', { defaultValue: 'Pictures' })} id="pictures">
        <Rows>
          <Row>
            <p className="pp-paper-title">{t('rr-cr-blots', { defaultValue: 'Inkblots 1 to 10' })}</p>
            <p>
              {t('pp-cr-blots-text', {
                defaultValue:
                  'Hermann Rorschach, Psychodiagnostik, 1921. Public domain, from Wikimedia Commons. Turned to grey, levels set and toned, and cut to a square.',
              })}
            </p>
          </Row>
          <Row>
            <p className="pp-paper-title">{t('rr-cr-portraits', { defaultValue: 'Portraits' })}</p>
            <p>
              {t('rr-cr-portraits-text', {
                defaultValue:
                  'From Wikimedia Commons, each credited with its author and licence beside it on the Psychology page.',
              })}
            </p>
            <Act to="/rmh-research/psychology">{t('rr-nav-psychology', { defaultValue: 'Psychology' })}</Act>
          </Row>
        </Rows>
      </Part>

      <Part label={t('pp-sources-drawn', { defaultValue: 'Drawn here' })} id="drawn">
        <p>
          {t('pp-sources-drawn-home', {
            defaultValue: 'The Home page, its concrete, light and paper, and everything printed on the sheets are drawn by this site’s own code.',
          })}
        </p>
      </Part>
    </SheetBody>
  );
}

import { describe, expect, it } from 'vitest';
import {
  CITE_FORMATS,
  CITE_STYLES,
  citationParts,
  exportCitations,
  formatCitation,
  initials,
  splitName,
  toBibtex,
  toCslJson,
  toRis,
} from '../cite';
import type { CiteRecord } from '../cite-record';
import { pubmedType } from '../scholar/pubmed.server';

const DOUDNA: CiteRecord = {
  id: 'W1',
  title: 'The new frontier of genome engineering with CRISPR-Cas9',
  authors: ['Jennifer A. Doudna', 'Emmanuelle Charpentier'],
  moreAuthors: false,
  year: 2014,
  date: '2014-11-28',
  type: 'review',
  venue: 'Science',
  publisher: 'American Association for the Advancement of Science',
  biblio: { volume: '346', issue: '6213', firstPage: '1258096', lastPage: null },
  ids: { openalex: 'W1', doi: '10.1126/science.1258096', pmid: '25430774', pmcid: null, arxiv: null },
  url: 'https://doi.org/10.1126/science.1258096',
};

const FAMILIES = 'Ito Berg Chen Diaz Eze Fox Gil Hart Ivers Jung Kahn Lund Moss Nair Ortiz Park Quinn Ruiz Sato Tan Urban Vos Wu Xu Young'
  .split(' ');
const withAuthors = (n: number, extra: Partial<CiteRecord> = {}): CiteRecord => ({
  ...DOUDNA,
  authors: FAMILIES.slice(0, n).map((f) => `Ada Bea ${f}`),
  biblio: { volume: '12', issue: '3', firstPage: '1258', lastPage: '1265' },
  ...extra,
});

const BARE: CiteRecord = {
  id: 'pmid:1',
  title: 'Notes on an unnamed sample',
  authors: [],
  moreAuthors: false,
  year: null,
  date: null,
  type: null,
  venue: null,
  publisher: null,
  biblio: { volume: null, issue: null, firstPage: null, lastPage: null },
  ids: { openalex: null, doi: null, pmid: null, pmcid: null, arxiv: null },
  url: 'https://example.org/sample',
};

const PREPRINT: CiteRecord = {
  ...DOUDNA,
  id: 'W2',
  title: 'Attention is all you need',
  authors: ['Ashish Vaswani', 'Noam Shazeer'],
  moreAuthors: true,
  year: 2017,
  date: '2017-06-12',
  type: 'preprint',
  venue: 'arXiv',
  publisher: null,
  biblio: { volume: null, issue: null, firstPage: null, lastPage: null },
  ids: { openalex: 'W2', doi: null, pmid: null, pmcid: null, arxiv: '1706.03762' },
  url: 'https://arxiv.org/abs/1706.03762',
};

/** A thesis as OpenAlex gives one from a repository: the host institution as publisher, the repository as venue. */
const THESIS: CiteRecord = {
  ...BARE,
  id: 'W3',
  title: 'Deep learning for protein folding',
  authors: ['Ada Lovelace'],
  year: 2020,
  date: '2020-06-01',
  type: 'dissertation',
  venue: 'DSpace@MIT',
  publisher: 'Massachusetts Institute of Technology',
  ids: { ...BARE.ids, openalex: 'W3', doi: '10.1000/thesis.1' },
  url: 'https://doi.org/10.1000/thesis.1',
};

describe('splitName', () => {
  it.each([
    ['Jennifer A. Doudna', { family: 'Doudna', given: 'Jennifer A.' }],
    ['Doudna, Jennifer A.', { family: 'Doudna', given: 'Jennifer A.' }],
    ['Doudna JA', { family: 'Doudna', given: 'J. A.' }],
    ['Ludwig van Beethoven', { family: 'van Beethoven', given: 'Ludwig' }],
    ['Juan Carlos de la Cruz', { family: 'de la Cruz', given: 'Juan Carlos' }],
    ['van Gogh, Vincent', { family: 'van Gogh', given: 'Vincent' }],
    ['Al Gore', { family: 'Gore', given: 'Al' }],
    ['Martin Luther King Jr.', { family: 'King', given: 'Martin Luther', suffix: 'Jr.' }],
    ['King, Martin Luther, Jr.', { family: 'King', given: 'Martin Luther', suffix: 'Jr.' }],
    ['Martin Luther King, Jr.', { family: 'King', given: 'Martin Luther', suffix: 'Jr.' }],
    ['King ML Jr', { family: 'King', given: 'M. L.', suffix: 'Jr.' }],
    ['Henry Ford II', { family: 'Ford', given: 'Henry', suffix: 'II' }],
    ['Plato', { family: 'Plato', given: '', literal: 'Plato' }],
    ['World Health Organization', { family: 'World Health Organization', given: '', literal: 'World Health Organization' }],
    ['屠呦呦', { family: '屠呦呦', given: '', literal: '屠呦呦' }],
  ])('%s', (name, want) => {
    expect(splitName(name)).toEqual(want);
  });

  it('gives hyphenated initials for a hyphenated given name', () => {
    expect(initials('Jennifer Anne')).toBe('J. A.');
    expect(initials('Jean-Paul')).toBe('J.-P.');
    expect(initials('J.A.')).toBe('J. A.');
    expect(initials(splitName('Jean-Paul Sartre').given)).toBe('J.-P.');
  });
});

describe('the five styles', () => {
  it('lists the styles and formats in order', () => {
    expect(CITE_STYLES).toEqual(['apa', 'mla', 'chicago', 'harvard', 'vancouver']);
    expect(CITE_FORMATS).toEqual(['bibtex', 'ris', 'csl-json']);
  });

  it('formats two authors in each style', () => {
    expect(formatCitation(DOUDNA, 'apa')).toBe(
      'Doudna, J. A., & Charpentier, E. (2014). The new frontier of genome engineering with CRISPR-Cas9. Science, 346(6213), 1258096. https://doi.org/10.1126/science.1258096',
    );
    expect(formatCitation(DOUDNA, 'mla')).toBe(
      'Doudna, Jennifer A., and Emmanuelle Charpentier. “The new frontier of genome engineering with CRISPR-Cas9.” Science, vol. 346, no. 6213, 2014, p. 1258096, https://doi.org/10.1126/science.1258096.',
    );
    expect(formatCitation(DOUDNA, 'chicago')).toBe(
      'Doudna, Jennifer A., and Emmanuelle Charpentier. 2014. “The new frontier of genome engineering with CRISPR-Cas9.” Science 346 (6213): 1258096. https://doi.org/10.1126/science.1258096.',
    );
    expect(formatCitation(DOUDNA, 'harvard')).toBe(
      'Doudna, J.A. and Charpentier, E. (2014) ‘The new frontier of genome engineering with CRISPR-Cas9’, Science, 346(6213), p. 1258096. Available at: https://doi.org/10.1126/science.1258096.',
    );
    expect(formatCitation(DOUDNA, 'vancouver')).toBe(
      'Doudna JA, Charpentier E. The new frontier of genome engineering with CRISPR-Cas9. Science. 2014;346(6213):1258096. doi:10.1126/science.1258096. PMID: 25430774.',
    );
  });

  it('sets the venue in italics, and the volume too in APA', () => {
    expect(citationParts(DOUDNA, 'apa').filter((p) => p.em)).toEqual([
      { text: 'Science', em: true },
      { text: '346', em: true },
    ]);
    expect(citationParts(DOUDNA, 'mla').filter((p) => p.em)).toEqual([{ text: 'Science', em: true }]);
    expect(citationParts(DOUDNA, 'vancouver').some((p) => p.em)).toBe(false);
  });

  it('formats one author', () => {
    const one = { ...DOUDNA, authors: ['Jennifer A. Doudna'] };
    expect(formatCitation(one, 'apa')).toMatch(/^Doudna, J\. A\. \(2014\)\. The new/);
    expect(formatCitation(one, 'mla')).toMatch(/^Doudna, Jennifer A\. “The new/);
    expect(formatCitation(one, 'chicago')).toMatch(/^Doudna, Jennifer A\. 2014\. “The new/);
    expect(formatCitation(one, 'harvard')).toMatch(/^Doudna, J\.A\. \(2014\) ‘The new/);
    expect(formatCitation(one, 'vancouver')).toMatch(/^Doudna JA\. The new/);
  });

  it('formats three authors', () => {
    const three = { ...DOUDNA, authors: ['Jennifer A. Doudna', 'Emmanuelle Charpentier', 'Feng Zhang'] };
    expect(formatCitation(three, 'apa')).toMatch(/^Doudna, J\. A\., Charpentier, E\., & Zhang, F\. \(2014\)\. /);
    expect(formatCitation(three, 'mla')).toMatch(/^Doudna, Jennifer A\., et al\. “/);
    expect(formatCitation(three, 'chicago')).toMatch(
      /^Doudna, Jennifer A\., Emmanuelle Charpentier, and Feng Zhang\. 2014\. “/,
    );
    expect(formatCitation(three, 'harvard')).toMatch(/^Doudna, J\.A\., Charpentier, E\. and Zhang, F\. \(2014\) ‘/);
    expect(formatCitation(three, 'vancouver')).toMatch(/^Doudna JA, Charpentier E, Zhang F\. The new/);
  });

  it('formats eight authors', () => {
    const eight = withAuthors(8);
    expect(formatCitation(eight, 'apa')).toMatch(/^Ito, A\. B\., Berg, A\. B\., .*Gil, A\. B\., & Hart, A\. B\. \(2014\)/);
    expect(formatCitation(eight, 'mla')).toMatch(/^Ito, Ada Bea, et al\. “/);
    expect(formatCitation(eight, 'chicago')).toMatch(/^Ito, Ada Bea, Ada Bea Berg, .*Ada Bea Gil, and Ada Bea Hart\. 2014\./);
    expect(formatCitation(eight, 'harvard')).toMatch(/^Ito, A\.B\. et al\. \(2014\) ‘/);
    expect(formatCitation(eight, 'vancouver')).toMatch(/^Ito AB, Berg AB, Chen AB, Diaz AB, Eze AB, Fox AB, et al\. The new/);
    // NLM shortens the last page; the others print both in full with an en dash.
    expect(formatCitation(eight, 'vancouver')).toContain('2014;12(3):1258-65.');
    expect(formatCitation(eight, 'apa')).toContain('12(3), 1258–1265.');
    expect(formatCitation(eight, 'mla')).toContain('pp. 1258–1265,');
    expect(formatCitation(eight, 'harvard')).toContain('pp. 1258–1265.');
  });

  it('formats twenty-five authors by each style’s cut-off', () => {
    const many = withAuthors(25);
    const apa = formatCitation(many, 'apa');
    // The first nineteen, an ellipsis, then the last.
    expect(apa).toMatch(/Sato, A\. B\., \. \. \. Young, A\. B\. \(2014\)/);
    expect(apa).not.toContain('Tan,');
    expect(apa).not.toContain('&');
    expect(formatCitation(many, 'mla')).toMatch(/^Ito, Ada Bea, et al\. “/);
    const chicago = formatCitation(many, 'chicago');
    expect(chicago).toMatch(/Ada Bea Gil, et al\. 2014\./);
    expect(chicago).not.toContain('Hart');
    expect(formatCitation(many, 'harvard')).toMatch(/^Ito, A\.B\. et al\. \(2014\)/);
    expect(formatCitation(many, 'vancouver')).toMatch(/^Ito AB, Berg AB, Chen AB, Diaz AB, Eze AB, Fox AB, et al\. /);
  });

  it('says et al. when the byline was cut, where the style would list everyone', () => {
    const cut = { ...DOUDNA, moreAuthors: true };
    expect(formatCitation(cut, 'apa')).toMatch(/^Doudna, J\. A\., Charpentier, E\., et al\. \(2014\)/);
    expect(formatCitation(cut, 'mla')).toMatch(/^Doudna, Jennifer A\., et al\. “/);
    expect(formatCitation(cut, 'chicago')).toMatch(/^Doudna, Jennifer A\., Emmanuelle Charpentier, et al\. 2014\./);
    expect(formatCitation(cut, 'harvard')).toMatch(/^Doudna, J\.A\. et al\. \(2014\)/);
    expect(formatCitation(cut, 'vancouver')).toMatch(/^Doudna JA, Charpentier E, et al\. /);
  });

  it('starts with the title when there is no author, and closes up around a missing year and venue', () => {
    expect(formatCitation(BARE, 'apa')).toBe('Notes on an unnamed sample. (n.d.). https://example.org/sample');
    expect(formatCitation(BARE, 'mla')).toBe('“Notes on an unnamed sample.” https://example.org/sample.');
    expect(formatCitation(BARE, 'chicago')).toBe('“Notes on an unnamed sample.” n.d. https://example.org/sample.');
    expect(formatCitation(BARE, 'harvard')).toBe(
      '‘Notes on an unnamed sample’ (no date). Available at: https://example.org/sample.',
    );
    expect(formatCitation(BARE, 'vancouver')).toBe(
      'Notes on an unnamed sample. Available from: https://example.org/sample',
    );
  });

  it('names a preprint’s repository', () => {
    expect(formatCitation(PREPRINT, 'apa')).toBe(
      'Vaswani, A., Shazeer, N., et al. (2017). Attention is all you need [Preprint]. arXiv. https://arxiv.org/abs/1706.03762',
    );
    expect(formatCitation(PREPRINT, 'vancouver')).toBe(
      'Vaswani A, Shazeer N, et al. Attention is all you need [Preprint]. arXiv; 2017. Available from: https://arxiv.org/abs/1706.03762',
    );
    // APA sets an informally published work's title in italics, and the bracketed description in roman.
    expect(citationParts(PREPRINT, 'apa').filter((p) => p.em)).toEqual([{ text: 'Attention is all you need', em: true }]);
  });

  it('formats a dissertation in each style, with the degree label and the awarding institution', () => {
    expect(formatCitation(THESIS, 'apa')).toBe(
      'Lovelace, A. (2020). Deep learning for protein folding [Doctoral dissertation, Massachusetts Institute of Technology]. DSpace@MIT. https://doi.org/10.1000/thesis.1',
    );
    expect(formatCitation(THESIS, 'mla')).toBe(
      'Lovelace, Ada. Deep learning for protein folding. 2020. Massachusetts Institute of Technology, PhD dissertation. DSpace@MIT, https://doi.org/10.1000/thesis.1.',
    );
    expect(formatCitation(THESIS, 'chicago')).toBe(
      'Lovelace, Ada. 2020. “Deep learning for protein folding.” PhD diss., Massachusetts Institute of Technology. https://doi.org/10.1000/thesis.1.',
    );
    expect(formatCitation(THESIS, 'harvard')).toBe(
      'Lovelace, A. (2020) Deep learning for protein folding. PhD thesis. Massachusetts Institute of Technology. Available at: https://doi.org/10.1000/thesis.1.',
    );
    expect(formatCitation(THESIS, 'vancouver')).toBe(
      'Lovelace A. Deep learning for protein folding [dissertation]. Massachusetts Institute of Technology; 2020. doi:10.1000/thesis.1.',
    );
    const em = (style: (typeof CITE_STYLES)[number]) => citationParts(THESIS, style).filter((p) => p.em).map((p) => p.text);
    expect(em('apa')).toEqual(['Deep learning for protein folding']);
    expect(em('mla')).toEqual(['Deep learning for protein folding', 'DSpace@MIT']);
    expect(em('chicago')).toEqual([]);
    expect(em('harvard')).toEqual(['Deep learning for protein folding']);
    // With only a venue, the venue is the institution and no archive is named.
    const school = { ...THESIS, venue: 'Massachusetts Institute of Technology', publisher: null };
    expect(formatCitation(school, 'apa')).toBe(
      'Lovelace, A. (2020). Deep learning for protein folding [Doctoral dissertation, Massachusetts Institute of Technology]. https://doi.org/10.1000/thesis.1',
    );
    expect(formatCitation(school, 'mla')).toBe(
      'Lovelace, Ada. Deep learning for protein folding. 2020. Massachusetts Institute of Technology, PhD dissertation. https://doi.org/10.1000/thesis.1.',
    );
    expect(toBibtex([THESIS])).toContain('school = {Massachusetts Institute of Technology}');
  });

  it('never prints an empty slot', () => {
    const records = [
      DOUDNA,
      BARE,
      PREPRINT,
      THESIS,
      { ...THESIS, title: 'Why?', venue: null, publisher: null, year: null, ids: BARE.ids, url: null },
      { ...THESIS, authors: [] },
      withAuthors(1),
      withAuthors(25),
      { ...BARE, title: 'Why?', year: 2001 },
    ];
    for (const rec of records) {
      for (const style of CITE_STYLES) {
        const text = formatCitation(rec, style);
        expect(text, `${style} ${rec.id}`).not.toMatch(/undefined|null|\.\.|\?\.|  |,\s*,|,\.|\(\)|^\s|\s$/);
      }
    }
  });
});

describe('BibTeX', () => {
  it('writes an article with a Scholar-style key', () => {
    expect(toBibtex([DOUDNA])).toBe(
      [
        '@article{doudna2014new,',
        '  author = {Doudna, Jennifer A. and Charpentier, Emmanuelle},',
        '  title = {{The new frontier of genome engineering with CRISPR-Cas9}},',
        '  journal = {Science},',
        '  year = {2014},',
        '  volume = {346},',
        '  number = {6213},',
        '  pages = {1258096},',
        '  doi = {10.1126/science.1258096},',
        '  note = {PMID: 25430774}',
        '}',
        '',
      ].join('\n'),
    );
  });

  it('escapes the LaTeX specials and dedupes keys in a batch', () => {
    const odd = { ...DOUDNA, title: 'The 50% & $5 a_b {c} #1 ^ ~ \\ test', authors: ['José Núñez', 'World Health Organization'] };
    const bib = toBibtex([DOUDNA, DOUDNA, DOUDNA, odd]);
    expect(bib).toContain(
      'title = {{The 50\\% \\& \\$5 a\\_b \\{c\\} \\#1 \\textasciicircum{} \\textasciitilde{} \\textbackslash{} test}}',
    );
    expect(bib).toContain('author = {Núñez, José and {World Health Organization}}');
    expect([...bib.matchAll(/^@\w+\{([^,]+),/gm)].map((m) => m[1])).toEqual([
      'doudna2014new',
      'doudna2014newa',
      'doudna2014newb',
      'nunez201450',
    ]);
    expect(bib).toMatch(/\}\n\n@article/);
    expect(bib.endsWith('}\n')).toBe(true);
    expect(bib.endsWith('\n\n')).toBe(false);
  });

  it('writes a preprint as @misc with its arXiv eprint, and a cut byline as and others', () => {
    const bib = toBibtex([PREPRINT]);
    expect(bib).toMatch(/^@misc\{vaswani2017attention,/);
    expect(bib).toContain('author = {Vaswani, Ashish and Shazeer, Noam and others}');
    expect(bib).toContain('eprint = {1706.03762}');
    expect(bib).toContain('archivePrefix = {arXiv}');
    expect(bib).toContain('url = {https://arxiv.org/abs/1706.03762}');
  });

  it('maps the work types to entry types', () => {
    const type = (t: string | null, venue: string | null = 'Venue') =>
      /^@(\w+)/.exec(toBibtex([{ ...DOUDNA, type: t, venue }]))?.[1];
    expect(type('letter')).toBe('article');
    expect(type('book')).toBe('book');
    expect(type('book-chapter')).toBe('incollection');
    expect(type('proceedings-article')).toBe('inproceedings');
    expect(type('dissertation')).toBe('phdthesis');
    expect(type('dataset')).toBe('misc');
    expect(toBibtex([{ ...DOUDNA, type: 'book-chapter' }])).toContain('booktitle = {Science}');
    expect(toBibtex([{ ...DOUDNA, type: 'book-chapter', biblio: { ...DOUDNA.biblio, lastPage: '1258099' } }])).toContain(
      'pages = {1258096--1258099}',
    );
  });
});

describe('PubMed publication types', () => {
  it('reads a PubMed record as a journal article whatever type ESummary lists first', () => {
    expect(pubmedType(['Case Reports', 'Journal Article'])).toBe('journal article');
    expect(
      pubmedType(['Clinical Trial, Phase III', 'Comparative Study', 'Journal Article', 'Randomized Controlled Trial']),
    ).toBe('journal article');
    expect(pubmedType(['Journal Article', 'Preprint'])).toBe('preprint');
    expect(pubmedType(['Comment', 'Letter'])).toBe('comment');
    expect(pubmedType([])).toBeNull();
    expect(pubmedType(undefined)).toBeNull();

    const pubmed = (pubtype: string[]): CiteRecord => ({ ...DOUDNA, type: pubmedType(pubtype) });
    const caseReport = pubmed(['Case Reports', 'Journal Article']);
    expect(toBibtex([caseReport])).toMatch(/^@article\{/);
    expect(toRis([caseReport])).toMatch(/^TY {2}- JOUR\r\n/);
    expect(JSON.parse(toCslJson([caseReport]))[0].type).toBe('article-journal');
    expect(JSON.parse(toCslJson([pubmed(['Journal Article', 'Preprint'])]))[0].type).toBe('article');
  });

  it('reads an unlisted type with a venue as a journal article, as records saved before the fix carry them', () => {
    const kind = (type: string, venue: string | null = 'The Lancet') =>
      JSON.parse(toCslJson([{ ...DOUDNA, type, venue }]))[0].type;
    expect(kind('meta-analysis')).toBe('article-journal');
    expect(kind('case reports')).toBe('article-journal');
    expect(kind('meta-analysis', null)).toBe('document');
    // A type known not to be a paper stays generic even with a venue.
    expect(kind('dataset', 'Zenodo')).toBe('document');
  });
});

describe('RIS', () => {
  it('writes CRLF lines and closes every record', () => {
    const ris = toRis([DOUDNA, PREPRINT, BARE]);
    expect(ris).not.toMatch(/[^\r]\n/);
    const lines = ris.split('\r\n');
    expect(lines[0]).toBe('TY  - JOUR');
    expect(lines.filter((l) => l.startsWith('TY  - '))).toEqual(['TY  - JOUR', 'TY  - UNPB', 'TY  - GEN']);
    expect(lines.filter((l) => l === 'ER  - ')).toHaveLength(3);
    for (const line of lines) if (line) expect(line).toMatch(/^[A-Z][A-Z0-9]  - /);
    const first = lines.slice(0, lines.indexOf('ER  - ') + 1);
    expect(first).toEqual([
      'TY  - JOUR',
      'AU  - Doudna, Jennifer A.',
      'AU  - Charpentier, Emmanuelle',
      'TI  - The new frontier of genome engineering with CRISPR-Cas9',
      'T2  - Science',
      'PY  - 2014',
      'DA  - 2014/11/28',
      'VL  - 346',
      'IS  - 6213',
      'SP  - 1258096',
      'PB  - American Association for the Advancement of Science',
      'DO  - 10.1126/science.1258096',
      'UR  - https://doi.org/10.1126/science.1258096',
      'AN  - 25430774',
      'ID  - W1',
      'ER  - ',
    ]);
  });
});

describe('CSL-JSON', () => {
  it('round-trips through JSON.parse with date-parts', () => {
    const items = JSON.parse(toCslJson([DOUDNA, { ...BARE, year: 1999 }, PREPRINT, withAuthors(1, { authors: ['WHO Working Group'] })]));
    expect(items).toHaveLength(4);
    expect(items[0]).toEqual({
      id: 'W1',
      type: 'article-journal',
      title: 'The new frontier of genome engineering with CRISPR-Cas9',
      author: [
        { family: 'Doudna', given: 'Jennifer A.' },
        { family: 'Charpentier', given: 'Emmanuelle' },
      ],
      issued: { 'date-parts': [[2014, 11, 28]] },
      'container-title': 'Science',
      volume: '346',
      issue: '6213',
      page: '1258096',
      publisher: 'American Association for the Advancement of Science',
      DOI: '10.1126/science.1258096',
      URL: 'https://doi.org/10.1126/science.1258096',
      PMID: '25430774',
    });
    expect(items[1].issued).toEqual({ 'date-parts': [[1999]] });
    expect(items[1].type).toBe('document');
    expect(items[1].author).toBeUndefined();
    expect(items[2].type).toBe('article');
    expect(items[3].author).toEqual([{ literal: 'WHO Working Group' }]);
    expect(items[3].page).toBe('1258-1265');
  });

  it('files a thesis under its institution and the repository that holds it', () => {
    const [item] = JSON.parse(toCslJson([THESIS]));
    expect(item).toMatchObject({ type: 'thesis', publisher: 'Massachusetts Institute of Technology', archive: 'DSpace@MIT' });
    expect(item['container-title']).toBeUndefined();
    const [bare] = JSON.parse(toCslJson([{ ...THESIS, publisher: null }]));
    expect(bare).toMatchObject({ publisher: 'DSpace@MIT' });
    expect(bare.archive).toBeUndefined();
  });
});

describe('exportCitations', () => {
  it('names the media type and extension of each format', () => {
    expect(exportCitations([DOUDNA], 'bibtex')).toMatchObject({ mime: 'application/x-bibtex', ext: 'bib' });
    expect(exportCitations([DOUDNA], 'ris')).toMatchObject({ mime: 'application/x-research-info-systems', ext: 'ris' });
    const csl = exportCitations([DOUDNA], 'csl-json');
    expect(csl).toMatchObject({ mime: 'application/vnd.citationstyles.csl+json', ext: 'json' });
    expect(csl.text).toBe(toCslJson([DOUDNA]));
  });
});

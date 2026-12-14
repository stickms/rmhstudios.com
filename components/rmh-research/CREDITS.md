# RMH Research credits

| Asset | Source | Licence | Where |
| ----- | ------ | ------- | ----- |
| Fraunces (variable, opsz and wght, upright and italic) | Fontsource `@fontsource-variable/fraunces`, by Undercase Type | OFL-1.1 | `app/fonts/vendor/@fontsource-variable/fraunces/`; display type for the bench (2026-12 redesign) |
| Public Sans (variable wght, upright and italic) | Fontsource `@fontsource-variable/public-sans`, by the USWDS team | OFL-1.1 | `app/fonts/vendor/@fontsource-variable/public-sans/`; text and controls |
| JetBrains Mono (variable wght, Latin) | Fontsource `@fontsource-variable/jetbrains-mono`, by JetBrains | OFL-1.1 | `app/fonts/vendor/@fontsource-variable/jetbrains-mono/`; identifiers, counts, labels |
| Bench icons (search, arrows, lock, PDF, quote, bookmark, zoom, contents, dim, sheet, upload, trash, tag and the rest) | Drawn in SVG by us on a 24px grid, 1.6px strokes; no external source | ours | `components/rmh-research/icons.tsx` |
| Domain folders, year ruler, r-index sieve bars, reach meters, the `--rr-*` palette | Drawn in CSS from live OpenAlex counts by us (2026-12 redesign); ideas and measurements from the sites in REFERENCES.md, no code or assets | ours | `components/rmh-research/rmh-research.css`, `pages/*.css`, `Folders.tsx`, `rows.tsx`, `RIndexPanel.tsx` |
| Dark walnut texture (`wood-dark.webp`, resized and recompressed) | Poly Haven "Dark Wood" (`dark_wood_diff_1k`) | CC0-1.0 | `public/rmh-research/wood-dark.webp`; unused since the 2026-12 bench redesign retired the cabinet |
| Bone paper texture (`paper-bone.webp`, resized and recompressed) | ambientCG "Paper006" (1K colour) | CC0-1.0 | `public/rmh-research/paper-bone.webp`; unused since the 2026-12 bench redesign retired the plates |
| r-index fern (`rindex-fern.webp`), academy rings, psychology blots (`blots/*.webp`), methods wax seal | Anna Atkins cyanotype (Cleveland Museum of Art, CC0); Hermann Rorschach, Inkblots 1-10 (Wikimedia Commons, public domain); a seal on a charter (Wikimedia Commons, public domain) | CC0 / public domain | `public/images/rmh-research/`, rows and recipes in its CREDITS.md |
| Psychology portraits | Wikimedia Commons, each author and licence listed on the page and in `lib/psychology/people.ts` | per item | `public/images/psychology/` |
| Folio print recipe (ink #1d1712 to vellum #f3ebdb, 1px ink frame and an 8px vellum mat, Spectral italic caption, Courier source line); the feature-leak map plate, the nine-frame contact strip and the optimization chronograph | Drawn in CSS and SVG by us (2026-12-07, chunk 2); the pictures it frames are credited in `public/images/rmh-research/CREDITS.md` | ours | `rmh-research.css` (`.folio-print`), `components/covid/CovidPage.tsx`, `components/optimization/Chronograph.tsx`, `scripts/gen-rmh-research-folio-print.mjs` |
| The reader's text-layer rules (`.textLayer` in `pages/reader.css`) | Ported from pdf.js's `pdf_viewer.css` (`pdfjs-dist` 6.5.438, `web/pdf_viewer.css`), by Mozilla: the positioning that lays the selectable words over each page | Apache-2.0 | `components/rmh-research/pages/reader.css` |
| pdf.js data files (character maps, standard fonts, image decoders, the CMYK profile) | `pdfjs-dist`, copied unchanged | per file, in `public/vendor/pdfjs/README.md` | `public/vendor/pdfjs/` |
| Reader desk, sheets, progress line, library status marks (ring, half, disc) | Drawn in CSS by us (2026-12, second chunk); ideas and measurements from the reader sites in REFERENCES.md, no code or assets | ours | `pages/reader.css`, `pages/library.css`, `rmh-research.css` (cite and save) |

## Data sources

Every source is keyless and free. No source needs an account, and none is paid. The terms each one sets are on the
`/rmh-research/sources` page, which reads from `lib/rmh-research/scholar/sources.ts`.

| Source | What the site takes | Licence or terms | Where shown |
| ------ | ------------------- | ---------------- | ----------- |
| OpenAlex | Papers, researchers, fields, citation counts, open-copy links | CC0; [pricing and access](https://help.openalex.org/access/pricing) (the free daily allowance, no key) | Search, paper, researcher, field, r-index and home pages; named in the footer and the paper's sources panel |
| Crossref | DOI records for papers, books and datasets | Facts, no licence asserted; [metadata licence information](https://www.crossref.org/documentation/retrieve-metadata/rest-api/rest-api-metadata-license-information/) | Search (all indexes, or Crossref alone) and DOI paper pages; named beside the record |
| PubMed (NCBI E-utilities) | Biomedical records and abstracts | [NLM policies](https://www.ncbi.nlm.nih.gov/home/about/policies/); the NCBI line with its disclaimer and copyright links is required | Search and PubMed paper pages; the NCBI line in the footer, under results that asked PubMed and on PubMed-sourced papers |
| Europe PMC | Life-science papers and preprints | [EMBL-EBI terms of use](https://www.ebi.ac.uk/about/terms-of-use/); named where its data shows | Search and paper pages; named beside the record |
| arXiv | Preprint metadata only, never the papers themselves | CC0 metadata; [API terms of use](https://info.arxiv.org/help/api/tou.html), whose acknowledgement sentence is carried verbatim | Search and arXiv paper pages; the sentence in the footer, under results that asked arXiv and on papers with an arXiv id |
| DataCite | Datasets and software | CC0; [data file use policy](https://support.datacite.org/docs/datacite-data-file-use-policy) | Search (all indexes, or DataCite alone) and DOI paper pages |
| OpenCitations | Citation counts for papers OpenAlex lacks | CC0; [about](https://opencitations.net/about) | Paper pages, in the citation line |
| ROR | Institution records | CC0; [ror.org](https://ror.org/) | The researcher page's facts panel |
| Wikidata | Facts about researchers (fields of work, employers, awards, education) | CC0; [licensing](https://www.wikidata.org/wiki/Wikidata:Licensing) | The researcher page's facts panel |

The site does not use Unpaywall (its API asks for an email address with each call), Semantic Scholar (non-commercial
licence), the ORCID API (its terms bar revenue use), CORE or NASA ADS, and it never scrapes Google Scholar. The PR2
licence rule still holds: the reader fetches, keeps and serves a copy only under CC BY, CC BY-SA, CC BY-ND, CC0 or
public domain.

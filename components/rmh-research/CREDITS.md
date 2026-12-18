# RMH Research credits

| Asset | Source | Licence | Where |
| ----- | ------ | ------- | ----- |
| Literata (variable, wght 200-900, optical size, upright and italic) | Fontsource `@fontsource-variable/literata` 5.3.0, by The Literata Project Authors | OFL-1.1 | `app/fonts/vendor/@fontsource-variable/literata/`; every word, figure and identifier of Concept-script (2026-12-13), `swap` behind 'Literata Fallback'. Row in `app/fonts/CREDITS.md` |
| Noto Naskh Arabic (variable wght 400-700, the Arabic subset) | Fontsource `@fontsource-variable/noto-naskh-arabic` 5.3.1, by the Noto Project Authors; taken 2026-12-13 | OFL-1.1 | `app/fonts/vendor/@fontsource-variable/noto-naskh-arabic/`; Arabic, second in the stack after Literata |
| Psychology inkblots (`blots/plate-1.webp` to `plate-10.webp`) | Hermann Rorschach, Inkblots 1-10 (Wikimedia Commons, public domain), treated by `scripts/gen-rmh-research-folio-print.mjs blots` | Public domain | `public/images/rmh-research/`, rows and recipe in its CREDITS.md |
| Psychology portraits | Wikimedia Commons, each author and licence listed on the page and in `lib/psychology/people.ts` | per item | `public/images/psychology/` |
| The reader's text-layer rules (`.textLayer` in `pages/reader.css`) | Ported from pdf.js's `pdf_viewer.css` (`pdfjs-dist` 6.5.438, `web/pdf_viewer.css`), by Mozilla: the positioning that lays the selectable words over each page | Apache-2.0 | `components/rmh-research/pages/reader.css` |
| pdf.js data files (character maps, standard fonts, image decoders, the CMYK profile) | `pdfjs-dist`, copied unchanged | per file, in `public/vendor/pdfjs/README.md` | `public/vendor/pdfjs/` |
| The silo (2026-12-17): the concrete wall and its normal map (lift lines, panel joints, tie holes, water runs), the steel hoops, the opening and its glow, the light shaft and dust, the paper sheets and everything set on them, and the site's name painted on the wall in Literata (worn by the concrete's own tone under it) | Drawn at run time by our own code on 2D canvases and in three.js; no picture, model, texture or shader file is loaded. Ideas and measurements from the three sites under "The silo" in REFERENCES.md, no code or assets | ours | `components/rmh-research/silo/` |
| IBM Plex Mono (400, 600; Latin, Latin Extended, Cyrillic) | Fontsource `@fontsource/ibm-plex-mono`, by IBM | OFL-1.1 | `app/fonts/vendor/@fontsource/ibm-plex-mono/`; the typed hand of every sheet (identifiers, counts, dates, labels, the running head), `swap` behind a metric-matched fallback. Row in `app/fonts/CREDITS.md` |
| The paper (2026-12-18): the sheet's proportions, margins and margin column, the placard, the running head and foot, the folded corner, the action line, the check box, the ruled field, the stamp, the bar figure and its hatching, the `--pp-*` palette (Day and Night paper) and type scale | Drawn in CSS by us; ideas from the sites under "The paper" in REFERENCES.md, no code or assets | ours | `components/rmh-research/paper/`, `room.css` |
| The page sheets (`pages/*.css`, 2026-12-18): each page's own small rules on the paper's tokens (the rows of fields, the r-index bars, the reader's strip and rails, the library map's arcs and dots, the leak page's map, the optimization figures) | Drawn in CSS and SVG by us; ideas from the sites under "The paper" in REFERENCES.md, no code or assets | ours | `components/rmh-research/pages/` |
| The painted words beside the name (Light, Motion, Sign in or Account, RMH Studios) and the guest sheet a page gets for its trip | Drawn at run time by our own code on 2D canvases, in Literata and IBM Plex Mono | ours | `components/rmh-research/silo/silo-draw.ts`, `silo-scene.ts` |
| The held page's sheet in the scene: its two faces, its added length, its contact shadow and the veil | Drawn by our own code in three.js and CSS; no texture or model file | ours | `silo-scene.ts`, `room.css` |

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

## Retired

| Asset | Source | Licence | Where now |
| ----- | ------ | ------- | --------- |
| Fraunces (variable, opsz and wght, upright and italic) | Fontsource `@fontsource-variable/fraunces`, by Undercase Type | OFL-1.1 | The bench's display face until 2026-12-13, then the folio sheet's until 2026-12-18. No longer loaded by RMH Research; the vendored files serve the wash apps (`app/fonts/app-wash.css`) |
| Public Sans (variable wght, upright and italic) | Fontsource `@fontsource-variable/public-sans`, by the USWDS team | OFL-1.1 | The bench's text face until 2026-12-13. No longer loaded here; stays vendored for the reader's font catalogue |
| JetBrains Mono (variable wght, Latin) | Fontsource `@fontsource-variable/jetbrains-mono`, by JetBrains | OFL-1.1 | The bench's identifier face until 2026-12-13, then the folio sheet's data face until 2026-12-18. No longer loaded by RMH Research |
| Formula: KaTeX_Math-Italic and KaTeX_Main-Regular, unmodified | `katex@0.18.10` `dist/fonts`, by Design Science and Khan Academy; OFL-1.1, Reserved Font Names KaTeX_Main and KaTeX_Math | OFL-1.1 | The notation's kind marks and signs until 2026-12-18. No longer loaded by RMH Research; the vendored files stay because the Open Graph cards read them |
| The Concept-script tokens, the bench icons, the notation, the domain folders and year ruler, the folio print recipe, the reader desk signs, the plates and their wall textures (`wood-dark.webp`, `paper-bone.webp`), the r-index fern, the academy rings, the methods seal, the credits page | Drawn by us (2026-12-07 to 2026-12-14), the textures from Poly Haven and ambientCG (CC0) and the plates from Wikimedia Commons, the Library of Congress and the Cleveland Museum of Art; the paper replaced them | ours or CC0 or public domain | Deleted from the tree on 2026-12-18 (`components/rmh-research/__tests__/no-traces.test.ts` keeps them out) |

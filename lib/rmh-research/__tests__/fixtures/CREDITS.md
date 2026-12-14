# Research fixtures

Test fixtures for `lib/rmh-research/` beside this file. The passages engine's fixtures have their own record in
`passages/CREDITS.md`.

| File | What it is | Source | Licence | Taken from | What was cut or changed |
| --- | --- | --- | --- | --- | --- |
| `oa-author-greif.json` | The OpenAlex author record of Avner Greif (A5006515995) | [OpenAlex](https://openalex.org) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | `api.openalex.org/authors/…`, read 13 Dec 2026 | Only the fields the site's author mapping reads were kept; each topic keeps its id, name, count, subfield, field and domain. |
| `cosci/oa-work-taheri.json` | The OpenAlex work record of Taheri et al. 2004, PLoS Medicine (W2130357926) | [OpenAlex](https://openalex.org) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | `api.openalex.org/works/pmid:15602591`, read 13 Dec 2026 | Only the id, DOI, title, year, citation count, related and referenced works, primary topic and retraction flag were kept. |
| `cosci/oa-related-rows.json` | The ten works OpenAlex lists as related to W2130357926, as one list call returned them (nine; W6902518206 did not resolve) | [OpenAlex](https://openalex.org) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | `api.openalex.org/works?filter=openalex_id:…`, read 13 Dec 2026 | The response's `meta` was cut to its count. |
| `cosci/oa-citers-taheri-stems.json` | The 100 most cited articles from 2008 on that cite W2130357926, reduced to id, title, year, citation count and word stems | [OpenAlex](https://openalex.org) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | `api.openalex.org/works?filter=cites:W2130357926,from_publication_date:2008-01-01,type:article&sort=cited_by_count:desc&per-page=100`, read 13 Dec 2026 | No abstract text is kept: titles, keywords and abstracts were reduced to the stems `lib/rmh-research/cosci/followup.ts` compares. |
| `cosci/oa-citers-taheri-rows.json` | The 20 most cited of those citing articles, as the list call returns them (19 from the top, plus W2118088202) | [OpenAlex](https://openalex.org) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | the same call, read 13 Dec 2026 | Each record keeps its id, title, year, citation count and keyword names; the abstract index was set to null and the response's `meta` cut to its count. |

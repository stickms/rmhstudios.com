# Research fixtures

Test fixtures for `lib/rmh-research/` beside this file. The passages engine's fixtures have their own record in
`passages/CREDITS.md`.

| File | What it is | Source | Licence | Taken from | What was cut or changed |
| --- | --- | --- | --- | --- | --- |
| `oa-author-greif.json` | The OpenAlex author record of Avner Greif (A5006515995) | [OpenAlex](https://openalex.org) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | `api.openalex.org/authors/…`, read 13 Dec 2026 | Only the fields the site's author mapping reads were kept; each topic keeps its id, name, count, subfield, field and domain. |
| `cosci/oa-work-taheri.json` | The OpenAlex work record of Taheri et al. 2004, PLoS Medicine (W2130357926) | [OpenAlex](https://openalex.org) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | `api.openalex.org/works/pmid:15602591`, read 13 Dec 2026 | Only the id, DOI, title, year, citation count, related and referenced works, primary topic and retraction flag were kept. |
| `cosci/oa-related-rows.json` | The ten works OpenAlex lists as related to W2130357926, as one list call returned them (nine; W6902518206 did not resolve) | [OpenAlex](https://openalex.org) | [CC0](https://creativecommons.org/publicdomain/zero/1.0/) | `api.openalex.org/works?filter=openalex_id:…`, read 13 Dec 2026 | The response's `meta` was cut to its count. |

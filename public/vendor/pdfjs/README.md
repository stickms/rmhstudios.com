# PDF.js data files

`cmaps/` (character maps for CJK and other PDFs that do not embed them) and `standard_fonts/` (the 14 standard PDF
fonts, for PDFs that name one without embedding it) are copied from the `pdfjs-dist` package, at the version in
`VERSION`. `components/library/BookReader.tsx` points PDF.js here instead of at cdn.jsdelivr.net, which the site's
CSP does not allow. `lib/__tests__/pdfjs-data-version.test.ts` fails when `pdfjs-dist` moves without a refresh:

    cp -r node_modules/pdfjs-dist/{cmaps,standard_fonts} public/vendor/pdfjs/ && echo <version> > public/vendor/pdfjs/VERSION

Licences: `standard_fonts/LICENSE_FOXIT` and `LICENSE_LIBERATION`; the cmaps are Adobe's, BSD-licensed.

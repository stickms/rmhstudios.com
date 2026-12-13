# PDF.js data files

Everything here is copied unchanged from the `pdfjs-dist` package, at the version in `VERSION`, so PDF.js loads it from
the site instead of from cdn.jsdelivr.net, which the site's CSP does not allow. `components/library/BookReader.tsx` and
the RMH Research reader point PDF.js here. `lib/__tests__/pdfjs-data-version.test.ts` fails when `pdfjs-dist` moves
without a refresh:

    cp -r node_modules/pdfjs-dist/{cmaps,standard_fonts,wasm,iccs} public/vendor/pdfjs/ && echo <version> > public/vendor/pdfjs/VERSION

| Folder            | What it is                                                                                     | Licence                                                                |
| ----------------- | ---------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| `cmaps/`          | Character maps for CJK and other PDFs that do not embed them (`cMapUrl`)                       | Adobe's, BSD (`cmaps/LICENSE`)                                         |
| `standard_fonts/` | The 14 standard PDF fonts, for PDFs that name one without embedding it (`standardFontDataUrl`) | `standard_fonts/LICENSE_FOXIT` and `standard_fonts/LICENSE_LIBERATION` |
| `wasm/`           | Image decoders, colour management and the form-script sandbox (`wasmUrl`)                      | per file, below                                                        |
| `iccs/`           | `CGATS001Compat-v2-micro.icc`, the CMYK profile PDF.js converts CMYK images with (`iccUrl`)    | CC0 1.0 (`iccs/LICENSE`)                                               |

`wasm/`, file by file. Each licence file sits beside the files it covers.

| Files                                          | Purpose                                                                                                          | Licence                                                                                               |
| ---------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| `openjpeg.wasm`, `openjpeg_nowasm_fallback.js` | JPEG 2000 (JPX) images, common in scanned papers; the `.js` file is the decoder for browsers without WebAssembly | OpenJPEG, BSD-2-Clause (`LICENSE_OPENJPEG`); Mozilla's build, BSD-2-Clause (`LICENSE_PDFJS_OPENJPEG`) |
| `jbig2.wasm`, `jbig2_nowasm_fallback.js`       | JBIG2 black-and-white images, common in scanned papers; the same fallback arrangement                            | PDFium's decoder, BSD-3-Clause (`LICENSE_JBIG2`); Mozilla's build, Apache-2.0 (`LICENSE_PDFJS_JBIG2`) |
| `qcms_bg.wasm`                                 | ICC colour conversion                                                                                            | qcms, MIT (`LICENSE_QCMS`); Mozilla's build, MIT (`LICENSE_PDFJS_QCMS`)                               |
| `quickjs-eval.wasm`, `quickjs-eval.js`         | The sandbox for JavaScript inside PDF forms, loaded only when a viewer turns scripting on (neither reader does)  | QuickJS, MIT (`LICENSE_QUICKJS`); Mozilla's build, MIT (`LICENSE_PDFJS_QUICKJS`)                      |

`wasm/` and `iccs/` together are 1.4 MB (1,403,504 bytes at 6.5.438). PDF.js fetches a file only when a PDF needs it.

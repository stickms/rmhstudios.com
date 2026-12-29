# PDF editor: credits

What the PDF editor (`/tools/pdf`) runs on, with its licence (docs/design-sources.md, SR4). One row per source. Each is
downloaded when a file is first opened, and a typeface when a page first needs it.

| What | Source | Author | Licence | Taken | Changes |
| ---- | ------ | ------ | ------- | ----- | ------- |
| Writing the changed file (`@cantoo/pdf-lib` 2.11.1) | [pdf-lib](https://github.com/cantoo-scribe/pdf-lib), continued from [Hopding/pdf-lib](https://github.com/Hopding/pdf-lib) | Andrew Dillon; the continuation by Cantoo Scribe | MIT | 2026-12-28 | None |
| Letters a file's own fonts lack: Arimo, Tinos and Cousine in four styles each (`@expo-google-fonts/arimo` 0.4.3, `tinos` 0.4.2, `cousine` 0.4.3), 0.3 to 0.6 MB a style | [Google Fonts](https://fonts.google.com/?query=Steve+Matteson) | Steve Matteson; the packages by Expo | OFL-1.1 (the typefaces), MIT (the packages) | 2026-12-28 | None in the repository. A saved PDF holds only the letters it uses |
| A typed signature: Pinyon Script, already in `app/fonts/vendor/` | [Google Fonts](https://fonts.google.com/specimen/Pinyon+Script) | Nicole Fally | OFL-1.1 | 2026-12-28 | None. A signature is saved as a picture |

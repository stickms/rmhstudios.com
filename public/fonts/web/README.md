# Self-hosted webfonts for static pages

`fonts.css` and `files/` serve the standalone HTML pages that sit outside the app bundle
(`lib/deeplink/*.html`, `public/rmh-capital-board-book.html`, `public/rmh-designs/index.html`). Those pages
used to call fonts.googleapis.com; the site's CSP no longer allows it.

The files are the Latin and Latin Extended woff2 subsets from Fontsource 5.3.0 (the exact packages are in the
header of `fonts.css`). Every family is licensed under the SIL Open Font License 1.1; the licence texts ship with
each Fontsource package.

To add a family or change a weight, copy its woff2 file into `files/` and add an `@font-face` rule that keeps the
`unicode-range` Fontsource gives it. App routes do not use this folder: they import `@fontsource` packages through
`app/fonts/` so Vite fingerprints them.

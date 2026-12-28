# The check-in pad's numerals

The ten numerals on the check-in pad and the day counts on `/progress`, drawn as SVG paths by
`scripts/outline-numerals.py` into `numerals.gen.ts`. No font file is shipped: the outlines are artwork made from an
OFL-1.1 font, whose licence text is in `OFL.txt` beside this file. The source file is the copy vendored under
`app/fonts/vendor/`. Everything else on the two tabs (the sheets, the piles, the wheel, the puzzle marks) is drawn in
code by the project.

| Numerals | Source face | Package | Author (as in the font) | Licence | Changes |
| -------- | ----------- | ------- | ----------------------- | ------- | ------- |
| `numerals.gen.ts` (0 to 9) | Besley 800 | `@fontsource-variable/besley` (Fontsource, from Google Fonts) | The Besley Project Authors (Owen Earl, indestructible type*) | OFL-1.1 | Static instance with fontTools, ten glyph outlines drawn as SVG paths, scaled to 1000 units |

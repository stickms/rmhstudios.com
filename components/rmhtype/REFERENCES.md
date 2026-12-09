# RMH Type references

The proof scheme (a type proof inked by the typist: Martian Mono at three widths, warm paper or warm black, one magenta
signal, the inking letter, the caret that glides and the passage that splits into the result) is recorded in
`docs/superpowers/specs/2026-12-09-rmhtype-redesign.md`. These are the references it was measured against. Ideas and
measurements only (SR2): no markup, styles, script, pictures, fonts or copy came from any of them. Measured on
2026-12-09 with a computed-style census of each public home page in Chromium at 1280 by 800, with no clicks, typing or
forms.

- [PP Neue Montreal](https://neuemontreal.com/): took the letter as the unit that moves (a 30 ms step per letter on a
  400 ms `cubic-bezier(0.76, 0, 0.24, 1)` curve) and a font's weight axis used as a state. Those became the passage
  arriving word by word and the weight step that inks each typed letter. Also took its two-beat arrival (structure at
  400 ms, then content over 750 ms on `(0.65, 0, 0.15, 1)`) and the specimen line set between hairline rules. Left its
  smooth-scroll runtime (207 frame callbacks a second at rest), its idle wave loops, its red field and its face.
- [Soo](https://soofonts.com): took the hidden input that drives rendered letters, the placed letter (900 ms on
  `(0.3, 0.7, 0.2, 1)` from 1.6 scale with a small tilt, 90 ms apart) for the result figures and lesson stars, the 200
  ms overshooting hop `(0.3, 1.6, 0.5, 1)` for the committed letter, and the glyph as a fill over a line, so an error is
  a shape (a wavy underline) as well as a colour. Its needle pulse, slowed to a quarter tempo, became the idle caret.
  Left its craft theme, its faces, its colour loops and the drop-shadow filters inside its animation.
- [M-MODE](https://m-mode.cam): took the instrument grammar (small numbered keys over large values, a hairline frame,
  a readout band across it), labels typed in once, the 700 ms expo-out panels, and one view splitting into the next,
  which became the end of a run. Left its proportions: its four-column grid with 5.6% outer margins became a frame of
  three tracks counted in the passage's own character cell and line (a key track, the 44-character measure and a margin
  track), and its band is one passage line tall. Left its 0.55 em block caret (labels are typed behind the passage's
  own 2 px caret) and its smooth rule draws at 520, 700 and 900 ms (rules here advance one character cell a step, so a
  rule's length sets its duration). Also left its film grain and canvases (75 frame callbacks a second at rest), its
  all-caps running text, its face and its orange.
- [FieldRank](https://www.fieldrank.run): took the standings row (52 px pitch, 40 px head, tabular figures, a 28 px
  initials chip, movement as an arrow plus a figure) and mono column heads over names in the reader's face, for the
  landing board, the daily board and race results, and its row hover of 150 ms on `(0.4, 0, 0.2, 1)`. Left its layout
  and its hover-only motion.

Not from a reference: the landing's line that can be typed in place, and the result as a proofreader's proof, with
each error marked in the line and its correction written in the margin beside it.

Runners-up, not used: ARS Type (a 6 s stepped counter loop and 8 frame callbacks a second at rest) and Setform (60 frame
callbacks a second from eight canvases).

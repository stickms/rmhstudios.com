# References: how a book looks (/library/$slug)

The Appearance panel of the book reader: page colours, the text's face, size and spacing, and what surrounds the book.
Ideas and measurements only (SR2): no palette, markup, wording or picture left any of these. The colours are our own.
The Awwwards MCP has no reading app in its index (searched 2026-12-27), so these are the products' own pages.

- [Ellipsus, preferred theme](https://help.ellipsus.com/article/set-your-preferred-theme) and
  [custom themes](https://help.ellipsus.com/article/custom-themes): taken, a small set of named moods beside plain light
  and dark, each shown as itself, and "your own" as one more of them. Left its editor chrome.
- [Apple Books, themes](https://support.apple.com/guide/books/ibks8923126d): taken, one panel for colour, face, size and
  spacing with "Aa" on the page colour as the button, and the book's own face as a choice. Left bold and justification:
  a book's own emphasis and setting stay its own.
- [Kindle, reading settings](https://digprjsurvey.amazon.com/csad/help/node/TABlJ4ot69emTO8jJG): taken, the order of the
  choices and that a change keeps the reader's place.

## What each part says

- Every ready-made theme has at least 7:1 between text and page. A reader's own pair may be any two colours; under 4.5:1
  the panel says so and offers a text colour that reads.
- What surrounds the book is the site, the page's colour, the average of the pages on show, those pages blurred, or a
  colour of the reader's own. The bars and the panel take their tokens from that ground (`groundTokens`), so their text
  keeps 4.5:1 on any of them. The blurred picture is settled towards its average only where the text needs it.
- A PDF's page is re-inked in the shader: paper to the page colour, ink to the text colour, hues kept, and pictures left
  as they are (pdf.js says where they lie). Its face cannot change on the page, so a PDF's type choices go to Text view.
- An EPUB is laid out again in the new face, size or spacing behind the open pages, then swapped in at the same words.

## Cost

At rest nothing runs. Surroundings taken from the pages are worked out once a turn on a thumbnail: about 10 ms at the
median for two pages on software rendering (7 to sample, 2 to ink, 1 to blur). Re-inking a PDF is a few operations a
pixel in a shader that was already there. A chosen face is fetched once, when it is chosen.

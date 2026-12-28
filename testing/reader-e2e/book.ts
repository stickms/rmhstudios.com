import { strToU8, zipSync } from 'fflate';

/** One pixel of rgb(224, 16, 16). */
const PNG =
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGN4ICAAAALUAQGyAqNSAAAAAElFTkSuQmCC';

const page = (body: string, attrs = '') =>
  `<?xml version="1.0" encoding="utf-8"?><html xmlns="http://www.w3.org/1999/xhtml" ${attrs}><head><title>t</title>` +
  `<link rel="stylesheet" type="text/css" href="s.css"/></head><body>${body}</body></html>`;

const lines = (tag: string, count: number, text: string) =>
  Array.from({ length: count }, (_, i) => `<p>${tag}${i + 1} ${text.repeat(3)}</p>`).join('');

/**
 * A small EPUB with what has gone wrong in the reader before: chapters longer than one screen, a cover picture inside
 * an SVG (Project Gutenberg's covers are), a page set from right to left and one set in vertical lines.
 */
export function makeBook(): Uint8Array {
  const english = 'It was a bright cold day and the clocks were striking as they went up the long hill road. ';
  const files: Record<string, { body: string; attrs?: string }> = {
    cover: {
      body:
        '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="100%" height="100%" ' +
        'viewBox="0 0 10 16"><image width="10" height="16" preserveAspectRatio="none" xlink:href="red.png"/></svg>',
    },
    one: { body: `<h1>One</h1><br/><div></div>${lines('a', 40, english)}` },
    two: { body: `<h1>Two</h1>${lines('b', 24, english)}` },
    rtl: { body: lines('c', 40, 'كلمة طويلة هنا في الطريق إلى البيت '), attrs: 'dir="rtl" lang="ar"' },
    tall: { body: lines('d', 40, '吾輩は猫である。名前はまだ無い。'), attrs: 'lang="ja" class="tall"' },
  };
  const names = Object.keys(files);
  const opf =
    '<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" version="3.0" unique-identifier="id">' +
    '<metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:identifier id="id">reader-e2e</dc:identifier>' +
    '<dc:title>Reader test</dc:title><dc:language>en</dc:language></metadata><manifest>' +
    names.map((n) => `<item id="${n}" href="${n}.xhtml" media-type="application/xhtml+xml"/>`).join('') +
    '<item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>' +
    '<item id="css" href="s.css" media-type="text/css"/><item id="red" href="red.png" media-type="image/png"/>' +
    `</manifest><spine>${names.map((n) => `<itemref idref="${n}"/>`).join('')}</spine></package>`;
  const nav = page(
    `<nav xmlns:epub="http://www.idpf.org/2007/ops" epub:type="toc"><ol>${names
      .map((n) => `<li><a href="${n}.xhtml">${n}</a></li>`)
      .join('')}</ol></nav>`,
  );
  return zipSync({
    mimetype: [strToU8('application/epub+zip'), { level: 0 }],
    'META-INF/container.xml': strToU8(
      '<?xml version="1.0"?><container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles>' +
        '<rootfile full-path="b.opf" media-type="application/oebps-package+xml"/></rootfiles></container>',
    ),
    'b.opf': strToU8(opf),
    'nav.xhtml': strToU8(nav),
    's.css': strToU8('p{margin:0 0 1em}.tall{writing-mode:vertical-rl}h1{margin:1em 0;color:#000}'),
    'red.png': new Uint8Array(Buffer.from(PNG, 'base64')),
    ...Object.fromEntries(names.map((n) => [`${n}.xhtml`, strToU8(page(files[n].body, files[n].attrs))])),
  });
}

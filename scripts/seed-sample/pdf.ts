/**
 * A tiny hand-written PDF builder for the sample seed: a title page and a few
 * pages of wrapped Helvetica text. Enough for the library reader to open a
 * sample book; no dependency beyond Node.
 */

function escapePdf(s: string): string {
  // Standard 14 fonts take WinAnsi; keep the sample text to ASCII.
  return s
    .replace(/[^\x20-\x7e]/g, '')
    .replace(/\\/g, '\\\\')
    .replace(/\(/g, '\\(')
    .replace(/\)/g, '\\)');
}

function wrap(text: string, max: number): string[] {
  const out: string[] = [];
  let line = '';
  for (const w of text.split(/\s+/)) {
    if ((line + ' ' + w).trim().length > max && line) {
      out.push(line);
      line = w;
    } else line = (line + ' ' + w).trim();
  }
  if (line) out.push(line);
  return out;
}

export interface PdfBook {
  title: string;
  author: string;
  /** One entry per chapter: a heading and its paragraphs. */
  chapters: { heading: string; paragraphs: string[] }[];
}

export function buildPdf(book: PdfBook): { bytes: Buffer; pages: number } {
  const W = 432; // 6in x 9in trade paperback
  const H = 648;
  const streams: string[] = [];

  // Title page.
  const title = wrap(book.title, 22);
  let s = 'BT /F2 26 Tf\n';
  title.forEach((l, i) => {
    s += `1 0 0 1 48 ${H - 200 - i * 32} Tm (${escapePdf(l)}) Tj\n`;
  });
  s += `/F1 13 Tf 1 0 0 1 48 ${H - 230 - title.length * 32} Tm (${escapePdf(book.author)}) Tj\n`;
  s += `/F1 9 Tf 1 0 0 1 48 60 Tm (Sample book generated for local design review) Tj\nET`;
  streams.push(s);

  // Body pages: each chapter starts a page; text flows onto more pages.
  for (const ch of book.chapters) {
    const lines: { text: string; font: 'F1' | 'F2'; size: number; gap: number }[] = [
      { text: ch.heading, font: 'F2', size: 16, gap: 30 },
    ];
    for (const p of ch.paragraphs) {
      wrap(p, 62).forEach((l, i, arr) => lines.push({ text: l, font: 'F1', size: 10.5, gap: i === arr.length - 1 ? 22 : 15 }));
    }
    let y = H - 72;
    let page = 'BT\n';
    for (const l of lines) {
      if (y < 72) {
        streams.push(page + 'ET');
        page = 'BT\n';
        y = H - 72;
      }
      page += `/${l.font} ${l.size} Tf 1 0 0 1 54 ${y.toFixed(1)} Tm (${escapePdf(l.text)}) Tj\n`;
      y -= l.gap;
    }
    streams.push(page + 'ET');
  }

  // Objects: 1 catalog, 2 pages, 3 F1, 4 F2, then (page, content) pairs.
  const objects: string[] = [];
  const pageIds: number[] = [];
  streams.forEach((_, i) => pageIds.push(5 + i * 2));
  objects[1] = '<< /Type /Catalog /Pages 2 0 R >>';
  objects[2] = `<< /Type /Pages /Kids [${pageIds.map((id) => `${id} 0 R`).join(' ')}] /Count ${pageIds.length} >>`;
  objects[3] = '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>';
  objects[4] = '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>';
  streams.forEach((content, i) => {
    const pageId = 5 + i * 2;
    objects[pageId] =
      `<< /Type /Page /Parent 2 0 R /MediaBox [0 0 ${W} ${H}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents ${pageId + 1} 0 R >>`;
    objects[pageId + 1] = `<< /Length ${Buffer.byteLength(content, 'latin1')} >>\nstream\n${content}\nendstream`;
  });

  let out = '%PDF-1.4\n%\xe2\xe3\xcf\xd3\n';
  const offsets: number[] = [];
  for (let id = 1; id < objects.length; id++) {
    offsets[id] = Buffer.byteLength(out, 'latin1');
    out += `${id} 0 obj\n${objects[id]}\nendobj\n`;
  }
  const xref = Buffer.byteLength(out, 'latin1');
  out += `xref\n0 ${objects.length}\n0000000000 65535 f \n`;
  for (let id = 1; id < objects.length; id++) out += `${String(offsets[id]).padStart(10, '0')} 00000 n \n`;
  out += `trailer\n<< /Size ${objects.length} /Root 1 0 R >>\nstartxref\n${xref}\n%%EOF\n`;
  return { bytes: Buffer.from(out, 'latin1'), pages: streams.length };
}

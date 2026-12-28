/**
 * The picture-to-text tool's own rules: the languages it reads, how large a picture is read, and what is done to the
 * text afterwards. The reading itself is PaddleOCR (`ocr-engine.ts`), and Tesseract for Arabic.
 */

/** Languages, by ISO 639-3 code (Chinese by its script), each named in itself: the site's nine and three more that are often asked for. */
export const OCR_LANGUAGES = [
  { code: 'eng', name: 'English' },
  { code: 'spa', name: 'Español' },
  { code: 'fra', name: 'Français' },
  { code: 'deu', name: 'Deutsch' },
  { code: 'ita', name: 'Italiano' },
  { code: 'por', name: 'Português' },
  { code: 'rus', name: 'Русский' },
  { code: 'ara', name: 'العربية' },
  { code: 'hin', name: 'हिन्दी' },
  { code: 'chi_sim', name: '简体中文' },
  { code: 'jpn', name: '日本語' },
  { code: 'kor', name: '한국어' },
] as const;
export type OcrLanguage = (typeof OCR_LANGUAGES)[number]['code'];

export const isOcrLanguage = (value: unknown): value is OcrLanguage => OCR_LANGUAGES.some((l) => l.code === value);

const OF_LOCALE: Readonly<Record<string, OcrLanguage>> = {
  en: 'eng', es: 'spa', fr: 'fra', de: 'deu', it: 'ita', pt: 'por', ru: 'rus', ar: 'ara', hi: 'hin', zh: 'chi_sim', ja: 'jpn', ko: 'kor',
};

/** The language to start on for a visitor reading the site in `locale`. */
export const languageForLocale = (locale: string): OcrLanguage => OF_LOCALE[locale.toLowerCase().split(/[-_]/)[0]!] ?? 'eng';

/** What reads a line. Each also reads English. The common one reads the European languages and simplified Chinese together. */
export type OcrModel = 'common' | 'japanese' | 'cyrillic' | 'arabic' | 'devanagari' | 'korean';
const OF_LANGUAGE: Readonly<Partial<Record<OcrLanguage, OcrModel>>> = { rus: 'cyrillic', ara: 'arabic', hin: 'devanagari', jpn: 'japanese', kor: 'korean' };
export const modelFor = (language: OcrLanguage): OcrModel => OF_LANGUAGE[language] ?? 'common';

/** About an A4 page at 300 dpi. More pixels take longer and read no better. */
const MOST_PIXELS = 9_000_000;

/** The size `size` is read at. */
export function readingSize(size: { width: number; height: number }): { width: number; height: number } {
  const k = Math.min(1, Math.sqrt(MOST_PIXELS / (size.width * size.height)));
  return { width: Math.max(1, Math.round(size.width * k)), height: Math.max(1, Math.round(size.height * k)) };
}

/** Scripts written with no space between words. Hangul is not one. */
const UNSPACED = '\\p{Script=Han}\\p{Script=Hiragana}\\p{Script=Katakana}\\u3001-\\u3011\\u30fc\\uff01-\\uff1f';
const UNSPACED_END = new RegExp(`[${UNSPACED}]$`, 'u');
const UNSPACED_START = new RegExp(`^[${UNSPACED}]`, 'u');

/** The lines of each paragraph as one line, with words split over two lines put back together. */
export function joinLines(text: string): string {
  return text
    .split(/\n\s*\n/)
    .map((paragraph) =>
      paragraph
        .split('\n')
        .map((line) => line.trim())
        .filter(Boolean)
        .reduce((whole, line) => {
          if (!whole) return line;
          if (/\p{L}-$/u.test(whole) && /^\p{Ll}/u.test(line)) return whole.slice(0, -1) + line;
          return whole + (UNSPACED_END.test(whole) && UNSPACED_START.test(line) ? '' : ' ') + line;
        }, ''),
    )
    .filter(Boolean)
    .join('\n\n');
}

/** The reader's own confidence, 0 to 100, under which the text is likely wrong in places. */
export const LOW_CONFIDENCE = 85;

/** A PDF by its type, or by its name where the browser gives none. */
export const isPdf = (file: Pick<File, 'name' | 'type'>): boolean => file.type === 'application/pdf' || /\.pdf$/i.test(file.name);

/**
 * How much larger than its own size, 72 dots to the inch, a PDF's page is drawn to be read: 200 dpi. A 300 dpi scan
 * reads as well at that size, and one enlarged past its own takes longer and reads worse.
 */
export const PDF_SCALE = 200 / 72;

/** What has been read of a file so far. A picture is one page. */
export interface Reading {
  /** As read, then as edited. */
  text: string;
  pagesRead: number;
  /** 0 until the file is open. */
  pages: number;
  /** Whether any page had text. */
  found: boolean;
  /** Pages, from 1, that are likely wrong in places, or could not be drawn. */
  unsure: readonly number[];
}

export const NOTHING_READ: Reading = { text: '', pagesRead: 0, pages: 0, found: false, unsure: [] };

/** `reading` with its next page, or with null for one that could not be drawn. */
export function addPage(reading: Reading, page: { text: string; confidence: number } | null): Reading {
  const pagesRead = reading.pagesRead + 1;
  const poor = !page || (page.text !== '' && page.confidence < LOW_CONFIDENCE);
  return {
    ...reading,
    pagesRead,
    text: [reading.text, page?.text].filter(Boolean).join('\n\n'),
    found: reading.found || Boolean(page?.text),
    unsure: poor ? [...reading.unsure, pagesRead] : reading.unsure,
  };
}

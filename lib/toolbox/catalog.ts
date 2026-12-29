/**
 * The Toolbox catalog: every tool under `/tools`, in the order the hub lists them.
 *
 * Client-safe data only. The hub (`components/toolbox/ToolboxHub.tsx`) renders it, each
 * tool's route reads its own entry, and `lib/toolbox/__tests__/catalog.test.ts` holds that
 * every entry has a route file and that slugs are unique. Names and descriptions are not
 * here: they are `t()` strings in `components/toolbox/tool-copy.ts`, so they translate.
 *
 * Every tool works in the browser, and three also have API routes. The regex builder and the bingo card maker have an
 * optional AI helper, which sends what the page says it sends, and only when its button is pressed. The media
 * downloader needs the server to open a post.
 */

export type ToolCategory = 'files' | 'text' | 'developer' | 'numbers' | 'time' | 'everyday';

/** In hub order. Files leads (owner, 2026-12-18: the file converter goes "in the first section at the top"). */
export const TOOL_CATEGORIES: readonly ToolCategory[] = ['files', 'text', 'developer', 'numbers', 'time', 'everyday'];

export interface ToolEntry {
  /** The path segment under `/tools/`. Stable: it is a public URL. */
  slug: string;
  category: ToolCategory;
  /** Extra words the hub's filter matches, beyond the translated name and description. */
  keywords: readonly string[];
}

export const TOOLS: readonly ToolEntry[] = [
  {
    slug: 'convert',
    category: 'files',
    keywords: [
      'file converter', 'mp4', 'mov', 'webm', 'mkv', 'gif', 'mp3', 'wav', 'flac', 'ogg', 'm4a', 'extract audio',
      'frames', 'png', 'jpg', 'webp', 'avif', 'ico', 'json', 'yaml', 'csv', 'ffmpeg', 'video', 'audio',
    ],
  },
  {
    slug: 'compress',
    category: 'files',
    keywords: [
      'compressor',
      'shrink',
      'smaller',
      'file size',
      'under 8mb',
      'discord',
      'zip',
      'gzip',
      'deflate',
      'archive',
      'image',
      'photo',
      'resize',
      'jpeg',
      'webp',
      'png',
      'exif',
    ],
  },
  { slug: 'clip', category: 'files', keywords: ['clipper', 'trim', 'cut', 'video', 'gif', 'audio', 'clip', 'shorten'] },
  { slug: 'crop', category: 'files', keywords: ['cropper', 'crop', 'cut out', 'aspect ratio', 'square', 'picture', 'photo', 'gif', 'video', 'frame'] },
  {
    slug: 'pdf',
    category: 'files',
    keywords: ['pdf editor', 'edit pdf', 'edit text', 'scanned pdf', 'scan', 'sign', 'signature', 'fill form', 'redact', 'black out', 'erase', 'highlight', 'annotate', 'merge pdf', 'split pdf', 'rotate', 'reorder pages', 'delete page', 'acrobat', 'document'],
  },
  {
    slug: 'ocr',
    category: 'files',
    keywords: ['ocr', 'text recognition', 'image to text', 'photo', 'picture', 'scan', 'screenshot', 'extract text', 'copy text', 'read', 'scanner', 'document', 'receipt', 'pdf', 'scanned pdf', 'pdf to text'],
  },
  {
    slug: 'metadata',
    category: 'files',
    keywords: [
      'tag editor', 'tags', 'id3', 'mp3tag', 'album', 'album art', 'cover', 'track number', 'disc', 'artist', 'genre', 'lyrics', 'music', 'flac', 'm4a', 'epub', 'ebook', 'comic', 'cbz',
      'exif', 'gps', 'location', 'photo', 'iptc', 'xmp', 'pdf', 'author', 'docx', 'video', 'mp4', 'mkv', 'rename', 'strip',
    ],
  },
  {
    slug: 'downloader',
    category: 'files',
    keywords: [
      'download', 'save', 'twitter', 'x', 'instagram', 'tiktok', 'reel', 'reels', 'carousel', 'slideshow', 'video', 'photo', 'gif', 'tweet', 'music', 'mp3',
    ],
  },
  { slug: 'text-stats', category: 'text', keywords: ['word count', 'characters', 'reading time'] },
  { slug: 'case', category: 'text', keywords: ['camel', 'snake', 'kebab', 'title case'] },
  { slug: 'diff', category: 'text', keywords: ['compare', 'changes', 'difference'] },
  { slug: 'json', category: 'developer', keywords: ['format', 'validate', 'minify', 'pretty'] },
  { slug: 'csv', category: 'developer', keywords: ['spreadsheet', 'json', 'convert', 'table'] },
  { slug: 'regex', category: 'developer', keywords: ['regular expression', 'regex', 'regexp', 'match', 'pattern', 'builder', 'generator'] },
  { slug: 'encode', category: 'developer', keywords: ['base64', 'url', 'html entities', 'hex'] },
  { slug: 'hash', category: 'developer', keywords: ['sha', 'checksum', 'digest', 'verify'] },
  { slug: 'ids', category: 'developer', keywords: ['uuid', 'ulid', 'nanoid', 'guid'] },
  { slug: 'cron', category: 'developer', keywords: ['schedule', 'crontab', 'next run'] },
  { slug: 'contrast', category: 'developer', keywords: ['wcag', 'colour', 'color', 'accessibility'] },
  { slug: 'base', category: 'numbers', keywords: ['binary', 'hex', 'octal', 'radix'] },
  { slug: 'loan', category: 'numbers', keywords: ['mortgage', 'interest', 'amortization'] },
  { slug: 'split-bill', category: 'numbers', keywords: ['tip', 'restaurant', 'share'] },
  { slug: 'timestamp', category: 'time', keywords: ['unix', 'epoch', 'iso 8601'] },
  { slug: 'timezones', category: 'time', keywords: ['world clock', 'time zone', 'meeting'] },
  { slug: 'date-calc', category: 'time', keywords: ['days between', 'business days', 'add days'] },
  { slug: 'password', category: 'everyday', keywords: ['passphrase', 'generator', 'strength'] },
  { slug: 'dice', category: 'everyday', keywords: ['d20', 'roll', 'tabletop'] },
  { slug: 'picker', category: 'everyday', keywords: ['random', 'teams', 'raffle', 'shuffle'] },
  {
    slug: 'bingo',
    category: 'everyday',
    keywords: ['bingo', 'card generator', 'printable', 'caller', '75 ball', '90 ball', 'housie', 'tombola', 'party', 'classroom', 'ai'],
  },
  { slug: 'units', category: 'numbers', keywords: ['convert', 'length', 'weight', 'temperature', 'metric', 'imperial', 'cooking'] },
  { slug: 'recipe', category: 'everyday', keywords: ['ingredients', 'servings', 'scale', 'cooking', 'fractions'] },
  { slug: 'percent', category: 'numbers', keywords: ['percentage', 'increase', 'decrease', 'change', 'markup'] },
  { slug: 'discount', category: 'numbers', keywords: ['sale', 'coupon', 'price', 'savings', 'tax'] },
  { slug: 'savings', category: 'numbers', keywords: ['compound interest', 'investing', 'retirement', 'goal', 'inflation'] },
  { slug: 'home', category: 'numbers', keywords: ['mortgage', 'afford', 'rent vs buy', 'house', 'down payment'] },
  { slug: 'trip', category: 'everyday', keywords: ['fuel', 'gas', 'petrol', 'mpg', 'road trip', 'cost'] },
  { slug: 'health', category: 'everyday', keywords: ['bmi', 'calories', 'bmr', 'tdee', 'weight', 'fitness'] },
  { slug: 'paper', category: 'numbers', keywords: ['aspect ratio', 'a4', 'letter', 'resolution', 'resize', 'dpi'] },
  { slug: 'jwt', category: 'developer', keywords: ['json web token', 'bearer', 'decode', 'claims', 'expiry'] },
  { slug: 'url', category: 'developer', keywords: ['query string', 'parameters', 'parse', 'host', 'path'] },
  { slug: 'color', category: 'developer', keywords: ['hex', 'rgb', 'hsl', 'oklch', 'palette', 'shades', 'harmony'] },
  { slug: 'data', category: 'developer', keywords: ['yaml', 'toml', 'json', 'convert', 'config'] },
  { slug: 'sql', category: 'developer', keywords: ['query', 'format', 'beautify', 'minify', 'postgres', 'mysql'] },
  { slug: 'http-status', category: 'developer', keywords: ['404', '500', 'redirect', 'status code', 'http', 'error'] },
  { slug: 'duration', category: 'time', keywords: ['iso 8601', 'seconds', 'period', 'pt1h', 'convert'] },
  { slug: 'escape', category: 'developer', keywords: ['escape', 'unescape', 'quotes', 'string', 'backslash', 'shell', 'sql'] },
  { slug: 'semver', category: 'developer', keywords: ['version', 'range', 'npm', 'caret', 'tilde', 'bump'] },
  { slug: 'user-agent', category: 'developer', keywords: ['browser', 'device', 'os', 'ua', 'what is my browser', 'screen'] },
  { slug: 'json-diff', category: 'developer', keywords: ['compare', 'json', 'changes', 'structural', 'paths'] },
  { slug: 'totp', category: 'developer', keywords: ['2fa', 'otp', 'authenticator', 'two factor', 'rfc 6238'] },
  { slug: 'cron-builder', category: 'developer', keywords: ['cron', 'schedule', 'crontab', 'generator', 'builder'] },
  { slug: 'markdown', category: 'text', keywords: ['md', 'preview', 'html', 'gfm', 'tables'] },
  { slug: 'clean', category: 'text', keywords: ['sort lines', 'dedupe', 'remove blank', 'find replace', 'trim', 'list'] },
  { slug: 'lorem', category: 'text', keywords: ['placeholder', 'lorem ipsum', 'dummy', 'mock data', 'sample'] },
  { slug: 'readability', category: 'text', keywords: ['flesch', 'grade level', 'reading ease', 'gunning fog', 'smog'] },
  { slug: 'slug', category: 'text', keywords: ['url', 'title case', 'headline', 'permalink', 'kebab'] },
  { slug: 'ciphers', category: 'everyday', keywords: ['morse', 'rot13', 'caesar', 'nato', 'atbash', 'vigenere', 'cipher', 'code'] },
  { slug: 'unicode', category: 'text', keywords: ['emoji', 'code point', 'utf-8', 'utf-16', 'normalize', 'character'] },
  { slug: 'keywords', category: 'text', keywords: ['keyword density', 'word frequency', 'seo', 'phrases', 'count words'] },
  { slug: 'countdown', category: 'time', keywords: ['timer', 'stopwatch', 'laps', 'countdown', 'days until'] },
  { slug: 'pomodoro', category: 'time', keywords: ['focus', 'study', 'work', 'breaks', 'productivity'] },
  { slug: 'typing', category: 'everyday', keywords: ['wpm', 'speed', 'accuracy', 'practice', 'words per minute'] },
  { slug: 'coin', category: 'everyday', keywords: ['flip', 'heads', 'tails', 'yes no', 'random number', 'decide'] },
  { slug: 'age', category: 'time', keywords: ['birthday', 'how old', 'days until birthday', 'born', 'years'] },
  { slug: 'timecard', category: 'time', keywords: ['hours worked', 'timesheet', 'overtime', 'pay', 'shift', 'break'] },
  { slug: 'qr', category: 'everyday', keywords: ['qr code', 'wifi', 'vcard', 'barcode', 'scan'] },
  { slug: 'colorblind', category: 'developer', keywords: ['color blind', 'protanopia', 'deuteranopia', 'accessibility', 'simulator'] },
  { slug: 'datauri', category: 'developer', keywords: ['base64', 'data uri', 'svg', 'optimize', 'image', 'inline'] },
  { slug: 'codeformat', category: 'developer', keywords: ['prettier', 'minify', 'beautify', 'javascript', 'css', 'html', 'typescript', 'format'] },
  { slug: 'css', category: 'developer', keywords: ['box shadow', 'gradient', 'border radius', 'flexbox', 'clamp', 'fluid typography'] },
  { slug: 'locale', category: 'developer', keywords: ['intl', 'i18n', 'number format', 'date format', 'currency', 'localization'] },
  { slug: 'calc', category: 'numbers', keywords: ['calculator', 'scratchpad', 'expression', 'variables', 'math', 'percent'] },
];

export type ToolSlug = (typeof TOOLS)[number]['slug'];

export function toolBySlug(slug: string): ToolEntry | undefined {
  return TOOLS.find((tool) => tool.slug === slug);
}

/**
 * Filter for the hub: every whitespace-separated term must appear in the tool's
 * searchable text (its translated name and description plus its keywords).
 */
export function matchesToolQuery(haystack: string, query: string): boolean {
  const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
  const text = haystack.toLowerCase();
  return terms.every((term) => text.includes(term));
}

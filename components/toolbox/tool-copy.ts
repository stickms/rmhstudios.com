import type { TFunction } from 'i18next';
import {
  Binary,
  BookOpen,
  Braces,
  Cake,
  Calculator,
  CalendarClock,
  CalendarRange,
  Car,
  CaseSensitive,
  ChefHat,
  Clock,
  Code2,
  Coffee,
  Coins,
  Contrast,
  Crop,
  Database,
  Dices,
  FilePen,
  Diff,
  Download,
  Eraser,
  Eye,
  FileCode2,
  FileCog,
  FileArchive,
  Scissors,
  FileJson,
  FileText,
  Fingerprint,
  GitCompare,
  Globe,
  Globe2,
  Grid3x3,
  Hash,
  HeartPulse,
  Home,
  Hourglass,
  KeyRound,
  Keyboard,
  Landmark,
  Languages,
  Link2,
  Maximize,
  Package,
  Palette,
  Percent,
  QrCode,
  Quote,
  Radio,
  Receipt,
  Regex,
  Ruler,
  ScanText,
  Search,
  ShieldCheck,
  Shuffle,
  SlidersHorizontal,
  Smartphone,
  Tags,
  Table,
  Tag,
  Timer,
  TrendingUp,
  Type,
  Wand2,
  type LucideIcon,
} from 'lucide-react';
import type { ToolCategory } from '@/lib/toolbox/catalog';

/**
 * The translated name and one-line description of each tool, and its icon.
 *
 * Every key is written out literally so `i18next-cli` can find it: a key built
 * from the slug (`tool-${slug}-name`) would never reach `locales/en/tools.json`.
 */
export interface ToolCopy {
  name: string;
  description: string;
  icon: LucideIcon;
}

export function toolCopy(t: TFunction, slug: string): ToolCopy {
  switch (slug) {
    case 'convert':
      return {
        name: t('tool-convert-name', { ns: 'toolbox', defaultValue: 'File converter' }),
        description: t('tool-convert-desc', {
          ns: 'toolbox',
          defaultValue: 'Convert video, audio, pictures and data files, pull audio or frames from a video. Nothing is uploaded.',
        }),
        icon: FileCog,
      };
    case 'compress':
      return {
        name: t('tool-compress-name', { ns: 'toolbox', defaultValue: 'File compressor' }),
        description: t('tool-compress-desc-2', {
          ns: 'toolbox',
          defaultValue: 'Make videos, sound, GIFs and photos smaller or resize them, or pack any files into a ZIP. Nothing is uploaded.',
        }),
        icon: FileArchive,
      };
    case 'clip':
      return {
        name: t('tool-clip-name', { ns: 'toolbox', defaultValue: 'Video and GIF clipper' }),
        description: t('tool-clip-desc', {
          ns: 'toolbox',
          defaultValue: 'Cut the part you want from a video, song or GIF and save it in any format. Nothing is uploaded.',
        }),
        icon: Scissors,
      };
    case 'crop':
      return {
        name: t('tool-crop-name', { ns: 'toolbox', defaultValue: 'Image, GIF and video cropper' }),
        description: t('tool-crop-desc', {
          ns: 'toolbox',
          defaultValue: 'Cut a picture, GIF or video down to the part you want, in any shape. Nothing is uploaded.',
        }),
        icon: Crop,
      };
    case 'pdf':
      return {
        name: t('tool-pdf-name', { ns: 'toolbox', defaultValue: 'PDF editor' }),
        description: t('tool-pdf-desc', {
          ns: 'toolbox',
          defaultValue: 'Change the text in a PDF, scans included. Erase, sign, fill in forms and move pages. Nothing is uploaded.',
        }),
        icon: FilePen,
      };
    case 'ocr':
      return {
        name: t('tool-ocr-name', { ns: 'toolbox', defaultValue: 'Image to text' }),
        description: t('tool-ocr-desc', {
          ns: 'toolbox',
          defaultValue: 'Copy the text out of a photo, scan, screenshot or PDF, in 12 languages. Nothing is uploaded.',
        }),
        icon: ScanText,
      };
    case 'metadata':
      return {
        name: t('tool-metadata-name', { ns: 'toolbox', defaultValue: 'Metadata editor' }),
        description: t('tool-metadata-desc', {
          ns: 'toolbox',
          defaultValue: 'Edit the tags, covers and details inside music, video, photos, books and documents, whole albums at once. Nothing is uploaded.',
        }),
        icon: Tags,
      };
    case 'downloader':
      return {
        name: t('tool-downloader-name', { ns: 'toolbox', defaultValue: 'Social media downloader' }),
        description: t('tool-downloader-desc', {
          ns: 'toolbox',
          defaultValue: 'Save videos and pictures from public X, Instagram and TikTok posts, in another format or smaller, or with music.',
        }),
        icon: Download,
      };
    case 'text-stats':
      return {
        name: t('tool-text-stats-name', { ns: 'toolbox', defaultValue: 'Text statistics' }),
        description: t('tool-text-stats-desc', {
          ns: 'toolbox',
          defaultValue: 'Count words, characters and sentences, and estimate reading time.',
        }),
        icon: Type,
      };
    case 'case':
      return {
        name: t('tool-case-name', { ns: 'toolbox', defaultValue: 'Case converter' }),
        description: t('tool-case-desc', {
          ns: 'toolbox',
          defaultValue: 'Turn text into camelCase, snake_case, kebab-case, Title Case and more.',
        }),
        icon: CaseSensitive,
      };
    case 'diff':
      return {
        name: t('tool-diff-name', { ns: 'toolbox', defaultValue: 'Text diff' }),
        description: t('tool-diff-desc', {
          ns: 'toolbox',
          defaultValue: 'Compare two texts line by line and see what was added or removed.',
        }),
        icon: Diff,
      };
    case 'json':
      return {
        name: t('tool-json-name', { ns: 'toolbox', defaultValue: 'JSON formatter' }),
        description: t('tool-json-desc', {
          ns: 'toolbox',
          defaultValue: 'Validate, format, minify and sort JSON, with the exact position of any error.',
        }),
        icon: Braces,
      };
    case 'csv':
      return {
        name: t('tool-csv-name', { ns: 'toolbox', defaultValue: 'CSV and JSON converter' }),
        description: t('tool-csv-desc', {
          ns: 'toolbox',
          defaultValue: 'Convert CSV to JSON and back, with quoted fields and any delimiter.',
        }),
        icon: Table,
      };
    case 'regex':
      return {
        name: t('tool-regex-builder-name', { ns: 'toolbox', defaultValue: 'Regex builder and tester' }),
        description: t('tool-regex-builder-desc', {
          ns: 'toolbox',
          defaultValue: 'Build a regular expression from pieces, examples or a description, then test and explain it.',
        }),
        icon: Regex,
      };
    case 'encode':
      return {
        name: t('tool-encode-name', { ns: 'toolbox', defaultValue: 'Encoder and decoder' }),
        description: t('tool-encode-desc', {
          ns: 'toolbox',
          defaultValue: 'Base64, URL, HTML entity and hex encoding, both ways.',
        }),
        icon: FileCode2,
      };
    case 'hash':
      return {
        name: t('tool-hash-name', { ns: 'toolbox', defaultValue: 'Hash generator' }),
        description: t('tool-hash-desc', {
          ns: 'toolbox',
          defaultValue: 'SHA-1, SHA-256, SHA-384 and SHA-512 of text or a file, and checksum checks.',
        }),
        icon: Hash,
      };
    case 'ids':
      return {
        name: t('tool-ids-name', { ns: 'toolbox', defaultValue: 'ID generator' }),
        description: t('tool-ids-desc', {
          ns: 'toolbox',
          defaultValue: 'Generate UUIDs, ULIDs and nano IDs, and read the time inside one.',
        }),
        icon: Fingerprint,
      };
    case 'cron':
      return {
        name: t('tool-cron-name', { ns: 'toolbox', defaultValue: 'Cron helper' }),
        description: t('tool-cron-desc', {
          ns: 'toolbox',
          defaultValue: 'Check a cron expression field by field and see when it runs next.',
        }),
        icon: Timer,
      };
    case 'contrast':
      return {
        name: t('tool-contrast-name', { ns: 'toolbox', defaultValue: 'Contrast checker' }),
        description: t('tool-contrast-desc', {
          ns: 'toolbox',
          defaultValue: 'Check a text and background colour pair against WCAG 2.2.',
        }),
        icon: Contrast,
      };
    case 'base':
      return {
        name: t('tool-base-name', { ns: 'toolbox', defaultValue: 'Number base converter' }),
        description: t('tool-base-desc', {
          ns: 'toolbox',
          defaultValue: 'Binary, octal, decimal, hex and any base to 36, with signed integers.',
        }),
        icon: Binary,
      };
    case 'loan':
      return {
        name: t('tool-loan-name', { ns: 'toolbox', defaultValue: 'Loan calculator' }),
        description: t('tool-loan-desc', {
          ns: 'toolbox',
          defaultValue: 'Monthly payment, total interest and a full repayment schedule.',
        }),
        icon: Landmark,
      };
    case 'split-bill':
      return {
        name: t('tool-split-bill-name', { ns: 'toolbox', defaultValue: 'Bill splitter' }),
        description: t('tool-split-bill-desc', {
          ns: 'toolbox',
          defaultValue: 'Add tax and tip, then split a bill evenly or by shares.',
        }),
        icon: Receipt,
      };
    case 'timestamp':
      return {
        name: t('tool-timestamp-name', { ns: 'toolbox', defaultValue: 'Timestamp converter' }),
        description: t('tool-timestamp-desc', {
          ns: 'toolbox',
          defaultValue: 'Convert Unix timestamps to dates and back.',
        }),
        icon: Clock,
      };
    case 'timezones':
      return {
        name: t('tool-timezones-name', { ns: 'toolbox', defaultValue: 'Time zone converter' }),
        description: t('tool-timezones-desc', {
          ns: 'toolbox',
          defaultValue: 'See one moment in several time zones, for planning across them.',
        }),
        icon: Globe2,
      };
    case 'date-calc':
      return {
        name: t('tool-date-calc-name', { ns: 'toolbox', defaultValue: 'Date calculator' }),
        description: t('tool-date-calc-desc', {
          ns: 'toolbox',
          defaultValue: 'Days between two dates, business days, and adding or subtracting time.',
        }),
        icon: CalendarRange,
      };
    case 'password':
      return {
        name: t('tool-password-name', { ns: 'toolbox', defaultValue: 'Password generator' }),
        description: t('tool-password-desc', {
          ns: 'toolbox',
          defaultValue: 'Strong random passwords and passphrases, made on your device.',
        }),
        icon: KeyRound,
      };
    case 'dice':
      return {
        name: t('tool-dice-name', { ns: 'toolbox', defaultValue: 'Dice roller' }),
        description: t('tool-dice-desc', {
          ns: 'toolbox',
          defaultValue: 'Roll any dice in standard notation, like 4d6kh3 or 2d20+5.',
        }),
        icon: Dices,
      };
    case 'picker':
      return {
        name: t('tool-picker-name', { ns: 'toolbox', defaultValue: 'Random picker' }),
        description: t('tool-picker-desc', {
          ns: 'toolbox',
          defaultValue: 'Draw winners from a list, shuffle it, or split it into teams.',
        }),
        icon: Shuffle,
      };
    case 'bingo':
      return {
        name: t('tool-bingo-name', { ns: 'toolbox', defaultValue: 'Bingo card maker' }),
        description: t('tool-bingo-desc', {
          ns: 'toolbox',
          defaultValue: 'Make word or number cards to print, share or play on screen, and call the game.',
        }),
        icon: Grid3x3,
      };
    case 'units':
      return {
        name: t('tool-units-name', { ns: 'toolbox', defaultValue: "Unit converter" }),
        description: t('tool-units-desc', {
          ns: 'toolbox',
          defaultValue: "Length, weight, volume, temperature, speed, area, data and time, with two-way fields.",
        }),
        icon: Ruler,
      };
    case 'recipe':
      return {
        name: t('tool-recipe-name', { ns: 'toolbox', defaultValue: "Recipe scaler" }),
        description: t('tool-recipe-desc', {
          ns: 'toolbox',
          defaultValue: "Scale ingredient lists for a different number of servings, in cooking fractions.",
        }),
        icon: ChefHat,
      };
    case 'percent':
      return {
        name: t('tool-percent-name', { ns: 'toolbox', defaultValue: "Percentage calculator" }),
        description: t('tool-percent-desc', {
          ns: 'toolbox',
          defaultValue: "Percent of, percent change, adding or removing a percentage, and working backwards.",
        }),
        icon: Percent,
      };
    case 'discount':
      return {
        name: t('tool-discount-name', { ns: 'toolbox', defaultValue: "Discount and sale price" }),
        description: t('tool-discount-desc', {
          ns: 'toolbox',
          defaultValue: "Sale price with a stacked coupon and sales tax, and what you save.",
        }),
        icon: Tag,
      };
    case 'savings':
      return {
        name: t('tool-savings-name', { ns: 'toolbox', defaultValue: "Savings and compound interest" }),
        description: t('tool-savings-desc', {
          ns: 'toolbox',
          defaultValue: "Growth with monthly contributions, a year-by-year table, or what to save to reach a goal.",
        }),
        icon: TrendingUp,
      };
    case 'home':
      return {
        name: t('tool-home-name', { ns: 'toolbox', defaultValue: "Home affordability and rent vs buy" }),
        description: t('tool-home-desc', {
          ns: 'toolbox',
          defaultValue: "What you can afford, and whether renting or buying comes out ahead.",
        }),
        icon: Home,
      };
    case 'trip':
      return {
        name: t('tool-trip-name', { ns: 'toolbox', defaultValue: "Trip cost" }),
        description: t('tool-trip-desc', {
          ns: 'toolbox',
          defaultValue: "Fuel and cost for a drive, in miles or kilometres, split between people.",
        }),
        icon: Car,
      };
    case 'health':
      return {
        name: t('tool-health-name', { ns: 'toolbox', defaultValue: "BMI and calories" }),
        description: t('tool-health-desc', {
          ns: 'toolbox',
          defaultValue: "Body mass index, the healthy range for your height, and daily calorie estimates.",
        }),
        icon: HeartPulse,
      };
    case 'paper':
      return {
        name: t('tool-paper-name', { ns: 'toolbox', defaultValue: "Aspect ratio and paper sizes" }),
        description: t('tool-paper-desc', {
          ns: 'toolbox',
          defaultValue: "Simplify a ratio, resize to keep it, and look up A4, Letter and other sheet sizes.",
        }),
        icon: Maximize,
      };
    case 'jwt':
      return {
        name: t('tool-jwt-name', { ns: 'toolbox', defaultValue: "JWT decoder" }),
        description: t('tool-jwt-desc', {
          ns: 'toolbox',
          defaultValue: "Read a token's header, claims and expiry in your browser. It never checks the signature.",
        }),
        icon: KeyRound,
      };
    case 'url':
      return {
        name: t('tool-url-name', { ns: 'toolbox', defaultValue: "URL parser" }),
        description: t('tool-url-desc', {
          ns: 'toolbox',
          defaultValue: "Split a URL into parts, edit its query parameters as rows and rebuild it.",
        }),
        icon: Link2,
      };
    case 'color':
      return {
        name: t('tool-color-name', { ns: 'toolbox', defaultValue: "Colour converter and palette" }),
        description: t('tool-color-desc', {
          ns: 'toolbox',
          defaultValue: "HEX, RGB, HSL and OKLCH conversion, plus shades and matching colour schemes.",
        }),
        icon: Palette,
      };
    case 'data':
      return {
        name: t('tool-data-name', { ns: 'toolbox', defaultValue: "YAML, JSON and TOML converter" }),
        description: t('tool-data-desc', {
          ns: 'toolbox',
          defaultValue: "Convert config files between YAML, JSON and TOML, editing either side.",
        }),
        icon: FileJson,
      };
    case 'sql':
      return {
        name: t('tool-sql-name', { ns: 'toolbox', defaultValue: "SQL formatter" }),
        description: t('tool-sql-desc', {
          ns: 'toolbox',
          defaultValue: "Format or minify SQL, with dialects for PostgreSQL, MySQL, SQLite and more.",
        }),
        icon: Database,
      };
    case 'http-status':
      return {
        name: t('tool-http-status-name', { ns: 'toolbox', defaultValue: "HTTP status codes" }),
        description: t('tool-http-status-desc', {
          ns: 'toolbox',
          defaultValue: "Search HTTP status codes by number, name or meaning.",
        }),
        icon: Globe,
      };
    case 'duration':
      return {
        name: t('tool-duration-name', { ns: 'toolbox', defaultValue: "ISO 8601 duration converter" }),
        description: t('tool-duration-desc', {
          ns: 'toolbox',
          defaultValue: "Convert between ISO 8601 durations and seconds, in either direction.",
        }),
        icon: Hourglass,
      };
    case 'escape':
      return {
        name: t('tool-escape-name', { ns: 'toolbox', defaultValue: "Escape and unescape" }),
        description: t('tool-escape-desc', {
          ns: 'toolbox',
          defaultValue: "Escape text for JSON, JavaScript, regex, SQL, shell, CSV and XML, and reverse it.",
        }),
        icon: Quote,
      };
    case 'semver':
      return {
        name: t('tool-semver-name', { ns: 'toolbox', defaultValue: "Semver checker" }),
        description: t('tool-semver-desc', {
          ns: 'toolbox',
          defaultValue: "Parse and compare versions, test npm-style ranges and bump a version.",
        }),
        icon: Package,
      };
    case 'user-agent':
      return {
        name: t('tool-user-agent-name', { ns: 'toolbox', defaultValue: "User-Agent parser" }),
        description: t('tool-user-agent-desc', {
          ns: 'toolbox',
          defaultValue: "Read a User-Agent string, and see your own browser's details.",
        }),
        icon: Smartphone,
      };
    case 'json-diff':
      return {
        name: t('tool-json-diff-name', { ns: 'toolbox', defaultValue: "JSON diff" }),
        description: t('tool-json-diff-desc', {
          ns: 'toolbox',
          defaultValue: "Compare two JSON documents and list every difference by path.",
        }),
        icon: GitCompare,
      };
    case 'totp':
      return {
        name: t('tool-totp-name', { ns: 'toolbox', defaultValue: "TOTP generator" }),
        description: t('tool-totp-desc', {
          ns: 'toolbox',
          defaultValue: "Time-based one-time codes from a secret, with a countdown, for testing 2FA.",
        }),
        icon: ShieldCheck,
      };
    case 'cron-builder':
      return {
        name: t('tool-cron-builder-name', { ns: 'toolbox', defaultValue: "Cron builder" }),
        description: t('tool-cron-builder-desc', {
          ns: 'toolbox',
          defaultValue: "Build a cron expression from plain choices and preview when it runs.",
        }),
        icon: CalendarClock,
      };
    case 'markdown':
      return {
        name: t('tool-markdown-name', { ns: 'toolbox', defaultValue: "Markdown previewer" }),
        description: t('tool-markdown-desc', {
          ns: 'toolbox',
          defaultValue: "Live Markdown preview with tables, and copy the result as HTML.",
        }),
        icon: FileText,
      };
    case 'clean':
      return {
        name: t('tool-clean-name', { ns: 'toolbox', defaultValue: "Text cleaner" }),
        description: t('tool-clean-desc', {
          ns: 'toolbox',
          defaultValue: "Sort, dedupe, trim and replace across lines of text.",
        }),
        icon: Eraser,
      };
    case 'lorem':
      return {
        name: t('tool-lorem-name', { ns: 'toolbox', defaultValue: "Lorem ipsum and fake data" }),
        description: t('tool-lorem-desc', {
          ns: 'toolbox',
          defaultValue: "Placeholder paragraphs, or rows of fake records as JSON or CSV.",
        }),
        icon: Wand2,
      };
    case 'readability':
      return {
        name: t('tool-readability-name', { ns: 'toolbox', defaultValue: "Readability scorer" }),
        description: t('tool-readability-desc', {
          ns: 'toolbox',
          defaultValue: "Reading ease and grade level by five standard formulas.",
        }),
        icon: BookOpen,
      };
    case 'slug':
      return {
        name: t('tool-slug-name', { ns: 'toolbox', defaultValue: "Slug and title case" }),
        description: t('tool-slug-desc', {
          ns: 'toolbox',
          defaultValue: "Clean URL slugs, and headline, every-word or sentence case.",
        }),
        icon: Hash,
      };
    case 'ciphers':
      return {
        name: t('tool-ciphers-name', { ns: 'toolbox', defaultValue: "Morse and ciphers" }),
        description: t('tool-ciphers-desc', {
          ns: 'toolbox',
          defaultValue: "Morse, NATO spelling, ROT13 and Caesar, Atbash and Vigen\u00e8re.",
        }),
        icon: Radio,
      };
    case 'unicode':
      return {
        name: t('tool-unicode-name', { ns: 'toolbox', defaultValue: "Unicode inspector" }),
        description: t('tool-unicode-desc', {
          ns: 'toolbox',
          defaultValue: "Code points, UTF-8 and UTF-16 bytes, character kinds and normalisation.",
        }),
        icon: Languages,
      };
    case 'keywords':
      return {
        name: t('tool-keywords-name', { ns: 'toolbox', defaultValue: "Keyword density" }),
        description: t('tool-keywords-desc', {
          ns: 'toolbox',
          defaultValue: "Word and phrase frequency, with each one's share of the text.",
        }),
        icon: Search,
      };
    case 'countdown':
      return {
        name: t('tool-countdown-name', { ns: 'toolbox', defaultValue: "Countdown, timer and stopwatch" }),
        description: t('tool-countdown-desc', {
          ns: 'toolbox',
          defaultValue: "Count down to a date, run a timer, or time laps.",
        }),
        icon: Timer,
      };
    case 'pomodoro':
      return {
        name: t('tool-pomodoro-name', { ns: 'toolbox', defaultValue: "Pomodoro timer" }),
        description: t('tool-pomodoro-desc', {
          ns: 'toolbox',
          defaultValue: "Focus blocks and breaks, with the countdown in the tab title.",
        }),
        icon: Coffee,
      };
    case 'typing':
      return {
        name: t('tool-typing-name', { ns: 'toolbox', defaultValue: "Typing speed test" }),
        description: t('tool-typing-desc', {
          ns: 'toolbox',
          defaultValue: "Words per minute and accuracy on a passage or random words.",
        }),
        icon: Keyboard,
      };
    case 'coin':
      return {
        name: t('tool-coin-name', { ns: 'toolbox', defaultValue: "Coin flip and random number" }),
        description: t('tool-coin-desc', {
          ns: 'toolbox',
          defaultValue: "Flip coins, get a yes or no, or draw random numbers.",
        }),
        icon: Coins,
      };
    case 'age':
      return {
        name: t('tool-age-name', { ns: 'toolbox', defaultValue: "Age and birthday calculator" }),
        description: t('tool-age-desc', {
          ns: 'toolbox',
          defaultValue: "Exact age, the weekday you were born, and days to the next birthday.",
        }),
        icon: Cake,
      };
    case 'timecard':
      return {
        name: t('tool-timecard-name', { ns: 'toolbox', defaultValue: "Time card" }),
        description: t('tool-timecard-desc', {
          ns: 'toolbox',
          defaultValue: "Hours worked from start, end and break, with overtime and pay.",
        }),
        icon: CalendarClock,
      };
    case 'qr':
      return {
        name: t('tool-qr-name', { ns: 'toolbox', defaultValue: "QR code generator" }),
        description: t('tool-qr-desc', {
          ns: 'toolbox',
          defaultValue: "QR codes for links, Wi-Fi, contacts and email, as PNG or SVG.",
        }),
        icon: QrCode,
      };
    case 'colorblind':
      return {
        name: t('tool-colorblind-name', { ns: 'toolbox', defaultValue: "Colour-blindness simulator" }),
        description: t('tool-colorblind-desc', {
          ns: 'toolbox',
          defaultValue: "See colours and pictures as different kinds of colour blindness show them.",
        }),
        icon: Eye,
      };
    case 'datauri':
      return {
        name: t('tool-datauri-name', { ns: 'toolbox', defaultValue: "Data URI and SVG optimiser" }),
        description: t('tool-datauri-desc', {
          ns: 'toolbox',
          defaultValue: "Pictures to and from data URIs, and a safe SVG minifier.",
        }),
        icon: FileCode2,
      };
    case 'codeformat':
      return {
        name: t('tool-codeformat-name', { ns: 'toolbox', defaultValue: "Code beautifier and minifier" }),
        description: t('tool-codeformat-desc', {
          ns: 'toolbox',
          defaultValue: "Format or minify JavaScript, TypeScript, CSS, HTML and JSON.",
        }),
        icon: Code2,
      };
    case 'css':
      return {
        name: t('tool-css-name', { ns: 'toolbox', defaultValue: "CSS generators" }),
        description: t('tool-css-desc', {
          ns: 'toolbox',
          defaultValue: "Shadows, gradients, corners, flexbox and fluid sizes, with live previews.",
        }),
        icon: SlidersHorizontal,
      };
    case 'locale':
      return {
        name: t('tool-locale-name', { ns: 'toolbox', defaultValue: "Locale formatter" }),
        description: t('tool-locale-desc', {
          ns: 'toolbox',
          defaultValue: "How a number, date or list reads in 25 languages and regions.",
        }),
        icon: Languages,
      };
    case 'calc':
      return {
        name: t('tool-calc-name', { ns: 'toolbox', defaultValue: "Calculator scratchpad" }),
        description: t('tool-calc-desc', {
          ns: 'toolbox',
          defaultValue: "A line-by-line calculator with named values, percentages and functions.",
        }),
        icon: Calculator,
      };
    default:
      return { name: slug, description: '', icon: Hash };
  }
}

export function categoryLabel(t: TFunction, category: ToolCategory): string {
  switch (category) {
    case 'files':
      return t('category-files', { ns: 'toolbox', defaultValue: 'Files' });
    case 'text':
      return t('category-text', { ns: 'toolbox', defaultValue: 'Text' });
    case 'developer':
      return t('category-developer', { ns: 'toolbox', defaultValue: 'Developer' });
    case 'numbers':
      return t('category-numbers', { ns: 'toolbox', defaultValue: 'Numbers and money' });
    case 'time':
      return t('category-time', { ns: 'toolbox', defaultValue: 'Dates and time' });
    case 'everyday':
      return t('category-everyday', { ns: 'toolbox', defaultValue: 'Everyday' });
  }
}

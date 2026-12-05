/**
 * Beautify and minify web code. Prettier does the beautifying and Terser the JavaScript
 * minifying; both load on first use so the page does not pay for them until they are needed.
 * CSS and HTML are minified by small, conservative routines.
 */

export type CodeLanguage = 'javascript' | 'typescript' | 'css' | 'html' | 'json';
export const CODE_LANGUAGES: readonly CodeLanguage[] = ['javascript', 'typescript', 'css', 'html', 'json'];

export type CodeResult = { ok: true; text: string } | { ok: false; message: string };

const firstLine = (err: unknown) => (err instanceof Error ? (err.message.split('\n')[0] ?? 'Error') : String(err));

export async function beautify(code: string, language: CodeLanguage, indent: number, useTabs: boolean): Promise<CodeResult> {
  if (code.trim() === '') return { ok: true, text: '' };
  try {
    const prettier = await import('prettier/standalone');
    const plugins =
      language === 'css'
        ? [await import('prettier/plugins/postcss')]
        : language === 'html'
          ? [await import('prettier/plugins/html'), await import('prettier/plugins/postcss'), await import('prettier/plugins/babel'), await import('prettier/plugins/estree')]
          : language === 'typescript'
            ? [await import('prettier/plugins/typescript'), await import('prettier/plugins/estree')]
            : [await import('prettier/plugins/babel'), await import('prettier/plugins/estree')];
    const parser = language === 'javascript' ? 'babel' : language === 'typescript' ? 'typescript' : language === 'json' ? 'json' : language;
    const text = await prettier.format(code, { parser, plugins: plugins as never[], tabWidth: indent, useTabs, printWidth: 100 });
    return { ok: true, text: text.trimEnd() };
  } catch (err) {
    return { ok: false, message: firstLine(err) };
  }
}

export function minifyCss(css: string): string {
  const strings: string[] = [];
  // Park strings so nothing inside them is touched.
  const parked = css.replace(/"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'/g, (m) => `\uE000${strings.push(m) - 1}\uE000`);
  const out = parked
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/\s+/g, ' ')
    .replace(/\s*([{};,>~])\s*/g, '$1')
    .replace(/\s*:\s*/g, ':')
    .replace(/;}/g, '}')
    .replace(/\b0(?:px|em|rem|%|pt|vh|vw)\b/g, '0')
    .replace(/(^|[^\d.])0\.(\d)/g, '$1.$2')
    .trim();
  return out.replace(/\uE000(\d+)\uE000/g, (_, i: string) => strings[Number(i)] as string);
}

const RAW_BLOCKS = /<(pre|textarea|script|style)\b[\s\S]*?<\/\1>/gi;

export function minifyHtml(html: string): string {
  const raw: string[] = [];
  // `pre`, `textarea`, `script` and `style` keep their whitespace; park them.
  const parked = html.replace(RAW_BLOCKS, (m) => `<\uE000${raw.push(m) - 1}\uE000/>`);
  const out = parked
    .replace(/<!--(?!\[if)[\s\S]*?-->/g, '')
    .replace(/>\s+</g, '><')
    .replace(/\s{2,}/g, ' ')
    .replace(/\s*\n\s*/g, ' ')
    .trim();
  return out.replace(/<\uE000(\d+)\uE000\/>/g, (_, i: string) => raw[Number(i)] as string);
}

export async function minifyJs(code: string): Promise<CodeResult> {
  if (code.trim() === '') return { ok: true, text: '' };
  try {
    const { minify } = await import('terser');
    const result = await minify(code, { compress: true, mangle: true });
    return { ok: true, text: result.code ?? '' };
  } catch (err) {
    return { ok: false, message: firstLine(err) };
  }
}

export function minifyJson(code: string): CodeResult {
  try {
    return { ok: true, text: JSON.stringify(JSON.parse(code)) };
  } catch (err) {
    return { ok: false, message: firstLine(err) };
  }
}

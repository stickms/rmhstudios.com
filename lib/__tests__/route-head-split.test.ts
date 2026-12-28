import { transformSync } from 'esbuild';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { describe, expect, it } from 'vitest';
import { defaultCodeSplitGroupings } from '@tanstack/router-plugin';

/**
 * A page's `head()` belongs in the page's chunk, not in the entry every page loads (patches/README.md, "TanStack router
 * plugin"). This compiles a route with the installed splitter, so a plugin update that loses the patch fails here.
 */
const ROUTE = `
import { createFileRoute } from '@tanstack/react-router';
import { buildMeta } from '@/lib/seo';
import { Page } from '@/components/page';
import { read } from '@/lib/read';
const TITLE = 'A title only the head uses';
export const Route = createFileRoute('/x')({
  loader: () => read(),
  head: ({ loaderData }) => ({ meta: buildMeta({ title: TITLE, description: loaderData.text }) }),
  component: Page,
});
`;

interface Compilers {
  compileCodeSplitReferenceRoute: (options: Record<string, unknown>) => { code: string } | null;
  compileCodeSplitVirtualRoute: (options: Record<string, unknown>) => { code: string };
}

const compilers = () =>
  import(
    pathToFileURL(
      resolve(__dirname, '../../node_modules/@tanstack/router-plugin/dist/esm/core/code-splitter/compilers.js'),
    ).href
  ) as Promise<Compilers>;

describe('route head splitting', () => {
  it('puts head in the same chunk as the component by default, and leaves the loader in the entry', () => {
    expect(defaultCodeSplitGroupings.find((group) => group.includes('component'))).toEqual(['component', 'head']);
    expect(defaultCodeSplitGroupings.flat()).not.toContain('loader');
  });

  it('leaves only a lazy call for head in the entry, and none of what it imports', async () => {
    const { compileCodeSplitReferenceRoute } = await compilers();
    const entry = compileCodeSplitReferenceRoute({
      code: ROUTE,
      filename: '/app/routes/x.tsx',
      id: '/app/routes/x.tsx',
      codeSplitGroupings: defaultCodeSplitGroupings,
      targetFramework: 'react',
      isProduction: true,
      addHmr: false,
    })!.code;
    expect(entry).toMatch(/head: lazyFn\(\$\$splitHeadImporter, ["']head["']\)/);
    expect(entry).not.toContain('buildMeta');
    expect(entry).not.toContain('A title only the head uses');
    expect(entry).toContain('loader: () => read()');
  });

  it('exports the real head from the page chunk', async () => {
    const { compileCodeSplitVirtualRoute } = await compilers();
    const chunk = compileCodeSplitVirtualRoute({
      code: ROUTE,
      filename: '/app/routes/x.tsx?tsr-split=component---head',
      splitTargets: ['component', 'head'],
    }).code;
    expect(chunk).toContain('buildMeta');
    expect(chunk).toContain('A title only the head uses');
    expect(chunk).toMatch(/export \{ SplitHead as head \}/);
  });

  // The splitter read a call back as plain JavaScript, where `definePage<Data>({ … })` is two comparisons. The page
  // then threw "Data is not defined" on the server and was served as the error page (/med, /compete, 2026-12-28).
  it('keeps a head built by a call with type arguments a call', async () => {
    const { compileCodeSplitVirtualRoute } = await compilers();
    const chunk = compileCodeSplitVirtualRoute({
      code: ROUTE.replace(/head: .*\n/, "head: definePage<Data, { id: string }>({ title: 'Typed' }),\n").replace(
        "import { buildMeta }",
        "type Data = { text: string };\nimport { definePage }",
      ),
      filename: '/app/routes/x.tsx?tsr-split=component---head',
      splitTargets: ['component', 'head'],
    }).code;
    expect(transformSync(chunk, { loader: 'tsx' }).code.replace(/\s+/g, '')).toContain('constSplitHead=definePage({');
  });
});

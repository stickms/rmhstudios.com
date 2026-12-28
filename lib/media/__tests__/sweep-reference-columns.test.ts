import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import * as ts from '@/lib/__tests__/ts-ast';
import { describe, expect, it } from 'vitest';
import { type FieldInfo, schemaModels } from '@/lib/db/query-shape';
import { SWEEP_REFERENCE_EXEMPT } from '@/lib/media/sweep-surfaces';

/**
 * The gate for picture columns (s11-18). The media sweep deletes stored objects, so a column that names an uploaded
 * picture must be known to it: named as a field in a `where` inside `referencedUrls` (found by parsing
 * `sweep.server.ts` with the TypeScript compiler API, never by a substring or a comment), or listed in
 * `SWEEP_REFERENCE_EXEMPT` with a reason. A new `heroImageUrl` text column on any model fails here until it is one or
 * the other; an exempt entry for a column that is gone, or that the sweep now names, fails too.
 */

const root = join(__dirname, '..', '..', '..');

/** Column names that hold an uploaded picture, sound or clip address. */
const PICTURE_COLUMN = /(image|images|imageUrls?|thumbnailUrl|coverUrl|bannerUrl|mediaUrls?|soundUrl|avatarUrl)$/i;

interface ScannedModel {
  name: string;
  fields: Pick<FieldInfo, 'name' | 'type'>[];
}

/** `Model.field` for every text or text-array column whose name matches. */
const pictureColumns = (models: readonly ScannedModel[]): string[] =>
  models
    .flatMap((m) =>
      m.fields.filter((f) => f.type === 'String' && PICTURE_COLUMN.test(f.name)).map((f) => `${m.name}.${f.name}`),
    )
    .sort();

/** `Model.field` for every field named in a `where` of a client call inside `referencedUrls`. */
function namedByReferencedUrls(sweepSource: string, models: readonly string[]): Set<string> {
  const file = ts.createSourceFile('sweep.server.ts', sweepSource, ts.ScriptTarget.Latest, true);
  const modelOf = new Map(models.map((m) => [m.charAt(0).toLowerCase() + m.slice(1), m] as const));
  const named = new Set<string>();

  const whereFields = (node: ts.Expression, out: string[]): void => {
    if (!ts.isObjectLiteralExpression(node)) return;
    for (const prop of node.properties) {
      if (!ts.isPropertyAssignment(prop)) continue;
      const key = ts.isIdentifier(prop.name) || ts.isStringLiteral(prop.name) ? prop.name.text : null;
      if (key === 'OR' || key === 'AND' || key === 'NOT') {
        const value = prop.initializer;
        if (ts.isArrayLiteralExpression(value)) for (const el of value.elements) whereFields(el, out);
        else whereFields(value, out);
      } else if (key) out.push(key);
    }
  };

  const visitCalls = (node: ts.Node): void => {
    if (ts.isCallExpression(node) && ts.isPropertyAccessExpression(node.expression)) {
      const method = node.expression.expression;
      if (ts.isPropertyAccessExpression(method)) {
        const delegate = method.name.text;
        const model = modelOf.get(delegate) ?? modelOf.get(delegate.charAt(0).toLowerCase() + delegate.slice(1));
        const arg = node.arguments[0];
        if (model && arg && ts.isObjectLiteralExpression(arg)) {
          for (const prop of arg.properties) {
            if (ts.isPropertyAssignment(prop) && ts.isIdentifier(prop.name) && prop.name.text === 'where') {
              const fields: string[] = [];
              whereFields(prop.initializer, fields);
              for (const f of fields) named.add(`${model}.${f}`);
            }
          }
        }
      }
    }
    ts.forEachChild(node, visitCalls);
  };

  const fn = file.statements.find(
    (s): s is ts.FunctionDeclaration => ts.isFunctionDeclaration(s) && s.name?.text === 'referencedUrls',
  );
  if (fn) visitCalls(fn);
  return named;
}

/** What is wrong, as sentences; empty when the gate holds. */
function gateProblems(
  columns: readonly string[],
  named: ReadonlySet<string>,
  exempt: Readonly<Record<string, string>>,
): string[] {
  const problems: string[] = [];
  for (const column of columns) {
    if (!named.has(column) && !(column in exempt)) {
      problems.push(
        `${column} names an uploaded picture but referencedUrls does not and SWEEP_REFERENCE_EXEMPT has no entry`,
      );
    }
  }
  for (const [column, reason] of Object.entries(exempt)) {
    if (!columns.includes(column)) problems.push(`${column} is exempt but no such picture column exists`);
    if (named.has(column)) problems.push(`${column} is exempt but referencedUrls names it`);
    if (reason.trim().length < 20) problems.push(`${column} has no real reason`);
  }
  return problems;
}

const sweepSource = readFileSync(join(root, 'lib/media/sweep.server.ts'), 'utf8');
const models: ScannedModel[] = [...schemaModels().values()].map((m) => ({
  name: m.name,
  fields: [...m.fields.values()],
}));

describe('picture columns and the media sweep', () => {
  const columns = pictureColumns(models);
  const named = namedByReferencedUrls(
    sweepSource,
    models.map((m) => m.name),
  );

  it('finds the columns the sweep already names', () => {
    for (const column of ['HomeListing.images', 'EmailCampaign.imageUrls', 'SiteEra.imageUrl', 'RMHark.imageUrls']) {
      expect(columns).toContain(column);
      expect(named.has(column), `${column} not found in referencedUrls`).toBe(true);
    }
  });

  it('knows every picture column: named by referencedUrls or exempt with a reason', () => {
    expect(gateProblems(columns, named, SWEEP_REFERENCE_EXEMPT)).toEqual([]);
  });

  describe('the gate itself', () => {
    const exempt = { 'Page.coverUrl': 'A third-party address the site never stores.' };

    it('fails a new column no one listed', () => {
      const cols = pictureColumns([
        {
          name: 'Page',
          fields: [
            { name: 'id', type: 'String' },
            { name: 'heroImageUrl', type: 'String' },
          ],
        },
      ]);
      expect(cols).toEqual(['Page.heroImageUrl']);
      expect(gateProblems(cols, new Set(), {})).toHaveLength(1);
    });

    it('is not satisfied by a comment that names the column', () => {
      const source = [
        'export async function referencedUrls(deps: D, urls: string[]) {',
        '  // Page.heroImageUrl is kept: deps.prisma.page.findMany({ where: { heroImageUrl: { in: urls } } })',
        '  /* page: { where: { heroImageUrl: 1 } } */',
        '  return deps.prisma.other.findMany({ where: { id: { in: urls } } });',
        '}',
      ].join('\n');
      const got = namedByReferencedUrls(source, ['Page', 'Other']);
      expect(got.has('Page.heroImageUrl')).toBe(false);
      expect(got.has('Other.id')).toBe(true);
    });

    it('is satisfied by a field in a where, including inside OR', () => {
      const source = [
        'export async function referencedUrls(deps: D, urls: string[]) {',
        '  await deps.prisma.page.findMany({ where: { OR: [{ heroImageUrl: { in: urls } }, { coverUrl: { in: urls } }] } });',
        '}',
      ].join('\n');
      const got = namedByReferencedUrls(source, ['Page']);
      expect(got.has('Page.heroImageUrl')).toBe(true);
      expect(got.has('Page.coverUrl')).toBe(true);
    });

    it('fails a stale exempt entry, and one the sweep now names', () => {
      expect(gateProblems([], new Set(), exempt)).toEqual([
        'Page.coverUrl is exempt but no such picture column exists',
      ]);
      expect(gateProblems(['Page.coverUrl'], new Set(['Page.coverUrl']), exempt)).toEqual([
        'Page.coverUrl is exempt but referencedUrls names it',
      ]);
    });

    it('only counts text and text-array columns', () => {
      const page = {
        name: 'Page',
        fields: [
          { name: 'imageCount', type: 'Int' },
          { name: 'image', type: 'String' },
          { name: 'imageUrls', type: 'String' },
          { name: 'coverUrl', type: 'Json' },
        ],
      };
      const other = { name: 'Other', fields: [{ name: 'avatarUrl', type: 'String' }] };
      expect(pictureColumns([page, other])).toEqual(['Other.avatarUrl', 'Page.image', 'Page.imageUrls']);
      // The schema really gives a list column its element's type, so an array of addresses is counted.
      expect(schemaModels().get('RMHark')!.fields.get('imageUrls')).toMatchObject({ type: 'String', list: true });
    });
  });
});

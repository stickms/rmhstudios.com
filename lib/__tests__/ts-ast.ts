/**
 * The TypeScript syntax-tree API the ratchet tests and a few scripts walk files with.
 *
 * `typescript` is 7.x (the native compiler). Its JS API, since 7.1, is the `typescript/sync` and `typescript/ast` entry
 * points. This module gives that API the shape the tests were written against (`createSourceFile`, `forEachChild`, the
 * `isX` guards, `SyntaxKind`), so a test reads `import * as ts from './ts-ast'` and its AST walk is unchanged.
 *
 * Parsing happens in a helper process (typescript-go) that this module starts on the first call and shuts down when
 * the worker exits. `createSourceFile` is synchronous, so a test needs no `await`.
 */
import { API } from 'typescript/sync';
import * as ast from 'typescript/ast';

export * from 'typescript/ast';

type SourceFile = ast.SourceFile;
type Node = ast.Node;

let api: API | undefined;

/** The last file parsed: a rule with several passes over one file (`field-names-scan.ts`) parses it once. */
let last: { fileName: string; text: string; tree: SourceFile } | undefined;

function client(): API {
  if (!api) {
    api = new API({ cwd: process.cwd() });
    const stop = () => {
      api?.close();
      api = undefined;
    };
    // First, as the API's own exit listener kills the helper that `close()` says goodbye to.
    process.prependOnceListener('exit', stop);
    process.once('beforeExit', stop);
  }
  return api;
}

/**
 * Parse `text` as `fileName` (the extension picks .ts / .tsx / .js). The arguments after `text` are the old
 * `createSourceFile(name, text, target, setParentNodes, scriptKind)` ones; they are accepted and ignored because the
 * parser always sets parents, targets the latest syntax and reads the script kind from the file name.
 */
export function createSourceFile(fileName: string, text: string, ..._legacy: unknown[]): SourceFile {
  if (last?.fileName !== fileName || last.text !== text) {
    last = { fileName, text, tree: client().createSourceFile(fileName, text).sourceFile };
  }
  return last.tree;
}

/** `ts.forEachChild(node, visit)`: visit each child, stopping at (and returning) the first truthy result. */
export function forEachChild<T>(node: Node, visit: (child: Node) => T | undefined): T | undefined {
  return node.forEachChild(visit as (child: Node) => T | undefined);
}

/** Missing from `typescript/ast`: a string literal, or a template literal with no substitutions. */
export function isStringLiteralLike(node: Node): node is ast.StringLiteral | ast.NoSubstitutionTemplateLiteral {
  return ast.isStringLiteral(node) || ast.isNoSubstitutionTemplateLiteral(node);
}

/** Called `isParameterDeclaration` in `typescript/ast`. */
export const isParameter = ast.isParameterDeclaration;

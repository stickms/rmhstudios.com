#!/usr/bin/env node
/**
 * Prints a first Rust draft of a React component's markup, for the move to Leptos (docs/web-rs.md).
 *
 *   node scripts/web-rs/tsx-to-leptos.mjs app/routes/_site/privacy.tsx [Component ...]
 *
 * It rewrites what is mechanical: elements, attributes, text (with React's whitespace rules), `t(...)` calls, `<Link>`,
 * lucide icons and `&&`, `?:` and `.map()` around markup. Handlers, hooks and everything else are printed as `todo!`
 * with the source beside them, so a draft with logic in it does not compile until someone has read that logic.
 */
import { readFileSync } from 'node:fs';
import { parseSync } from 'vite';

const [file, ...only] = process.argv.slice(2);
if (!file) {
  console.error('usage: tsx-to-leptos.mjs <file.tsx> [Component ...]');
  process.exit(2);
}
const source = readFileSync(file, 'utf8');
const parsed = parseSync(file, source);
if (parsed.errors.length) throw new Error(parsed.errors.map((e) => e.message).join('\n'));

const snake = (s) =>
  s
    .replace(/([a-z0-9])([A-Z])/g, '$1_$2')
    .replace(/-/g, '_')
    .toLowerCase();
const str = (s) =>
  JSON.stringify(s)
    .replace(/\\u([0-9a-fA-F]{4})/g, '\\u{$1}')
    .replace(/\\[bf]/g, '');
const src = (n) => source.slice(n.start, n.end).replace(/\s+/g, ' ');
const todo = (n) => `todo!(${str(src(n))})`;
const ATTRS = {
  className: 'class',
  htmlFor: 'for',
  tabIndex: 'tabindex',
  autoComplete: 'autocomplete',
  srcSet: 'srcset',
  dateTime: 'datetime',
  colSpan: 'colspan',
  rowSpan: 'rowspan',
  readOnly: 'readonly',
  strokeWidth: 'stroke-width',
  strokeLinecap: 'stroke-linecap',
  strokeLinejoin: 'stroke-linejoin',
  textAnchor: 'text-anchor',
};

const icons = new Set();
/** `t` functions in scope: local name → namespace. */
let translators = new Map();

for (const node of parsed.program.body) {
  if (node.type === 'ImportDeclaration' && node.source.value === 'lucide-react')
    for (const s of node.specifiers) icons.add(s.local.name);
}

const unwrap = (n) => {
  while (n && /^(ParenthesizedExpression|TSAsExpression|TSNonNullExpression|TSSatisfiesExpression)$/.test(n.type))
    n = n.expression;
  return n;
};
const isMarkup = (n) => {
  n = unwrap(n);
  if (!n) return false;
  if (n.type === 'JSXElement' || n.type === 'JSXFragment') return true;
  if (n.type === 'ConditionalExpression') return isMarkup(n.consequent) || isMarkup(n.alternate);
  if (n.type === 'LogicalExpression') return isMarkup(n.right);
  return false;
};

function tCall(n) {
  if (n.callee.type !== 'Identifier' || !translators.has(n.callee.name)) return null;
  const [key, options] = n.arguments;
  if (key?.type !== 'Literal') return null;
  const props = new Map(
    (options?.properties ?? [])
      .filter((p) => p.type === 'Property')
      .map((p) => [p.key.name ?? p.key.value, unwrap(p.value)]),
  );
  const text = (p) =>
    p?.type === 'Literal'
      ? p.value
      : p?.type === 'TemplateLiteral' && !p.expressions.length
        ? p.quasis[0].value.cooked
        : null;
  const t = snake(n.callee.name);
  const args = [...props].filter(([k]) => k !== 'defaultValue' && !k.startsWith('defaultValue_'));
  const vars = args.map(([k, v]) => `(${str(k)}, ${expr(v)})`).join(', ');
  if (props.has('defaultValue_one') || props.has('defaultValue_other')) {
    const other = text(props.get('defaultValue_other') ?? props.get('defaultValue'));
    return `${t}.count(${str(key.value)}, ${str(text(props.get('defaultValue_one')) ?? other)}, ${str(other)}, ${expr(props.get('count'))}, &[${vars}])`;
  }
  const value = text(props.get('defaultValue'));
  if (value === null) return null;
  return args.length
    ? `${t}.with(${str(key.value)}, ${str(value)}, &[${vars}])`
    : `${t}.s(${str(key.value)}, ${str(value)})`;
}

function expr(n) {
  n = unwrap(n);
  if (!n) return '()';
  if (isMarkup(n) && (n.type === 'JSXElement' || n.type === 'JSXFragment')) return `view! { ${jsx(n)} }`;
  switch (n.type) {
    case 'Literal':
      return typeof n.value === 'string' ? str(n.value) : n.value === null ? '()' : String(n.value);
    case 'TemplateLiteral': {
      const parts = n.quasis.map(
        (q, i) => q.value.cooked.replace(/[{}]/g, '$&$&') + (i < n.expressions.length ? '{}' : ''),
      );
      return n.expressions.length
        ? `format!(${str(parts.join(''))}, ${n.expressions.map(expr).join(', ')})`
        : str(n.quasis[0].value.cooked);
    }
    case 'Identifier':
      return n.name === 'undefined' ? 'None' : snake(n.name);
    case 'MemberExpression':
      return n.computed
        ? todo(n)
        : `${expr(n.object)}.${n.property.name === 'length' ? 'len()' : snake(n.property.name)}`;
    case 'CallExpression': {
      const translated = tCall(n);
      if (translated) return translated;
      if (
        n.callee.type === 'MemberExpression' &&
        n.callee.property.name === 'map' &&
        n.arguments[0]?.type === 'ArrowFunctionExpression'
      ) {
        const fn = n.arguments[0];
        const names = fn.params.map((p) => (p.type === 'Identifier' ? snake(p.name) : todo(p)));
        const body = fn.body.type === 'BlockStatement' ? todo(fn.body) : expr(fn.body);
        return names.length > 1
          ? `${expr(n.callee.object)}.iter().enumerate().map(|(${names[1]}, ${names[0]})| ${body}).collect_view()`
          : `${expr(n.callee.object)}.iter().map(|${names[0]}| ${body}).collect_view()`;
      }
      return todo(n);
    }
    case 'LogicalExpression':
      if (n.operator === '&&' && isMarkup(n.right)) return `${condition(n.left)}.then(|| ${expr(n.right)})`;
      return todo(n);
    case 'ConditionalExpression': {
      const none = (x) => unwrap(x).type === 'Literal' && unwrap(x).value === null;
      if (none(n.alternate)) return `${condition(n.test)}.then(|| ${expr(n.consequent)})`;
      const either = isMarkup(n);
      const [a, b] = [expr(n.consequent), expr(n.alternate)];
      return either
        ? `if ${condition(n.test)} { Either::Left(${a}) } else { Either::Right(${b}) }`
        : `if ${condition(n.test)} { ${a} } else { ${b} }`;
    }
    case 'ArrayExpression': {
      const mixed = n.elements.some(isMarkup);
      return `vec![${n.elements.map((e) => `${expr(e)}${mixed ? '.into_any()' : ''}`).join(', ')}]`;
    }
    default:
      return todo(n);
  }
}
function condition(n) {
  n = unwrap(n);
  if (n.type === 'UnaryExpression' && n.operator === '!') return `!${condition(n.argument)}`;
  if (n.type === 'Identifier' || n.type === 'MemberExpression') return expr(n);
  if (n.type === 'BinaryExpression')
    return `(${expr(n.left)} ${n.operator.replace('===', '==').replace('!==', '!=')} ${expr(n.right)})`;
  return todo(n);
}

/** React's rule: lines are trimmed, blank ones dropped, the rest joined by one space. */
function jsxText(raw) {
  const lines = raw.split(/\r\n|\n|\r/);
  const last = lines.findLastIndex((l) => /[^ \t]/.test(l));
  let out = '';
  lines.forEach((line, i) => {
    let s = line.replace(/\t/g, ' ');
    if (i > 0) s = s.replace(/^ +/, '');
    if (i < lines.length - 1) s = s.replace(/ +$/, '');
    if (s) out += s + (i < last ? ' ' : '');
  });
  return out;
}
const entities = {
  ldquo: '“',
  rdquo: '”',
  lsquo: '‘',
  rsquo: '’',
  apos: "'",
  quot: '"',
  amp: '&',
  lt: '<',
  gt: '>',
  nbsp: '\u00a0',
  mdash: '—',
  ndash: '–',
  hellip: '…',
  middot: '·',
  times: '×',
  rarr: '→',
  larr: '←',
  copy: '©',
};
const decode = (s) =>
  s.replace(/&(#x[\da-f]+|#\d+|\w+);/gi, (all, e) =>
    e[0] === '#'
      ? String.fromCodePoint(/x/i.test(e[1]) ? parseInt(e.slice(2), 16) : +e.slice(1))
      : (entities[e] ?? all),
  );

function attribute(a, component) {
  if (a.type === 'JSXSpreadAttribute') return `/* TODO spread: ${src(a)} */`;
  const raw = a.name.type === 'JSXNamespacedName' ? `${a.name.namespace.name}:${a.name.name.name}` : a.name.name;
  if (raw === 'key') return '';
  if (/^on[A-Z]/.test(raw)) return `on:${raw.slice(2).toLowerCase()}=move |_| ${todo(a.value)}`;
  const name = ATTRS[raw] ?? (component ? snake(raw) : raw);
  const aria = /^(aria|data)-/.test(raw) || raw === 'draggable';
  if (a.value === null) return `${name}=${aria ? '"true"' : 'true'}`;
  if (a.value.type === 'Literal') return `${name}=${str(decode(a.value.value))}`;
  const value = unwrap(a.value.expression);
  if (raw === 'style' && value.type === 'ObjectExpression') return `style=${todo(value)}`;
  if (value.type === 'Literal' && !component) return `${name}="${value.value}"`;
  const e = expr(value);
  return `${name}=${/^[\w.]+$/.test(e) || e.startsWith('"') ? e : `{${e}}`}`;
}

function children(nodes) {
  return nodes
    .map((c) => {
      if (c.type === 'JSXText') {
        const text = decode(jsxText(c.raw ?? c.value));
        return text ? `{${str(text)}}` : '';
      }
      if (c.type === 'JSXExpressionContainer')
        return c.expression.type === 'JSXEmptyExpression' ? '' : `{${expr(c.expression)}}`;
      return jsx(c);
    })
    .filter(Boolean)
    .join('\n');
}

function jsx(n) {
  if (n.type === 'JSXFragment') return `<>${children(n.children)}</>`;
  const open = n.openingElement;
  const tag = src(open.name);
  if (icons.has(tag)) {
    const cls = open.attributes.find((a) => a.name?.name === 'className');
    const value = cls ? (cls.value.type === 'Literal' ? str(cls.value.value) : expr(cls.value.expression)) : '""';
    return `{icon(Icon::${tag}, ${value})}`;
  }
  const component = /^[A-Z]/.test(tag);
  const attrs = open.attributes
    .map((a) => attribute(a, component))
    .filter(Boolean)
    .join(' ');
  const head = `<${tag}${attrs ? ` ${attrs}` : ''}`;
  if (open.selfClosing) return `${head}/>`;
  return `${head}>\n${children(n.children)}\n</${tag}>`;
}

function component(name, fn) {
  if (only.length && !only.includes(name)) return;
  translators = new Map();
  const out = [];
  const statements =
    fn.body.type === 'BlockStatement' ? fn.body.body : [{ type: 'ReturnStatement', argument: fn.body }];
  let hasMarkup = false;
  for (const s of statements) {
    if (s.type === 'ReturnStatement') {
      hasMarkup ||= isMarkup(s.argument);
      out.push(expr(s.argument));
      continue;
    }
    const d = s.type === 'VariableDeclaration' && s.declarations.length === 1 ? s.declarations[0] : null;
    if (
      d?.init?.type === 'CallExpression' &&
      d.init.callee.name === 'useTranslation' &&
      d.id.type === 'ObjectPattern'
    ) {
      const prop = d.id.properties.find((p) => p.key?.name === 't');
      const local = prop?.value.name ?? 't';
      const ns = d.init.arguments[0]?.value ?? 'common';
      translators.set(local, ns);
      out.push(`let ${snake(local)} = use_t(${str(ns)});`);
    } else out.push(`// TODO ${src(s)}`);
  }
  if (!hasMarkup) return;
  const params =
    fn.params[0]?.type === 'ObjectPattern'
      ? fn.params[0].properties.map(
          (p) =>
            `${snake(p.key?.name ?? p.argument?.name ?? '?')}: ${p.key?.name === 'children' ? 'Children' : "&'static str"}`,
        )
      : [];
  console.log(`#[component]\npub fn ${name}(${params.join(', ')}) -> impl IntoView {\n${out.join('\n')}\n}\n`);
}

for (let node of parsed.program.body) {
  if (/^Export(Named|Default)Declaration$/.test(node.type)) node = node.declaration ?? node;
  if (node.type === 'FunctionDeclaration' && node.body) component(node.id?.name ?? 'Component', node);
  if (node.type === 'VariableDeclaration')
    for (const d of node.declarations) {
      const init = unwrap(d.init);
      if (init && /^(Arrow)?FunctionExpression$/.test(init.type)) component(d.id.name, init);
    }
}

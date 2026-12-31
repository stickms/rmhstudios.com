/** Files read, asked about and edited: KeyValues, the scheme and where panels stand. */
import { kvAddBlock, kvRemove, kvRename, kvSet } from '@/lib/tf2-hud/kv/edit';
import { parseKv } from '@/lib/tf2-hud/kv/parse';
import { propsOf } from '@/lib/tf2-hud/kv/props';
import { kvChildren, kvPathOf, kvRange, kvWalk } from '@/lib/tf2-hud/kv/query';
import type { KvNode } from '@/lib/tf2-hud/kv/types';
import { layoutRect } from '@/lib/tf2-hud/layout/geometry';
import { growSize, shiftPosition } from '@/lib/tf2-hud/layout/inverse';
import { COND_ENVS, type CondEnvName } from '@/lib/tf2-hud/scheme/cond';
import { describeFont, listSchemeColors } from '@/lib/tf2-hud/scheme/inspect';
import { parseScheme, pickFont } from '@/lib/tf2-hud/scheme/scheme';
import type { Case } from '../../../../scripts/web-rs/compare';
import { FILES, PANELS, base, dice } from './base';

export const KEPT = 300;
/** What is broken or edited is in the question, so it is small. */
const SMALL = FILES.filter((path) => base(path)!.length < 1200);
const ENVS = Object.keys(COND_ENVS) as CondEnvName[];
/** Where the Rust side counts bytes. */
const bytes = (text: string, at: number) => Buffer.byteLength(text.slice(0, at));

function tree(node: KvNode, text: string): unknown {
  const { start, end } = kvRange(node);
  return [
    node.key.text,
    node.value?.text ?? null,
    node.cond?.text ?? null,
    bytes(text, start),
    bytes(text, end),
    node.children?.map((child) => tree(child, text)) ?? null,
  ];
}

/** A file with a few things done to it that nobody should. */
function broken(text: string, seed: number): string {
  const d = dice(seed);
  for (let i = d.upTo(4); i >= 0; i--) {
    const at = d.upTo(text.length + 1);
    const cut = d.next() < 0.5 ? d.upTo(12) : 0;
    text =
      text.slice(0, at) +
      d.pick(['{', '}', '"', '[$X360]', '\\', '//', '\r\n', ' a ', '[!$WIN32', '']) +
      text.slice(at + cut);
  }
  return text;
}

function read(text: string, env: CondEnvName, minmode: boolean) {
  const doc = parseKv(text);
  const opts = { env: COND_ENVS[env], minmode };
  const props: unknown[] = [];
  const screen = { x: 0, y: 0, w: 1706, h: 960 };
  kvWalk(doc, (node) => {
    if (!node.children) return;
    const own = propsOf(node, opts);
    const rect = layoutRect({ props: own, parent: screen, scale: 2, sibling: { x: 10, y: 20, w: 31, h: 41 } });
    props.push([own.keys().map((key) => [key, own.get(key)]), rect, own.num('zpos', -1), own.bool('visible', true)]);
  });
  return {
    roots: doc.roots.map((node) => tree(node, text)),
    problems: doc.diagnostics.map((d) => [
      d.severity === 'warning',
      d.message,
      d.line,
      d.column,
      bytes(text, d.offset),
    ]),
    props,
  };
}

export function* cases(count: number): Generator<Case> {
  for (let i = 0; i < count; i++) {
    const d = dice(i * 7919 + 13);
    const file = i % 3 === 0 || i % 5 === 0 ? d.pick(SMALL) : i % 2 ? d.pick(PANELS) : d.pick(FILES);
    const env = d.pick(ENVS);
    const original = base(file)!;
    if (i % 25 === 0) {
      const scheme = d.pick(['resource/clientscheme.res', 'resource/sourcescheme.res', 'resource/gamemenu.res']);
      const text = base(scheme) ?? '';
      const height = d.pick([480, 600, 720, 1080, 1440]);
      const read = parseScheme(text, COND_ENVS[env]);
      const names = [...read.fonts.keys()];
      yield {
        ask: { scheme, env, height },
        got: {
          read: {
            ...read,
            ...Object.fromEntries(
              Object.entries(read).flatMap(([k, v]) => (v instanceof Map ? [[k, Object.fromEntries(v)]] : [])),
            ),
          },
          fonts: names.map((name) => [pickFont(read, name, height) ?? null, describeFont(read, name, height)]),
          colors: [listSchemeColors(read), listSchemeColors(read, 'base')].map((all) =>
            all.map((c) => [c.name, c.raw, c.rgba ?? null, c.alias]),
          ),
        },
      };
      continue;
    }
    const text = i % 3 ? original : broken(original, i);
    if (i % 5 === 0) {
      // An edit at a path of the file, or beside one.
      const paths: string[][] = [];
      kvWalk(parseKv(text), (node) => void paths.push(kvPathOf(node)));
      const path = paths.length ? [...d.pick(paths)] : ['a'];
      if (d.next() < 0.4) path.push('new', 'key');
      if (d.next() < 0.3) path[path.length - 1] = path[path.length - 1]!.toUpperCase();
      const value = d.pick(['1', 'c-50', 'a "b" \\c', '', '[$X]', 'é']);
      const e = { env: COND_ENVS[env] };
      const by = d.upTo(400) / 7 - 20;
      const top = kvChildren(parseKv(text))[0]?.key.text ?? '';
      yield {
        ask: { text, path, value, env, by, top },
        got: [
          kvSet(text, path, value, e),
          kvSet(text, path, value),
          kvRemove(text, path, e),
          kvRename(text, path, value),
          kvAddBlock(text, path.slice(0, -1), value, { ControlName: 'Label', x: value }),
          ...['r120', 'c-40', '7', 'cs-0.5', 'c-34+273', 'f20', 'junk', '.5', ' R-3-2-1', value].flatMap((raw) => [
            shiftPosition(raw, by),
            growSize(raw, by),
          ]),
        ],
      };
      continue;
    }
    const minmode = d.next() < 0.3;
    yield { ask: text === original ? { file, env, minmode } : { text, env, minmode }, got: read(text, env, minmode) };
  }
}

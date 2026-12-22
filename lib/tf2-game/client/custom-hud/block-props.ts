import { activeEntries, propsOf, type Props } from '@/lib/tf2-hud/kv/props';
import type { KvNode } from '@/lib/tf2-hud/kv/types';
import { parseCached } from '@/lib/tf2-hud/scene/build';
import type { SceneSource } from './scene';

/** The props of a block by its name below the file's top block (first match, any depth). */
export function blockProps(text: string, source: Pick<SceneSource, 'env' | 'minmode'>, name: string): Props | undefined {
  const top = parseCached(text).roots.find((n) => n.children);
  const want = name.toLowerCase();
  const find = (entries: readonly KvNode[]): KvNode | undefined => {
    for (const e of entries) {
      if (!e.children) continue;
      if (e.key.text.toLowerCase() === want) return e;
      const hit = find(activeEntries(e, source.env));
      if (hit) return hit;
    }
    return undefined;
  };
  const block = top?.children ? find(activeEntries(top, source.env)) : undefined;
  return block
    ? propsOf(block, {
        env: source.env,
        minmode: source.minmode,
      })
    : undefined;
}

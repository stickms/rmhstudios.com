/**
 * What the running game reads of a HUD that is being typed. Half a line — a quote not closed yet — makes
 * the rest of a file part of one string, and the game would throw the whole panel off the screen until the
 * line is finished. So a file that has more syntax errors than when it last read well keeps that version
 * in the game, and the editor says which files are waiting.
 */

import { parseKv } from '@/lib/tf2-hud/kv/parse';
import type { LoadedHud } from './source';

type Overlay = LoadedHud['overlay'];
type Content = Overlay extends ReadonlyMap<string, infer V> ? V : never;

const errorsIn = (text: string): number => parseKv(text).diagnostics.filter((d) => d.severity === 'error').length;

export class LiveOverlay {
  /** Each text file as it last read well, and how many errors it had (Valve's own files are not spotless). */
  private good = new Map<string, { content: Content; errors: number }>();
  /** The base file's text, for a file edited for the first time. */
  constructor(private readonly baseText: (path: string) => string | undefined) {}

  /** The overlay for the game, and the files it holds back. */
  take(overlay: Overlay): { overlay: Overlay; waiting: string[] } {
    let out: Map<string, Content> | null = null;
    const waiting: string[] = [];
    for (const [path, content] of overlay) {
      if (!content || content.kind !== 'text' || !/\.res$/i.test(path)) continue;
      const known = this.good.get(path);
      if (known?.content === content) continue;
      const errors = errorsIn(content.text);
      const base = known ? undefined : this.baseText(path);
      const limit = known?.errors ?? (base === undefined ? Infinity : errorsIn(base));
      if (errors <= limit) {
        this.good.set(path, { content, errors });
        continue;
      }
      waiting.push(path);
      out ??= new Map(overlay);
      if (known) out.set(path, known.content);
      else out.delete(path);
    }
    // A file dropped from the HUD is the base's again.
    for (const path of this.good.keys()) if (!overlay.has(path)) this.good.delete(path);
    return { overlay: out ?? overlay, waiting };
  }

  /** Another project was opened. */
  reset(): void {
    this.good.clear();
  }
}

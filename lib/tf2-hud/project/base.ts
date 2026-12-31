/**
 * Lazy access to the vendored "TF2 Default" base HUD.
 *
 * Only `manifest.json` is fetched up front; each file is fetched the first time
 * something needs it (a panel the preview draws, a file the author opens, a
 * diff). Concurrent requests for the same file share one fetch.
 */

import { fetchFile } from '@/lib/core/fetch-file';
import { decodeUtf8 } from '../util/sha1';
import type { BaseIndex } from './types';

export interface BaseLoader {
  manifest(): Promise<unknown>;
  /** `sha1`: its content as the manifest names it, so a browser can keep it for good. */
  file(path: string, sha1?: string): Promise<Uint8Array>;
  /** A file the manifest lacks, from the copy that ships with the site; undefined when that lacks it too. */
  bundled?(path: string): Promise<Uint8Array | undefined>;
}

export const BASE_URL = '/tf2-hud/base';
/** Base files synced from the game itself (`scripts/tf2-assets`); absent until a sync has run. */
export const LIVE_BASE_URL = '/api/tf2-hud/base';

const encodePath = (path: string): string => path.split('/').map(encodeURIComponent).join('/');

// The manifest and the files must come from the same copy, so whichever one
// answers for the manifest also serves every file.
let root: Promise<string> | undefined;
function baseRoot(): Promise<string> {
  root ??= fetchFile(`${LIVE_BASE_URL}/manifest.json`)
    .then((res) => (res.ok ? LIVE_BASE_URL : BASE_URL))
    .catch(() => BASE_URL);
  return root;
}

export const browserLoader: BaseLoader = {
  async manifest() {
    const res = await fetchFile(`${await baseRoot()}/manifest.json`);
    if (!res.ok) throw new Error(`Base manifest failed (${res.status})`);
    return res.json();
  },
  async file(path, sha1) {
    const from = await baseRoot();
    const res = await fetchFile(
      `${from}/${encodePath(path)}${sha1 && from === LIVE_BASE_URL ? `?v=${sha1.slice(0, 12)}` : ''}`,
    );
    if (!res.ok) throw new Error(`Base file ${path} failed (${res.status})`);
    return new Uint8Array(await res.arrayBuffer());
  },
  async bundled(path) {
    if ((await baseRoot()) === BASE_URL) return undefined;
    const res = await fetch(`${BASE_URL}/${encodePath(path)}`);
    return res.ok ? new Uint8Array(await res.arrayBuffer()) : undefined;
  },
};

/**
 * The shapes HUD backgrounds are cut to (`assets/distance-field.ts`). Syncs before hud.py version 4 left
 * them out, so they may have to come from the bundled copy.
 */
const SHAPE_MASK = /^materials\/(hud\/\w*_(mask|area|competitive_bg)\w*|vgui\/message_dialog_mask)\.vtf$/;

export function parseManifest(raw: unknown): BaseIndex {
  const m = raw as {
    version?: number;
    source?: BaseIndex['source'];
    files?: [string, number, string][];
  };
  if (!m || !Array.isArray(m.files) || !m.source) throw new Error('Malformed base manifest');
  return {
    version: m.version ?? 2,
    source: m.source,
    files: new Map(
      m.files.map(([path, size, sha1]) => [
        path,
        {
          size,
          sha1,
        },
      ]),
    ),
  };
}

const CONCURRENCY = 8;

export class BaseCache {
  index: BaseIndex | undefined;
  private bytes = new Map<string, Uint8Array>();
  private texts = new Map<string, string>();
  private inflight = new Map<string, Promise<void>>();
  private masks = new Map<string, Promise<void>>();
  private indexPromise: Promise<BaseIndex> | undefined;

  constructor(private readonly loader: BaseLoader = browserLoader) {}

  loadIndex(): Promise<BaseIndex> {
    this.indexPromise ??= this.loader.manifest().then((raw) => {
      this.index = parseManifest(raw);
      return this.index;
    });
    // One that failed is asked for again by the next reader.
    this.indexPromise.catch(() => (this.indexPromise = undefined));
    return this.indexPromise;
  }

  has(path: string): boolean {
    return this.index?.files.has(path) ?? false;
  }

  getBytes(path: string): Uint8Array | undefined {
    return this.bytes.get(path);
  }

  getText(path: string): string | undefined {
    const cached = this.texts.get(path);
    if (cached !== undefined) return cached;
    const b = this.bytes.get(path);
    if (!b) return undefined;
    const t = decodeUtf8(b);
    this.texts.set(path, t);
    return t;
  }

  private fetchOne(path: string): Promise<void> {
    let p = this.inflight.get(path);
    if (!p) {
      p = this.loader
        .file(path, this.index?.files.get(path)?.sha1)
        .then((b) => {
          this.bytes.set(path, b);
        })
        .finally(() => this.inflight.delete(path));
      this.inflight.set(path, p);
    }
    return p;
  }

  /** A shape mask the synced copy lacks, asked for once. */
  private fetchMask(path: string): Promise<void> {
    let p = this.masks.get(path);
    if (!p) {
      p = (this.loader.bundled?.(path) ?? Promise.resolve(undefined)).then(
        (b) => void (b && this.bytes.set(path, b)),
        () => {},
      );
      this.masks.set(path, p);
    }
    return p;
  }

  /**
   * Fetch every listed base file that is not cached yet (unknown paths are skipped). One that fails does not hold
   * back the others: it is thrown once they are done.
   */
  async ensure(paths: readonly string[]): Promise<void> {
    await this.loadIndex();
    const todo = [...new Set(paths)].filter((p) => this.has(p) && !this.bytes.has(p));
    await Promise.all(paths.filter((p) => !this.has(p) && SHAPE_MASK.test(p)).map((p) => this.fetchMask(p)));
    let next = 0;
    const failed: unknown[] = [];
    const worker = async () => {
      while (next < todo.length) await this.fetchOne(todo[next++]).catch((error: unknown) => failed.push(error));
    };
    await Promise.all(
      Array.from(
        {
          length: Math.min(CONCURRENCY, todo.length),
        },
        worker,
      ),
    );
    if (failed.length) throw failed[0];
  }
}

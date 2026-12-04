/**
 * A recording stand-in for the engine's `FamilyContext`, for the floor families' node tests (jsdom is not installed):
 * planes that are small fake SVG nodes in per-layer lists (so creation order and attribute writes can be asserted),
 * `share`/`read`, and a `FrameContext` builder over the real ribbon geometry.
 */
import { geometry } from '../geometry';
import type {
  Band,
  Camera,
  DocRect,
  DrawingPlane,
  DrawingPlaneSpec,
  FamilyContext,
  FrameContext,
  LayerId,
  Strip,
  Viewport,
} from '../types';

export class FakeNode {
  readonly attrs = new Map<string, string>();
  readonly children: FakeNode[] = [];
  parentNode: FakeNode | null = null;
  readonly style: Record<string, string> = {};
  writes = 0;
  constructor(
    readonly name: string,
    readonly ownerDocument: FakeDoc,
  ) {}
  setAttribute(k: string, v: string): void {
    this.writes += 1;
    this.attrs.set(k, v);
  }
  getAttribute(k: string): string | null {
    return this.attrs.get(k) ?? null;
  }
  appendChild(n: FakeNode): FakeNode {
    if (n.parentNode) n.parentNode.removeChild(n);
    n.parentNode = this;
    this.children.push(n);
    return n;
  }
  removeChild(n: FakeNode): FakeNode {
    const i = this.children.indexOf(n);
    if (i >= 0) this.children.splice(i, 1);
    n.parentNode = null;
    return n;
  }
  get firstChild(): FakeNode | null {
    return this.children[0] ?? null;
  }
  find(name: string): FakeNode[] {
    return this.children.flatMap((c) => (c.name === name ? [c, ...c.find(name)] : c.find(name)));
  }
}

export class FakeDoc {
  createElementNS(_ns: string, name: string): FakeNode {
    return new FakeNode(name, this);
  }
}

export interface FakePlane extends DrawingPlane {
  readonly node: FakeNode;
  readonly layer: LayerId;
  removed: boolean;
}

export interface FakeCtx extends FamilyContext {
  planes: FakePlane[];
  layers: Record<LayerId, FakeNode>;
  shared: Map<string, unknown>;
  requests: string[];
  measured: Array<() => void>;
  emit(ev: 'layout' | 'theme' | 'tier'): void;
}

export function makeCtx(): FakeCtx {
  const doc = new FakeDoc();
  const layers = {
    floor: new FakeNode('div', doc),
    under: new FakeNode('div', doc),
    margin: new FakeNode('div', doc),
    over: new FakeNode('div', doc),
    hud: new FakeNode('div', doc),
  } satisfies Record<LayerId, FakeNode>;
  const planes: FakePlane[] = [];
  const shared = new Map<string, unknown>();
  const listeners = new Map<string, Set<() => void>>();
  const requests: string[] = [];
  const measured: Array<() => void> = [];
  const ctx = {
    planes,
    layers,
    shared,
    requests,
    measured,
    emit(ev: string) {
      for (const fn of listeners.get(ev) ?? []) fn();
    },
    plane(spec: DrawingPlaneSpec): DrawingPlane {
      const node = new FakeNode('svg', doc);
      layers[spec.layer].appendChild(node);
      const rec = {
        node,
        layer: spec.layer,
        removed: false,
        el: node as unknown as SVGSVGElement,
        ctx2d: null,
        rect: { ...spec.rect },
        setPose() {},
        setRect(r: DocRect) {
          rec.rect = { ...r };
        },
        remove() {
          rec.removed = true;
          layers[spec.layer].removeChild(node);
        },
      } as FakePlane;
      planes.push(rec);
      return rec;
    },
    margins: { reserve: () => null },
    hit: { add: () => () => {} },
    keepOut: { add: () => () => {} },
    request(ch: string) {
      requests.push(ch);
    },
    labels: {},
    format: { number: (n: number) => String(n) },
    on(ev: string, fn: () => void) {
      let set = listeners.get(ev);
      if (!set) listeners.set(ev, (set = new Set()));
      set.add(fn);
      return () => set.delete(fn);
    },
    share(key: string, value: unknown) {
      if (value === undefined) shared.delete(key);
      else shared.set(key, value);
    },
    read(key: string) {
      return shared.get(key);
    },
    state: () => 'active',
    measure(fn: () => void) {
      measured.push(fn);
    },
    child: () => null,
  };
  return ctx as unknown as FakeCtx;
}

export const desktop: Viewport = { w: 1280, h: 800, dpr: 1, scrollY: 3000, coarse: false, rtl: false, phone: false };
export const stripDesktop: Strip = { left: 260, right: 900, top: 0, bottom: 12000 };

export const INK = {
  text: 'ink-text',
  muted: 'ink-muted',
  border: 'ink-border',
  bg: 'ink-bg',
  subtle: 'ink-subtle',
  sans: 'sans',
  mono: 'mono',
};

export function frame(over: Partial<FrameContext> & { vp?: Viewport; progress?: number } = {}): FrameContext {
  const vp = over.vp ?? desktop;
  const cam: Camera = over.cam ?? geometry.camera(vp, over.progress ?? 1);
  return {
    now: 0,
    dt: 16,
    time: 0,
    vp,
    cam,
    geometry,
    strip: stripDesktop,
    planes: [],
    bands: [] as Band[],
    ink: INK,
    tier: 3,
    ambient: true,
    ...over,
  };
}

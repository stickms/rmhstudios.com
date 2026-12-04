/**
 * A synthetic family context and frame for the margin marks' tests (jsdom is not installed): recording drawing planes
 * made of the flyover's own fake DOM, and a margin that grants what the test says it grants.
 */
import { FakeDocument, FakeElement } from './fake-dom';
import { flatGeometry } from '../geometry';
import type {
  Band,
  DocRect,
  DrawingPlane,
  DrawingPlaneSpec,
  FamilyContext,
  FrameContext,
  MarginRequest,
  MarginSlot,
  Plane,
  PlaneKind,
  Viewport,
} from '../types';

class SvgEl extends FakeElement {
  replaceChildren(): void {
    for (const n of [...this.childNodes]) n.parentElement = null;
    this.childNodes.length = 0;
  }
}

/** The guard asks for every match of a selector (`querySelectorAll`); the shared fake document has only the element's. */
export class MarkDocument extends FakeDocument {
  querySelectorAll(selector: string): FakeElement[] {
    return this.documentElement.querySelectorAll(selector);
  }
}

export interface MadePlane extends DrawingPlane {
  spec: DrawingPlaneSpec;
  removed: boolean;
  svg: SvgEl;
}
export interface Made {
  planes: MadePlane[];
  requests: MarginRequest[];
  slots: Array<MarginSlot & { released: boolean }>;
}

export const desktop: Viewport = { w: 1280, h: 800, dpr: 1, scrollY: 0, coarse: false, rtl: false, phone: false };
export const phoneVp: Viewport = { w: 390, h: 844, dpr: 2, scrollY: 0, coarse: true, rtl: false, phone: true };

export interface FakeOptions {
  /** Decide a request: a rect to grant, or null. Default: a lane left of x=300 (start) or right of x=900 (end). */
  grant?(req: MarginRequest): { side: 'start' | 'end'; rect: DocRect } | null;
  labels?: Record<string, string>;
  format?(n: number): string;
}

export function defaultGrant(req: MarginRequest): { side: 'start' | 'end'; rect: DocRect } | null {
  const side = req.side === 'either' ? 'start' : req.side;
  const x = side === 'start' ? 300 - req.w : 900;
  return { side, rect: { x, y: req.y, w: req.w, h: req.h } };
}

export function fakeContext(opts: FakeOptions = {}): { ctx: FamilyContext; made: Made; doc: MarkDocument } {
  const doc = new MarkDocument();
  const made: Made = { planes: [], requests: [], slots: [] };
  const grant = opts.grant ?? defaultGrant;
  const ctx = {
    plane(spec: DrawingPlaneSpec): DrawingPlane {
      const svg = new SvgEl('svg', doc);
      const rec: MadePlane = {
        el: svg as unknown as SVGSVGElement,
        ctx2d: null,
        rect: { ...spec.rect },
        spec,
        removed: false,
        svg,
        setPose() {},
        setRect(r) {
          rec.rect = { ...r };
        },
        remove() {
          rec.removed = true;
          svg.remove();
        },
      };
      made.planes.push(rec);
      return rec;
    },
    margins: {
      reserve(req: MarginRequest): MarginSlot | null {
        made.requests.push(req);
        const g = grant(req);
        if (!g) return null;
        const slot = {
          side: g.side,
          rect: g.rect,
          released: false,
          release() {
            slot.released = true;
          },
        };
        made.slots.push(slot);
        return slot;
      },
    },
    hit: { add: () => () => undefined },
    keepOut: { add: () => () => undefined },
    request() {},
    labels: opts.labels ?? { 'rulers-since-top': 'Top' },
    format: { number: opts.format ?? ((n: number) => String(n)) },
    on: () => () => undefined,
    share() {},
    read: () => undefined,
    state: () => 'active' as const,
    measure: (fn: () => void) => fn(),
    child: () => null,
  } as unknown as FamilyContext;
  return { ctx, made, doc };
}

export function row(id: number, y: number, label: string | undefined, h = 120, kind: PlaneKind = 'row'): Plane {
  const el = {
    get textContent(): string {
      throw new Error('a family read a row element');
    },
  };
  const meta: { label?: string; time?: number; interactive: boolean } = { interactive: false };
  if (label !== undefined) meta.label = label;
  return {
    id,
    el: el as unknown as HTMLElement,
    kind,
    rect: { x: 300, y, w: 600, h },
    pose: { lift: 0, stand: 0, yaw: 0, raise: 0 },
    band: -1,
    meta,
  };
}

export function frame(over: Partial<FrameContext> & { planes?: readonly Plane[] } = {}): FrameContext {
  const vp = over.vp ?? desktop;
  return {
    now: 0,
    dt: 16,
    time: 0,
    vp,
    cam: flatGeometry.camera(vp, 1),
    geometry: flatGeometry,
    strip: { left: 300, right: 900, top: 100, bottom: 5000 },
    planes: [],
    bands: [] as Band[],
    ink: { text: '', muted: '', border: '', bg: '', subtle: '', sans: '', mono: '' },
    tier: 1,
    ambient: false,
    ...over,
  };
}

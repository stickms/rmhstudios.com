/**
 * Paints a menu's scene with its 3D models where the file has them. The flat panels between two models are
 * painted once each into a picture of their own, so a frame of a moving model costs that model and a few
 * copies, not the whole menu.
 */

import type { ImageStore } from '@/lib/tf2-hud/assets/images';
import { paintScene } from '@/lib/tf2-hud/scene/paint';
import type { DynamicOp, ModelSpec, PanelNode, Scene } from '@/lib/tf2-hud/scene/types';
import type { ModelView, PanelShow } from './panel-stage';

type MakeView = (spec: ModelSpec, changed: () => void) => ModelView;

/** What each model panel shows, by its lower-case name; a panel with a model of its own needs no entry. */
export type PanelShows = Readonly<Record<string, PanelShow | undefined>>;

interface ModelLayer {
  node: PanelNode;
  spec: ModelSpec;
  view: ModelView;
}
type Layer = HTMLCanvasElement | ModelLayer;

const specOf = (n: PanelNode): ModelSpec | undefined =>
  n.ops.find((o): o is DynamicOp => o.t === 'dynamic' && o.model !== undefined)?.model;

/** The panels of a scene that show a model now. */
export function modelNodes(scene: Scene, shows: PanelShows): PanelNode[] {
  return scene.nodes.filter((n) => {
    if (!n.shown || n.rect.w < 2 || n.rect.h < 2) return false;
    const spec = specOf(n);
    const show = shows[n.name.toLowerCase()];
    return !!spec && !!(show?.model ?? show?.player ?? spec.model);
  });
}

export interface PaintArgs {
  scene: Scene;
  images: ImageStore;
  shows: PanelShows;
  dpr: number;
}

export class ScenePainter {
  private layers: Layer[] = [];
  private readonly views = new Map<string, ModelView>();
  private args: PaintArgs | null = null;
  private frame = 0;
  private last = 0;

  constructor(
    private readonly canvas: HTMLCanvasElement,
    /** Asked again on each change: the visitor may stop motion while a menu is open. */
    private readonly still: () => boolean,
    /** The panels whose model is not to be had, by lower-case name, when that changes. */
    private readonly onMissing?: (names: ReadonlySet<string>) => void,
  ) {}

  /** Paints the scene; `make` (panel-stage.ts, once it has loaded) draws the models in it. */
  paint(args: PaintArgs, make: MakeView | null): void {
    this.args = args;
    const models = make ? modelNodes(args.scene, args.shows) : [];
    const kept = new Set<string>();
    this.layers = [];
    let flat: PanelNode[] = [];
    const flush = () => {
      if (flat.some((n) => n.shown && n.ops.length)) this.layers.push(this.picture(flat, this.layers.length));
      flat = [];
    };
    for (const n of args.scene.nodes) {
      if (!models.includes(n) || !make) {
        flat.push(n);
        continue;
      }
      flush();
      const spec = specOf(n)!;
      let view = this.views.get(n.id);
      if (!view) this.views.set(n.id, (view = make(spec, () => this.wake())));
      const show = args.shows[n.name.toLowerCase()] ?? {};
      view.set(spec, this.still() && show.player ? { ...show, player: { ...show.player, intro: undefined } } : show);
      kept.add(n.id);
      this.layers.push({ node: n, spec, view });
    }
    flush();
    for (const [id, view] of this.views)
      if (!kept.has(id)) {
        view.dispose();
        this.views.delete(id);
      }
    this.compose(0);
    this.wake();
  }

  private readonly pool: HTMLCanvasElement[] = [];

  /** The flat panels between two models. The only ones there are go straight on the menu's canvas. */
  private picture(nodes: PanelNode[], i: number): HTMLCanvasElement {
    const { scene, images, dpr } = this.args!;
    const c = (this.pool[i] ??= document.createElement('canvas'));
    const w = Math.max(1, Math.round(scene.screen.w * dpr));
    const h = Math.max(1, Math.round(scene.screen.h * dpr));
    if (c.width !== w || c.height !== h) {
      c.width = w;
      c.height = h;
    }
    const g = c.getContext('2d');
    if (g) {
      g.setTransform(1, 0, 0, 1, 0, 0);
      g.clearRect(0, 0, w, h);
      g.setTransform(dpr, 0, 0, dpr, 0, 0);
      // Avatars and lists are drawn by the page, and missing textures draw nothing.
      paintScene(g, { ...scene, nodes }, { images, skipDynamic: () => true, hideMissing: true });
    }
    return c;
  }

  private compose(dt: number): void {
    const args = this.args;
    if (!args) return;
    const { scene, dpr } = args;
    const w = Math.max(1, Math.round(scene.screen.w * dpr));
    const h = Math.max(1, Math.round(scene.screen.h * dpr));
    if (this.canvas.width !== w) this.canvas.width = w;
    if (this.canvas.height !== h) this.canvas.height = h;
    const g = this.canvas.getContext('2d');
    if (!g) return;
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, w, h);
    const missing = new Set<string>();
    for (const layer of this.layers) {
      if (!('view' in layer)) {
        g.drawImage(layer, 0, 0);
        continue;
      }
      const { rect, clip, alpha } = layer.node;
      const pw = Math.round(rect.w * dpr);
      const ph = Math.round(rect.h * dpr);
      g.save();
      if (alpha !== undefined) g.globalAlpha = alpha;
      const name = layer.node.name.toLowerCase();
      if (layer.view.missing) missing.add(name);
      if (clip) {
        g.beginPath();
        g.rect(clip.x * dpr, clip.y * dpr, clip.w * dpr, clip.h * dpr);
        g.clip();
      }
      const flat = layer.view.missing ? args.shows[name]?.fallback : undefined;
      const picture = flat && args.images.get(flat.image)?.bitmap;
      if (flat && picture) {
        const th = ph * flat.tall;
        const tw = (th * picture.width) / picture.height;
        g.drawImage(picture, (rect.x + rect.w / 2) * dpr - tw / 2, (rect.y + rect.h / 2) * dpr - th / 2, tw, th);
      }
      layer.view.draw(pw, ph, dt, (picture, top) =>
        g.drawImage(picture, 0, top, pw, ph, Math.round(rect.x * dpr), Math.round(rect.y * dpr), pw, ph),
      );
      g.restore();
    }
    const key = [...missing].sort().join();
    if (key !== this.missingKey) {
      this.missingKey = key;
      this.onMissing?.(missing);
    }
  }

  private missingKey = '';

  /** Draws until nothing moves. With motion stopped, one frame of where each model comes to rest. */
  private wake(): void {
    if (this.frame) return;
    this.last = 0;
    const tick = (now: number) => {
      this.frame = 0;
      const still = this.still();
      const dt = still ? 1e3 : this.last ? Math.min(0.1, (now - this.last) / 1000) : 0;
      this.last = now;
      const views = this.layers.filter((l): l is ModelLayer => 'view' in l);
      if (!views.some((l) => l.view.ready || l.view.missing)) return;
      this.compose(dt);
      if (!still && views.some((l) => l.view.moving)) this.frame = requestAnimationFrame(tick);
    };
    this.frame = requestAnimationFrame(tick);
  }

  dispose(): void {
    cancelAnimationFrame(this.frame);
    for (const v of this.views.values()) v.dispose();
    this.views.clear();
    this.layers = [];
    this.pool.length = 0;
  }
}

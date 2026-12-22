/**
 * The 3D models TF2's menus show: the medal on the main menu, the room and doors of team select, the class
 * on class select, the film screen behind the message of the day.
 *
 * One small renderer draws them all, whatever screen they are on, onto a canvas of its own that each
 * panel's picture is copied from: a browser keeps only a few WebGL contexts, and the match has one already.
 * It is made with the first model and given back a little after the last one goes. A `ModelView` is one
 * panel: its model, its animations (`CBaseModelPanel` returns to the default one when another ends) and, for
 * a player, the class body with its items.
 */

import {
  AdditiveBlending,
  AnimationMixer,
  CustomBlending,
  type AnimationAction,
  LoopOnce,
  OneFactor,
  PerspectiveCamera,
  Quaternion,
  Scene,
  SrcAlphaFactor,
  SRGBColorSpace,
  Vector3,
  WebGLRenderer,
  ZeroFactor,
} from 'three';
import type { ModelSpec } from '@/lib/tf2-hud/scene/types';
import { modelItemId, type Bodygroups } from '@/lib/tf2-loadout/catalog-types';
import { modelUrl } from '@/lib/tf2-loadout/use-models';
import { Tf2GLTFLoader } from '@/lib/tf2-loadout/gltf-loader';
import { gameAssetUrl } from '../../assets/urls';
import { SOURCE_UNIT, sourceAnglesToCameraQuaternion, srcDirToThree } from '../coords';
import { ItemInstance, LoadoutModels, paintColor, type LoadoutPart } from '../entities/loadout-models';
import { ModelLibrary, type ModelAsset } from '../entities/model-asset';
import { ModelInstance } from '../entities/model-instance';
import { createInstanceUniforms } from '../entities/model-material';
import type { PublicItem } from '../../sim/items/loadout';
import { catalogItem } from '../../sim/items/registry';
import { PANEL_FAR, PANEL_NEAR, panelLight, panelOrigin, panelVerticalFov } from './panel-camera';
import { panelLook } from './panel-look';

/** A player in a panel (`CTFPlayerModelPanel`): the class, its team and what it has on. */
export interface PanelPlayer {
  cls: string;
  team: number;
  /** What it wears, and the weapon it holds. */
  items: readonly PublicItem[];
  bodygroups?: Bodygroups;
  /** Played once when the class comes up, before its own standing pose. */
  intro?: string;
  /** The clip it stands in with what it holds; the body's own standing pose without one. */
  pose?: string | null;
}

/** What a panel shows now, over what its file says. */
export interface PanelShow {
  model?: string;
  skin?: number;
  bodygroups?: Bodygroups;
  /** An animation by the file's name for it; a new `at` plays it again. */
  play?: { name: string; at: number };
  player?: PanelPlayer;
  /** Degrees it was turned by hand (`allow_rot`). */
  turn?: number;
  /** The flat picture drawn when the model is not to be had, and how much of the panel's height it takes. */
  fallback?: { image: string; tall: number };
}

/** The published models, and beside them the menus' shapes alone (the job `menu-shapes` of steam-asset-sync.yml). */
const SHAPES_INDEX = 'mdl/menu-shapes.json';

const camera = new PerspectiveCamera();
const look = new Quaternion();
const dir = new Vector3();

/** Seconds a taken-down stage waits for the next menu before its context goes. */
const KEEP = 20;

class Stage {
  private gl: WebGLRenderer | null = null;
  private users = 0;
  private drop: ReturnType<typeof setTimeout> | undefined;
  private failed = false;
  readonly models = new ModelLibrary({ url: (p) => gameAssetUrl(p) });
  readonly shapes = new ModelLibrary({ url: (p) => gameAssetUrl(p === 'mdl/index.json' ? SHAPES_INDEX : p) });
  readonly loadout = new LoadoutModels();
  private readonly clips = new Map<string, Promise<LoadoutPart['asset']['gltf'] | null>>();
  private readonly loader = new Tf2GLTFLoader();

  hold(): () => void {
    this.users++;
    clearTimeout(this.drop);
    return () => {
      this.users--;
      if (!this.users) this.drop = setTimeout(() => this.free(), KEEP * 1000);
    };
  }

  private free(): void {
    if (this.users || !this.gl) return;
    this.gl.dispose();
    this.gl.forceContextLoss();
    this.gl = null;
  }

  /** The renderer at `w` × `h` pixels; null where WebGL is not to be had. */
  at(w: number, h: number): WebGLRenderer | null {
    if (this.failed) return null;
    if (!this.gl) {
      try {
        this.gl = new WebGLRenderer({ antialias: true, alpha: true, powerPreference: 'low-power' });
      } catch {
        this.failed = true;
        return null;
      }
      this.gl.outputColorSpace = SRGBColorSpace;
      this.gl.setPixelRatio(1);
      this.gl.setClearColor(0, 0);
      // The browser took the context back: the next picture makes another.
      this.gl.domElement.addEventListener('webglcontextlost', (e) => {
        e.preventDefault();
        this.gl = null;
      });
    }
    // Only ever grown while in use: changing the size throws the buffer away.
    const size = this.gl.domElement;
    if (size.width < w || size.height < h) this.gl.setSize(Math.max(size.width, w), Math.max(size.height, h), false);
    this.gl.setViewport(0, 0, w, h);
    this.gl.setScissor(0, 0, w, h);
    this.gl.setScissorTest(true);
    return this.gl;
  }

  async asset(path: string): Promise<ModelAsset | null> {
    const found = (await this.models.asset(path)) ?? (await this.shapes.asset(path));
    if (found && !looked.has(found)) {
      looked.add(found);
      found.templates.forEach((t, i) => (found.templates[i] = panelLook(path, t, found.materials[i])));
    }
    return found;
  }

  clip(cls: string, name: string) {
    const url = modelUrl(`anim_${cls}_${name}`);
    let p = this.clips.get(url);
    if (!p) {
      p = this.loader.loadAsync(url).catch(() => {
        this.clips.delete(url);
        return null;
      });
      this.clips.set(url, p);
    }
    return p;
  }
}

const looked = new WeakSet<ModelAsset>();
let stage: Stage | null = null;
const shared = (): Stage => (stage ??= new Stage());

const FADE = 0.2;
const itemKey = (e: PublicItem): string => `${e.item}:${e.style ?? ''}`;

export class ModelView {
  private readonly scene = new Scene();
  private readonly release: () => void;
  private inst: ModelInstance | null = null;
  private key = '';
  private playedAt = 0;
  private tall = 0;
  private show: PanelShow = {};
  /** Player only: the class body is an item of the loadout channel, moved by its own clips. */
  private body: ItemInstance | null = null;
  private mixer: AnimationMixer | null = null;
  /** The body's own standing pose, and the one it stands in now. */
  private idle: AnimationAction | null = null;
  private standing: AnimationAction | null = null;
  private pose: string | null = null;
  private worn = new Map<string, ItemInstance>();
  private disposed = false;

  constructor(
    private spec: ModelSpec,
    /** Something arrived: draw again. */
    private readonly changed: () => void,
  ) {
    this.scene.matrixWorldAutoUpdate = false;
    this.release = shared().hold();
  }

  /** What to show; cheap when nothing is new. */
  set(spec: ModelSpec, show: PanelShow): void {
    this.spec = spec;
    this.show = show;
    const model = show.model ?? spec.model;
    const key = show.player ? `player:${show.player.cls}` : model;
    if (key !== this.key) {
      this.key = key;
      this.clear();
      if (show.player) this.loadPlayer(key, show.player);
      else if (model) void shared().asset(model).then((asset) => this.arrive(key, asset));
    }
    this.apply();
  }

  /** The model is not to be had: not published, or it failed. */
  missing = false;

  /** Whether there is a model to see. */
  get ready(): boolean {
    return !!(this.inst ?? this.body);
  }

  /** Whether the picture changes by itself (a sequence of more than one frame). */
  get moving(): boolean {
    if (this.body) return true;
    const a = this.inst?.animator;
    const m = a?.main;
    return !!m && ((m.seq.looping && m.seq.frames > 1) || m.cycle < 1 || a.transitionCount > 0);
  }

  private arrive(key: string, asset: ModelAsset | null): void {
    if (this.disposed || key !== this.key) return;
    this.missing = !asset;
    if (!asset) {
      this.changed();
      return;
    }
    const inst = new ModelInstance(asset);
    this.inst = inst;
    // The picture is laid over the menu afterwards: a glow adds its light and covers nothing.
    inst.forEachMaterial((m) => {
      if (m.blending !== AdditiveBlending) return;
      m.blending = CustomBlending;
      m.blendSrc = SrcAlphaFactor;
      m.blendDst = OneFactor;
      m.blendSrcAlpha = ZeroFactor;
      m.blendDstAlpha = OneFactor;
    });
    this.scene.add(inst.root);
    const { min, max } = asset.hull;
    this.tall = max[2] - min[2];
    if (inst.animator)
      inst.animator.onEvent = (ev) => {
        const [group, value] = (ev.options ?? '').split(/\s+/);
        if (ev.name === 'AE_CL_BODYGROUP_SET_VALUE' && group && value !== undefined)
          inst.setBodygroups({ ...this.show.bodygroups, [group]: Number(value) || 0 });
      };
    this.stand(false);
    this.apply();
    this.changed();
  }

  /** The panel's own animation (`FindDefaultAnim`). */
  private stand(fade: boolean): void {
    const set = this.inst?.asset.anim;
    const seq = set?.seq(this.spec.plays ?? 'idle') ?? set?.seq('idle');
    if (seq) this.inst?.animator?.setSequence(seq, { fade });
  }

  private apply(): void {
    const { show, inst } = this;
    if (inst) {
      inst.setSkin(show.skin ?? this.spec.skin);
      if (show.bodygroups && !this.playedAt) inst.setBodygroups(show.bodygroups as Record<string, number>);
      if (show.play && show.play.at !== this.playedAt) {
        this.playedAt = show.play.at;
        const name = this.spec.sequences[show.play.name.toLowerCase()] ?? show.play.name;
        const seq = inst.asset.anim?.seq(name);
        if (seq) inst.animator?.setSequence(seq, { restart: true, fade: false });
      }
    }
    if (show.player && this.body) {
      this.dress(show.player);
      if ((show.player.pose ?? null) !== this.pose) void this.strike(show.player.cls, show.player.pose ?? null);
    }
  }

  /** Goes over to the pose for what the player holds now. */
  private async strike(cls: string, pose: string | null): Promise<void> {
    this.pose = pose;
    const { mixer, body } = this;
    if (!mixer || !body) return;
    const clip = pose ? (await shared().clip(cls, pose))?.animations[0] : null;
    if (this.mixer !== mixer || this.pose !== pose) return;
    const next = clip ? mixer.clipAction(clip, body.inst.scene) : this.idle;
    if (!next || next === this.standing) return;
    this.standing?.fadeOut(FADE);
    next.reset().fadeIn(FADE).play();
    this.standing = next;
    this.changed();
  }

  // ─── a player ────────────────────────────────────────────────────────────

  private loadPlayer(key: string, player: PanelPlayer): void {
    const { loadout } = shared();
    const start = async (): Promise<void> => {
      loadout.peek(`class_${player.cls}`);
      const intro = player.intro ? shared().clip(player.cls, player.intro) : null;
      const part = await loadout.part(`class_${player.cls}`);
      const clip = (await intro)?.animations[0];
      if (this.disposed || key !== this.key) return;
      this.missing = !part;
      if (!part) {
        this.changed();
        return;
      }
      const body = new ItemInstance(part, createInstanceUniforms());
      this.body = body;
      this.tall = 83;
      this.scene.add(body.inst.root);
      const root = body.inst.scene;
      this.mixer = new AnimationMixer(root);
      const idleClip = part.asset.gltf.animations.find((a) => a.name === 'idle');
      const idle = idleClip ? this.mixer.clipAction(idleClip, root) : null;
      this.idle = idle;
      if (clip) {
        const first = this.mixer.clipAction(clip, root).setLoop(LoopOnce, 1);
        first.clampWhenFinished = true;
        first.play();
        this.mixer.addEventListener('finished', () => {
          first.fadeOut(FADE);
          idle?.reset().fadeIn(FADE).play();
        });
      } else {
        idle?.play();
        this.standing = idle;
      }
      this.mixer.update(0);
      this.apply();
      this.changed();
    };
    void start();
  }

  private dress(player: PanelPlayer): void {
    const body = this.body;
    if (!body) return;
    body.dress({ cls: player.cls, team: player.team });
    body.inst.setBodygroups((player.bodygroups ?? {}) as Record<string, number>);
    const wanted = new Map(player.items.map((e) => [itemKey(e), e]));
    for (const [key, item] of this.worn)
      if (!wanted.has(key)) {
        item.dispose();
        this.worn.delete(key);
      }
    for (const [key, entry] of wanted) {
      const on = this.worn.get(key);
      if (on) this.wear(on, entry, player);
      else void this.fetchItem(body, key, entry);
    }
  }

  private wear(on: ItemInstance, entry: PublicItem, { cls, team }: PanelPlayer): void {
    const paint = catalogItem(entry.item)?.p ? paintColor(entry.paint, team) : undefined;
    on.dress({ paint, cls, festive: entry.festive, entry, team });
  }

  private async fetchItem(body: ItemInstance, key: string, entry: PublicItem): Promise<void> {
    const { loadout } = shared();
    const item = catalogItem(entry.item);
    const name = await loadout.name(item ? modelItemId(item) : entry.item, this.show.player?.cls ?? null, entry.style);
    const part = name ? await loadout.part(name) : null;
    const player = this.show.player;
    // Another class, or without this item, by the time it came.
    if (!part || !player || this.disposed || this.body !== body || this.worn.has(key)) return;
    if (!player.items.some((e) => itemKey(e) === key)) return;
    const on = new ItemInstance(part, body.inst.uniforms);
    if (!on.attachTo(body.inst)) {
      on.dispose();
      return;
    }
    this.worn.set(key, on);
    this.wear(on, entry, player);
    this.changed();
  }

  // ─── drawing ─────────────────────────────────────────────────────────────

  /**
   * Draws the model `w` × `h` pixels large after `dt` seconds and hands its picture to `copy`: the canvas
   * and the row its top is on (GL counts from the bottom). False when there is nothing to draw.
   */
  draw(w: number, h: number, dt: number, copy: (picture: HTMLCanvasElement, top: number) => void): boolean {
    const inst = this.inst ?? this.body?.inst;
    if (!inst || w < 1 || h < 1) return false;
    const gl = shared().at(w, h);
    if (!gl) return false;
    const { spec } = this;
    const aspect = w / h;
    camera.fov = panelVerticalFov(spec, aspect);
    camera.aspect = aspect;
    camera.near = PANEL_NEAR * SOURCE_UNIT;
    camera.far = PANEL_FAR * SOURCE_UNIT;
    camera.updateProjectionMatrix();
    camera.position.set(0, 0, 0);
    camera.quaternion.copy(sourceAnglesToCameraQuaternion(0, 0, 0, look));
    camera.updateMatrixWorld();
    const player = !!this.body;
    const [x, y, z] = panelOrigin(spec, player ? 'models/player/' : inst.asset.mdl, aspect);
    inst.place({ x, y, z }, { x: spec.angles[0], y: spec.angles[1] + (this.show.turn ?? 0), z: spec.angles[2] });
    if (this.mixer) {
      this.mixer.update(Math.min(dt, 0.1));
      inst.updateMatrices();
      for (const item of this.worn.values()) item.stepJiggle(Math.min(dt, 0.1), true);
    } else if (inst.animator) {
      inst.animate(dt);
      inst.applyPose();
      const m = inst.animator.main;
      if (m && !m.seq.looping && m.cycle >= 1 && spec.wideFov) this.stand(true);
    }
    inst.updateMatrices();
    const light = panelLight(spec, [x, y, z], this.tall);
    const u = inst.uniforms;
    for (const side of u.uAmbientCube.value) side.setScalar(light.ambient);
    u.uSunDir.value.copy(srcDirToThree(...light.to, dir));
    u.uSunColor.value.set(...light.color);
    gl.clear();
    gl.render(this.scene, camera);
    copy(gl.domElement, gl.domElement.height - h);
    return true;
  }

  private clear(): void {
    for (const item of this.worn.values()) item.dispose();
    this.worn.clear();
    this.mixer?.stopAllAction();
    this.mixer = null;
    this.idle = null;
    this.standing = null;
    this.pose = null;
    this.body?.dispose();
    this.body = null;
    this.inst?.dispose();
    this.inst = null;
    this.playedAt = 0;
    this.missing = false;
  }

  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    this.clear();
    this.release();
  }
}

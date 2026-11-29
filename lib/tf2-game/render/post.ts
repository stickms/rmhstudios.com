/**
 * Opt-in HDR frame post-processing (H7.2, Harmonic): the frame is drawn into a half-float target
 * (so values above 1 — lightmaps carry up to ~4.6, lamps and the sun exceed 1 — survive), a cheap
 * bloom (threshold → mip chain down → tent up) is added, and one pass applies exposure, a filmic
 * curve and the sRGB output encoding. HL2/Portal/TF2 never create one (`SpContent.post` absent).
 *
 * The game loop still owns the one requestAnimationFrame: the client calls `begin()` before its
 * draws and `end()` after them, in the same frame.
 */
import {
  BufferAttribute,
  BufferGeometry,
  ClampToEdgeWrapping,
  HalfFloatType,
  LinearFilter,
  Mesh,
  OrthographicCamera,
  RGBAFormat,
  Scene,
  ShaderMaterial,
  Vector2,
  WebGLRenderTarget,
  type Texture,
  type WebGLRenderer,
} from 'three';

export interface BloomOptions {
  /** Added to the scene, in linear HDR units (0.1–0.3 is subtle). */
  strength: number;
  /** Luminance (after exposure) above which pixels bloom. */
  threshold: number;
  /** 0..1: how much of the broad (low-resolution) glow versus the tight one. */
  radius: number;
}

export interface PostOptions {
  toneMapping: 'filmic' | 'none';
  /** Linear multiplier applied before the curve. */
  exposure: number;
  bloom: BloomOptions | null;
}

/** How the host sizes the work (from the quality plan). */
export interface PostPlan {
  /** MSAA samples of the scene target (0 = none). */
  samples: number;
  /** Bloom mip levels; 0 disables bloom whatever the options say (phone tier). */
  bloomLevels: number;
}

/** Soft-knee width of the bloom threshold. */
export const BLOOM_KNEE = 0.5;

/** Narkowicz's ACES fit — the curve in the shader, kept here for tests and tuning. */
export function filmicCurve(x: number): number {
  const v = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
  return Math.min(1, Math.max(0, v));
}

const VERT = /* glsl */ `
varying vec2 vUv;
void main() {
  vUv = position.xy * 0.5 + 0.5;
  gl_Position = vec4(position.xy, 0.0, 1.0);
}
`;

const PREFILTER = /* glsl */ `
uniform sampler2D tSrc;
uniform float uExposure;
uniform float uThreshold;
uniform float uKnee;
varying vec2 vUv;
void main() {
  vec3 c = texture2D(tSrc, vUv).rgb * uExposure;
  float br = max(max(c.r, c.g), c.b);
  float soft = clamp(br - uThreshold + uKnee, 0.0, 2.0 * uKnee);
  soft = soft * soft / (4.0 * uKnee + 1e-4);
  float k = max(soft, br - uThreshold) / max(br, 1e-4);
  // Capped so a lone specular pixel cannot flood the chain.
  gl_FragColor = vec4(min(c * k, vec3(16.0)), 1.0);
}
`;

const DOWN = /* glsl */ `
uniform sampler2D tSrc;
uniform vec2 uTexel; // of the source
varying vec2 vUv;
void main() {
  vec3 c = texture2D(tSrc, vUv + uTexel * vec2(-1.0, -1.0)).rgb
         + texture2D(tSrc, vUv + uTexel * vec2( 1.0, -1.0)).rgb
         + texture2D(tSrc, vUv + uTexel * vec2(-1.0,  1.0)).rgb
         + texture2D(tSrc, vUv + uTexel * vec2( 1.0,  1.0)).rgb;
  gl_FragColor = vec4(c * 0.25, 1.0);
}
`;

const UP = /* glsl */ `
uniform sampler2D tFine;
uniform sampler2D tCoarse;
uniform vec2 uTexel; // of the coarse level
uniform float uRadius;
varying vec2 vUv;
void main() {
  vec3 t = texture2D(tCoarse, vUv).rgb * 4.0;
  t += texture2D(tCoarse, vUv + uTexel * vec2(-1.0, 0.0)).rgb * 2.0;
  t += texture2D(tCoarse, vUv + uTexel * vec2( 1.0, 0.0)).rgb * 2.0;
  t += texture2D(tCoarse, vUv + uTexel * vec2( 0.0,-1.0)).rgb * 2.0;
  t += texture2D(tCoarse, vUv + uTexel * vec2( 0.0, 1.0)).rgb * 2.0;
  t += texture2D(tCoarse, vUv + uTexel * vec2(-1.0,-1.0)).rgb;
  t += texture2D(tCoarse, vUv + uTexel * vec2( 1.0,-1.0)).rgb;
  t += texture2D(tCoarse, vUv + uTexel * vec2(-1.0, 1.0)).rgb;
  t += texture2D(tCoarse, vUv + uTexel * vec2( 1.0, 1.0)).rgb;
  vec3 fine = texture2D(tFine, vUv).rgb;
  gl_FragColor = vec4(mix(fine, t / 16.0, uRadius), 1.0);
}
`;

const FINAL = /* glsl */ `
uniform sampler2D tScene;
uniform sampler2D tBloom;
uniform float uExposure;
uniform float uBloom;
varying vec2 vUv;
// Narkowicz's ACES fit (filmicCurve in post.ts).
vec3 filmic(vec3 x) {
  return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}
void main() {
  vec3 c = texture2D(tScene, vUv).rgb * uExposure;
#ifdef BLOOM
  c += texture2D(tBloom, vUv).rgb * uBloom;
#endif
#ifdef FILMIC
  c = filmic(c);
#endif
  gl_FragColor = vec4(clamp(c, 0.0, 1.0), 1.0);
  #include <colorspace_fragment>
}
`;

function makeTarget(w: number, h: number, depth: boolean, samples: number): WebGLRenderTarget {
  return new WebGLRenderTarget(w, h, {
    type: HalfFloatType,
    format: RGBAFormat,
    depthBuffer: depth,
    stencilBuffer: false,
    samples,
    minFilter: LinearFilter,
    magFilter: LinearFilter,
    wrapS: ClampToEdgeWrapping,
    wrapT: ClampToEdgeWrapping,
    generateMipmaps: false,
  });
}

/** Whether the context can render to half-float targets (WebGL 2 with a colour-buffer extension). */
export function supportsHdrTargets(renderer: WebGLRenderer): boolean {
  const ext = renderer.extensions;
  return ext.has('EXT_color_buffer_float') || ext.has('EXT_color_buffer_half_float');
}

/** The post plan for a quality tier: bloom is off on the phone tier, shallower on laptops. */
export function postPlanFor(tier: 'desktop' | 'laptop' | 'mobile', antialias: boolean): PostPlan {
  return {
    samples: antialias ? 4 : 0,
    bloomLevels: tier === 'desktop' ? 5 : tier === 'laptop' ? 4 : 0,
  };
}

export class PostFx {
  private readonly scene = new Scene();
  private readonly camera = new OrthographicCamera(-1, 1, 1, -1, 0, 1);
  private readonly quad: Mesh;
  private sceneRt: WebGLRenderTarget | null = null;
  private mips: WebGLRenderTarget[] = [];
  private ups: WebGLRenderTarget[] = [];
  private w = 0;
  private h = 0;
  private readonly size = new Vector2();
  private readonly prefilter: ShaderMaterial;
  private readonly down: ShaderMaterial;
  private readonly up: ShaderMaterial;
  private fin: ShaderMaterial | null = null;
  private finKey = '';
  private opts: PostOptions;

  private constructor(
    private readonly plan: PostPlan,
    opts: PostOptions,
  ) {
    this.opts = opts;
    const g = new BufferGeometry();
    g.setAttribute(
      'position',
      new BufferAttribute(new Float32Array([-1, -1, 0, 3, -1, 0, -1, 3, 0]), 3),
    );
    this.quad = new Mesh(g);
    this.quad.frustumCulled = false;
    this.scene.add(this.quad);
    const mat = (frag: string, uniforms: ShaderMaterial['uniforms']) =>
      new ShaderMaterial({
        vertexShader: VERT,
        fragmentShader: frag,
        uniforms,
        depthTest: false,
        depthWrite: false,
      });
    this.prefilter = mat(PREFILTER, {
      tSrc: { value: null },
      uExposure: { value: 1 },
      uThreshold: { value: 1 },
      uKnee: { value: BLOOM_KNEE },
    });
    this.down = mat(DOWN, { tSrc: { value: null }, uTexel: { value: new Vector2() } });
    this.up = mat(UP, {
      tFine: { value: null },
      tCoarse: { value: null },
      uTexel: { value: new Vector2() },
      uRadius: { value: 0.6 },
    });
  }

  /** A post pass, or null when the context cannot render half-float targets or nothing is asked for. */
  static create(renderer: WebGLRenderer, opts: PostOptions, plan: PostPlan): PostFx | null {
    if (!supportsHdrTargets(renderer)) return null;
    const bloom = opts.bloom && plan.bloomLevels > 0 ? opts.bloom : null;
    if (opts.toneMapping === 'none' && !bloom && opts.exposure === 1) return null;
    return new PostFx(plan, opts);
  }

  setOptions(opts: PostOptions): void {
    this.opts = opts;
  }

  private get bloom(): BloomOptions | null {
    return this.opts.bloom && this.plan.bloomLevels > 0 ? this.opts.bloom : null;
  }

  private ensure(renderer: WebGLRenderer): void {
    renderer.getDrawingBufferSize(this.size);
    const w = Math.max(1, Math.floor(this.size.x));
    const h = Math.max(1, Math.floor(this.size.y));
    if (this.sceneRt && w === this.w && h === this.h) return;
    this.w = w;
    this.h = h;
    this.disposeTargets();
    this.sceneRt = makeTarget(w, h, true, this.plan.samples);
    if (this.plan.bloomLevels > 0) {
      let mw = w;
      let mh = h;
      for (let i = 0; i < this.plan.bloomLevels; i++) {
        mw = Math.max(1, mw >> 1);
        mh = Math.max(1, mh >> 1);
        this.mips.push(makeTarget(mw, mh, false, 0));
        if (i < this.plan.bloomLevels - 1) this.ups.push(makeTarget(mw, mh, false, 0));
      }
    }
  }

  /** Redirects drawing into the HDR target (the caller's own clears apply to it). */
  begin(renderer: WebGLRenderer): void {
    this.ensure(renderer);
    renderer.setRenderTarget(this.sceneRt);
  }

  private pass(
    renderer: WebGLRenderer,
    mat: ShaderMaterial,
    target: WebGLRenderTarget | null,
  ): void {
    this.quad.material = mat;
    renderer.setRenderTarget(target);
    renderer.render(this.scene, this.camera);
  }

  /** Bloom, exposure, the filmic curve and the sRGB encode, to the canvas. */
  end(renderer: WebGLRenderer): void {
    const rt = this.sceneRt;
    if (!rt) return;
    const autoClear = renderer.autoClear;
    renderer.autoClear = false;
    const bloom = this.bloom;
    let bloomTex: Texture | null = null;
    if (bloom && this.mips.length) {
      const pu = this.prefilter.uniforms;
      pu.tSrc.value = rt.texture;
      pu.uExposure.value = this.opts.exposure;
      pu.uThreshold.value = bloom.threshold;
      this.pass(renderer, this.prefilter, this.mips[0]);
      const du = this.down.uniforms;
      for (let i = 1; i < this.mips.length; i++) {
        const src = this.mips[i - 1];
        du.tSrc.value = src.texture;
        (du.uTexel.value as Vector2).set(1 / src.width, 1 / src.height);
        this.pass(renderer, this.down, this.mips[i]);
      }
      const uu = this.up.uniforms;
      uu.uRadius.value = Math.min(1, Math.max(0, bloom.radius));
      let coarse = this.mips[this.mips.length - 1];
      for (let i = this.mips.length - 2; i >= 0; i--) {
        uu.tFine.value = this.mips[i].texture;
        uu.tCoarse.value = coarse.texture;
        (uu.uTexel.value as Vector2).set(1 / coarse.width, 1 / coarse.height);
        const dst = this.ups[i];
        this.pass(renderer, this.up, dst);
        coarse = dst;
      }
      bloomTex = coarse.texture;
    }
    const key = `${this.opts.toneMapping}|${bloomTex ? 1 : 0}`;
    if (!this.fin || this.finKey !== key) {
      this.fin?.dispose();
      const defines: Record<string, string> = {};
      if (this.opts.toneMapping === 'filmic') defines.FILMIC = '';
      if (bloomTex) defines.BLOOM = '';
      this.fin = new ShaderMaterial({
        vertexShader: VERT,
        fragmentShader: FINAL,
        defines,
        uniforms: {
          tScene: { value: null },
          tBloom: { value: null },
          uExposure: { value: 1 },
          uBloom: { value: 0 },
        },
        depthTest: false,
        depthWrite: false,
      });
      this.finKey = key;
    }
    const fu = this.fin.uniforms;
    fu.tScene.value = rt.texture;
    fu.tBloom.value = bloomTex;
    fu.uExposure.value = this.opts.exposure;
    fu.uBloom.value = bloom ? bloom.strength : 0;
    this.pass(renderer, this.fin, null);
    renderer.autoClear = autoClear;
  }

  private disposeTargets(): void {
    this.sceneRt?.dispose();
    this.sceneRt = null;
    for (const t of this.mips) t.dispose();
    for (const t of this.ups) t.dispose();
    this.mips = [];
    this.ups = [];
  }

  dispose(): void {
    this.disposeTargets();
    this.prefilter.dispose();
    this.down.dispose();
    this.up.dispose();
    this.fin?.dispose();
    this.quad.geometry.dispose();
  }
}

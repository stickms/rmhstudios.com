/** Sky dome (sun, stars, cloud bands, the ringed moon), the light rig that follows the clock, and the squall wall. */
import * as THREE from 'three';
import { daylightAt, dayPhase } from '../../engine/world';
import { SQUALL } from '../../engine/config';

interface Mood {
  at: number;
  top: number;
  low: number;
  sun: number;
  power: number;
  ambient: number;
}
/** Keyed on the sun's height, from deep night to noon. */
const MOODS: Mood[] = [
  { at: -0.6, top: 0x060d1f, low: 0x24505c, sun: 0x9fd6e2, power: 2.1, ambient: 1.25 },
  { at: -0.16, top: 0x0e1a36, low: 0x4a4a68, sun: 0x9db6d8, power: 1.3, ambient: 1.1 },
  { at: 0.0, top: 0x20405e, low: 0xe8846a, sun: 0xff8a5c, power: 1.4, ambient: 0.85 },
  { at: 0.22, top: 0x23708c, low: 0xf6b08c, sun: 0xffb27a, power: 3.9, ambient: 0.8 },
  { at: 0.75, top: 0x157d94, low: 0xf2c4ae, sun: 0xffe2bd, power: 4.3, ambient: 0.85 },
];

const c1 = new THREE.Color();
const c2 = new THREE.Color();
function mood(h: number): { top: THREE.Color; low: THREE.Color; sun: THREE.Color; power: number; ambient: number } {
  let i = 0;
  while (i < MOODS.length - 2 && h > MOODS[i + 1]!.at) i++;
  const a = MOODS[i]!;
  const b = MOODS[i + 1]!;
  const k = Math.min(1, Math.max(0, (h - a.at) / (b.at - a.at)));
  const mix = (x: number, y: number): THREE.Color => new THREE.Color().lerpColors(c1.set(x), c2.set(y), k);
  return {
    top: mix(a.top, b.top),
    low: mix(a.low, b.low),
    sun: mix(a.sun, b.sun),
    power: a.power + (b.power - a.power) * k,
    ambient: a.ambient + (b.ambient - a.ambient) * k,
  };
}

export const MOON_DIR = new THREE.Vector3(-0.55, 0.31, -0.72).normalize();
/** Moonlight falls from higher than the disc sits, so night dunes keep short shadows. */
const MOON_LIGHT = new THREE.Vector3(-0.5, 0.62, -0.6).normalize();

export class Sky {
  readonly group = new THREE.Group();
  readonly sun = new THREE.DirectionalLight(0xffffff, 3);
  readonly fill = new THREE.HemisphereLight(0xffffff, 0xc9a08c, 1);
  readonly fog = new THREE.FogExp2(0xffffff, 0.0012);
  readonly sunDir = new THREE.Vector3(0, 1, 0);
  readonly sunTint = new THREE.Color();
  day = 1;
  private readonly dome: THREE.ShaderMaterial;
  private readonly wall: THREE.ShaderMaterial;
  private readonly walls: THREE.Mesh[] = [];

  constructor(shadowSize: number) {
    this.dome = new THREE.ShaderMaterial({
      side: THREE.BackSide,
      depthWrite: false,
      depthTest: false,
      fog: false,
      uniforms: {
        uTop: { value: new THREE.Color() },
        uLow: { value: new THREE.Color() },
        uTint: { value: new THREE.Color() },
        uSun: { value: new THREE.Vector3() },
        uMoon: { value: MOON_DIR },
        uNight: { value: 0 },
        uSquall: { value: 0 },
        uTime: { value: 0 },
      },
      vertexShader: `varying vec3 vDir; void main(){ vDir = position; vec4 p = projectionMatrix * mat4(mat3(viewMatrix)) * vec4(position, 1.0); gl_Position = p.xyww; }`,
      fragmentShader: /* glsl */ `
        uniform vec3 uTop, uLow, uTint, uSun, uMoon; uniform float uNight, uSquall, uTime; varying vec3 vDir;
        float h21(vec2 p){ p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
        float n2(vec2 p){ vec2 i = floor(p), f = fract(p); f = f*f*(3.0-2.0*f);
          return mix(mix(h21(i),h21(i+vec2(1,0)),f.x),mix(h21(i+vec2(0,1)),h21(i+vec2(1,1)),f.x),f.y); }
        float fbm(vec2 p){ return n2(p)*0.5 + n2(p*2.1+3.0)*0.27 + n2(p*4.3+7.0)*0.15 + n2(p*8.9)*0.08; }
        void main(){
          vec3 d = normalize(vDir);
          float up = max(d.y, 0.0);
          vec3 col = mix(uLow, uTop, pow(smoothstep(0.0, 0.62, up), 0.5));
          float s = max(dot(d, uSun), 0.0);
          col += uTint * (pow(s, 6.0) * 0.22 + pow(s, 90.0) * 0.55) * (1.0 - uNight);
          /* stars */
          vec2 sp = d.xz / (up + 0.35) * 90.0;
          vec2 cell = floor(sp);
          float star = step(0.965, h21(cell)) * smoothstep(0.32, 0.0, length(fract(sp) - 0.5));
          col += star * uNight * up * 1.6 * (0.6 + 0.4 * sin(uTime * 2.0 + h21(cell + 1.0) * 40.0));
          /* long wind-combed cloud */
          vec2 cp = d.xz / (up + 0.16);
          float cl = fbm(vec2(cp.x * 0.5 + cp.y * 0.3, cp.y * 1.9 - cp.x * 0.9) + uTime * 0.004);
          cl = smoothstep(0.50, 0.80, cl) * smoothstep(0.015, 0.2, up) * (1.0 - smoothstep(0.5, 0.95, up));
          col = mix(col, mix(uLow * 1.06, uTint, 0.32 + 0.4 * pow(s, 3.0)), cl * (0.6 - 0.4 * uNight));
          /* the moon and its ring */
          vec3 mx = normalize(cross(vec3(0.0, 1.0, 0.0), uMoon));
          vec3 my = cross(uMoon, mx);
          float front = dot(d, uMoon);
          if (front > 0.5) {
            vec2 m = vec2(dot(d, mx), dot(d, my)) / front / 0.155;
            float tilt = 0.42; mat2 rot = mat2(cos(tilt), -sin(tilt), sin(tilt), cos(tilt));
            vec2 q = rot * m;
            float r = length(m);
            float show = 0.62 + 0.38 * uNight;
            float ringR = length(vec2(q.x, q.y / 0.24));
            float ring = smoothstep(1.38, 1.45, ringR) * (1.0 - smoothstep(2.18, 2.26, ringR));
            ring *= 0.45 + 0.55 * n2(vec2(ringR * 15.0, 1.0)); ring *= 1.0 - 0.8 * smoothstep(0.02, 0.0, abs(ringR - 1.86) - 0.02);
            vec3 ringCol = mix(vec3(0.95, 0.80, 0.70), vec3(0.62, 0.86, 0.80), smoothstep(1.4, 2.2, ringR));
            float disc = 1.0 - smoothstep(0.985, 1.0, r);
            vec3 mn = vec3(m, sqrt(max(0.0, 1.0 - r * r)));
            vec3 ls = normalize(vec3(dot(uSun, mx), dot(uSun, my), -dot(uSun, uMoon) + 0.45));
            float light = smoothstep(-0.15, 0.9, dot(mn, ls));
            float bands = fbm(vec2(q.y * 5.0 + n2(q * 2.0) * 0.7, q.x * 0.6));
            vec3 mc = mix(vec3(0.33, 0.62, 0.60), vec3(0.90, 0.83, 0.74), bands * 1.15) * (0.12 + light);
            /* ring shadow across the disc */
            mc *= 1.0 - 0.35 * smoothstep(0.10, 0.0, abs(q.y + 0.16 + q.x * q.x * 0.1) - 0.05) * disc;
            float behind = step(0.0, q.y) * disc;
            vec3 sky = col;
            col = mix(col, mix(sky, mc, show), disc);
            col = mix(col, mix(sky, ringCol, 0.75), ring * show * (1.0 - behind) * 0.85);
          }
          /* sun disc */
          col += uTint * smoothstep(0.99935, 0.99965, s) * 9.0 * (1.0 - uNight);
          col = mix(col, uLow, (1.0 - smoothstep(-0.02, 0.05, d.y)));
          col = mix(col, uLow * 0.9, uSquall * 0.93);
          gl_FragColor = vec4(col, 1.0);
          #include <colorspace_fragment>
        }`,
    });
    const dome = new THREE.Mesh(new THREE.SphereGeometry(1, 32, 20), this.dome);
    dome.frustumCulled = false;
    dome.renderOrder = -10;
    this.group.add(dome);

    this.sun.castShadow = true;
    this.sun.shadow.mapSize.set(shadowSize, shadowSize);
    const cam = this.sun.shadow.camera;
    cam.left = cam.bottom = -58;
    cam.right = cam.top = 58;
    cam.near = 1;
    cam.far = 320;
    this.sun.shadow.bias = -0.0006;
    this.sun.shadow.normalBias = 0.12;
    this.group.add(this.sun, this.sun.target, this.fill);

    this.wall = new THREE.ShaderMaterial({
      transparent: true,
      depthWrite: false,
      side: THREE.DoubleSide,
      fog: false,
      uniforms: {
        uTime: { value: 0 },
        uCol: { value: new THREE.Color() },
        uLit: { value: new THREE.Color() },
        uFog: { value: new THREE.Color() },
      },
      vertexShader: `varying vec2 vUv; varying float vD; void main(){ vUv = uv; vec4 m = modelViewMatrix * vec4(position,1.0); vD = -m.z; gl_Position = projectionMatrix * m; }`,
      fragmentShader: /* glsl */ `
        uniform float uTime; uniform vec3 uCol, uLit, uFog; varying vec2 vUv; varying float vD;
        float h21(vec2 p){ p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
        float n2(vec2 p){ vec2 i=floor(p),f=fract(p); f=f*f*(3.0-2.0*f); return mix(mix(h21(i),h21(i+vec2(1,0)),f.x),mix(h21(i+vec2(0,1)),h21(i+vec2(1,1)),f.x),f.y); }
        float fbm(vec2 p){ return n2(p)*.5+n2(p*2.0)*.26+n2(p*4.1)*.14+n2(p*8.3)*.1; }
        void main(){
          vec2 p = vec2(vUv.x * 34.0, vUv.y * 4.0);
          float b = fbm(p + vec2(uTime * 0.25, -uTime * 0.12) + fbm(p * 1.4 - uTime * 0.1) * 1.6);
          float top = 0.60 + 0.42 * n2(vec2(vUv.x * 22.0 + uTime * 0.05, 1.0));
          float a = smoothstep(top, top - 0.42, vUv.y + (b - 0.5) * 0.5);
          a *= smoothstep(0.0, 0.12, vUv.x) * smoothstep(1.0, 0.88, vUv.x);
          vec3 c = mix(uCol, uLit, smoothstep(0.3, 0.8, b) * (0.35 + 0.65 * vUv.y));
          c = mix(c, uFog, 0.55 * (1.0 - exp(-vD * 0.0012)));
          gl_FragColor = vec4(c, a * 0.8 * smoothstep(6.0, 70.0, vD));
          #include <colorspace_fragment>
        }`,
    });
    for (let i = 0; i < 4; i++) {
      const m = new THREE.Mesh(new THREE.PlaneGeometry(3000, 250), this.wall);
      m.visible = false;
      m.renderOrder = 5;
      this.walls.push(m);
      this.group.add(m);
    }
  }

  /** `inside` is how deep in the squall the viewer stands, 0 to 1. */
  update(t: number, eye: THREE.Vector3, focus: THREE.Vector3, squall: { dx: number; dz: number; at: number; live: boolean }, inside: number): void {
    const a = (dayPhase(t) - 0.25) * Math.PI * 2;
    const h = Math.sin(a);
    this.day = daylightAt(t);
    const night = 1 - THREE.MathUtils.smoothstep(h, -0.22, 0.12);
    const m = mood(h);
    const real = new THREE.Vector3(Math.cos(a) * 0.86, h * 0.8, Math.cos(a) * 0.32 + 0.4).normalize();
    // After dark the light comes from the moon, higher up, so shadows never go flat along the ground.
    this.sunDir.copy(real);
    if (h < 0.02) this.sunDir.lerp(MOON_LIGHT, THREE.MathUtils.smoothstep(-h, -0.02, 0.1)).normalize();
    this.sunDir.y = Math.max(this.sunDir.y, 0.1);
    this.sunDir.normalize();
    this.sunTint.copy(m.sun);
    this.sun.color.copy(m.sun);
    // The two lights trade places in the dark moment between them.
    const dip = 1 - 0.75 * Math.exp(-(((h + 0.04) / 0.05) ** 2));
    this.sun.intensity = m.power * dip * (1 - 0.8 * inside);
    const step = 116 / this.sun.shadow.mapSize.x;
    this.sun.target.position.set(Math.round(focus.x / step) * step, focus.y, Math.round(focus.z / step) * step);
    this.sun.position.copy(this.sun.target.position).addScaledVector(this.sunDir, 150);
    this.fill.color.copy(m.top).lerp(m.low, 0.35);
    this.fill.groundColor.copy(m.low).multiplyScalar(0.72);
    this.fill.intensity = m.ambient * (2.5 + night * 0.6);
    const dust = c1.set(0xb88674).multiplyScalar(0.25 + 0.75 * this.day);
    this.fog.color.copy(m.low).lerp(dust, inside * 0.85);
    this.fog.density = THREE.MathUtils.lerp(0.00095, 0.022, inside * inside);

    const u = this.dome.uniforms;
    u.uTop!.value.copy(m.top);
    u.uLow!.value.copy(this.fog.color);
    u.uTint!.value.copy(m.sun);
    u.uSun!.value.copy(real);
    u.uNight!.value = night;
    u.uSquall!.value = inside;
    u.uTime!.value = t;

    this.wall.uniforms.uTime!.value = t;
    this.wall.uniforms.uCol!.value.set(0x7d4c48).multiplyScalar(0.14 + 0.86 * this.day);
    this.wall.uniforms.uLit!.value.set(0xe9b69a).multiplyScalar(0.16 + 0.84 * this.day);
    this.wall.uniforms.uFog!.value.copy(m.low);
    this.walls.forEach((w, i) => {
      w.visible = squall.live;
      if (!squall.live) return;
      const off = squall.at + (i / 3 - 0.5) * 2 * SQUALL.halfWidth;
      const along = eye.x * -squall.dz + eye.z * squall.dx;
      w.position.set(squall.dx * off - squall.dz * along, 86, squall.dz * off + squall.dx * along);
      w.rotation.y = Math.atan2(squall.dx, squall.dz);
    });
  }
}

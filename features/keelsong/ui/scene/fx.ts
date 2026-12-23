/** One pool of soft particles: dust, spray, salt motes and squall grit. */
import * as THREE from 'three';

const MAX = 1400;

export class Particles {
  readonly points: THREE.Points;
  private readonly pos = new Float32Array(MAX * 3);
  private readonly vel = new Float32Array(MAX * 3);
  private readonly look = new Float32Array(MAX * 4);
  private readonly size = new Float32Array(MAX * 2);
  private readonly life = new Float32Array(MAX * 3);
  private next = 0;
  private readonly mat: THREE.ShaderMaterial;
  private readonly tint = new THREE.Color();

  constructor() {
    const g = new THREE.BufferGeometry();
    g.setAttribute('position', new THREE.BufferAttribute(this.pos, 3));
    g.setAttribute('look', new THREE.BufferAttribute(this.look, 4));
    g.setAttribute('size', new THREE.BufferAttribute(this.size, 2));
    this.mat = new THREE.ShaderMaterial({
      transparent: true,
      depthWrite: false,
      uniforms: { uScale: { value: 600 }, uLight: { value: new THREE.Color(1, 1, 1) } },
      vertexShader: `attribute vec4 look; attribute vec2 size; uniform float uScale; varying vec4 vL; varying float vGlow; varying float vSeed;
        void main(){ vL = look; vGlow = size.y; vSeed = float(gl_VertexID) * 0.731; vec4 m = modelViewMatrix * vec4(position, 1.0);
        gl_PointSize = look.a <= 0.0 ? 0.0 : min(420.0, size.x * uScale / max(0.5, -m.z)); gl_Position = projectionMatrix * m;
        vL.a *= smoothstep(0.6, 3.0, -m.z); }`,
      fragmentShader: `uniform vec3 uLight; varying vec4 vL; varying float vGlow; varying float vSeed;
        void main(){ vec2 p = gl_PointCoord - 0.5; float r = length(p) * 2.0;
        // Dust is ragged and lit from above; glowing motes stay round.
        float lump = sin(p.x * 9.0 + vSeed * 5.0) * sin(p.y * 8.0 + vSeed * 9.0) + 0.5 * sin(p.x * 21.0 - vSeed * 3.0 + p.y * 17.0);
        float dust = 1.0 - step(0.01, vGlow);
        float a = (1.0 - smoothstep(0.1, 1.0, r + lump * 0.22 * dust * smoothstep(0.0, 0.5, r))) * vL.a * (1.0 - smoothstep(0.85, 1.0, r)); if (a < 0.004) discard;
        gl_FragColor = vec4(vL.rgb * mix(uLight * (1.0 - p.y * 0.55 + lump * 0.06), vec3(vGlow), 1.0 - dust), a);
        #include <colorspace_fragment>
        }`,
    });
    this.points = new THREE.Points(g, this.mat);
    this.points.frustumCulled = false;
    this.points.renderOrder = 6;
  }

  /** `glow` above 0 ignores the light and shines at that strength. `drag` slows it, `fall` pulls it down. */
  spawn(x: number, y: number, z: number, vx: number, vy: number, vz: number, color: number, size: number, life: number, alpha: number, glow = 0, fall = 0): void {
    const i = this.next;
    this.next = (i + 1) % MAX;
    this.pos.set([x, y, z], i * 3);
    this.vel.set([vx, vy, vz], i * 3);
    this.tint.set(color).toArray(this.look, i * 4);
    this.look[i * 4 + 3] = alpha;
    this.size.set([size, glow], i * 2);
    this.life.set([life, alpha / life, fall], i * 3);
  }

  update(dt: number, height: number, light: THREE.Color): void {
    this.mat.uniforms.uScale!.value = height;
    this.mat.uniforms.uLight!.value.copy(light);
    for (let i = 0; i < MAX; i++) {
      if (this.life[i * 3]! <= 0) continue;
      this.life[i * 3]! -= dt;
      const drag = Math.exp(-dt * 1.3);
      this.vel[i * 3 + 1]! -= this.life[i * 3 + 2]! * dt;
      for (let a = 0; a < 3; a++) {
        this.pos[i * 3 + a]! += this.vel[i * 3 + a]! * dt;
        this.vel[i * 3 + a]! *= drag;
      }
      this.look[i * 4 + 3] = Math.max(0, this.life[i * 3]! * this.life[i * 3 + 1]!);
      this.size[i * 2]! *= 1 + dt * 0.55;
    }
    const at = this.points.geometry.attributes;
    at.position!.needsUpdate = at.look!.needsUpdate = at.size!.needsUpdate = true;
  }
}

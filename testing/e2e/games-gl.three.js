// The scenes of web-rs/games/gl/proof/src/lib.rs with three.js, line for line. See games-gl.mjs.
import * as THREE from 'three';
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';
import { EffectComposer } from 'three/examples/jsm/postprocessing/EffectComposer.js';
import { OutputPass } from 'three/examples/jsm/postprocessing/OutputPass.js';
import { RenderPass } from 'three/examples/jsm/postprocessing/RenderPass.js';
import { UnrealBloomPass } from 'three/examples/jsm/postprocessing/UnrealBloomPass.js';

const name = new URLSearchParams(location.search).get('scene') ?? 'standard';
const canvas = document.createElement('canvas');
canvas.style.cssText = 'display:block;width:640px;height:400px';
document.getElementById('play').append(canvas);
const said = document.createElement('output');
document.getElementById('play').append(said);
const renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
renderer.setSize(640, 400, false);
renderer.shadowMap.enabled = true;
renderer.shadowMap.type = THREE.PCFShadowMap;
renderer.toneMapping = THREE.ACESFilmicToneMapping;
const scene = new THREE.Scene();
scene.background = new THREE.Color(0x1a4450);
const camera = new THREE.PerspectiveCamera(45, 640 / 400, 0.1, 100);
camera.position.set(0, 4.5, 11);
camera.lookAt(0, 1, 0);
const standard = (options) => new THREE.MeshStandardMaterial({ roughness: 1, ...options });
const mesh = (geometry, material, [x, y, z] = [0, 0, 0], solid = true) => {
  const one = new THREE.Mesh(geometry, material);
  one.position.set(x, y, z);
  one.castShadow = one.receiveShadow = solid;
  scene.add(one);
  return one;
};
const checks = () => {
  const data = new Uint8Array(64 * 64 * 4);
  for (let i = 0; i < 64 * 64; i++)
    data.set((Math.floor((i % 64) / 8) + Math.floor(i / 64 / 8)) % 2 === 0 ? [255, 255, 255, 255] : [60, 90, 160, 255], i * 4);
  const map = new THREE.DataTexture(data, 64, 64);
  map.colorSpace = THREE.SRGBColorSpace;
  map.magFilter = THREE.LinearFilter;
  map.needsUpdate = true;
  return map;
};
const room = () => {
  const ground = mesh(new THREE.PlaneGeometry(30, 30), standard({ color: 0x808890, roughness: 0.9 }));
  ground.rotation.x = -Math.PI / 2;
  ground.castShadow = false;
  const sun = new THREE.DirectionalLight(0xfff0d8, 3);
  sun.position.set(5, 9, 6);
  sun.castShadow = true;
  sun.shadow.mapSize.set(1024, 1024);
  Object.assign(sun.shadow.camera, { left: -9, right: 9, top: 9, bottom: -9, near: 1, far: 40 });
  sun.shadow.bias = -0.0006;
  sun.shadow.normalBias = 0.03;
  scene.add(sun, new THREE.HemisphereLight(0x9fd8e0, 0x3a5560, 1.2));
};
let draw = () => renderer.render(scene, camera);
if (name !== 'environment') room();

const scenes = {
  standard() {
    const ball = new THREE.SphereGeometry(0.7, 32, 20);
    for (let i = 0; i < 10; i++) {
      const [x, y] = [i % 5, Math.floor(i / 5)];
      mesh(ball, standard({ color: 0xc89a5a, roughness: 0.05 + x * 0.23, metalness: y }), [x * 1.8 - 3.6, 0.8 + y * 1.7, -y]);
    }
    const cube = mesh(new THREE.BoxGeometry(1, 1, 1), standard({ color: 0xe8604c, flatShading: true }), [-2, 0.6, 3]);
    cube.rotation.set(0.3, 0.6, 0.1);
    cube.scale.set(1, 1.4, -0.6);
    const lamp = new THREE.PointLight(0xff4080, 30, 12);
    lamp.position.set(-4, 2, 3);
    const spot = new THREE.SpotLight(0x60a0ff, 200, 0, 0.35, 0.5);
    spot.position.set(6, 7, 5);
    spot.target.position.set(3, 0, 2);
    scene.add(lamp, spot, spot.target);
  },
  materials() {
    renderer.toneMapping = THREE.NoToneMapping;
    const map = checks();
    map.wrapS = map.wrapT = THREE.RepeatWrapping;
    map.generateMipmaps = true;
    map.minFilter = THREE.LinearMipmapLinearFilter;
    const twice = map.clone();
    twice.repeat.set(3, 2);
    twice.offset.set(0.1, 0);
    const ball = new THREE.IcosahedronGeometry(0.8, 5);
    const cloth = { color: 0xd05060, map, bumpMap: map, bumpScale: 0.35, roughness: 0.9 };
    [
      standard(cloth),
      new THREE.MeshPhysicalMaterial({ ...cloth, sheen: 0.65, sheenRoughness: 0.85, sheenColor: 0xff80a0 }),
      standard({ map: twice }),
    ].forEach((paint, i) => mesh(ball, paint, [i * 2 - 4, 0.9, 0]));
    const glass = standard({ color: 0xbfe8de, roughness: 0.1, transparent: true, opacity: 0.35, side: THREE.DoubleSide, forceSinglePass: true });
    mesh(new THREE.CylinderGeometry(0.8, 0.6, 1.8, 16, 1, true), glass, [2.2, 1, 0.5], false);
    const light = new THREE.MeshBasicMaterial({ color: 0x4080ff, blending: THREE.AdditiveBlending, transparent: true, depthWrite: false });
    mesh(new THREE.CircleGeometry(0.9, 24), light, [3.8, 1.2, 1], false);
    const torus = new THREE.TorusGeometry(0.7, 0.25, 10, 24);
    const places = torus.attributes.position;
    const colors = Array.from({ length: places.count }, (_, i) => [places.getX(i) + 0.5, places.getY(i) + 0.5, 0.4]).flat();
    torus.setAttribute('color', new THREE.Float32BufferAttribute(colors, 3));
    mesh(torus, standard({ vertexColors: true, roughness: 0.4 }), [4.2, 1, -1]);
    const many = new THREE.InstancedMesh(new THREE.BoxGeometry(0.4, 0.4, 0.4), standard({ roughness: 0.7 }), 40);
    for (let k = 0; k < 40; k++) {
      const turned = new THREE.Quaternion().setFromEuler(new THREE.Euler(k, k * 0.3, 0));
      const at = new THREE.Vector3(k * 0.26 - 5, 0.3 + Math.sin(k * 0.7) * 0.2, 3);
      many.setMatrixAt(k, new THREE.Matrix4().compose(at, turned, new THREE.Vector3(1, 1, 1)));
      many.setColorAt(k, new THREE.Color(k / 40, 0.5, 1 - k / 40));
    }
    many.castShadow = many.receiveShadow = true;
    scene.add(many);
  },
  bloom() {
    scene.fog = new THREE.FogExp2(0x1a4450, 0.06);
    renderer.toneMappingExposure = 0.92;
    const ball = new THREE.IcosahedronGeometry(0.6, 2);
    [0x8ff5d2, 0xffc98a, 0xe8604c].forEach((color, i) => {
      const glow = new THREE.MeshBasicMaterial({ color: new THREE.Color(color).multiplyScalar(4) });
      mesh(ball, glow, [i * 2.6 - 2.6, 2.4, -i * 2], false);
      mesh(ball, standard({ color }), [i * 2.6 - 2.6, 0.7, 1]);
    });
    const composer = new EffectComposer(renderer, new THREE.WebGLRenderTarget(640, 400, { type: THREE.HalfFloatType, samples: 4 }));
    composer.addPass(new RenderPass(scene, camera));
    composer.addPass(new UnrealBloomPass(new THREE.Vector2(640, 400), 0.42, 0.55, 1.25));
    composer.addPass(new OutputPass());
    draw = () => composer.render();
  },
  shaders() {
    scene.fog = new THREE.Fog(0x1a4450, 8, 24);
    const paint = standard({ color: 0xf2b441 });
    const wave = 'transformed.y += sin(transformed.x * 3.0 + 1.0) * 0.2;';
    const change = (shader) => {
      shader.vertexShader = shader.vertexShader
        .replace('#include <common>', '#include <common>\nvarying vec3 vAt;')
        .replace('#include <begin_vertex>', `#include <begin_vertex>\n${wave}\nvAt = (modelMatrix * vec4(transformed, 1.0)).xyz;`);
      shader.fragmentShader = shader.fragmentShader
        .replace('#include <common>', '#include <common>\nvarying vec3 vAt;')
        .replace('#include <color_fragment>', 'diffuseColor.rgb *= 0.5 + 0.5 * step(0.5, fract(vAt.x * 2.0));')
        .replace('#include <lights_fragment_end>', '#include <lights_fragment_end>\nreflectedLight.directDiffuse *= 0.5;');
    };
    paint.onBeforeCompile = change;
    const cloth = mesh(new THREE.BoxGeometry(6, 1, 2, 40, 1, 1), paint, [0, 1, 0]);
    cloth.customDepthMaterial = new THREE.MeshDepthMaterial();
    cloth.customDepthMaterial.onBeforeCompile = (shader) => {
      shader.vertexShader = shader.vertexShader.replace('#include <begin_vertex>', `#include <begin_vertex>\n${wave}`);
    };
    const dots = new THREE.BufferGeometry();
    dots.setAttribute('position', new THREE.Float32BufferAttribute(Array.from({ length: 30 }, (_, i) => [i * 0.3 - 4.5, 2.5 + Math.sin(i) * 0.5, 0]).flat(), 3));
    dots.setAttribute('aSize', new THREE.Float32BufferAttribute(Array.from({ length: 30 }, (_, i) => 0.2 + (i % 5) * 0.1), 1));
    const material = new THREE.ShaderMaterial({
      transparent: true,
      depthWrite: false,
      vertexShader: `attribute float aSize; varying float vSize; void main() { vSize = aSize; vec4 p = modelViewMatrix * vec4(position, 1.0);
        gl_PointSize = aSize * 400.0 / -p.z; gl_Position = projectionMatrix * p; }`,
      fragmentShader: `varying float vSize; void main() { float r = length(gl_PointCoord - 0.5) * 2.0; if (r > 1.0) discard;
        gl_FragColor = vec4(vSize, 0.6, 0.3, 1.0 - r);
        #include <colorspace_fragment>
      }`,
    });
    const points = new THREE.Points(dots, material);
    points.frustumCulled = false;
    const lines = new THREE.LineSegments(new THREE.EdgesGeometry(new THREE.BoxGeometry(2, 2, 2)), new THREE.LineBasicMaterial({ color: 0xffffff }));
    lines.position.set(4, 1.5, 0);
    lines.rotation.set(0.2, 0.4, 0);
    const label = new THREE.Sprite(new THREE.SpriteMaterial({ map: checks(), opacity: 0.8, rotation: 0.4 }));
    label.material.map.flipY = false;
    label.position.set(-4, 3, 0);
    label.scale.set(1.5, 0.75, 1);
    scene.add(points, lines, label);
  },
  environment() {
    const around = new THREE.Scene();
    around.background = new THREE.Color(0);
    for (const [color, power, at] of [
      [0x33ccff, 2.5, [-6, 4, -4]],
      [0xff3366, 2.5, [6, 4, 4]],
      [0xffcc88, 1.2, [0, 8, 0]],
    ]) {
      const paint = new THREE.MeshBasicMaterial({ color: new THREE.Color(color).multiplyScalar(power), side: THREE.DoubleSide });
      const one = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), paint);
      one.position.set(...at);
      one.up.set(0.1, 1, 0);
      one.lookAt(0, 0, 0);
      one.scale.set(8, 8, 1);
      around.add(one);
    }
    scene.environment = new THREE.PMREMGenerator(renderer).fromScene(around, 0, 0.1, 1000).texture;
    const ball = new THREE.SphereGeometry(0.9, 48, 32);
    for (let i = 0; i < 10; i++) {
      const [x, y] = [i % 5, Math.floor(i / 5)];
      mesh(ball, standard({ color: 0xd0d0d0, roughness: x * 0.25, metalness: y }), [x * 2 - 4, y * 2, 0], false);
    }
  },
  async fighter() {
    const load = (file) => new GLTFLoader().loadAsync(`/kowloon/fighter/${file}.glb`);
    const [body, hook] = await Promise.all([load('ybot'), load('hook')]);
    body.scene.scale.setScalar(0.025);
    body.scene.traverse((one) => {
      if (one.isMesh) one.castShadow = one.receiveShadow = true;
    });
    scene.add(body.scene);
    const mixer = new THREE.AnimationMixer(body.scene);
    mixer.clipAction(hook.animations[0]).play();
    mixer.update(0.4);
  },
};
await scenes[name]();
let count = 0;
renderer.setAnimationLoop(() => {
  draw();
  count += 1;
  if (count > 2) said.textContent = 'drawn';
});

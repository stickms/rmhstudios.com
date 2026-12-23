/** Small modelling kit: primitives with a colour and a transform, merged into one flat-shaded geometry per part. */
import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';

type V3 = readonly [number, number, number];
export interface Place {
  p?: V3;
  r?: V3;
  s?: V3 | number;
}

export class Builder {
  private parts: THREE.BufferGeometry[] = [];

  add(geo: THREE.BufferGeometry, color: number, { p = [0, 0, 0], r = [0, 0, 0], s = 1 }: Place = {}, tip?: number): this {
    const g = geo.index ? geo.toNonIndexed() : geo.clone();
    geo.dispose();
    for (const name of Object.keys(g.attributes)) if (name !== 'position' && name !== 'normal') g.deleteAttribute(name);
    const scale = typeof s === 'number' ? new THREE.Vector3(s, s, s) : new THREE.Vector3(...s);
    const n = g.attributes.position!.count;
    const a = new THREE.Color(color);
    const b = tip === undefined ? a : new THREE.Color(tip);
    // The tip colour blends in along the part's own height, before it is placed.
    g.computeBoundingBox();
    const box = g.boundingBox!;
    const span = Math.max(1e-6, box.max.y - box.min.y);
    const colors = new Float32Array(n * 3);
    const c = new THREE.Color();
    for (let i = 0; i < n; i++) {
      c.lerpColors(a, b, (g.attributes.position!.getY(i) - box.min.y) / span).toArray(colors, i * 3);
    }
    g.setAttribute('color', new THREE.BufferAttribute(colors, 3));
    g.applyMatrix4(
      new THREE.Matrix4().compose(new THREE.Vector3(...p), new THREE.Quaternion().setFromEuler(new THREE.Euler(...r)), scale),
    );
    this.parts.push(g);
    return this;
  }

  box(w: number, h: number, d: number, color: number, at?: Place, tip?: number): this {
    return this.add(new THREE.BoxGeometry(w, h, d), color, at, tip);
  }
  tube(top: number, bottom: number, h: number, sides: number, color: number, at?: Place, tip?: number): this {
    return this.add(new THREE.CylinderGeometry(top, bottom, h, sides), color, at, tip);
  }
  ball(r: number, color: number, at?: Place, detail = 1, tip?: number): this {
    return this.add(new THREE.IcosahedronGeometry(r, detail), color, at, tip);
  }
  /** A round bar between two points. */
  bar(a: V3, b: V3, r: number, color: number, sides = 5, r2 = r): this {
    const from = new THREE.Vector3(...a);
    const dir = new THREE.Vector3(...b).sub(from);
    const len = dir.length();
    const q = new THREE.Quaternion().setFromUnitVectors(new THREE.Vector3(0, 1, 0), dir.normalize());
    const e = new THREE.Euler().setFromQuaternion(q);
    const m = from.addScaledVector(dir, len / 2);
    return this.tube(r2, r, len, sides, color, { p: [m.x, m.y, m.z], r: [e.x, e.y, e.z] });
  }

  geometry(): THREE.BufferGeometry {
    const g = mergeGeometries(this.parts);
    this.parts.forEach((p) => p.dispose());
    this.parts = [];
    g.computeVertexNormals();
    return g;
  }
  mesh(material: THREE.Material = SOLID): THREE.Mesh {
    const m = new THREE.Mesh(this.geometry(), material);
    m.castShadow = m.receiveShadow = true;
    return m;
  }
}

export const SOLID = new THREE.MeshStandardMaterial({ vertexColors: true, flatShading: true, roughness: 0.86, metalness: 0.02 });
export const BRASS = new THREE.MeshStandardMaterial({ vertexColors: true, flatShading: true, roughness: 0.38, metalness: 0.75 });

/** Light-emitting parts. Values over 1 are what the bloom pass picks up. */
export function glow(color: number, power: number): THREE.MeshBasicMaterial {
  return new THREE.MeshBasicMaterial({ color: new THREE.Color(color).multiplyScalar(power), fog: true });
}

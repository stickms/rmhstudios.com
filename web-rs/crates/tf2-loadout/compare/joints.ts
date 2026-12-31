/** Skeletons put on each other, and bones that swing. */
import { Bone, BufferGeometry, Group, Matrix4, Object3D, Quaternion, Skeleton, SkinnedMesh, Vector3 } from 'three';
import { boneMerge } from '@/lib/tf2-loadout/bone-merge';
import { resetJiggle, setupJiggle, stepJiggle, type JiggleSpec } from '@/lib/tf2-loadout/jiggle';
import type { Case } from '../../../../scripts/web-rs/compare';
import { dice, near, type Dice } from './base';

export const KEPT = 30;

const NAMES = ['bip_pelvis', 'bip_spine', 'bip_foot_l', 'bip_foot_r', 'bip_head', 'spring_1', 'spring_2', 'prop'];

type Joint = { name: string; parent: number | null };
/** Bones in the order a walk from the root meets them. */
function skeleton(d: Dice, most: number) {
  const root = new Group();
  const names = [...NAMES]; // The loader gives no two nodes one name.
  const all = Array.from({ length: d.upTo(most + 1) }, () => {
    const bone = new Bone();
    bone.name = names.splice(d.upTo(names.length), 1)[0]!;
    return bone;
  });
  all.forEach((bone, i) => (i && d.odds(0.8) ? all[d.upTo(i)]! : root).add(bone));
  const bones: Bone[] = [];
  root.traverse((o) => void ((o as Bone).isBone && bones.push(o as Bone)));
  const list: Joint[] = bones.map((bone) => ({
    name: bone.name,
    parent: bones.indexOf(bone.parent as Bone) < 0 ? null : bones.indexOf(bone.parent as Bone),
  }));
  return { root, bones, list };
}

const turn = (d: Dice) => new Quaternion(d.range(-1, 1), d.range(-1, 1), d.range(-1, 1), d.range(-1, 1)).normalize();
const place = (d: Dice, far: number) => new Vector3(d.range(-far, far), d.range(-far, far), d.range(-far, far));
const scale = (d: Dice) => (d.odds(0.5) ? new Vector3(1, 1, 1) : new Vector3(1, 1, 1).multiplyScalar(d.range(0.5, 2)));

function swinging(d: Dice): Case {
  const root = new Group();
  // Each bone is under one before it, so a bone that swings may move others that do.
  const bones = Array.from({ length: 1 + d.upTo(5) }, (_, i) => {
    const bone = new Bone();
    bone.name = `b${i}`;
    bone.position.copy(place(d, 1));
    bone.quaternion.copy(turn(d));
    bone.scale.copy(scale(d));
    return bone;
  });
  const parents = bones.map((bone, i) => {
    const under = i && d.odds(0.8) ? d.upTo(i) : null;
    (under === null ? root : bones[under]!).add(bone);
    return under;
  });
  const specs: JiggleSpec[] = bones
    .filter(() => d.odds(0.7))
    .map((bone) => ({
      bone: d.odds(0.05) ? 'gone' : bone.name,
      length: d.odds(0.05) ? 0 : d.range(0.05, 3),
      yawStiffness: d.range(0, 400),
      yawDamping: d.range(0, 10),
      pitchStiffness: d.range(0, 400),
      pitchDamping: d.range(0, 10),
      alongStiffness: d.range(0, 400),
      alongDamping: d.range(0, 10),
      angleLimit: d.odds(0.5) ? 0 : d.range(0.05, 1),
    }));
  const local = bones.map((b) => [b.position.toArray(), b.quaternion.toArray(), b.scale.toArray()]);
  const jiggle = setupJiggle(root, specs);
  const frames: unknown[] = [];
  const got: unknown[] = [jiggle.map((b) => bones.indexOf(b.node as Bone))];
  let [at, heading] = [place(d, 1), turn(d)];
  for (let frame = 0; frame < 12; frame++) {
    at = at.clone().add(place(d, 0.1));
    if (d.odds(0.5)) heading = heading.clone().slerp(turn(d), 0.1);
    const size = scale(d);
    const dt = d.pick([1 / 60, 1 / 144, 1 / 24, 0.1, 0]);
    const reset = d.odds(0.05);
    root.position.copy(at);
    root.quaternion.copy(heading);
    root.scale.copy(size);
    root.updateMatrix();
    frames.push([root.matrix.toArray(), dt, reset]);
    if (reset) resetJiggle(jiggle);
    stepJiggle(jiggle, dt);
    got.push(jiggle.map((b) => b.node.quaternion.toArray().map(near)));
  }
  return { ask: { bones: bones.map((b) => b.name), parents, local, specs: JSON.stringify(specs), frames }, got };
}

function merging(d: Dice): Case {
  const [own, body] = [skeleton(d, 7), skeleton(d, 7)];
  const ask = { own: own.list, body: body.list };
  if (own.bones.length) {
    const mesh = new SkinnedMesh(new BufferGeometry());
    mesh.bind(
      new Skeleton(
        own.bones,
        own.bones.map(() => new Matrix4()),
      ),
    );
    own.root.add(mesh);
    const merged = boneMerge(own.root, body.root);
    if (merged) {
      const place = (bone: Object3D) => {
        const at = body.bones.indexOf(bone as Bone);
        return at < 0 ? null : at;
      };
      return {
        ask,
        got: {
          joints: mesh.skeleton.bones.map(place),
          moved: merged.moved.map((bone) => [own.bones.indexOf(bone), place(bone.parent!)]),
        },
      };
    }
  }
  return { ask, got: null };
}

export function* cases(count: number): Generator<Case> {
  for (let i = 0; i < count; i++) yield (i % 2 ? merging : swinging)(dice(i * 7919 + 3));
}

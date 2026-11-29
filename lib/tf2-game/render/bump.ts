/**
 * Radiosity normal mapping (Source's "bumped lightmaps"), pure maths shared by the level
 * compilers that bake them and by the renderer's shader (the GLSL in materials.ts mirrors
 * `bumpWeights`).
 *
 * A bumped face stores, per light style, four luxel blocks (SDK layout, see `faceStyle0Offset`
 * in lightmap.ts): the flat lightmap, then the irradiance a surface would receive if its normal
 * pointed along each of three fixed tangent-space directions (`BUMP_BASIS`, the SDK's
 * `g_localBumpBasis`). Per pixel the shader weights the three by the normal-mapped normal.
 *
 * Tangent space is the face's own texture space: X along the texture S axis, Y along T (down the
 * image, in Source's texture-vector sense), Z the face normal. Normal maps in the OpenGL
 * convention (+Y up the image) therefore enter as (x, -y, z) — `openglNormalToTangent`.
 */

const R6 = Math.sqrt(6);
const R3 = Math.sqrt(3);

/** SDK `g_localBumpBasis`: three unit vectors 120° apart about the normal, 54.7° above the plane. */
export const BUMP_BASIS: ReadonlyArray<readonly [number, number, number]> = [
  [Math.sqrt(2 / 3), 0, 1 / R3],
  [-1 / R6, Math.SQRT1_2, 1 / R3],
  [-1 / R6, -Math.SQRT1_2, 1 / R3],
];

/**
 * The bake scales each basis lightmap by this over the bare cosine so a flat normal (which sees the
 * average of the three) reproduces the flat lightmap for a light along the face normal: a basis
 * makes a 54.7° angle with it, cos = 1/√3.
 */
export const BUMP_LIGHT_GAIN = R3;
/** Highest value of `BUMP_LIGHT_GAIN × cos` the bake allows (keeps tilted-toward-light texels from blowing out). */
export const BUMP_LIGHT_CAP = 1.5;

/** Weights of the three basis lightmaps for a unit tangent-space normal (sum to 1). */
export function bumpWeights(
  nx: number,
  ny: number,
  nz: number,
  out: [number, number, number] = [0, 0, 0],
) {
  let sum = 0;
  for (let i = 0; i < 3; i++) {
    const b = BUMP_BASIS[i];
    const d = Math.max(0, Math.min(1, nx * b[0] + ny * b[1] + nz * b[2]));
    out[i] = d * d;
    sum += out[i];
  }
  const k = 1 / Math.max(sum, 1e-4);
  out[0] *= k;
  out[1] *= k;
  out[2] *= k;
  return out;
}

/** An OpenGL-convention (+Y up the image) tangent-space normal in texture space (Y down). */
export function openglNormalToTangent(x: number, y: number, z: number): [number, number, number] {
  return [x, -y, z];
}

export interface TangentFrame {
  /** Unit, in the face plane, along texture S. */
  s: [number, number, number];
  /** Unit, in the face plane, along (the positive side of) texture T. */
  t: [number, number, number];
  /** The unit face normal. */
  n: [number, number, number];
}

/**
 * The tangent frame of a face from its texinfo texture vectors (`textureVecs` rows 0 and 1 — only
 * their xyz parts are used) and its unit normal, in the same space as the inputs. `t` keeps the
 * side of the texture's T axis even for mirrored mappings (the frame is then left-handed, which is
 * correct: the normal map is mirrored too). Degenerate inputs fall back to any perpendicular.
 */
export function bumpTangentFrame(
  sv: ArrayLike<number>,
  tv: ArrayLike<number>,
  n: ArrayLike<number>,
  out?: TangentFrame,
): TangentFrame {
  const o = out ?? { s: [0, 0, 0], t: [0, 0, 0], n: [0, 0, 0] };
  let nx = n[0];
  let ny = n[1];
  let nz = n[2];
  const nl = Math.hypot(nx, ny, nz) || 1;
  nx /= nl;
  ny /= nl;
  nz /= nl;
  let sx = sv[0];
  let sy = sv[1];
  let sz = sv[2];
  const d = sx * nx + sy * ny + sz * nz;
  sx -= nx * d;
  sy -= ny * d;
  sz -= nz * d;
  let sl = Math.hypot(sx, sy, sz);
  if (sl < 1e-9) {
    // Texture S along the normal: any perpendicular.
    if (Math.abs(nx) < 0.9) {
      sx = 0;
      sy = nz;
      sz = -ny;
    } else {
      sx = -nz;
      sy = 0;
      sz = nx;
    }
    sl = Math.hypot(sx, sy, sz) || 1;
  }
  sx /= sl;
  sy /= sl;
  sz /= sl;
  // n × s lies along T when (s, t, n) is right-handed.
  let tx = ny * sz - nz * sy;
  let ty = nz * sx - nx * sz;
  let tz = nx * sy - ny * sx;
  const cx = sv[1] * tv[2] - sv[2] * tv[1];
  const cy = sv[2] * tv[0] - sv[0] * tv[2];
  const cz = sv[0] * tv[1] - sv[1] * tv[0];
  if (cx * nx + cy * ny + cz * nz < 0) {
    tx = -tx;
    ty = -ty;
    tz = -tz;
  }
  o.s[0] = sx;
  o.s[1] = sy;
  o.s[2] = sz;
  o.t[0] = tx;
  o.t[1] = ty;
  o.t[2] = tz;
  o.n[0] = nx;
  o.n[1] = ny;
  o.n[2] = nz;
  return o;
}

/** World direction of basis `i` for a frame. */
export function bumpBasisWorld(
  f: TangentFrame,
  i: number,
  out: [number, number, number] = [0, 0, 0],
) {
  const b = BUMP_BASIS[i];
  for (let k = 0; k < 3; k++) out[k] = f.s[k] * b[0] + f.t[k] * b[1] + f.n[k] * b[2];
  return out;
}

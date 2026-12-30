precision highp float;
precision highp int;
uniform vec3 cameraPosition;
out vec4 oColor;
uniform sampler2D uMap;
uniform float uHasMap;
uniform vec3 uColor;
uniform float uCutoff;
uniform vec3 uAmbientCube[6];
uniform vec3 uSunDir;
uniform vec3 uSunColor;
uniform vec3 uLocalDir[2];
uniform vec3 uLocalColor[2];
uniform vec4 uPhong;    // exponent, boost, base-alpha mask (0/1), enabled
uniform vec3 uFresnel;  // $phongfresnelranges
uniform vec3 uRim;      // exponent, boost, enabled
uniform vec3 uSelfIllumTint;
uniform vec3 uTint;
uniform vec3 uGlow;
uniform float uAlpha;
uniform float uCloak;
uniform vec3 uCloakColor;
uniform vec4 uFogColor;
uniform vec2 uFogRange;
uniform vec4 uSheen;
uniform float uSheenTime;
#ifdef PAINT
uniform vec3 uPaint;
uniform float uPaintOn;
uniform vec3 uPaintDefault;
uniform float uPaintReplace;
uniform float uPaintMasked;
#endif
in vec2 vUv;
in vec3 vNormalW;
in vec3 vWorldPos;
in vec3 vObjPos;
in float vDepth;
vec3 tf2AmbientCube(vec3 n, vec3 c0, vec3 c1, vec3 c2, vec3 c3, vec3 c4, vec3 c5) {
  vec3 s = vec3(n.z, n.x, n.y); // Source axes
  vec3 sq = s * s;
  return sq.x * (s.x < 0.0 ? c1 : c0) + sq.y * (s.y < 0.0 ? c3 : c2) + sq.z * (s.z < 0.0 ? c5 : c4);
}
float bayer4(vec2 p) {
  vec2 q = mod(floor(p), 4.0);
  int i = int(q.x + q.y * 4.0);
  float m[16] = float[16](0.,8.,2.,10.,12.,4.,14.,6.,3.,11.,1.,9.,15.,7.,13.,5.);
  return (m[i] + 0.5) / 16.0;
}
float hash3(vec3 p) {
  p = fract(p * 0.3183099 + 0.1);
  p *= 17.0;
  return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}
float noise3(vec3 x) {
  vec3 i = floor(x);
  vec3 f = fract(x);
  f = f * f * (3.0 - 2.0 * f);
  return mix(mix(mix(hash3(i + vec3(0,0,0)), hash3(i + vec3(1,0,0)), f.x),
                 mix(hash3(i + vec3(0,1,0)), hash3(i + vec3(1,1,0)), f.x), f.y),
             mix(mix(hash3(i + vec3(0,0,1)), hash3(i + vec3(1,0,1)), f.x),
                 mix(hash3(i + vec3(0,1,1)), hash3(i + vec3(1,1,1)), f.x), f.y), f.z);
}
// $lightwarptexture stand-in: half-Lambert squared, mid-tones warmed.
vec3 lightwarp(float x) {
  float w = x * x;
  return vec3(w) * mix(vec3(1.06, 0.9, 0.84), vec3(1.0), x);
}
void main() {
  if (uAlpha < 1.0 && uAlpha < bayer4(gl_FragCoord.xy)) discard;
  float edge = 1.0;
  if (uCloak > 0.0) {
    float n = noise3(vObjPos * 22.0) * 0.7 + noise3(vObjPos * 61.0) * 0.3;
    float cut = uCloak * 1.08 - 0.04;
    if (n < cut) discard;
    edge = smoothstep(cut, cut + 0.07, n);
  }
  vec4 albedo = uHasMap > 0.5 ? texture(uMap, vUv) : vec4(1.0);
  albedo.rgb *= uColor;
#ifdef PAINT
  // The game's paint tint (BLENDTINTBYBASEALPHA): where the base alpha says, the paint colour
  // multiplies the albedo, replacing it by the material's factor; unpainted, its own tint.
  vec3 paintC = uPaintOn > 0.5 ? uPaint : uPaintDefault;
  vec3 paintTinted = mix(albedo.rgb * paintC, paintC, uPaintReplace);
  albedo.rgb = mix(albedo.rgb, paintTinted, mix(1.0, albedo.a, uPaintMasked));
  albedo.a = mix(albedo.a, 1.0, uPaintMasked);
#endif
#ifdef ALPHATEST
  if (albedo.a < uCutoff) discard;
#endif
  vec3 n = normalize(vNormalW);
  if (!gl_FrontFacing) n = -n;
  vec3 v = normalize(cameraPosition - vWorldPos);
#ifdef UNLIT
  vec3 c = albedo.rgb;
#else
  float ndl = dot(n, uSunDir);
  vec3 diffuse = tf2AmbientCube(n, uAmbientCube[0], uAmbientCube[1], uAmbientCube[2], uAmbientCube[3], uAmbientCube[4], uAmbientCube[5])
    + uSunColor * lightwarp(ndl * 0.5 + 0.5)
    + uLocalColor[0] * lightwarp(dot(n, uLocalDir[0]) * 0.5 + 0.5)
    + uLocalColor[1] * lightwarp(dot(n, uLocalDir[1]) * 0.5 + 0.5);
  vec3 c = albedo.rgb * diffuse;
  float ndv = clamp(dot(n, v), 0.0, 1.0);
  if (uPhong.w > 0.5) {
    float f = (1.0 - ndv) * (1.0 - ndv);
    float fres = f < 0.5 ? mix(uFresnel.x, uFresnel.y, f * 2.0) : mix(uFresnel.y, uFresnel.z, f * 2.0 - 1.0);
    float mask = uPhong.z > 0.5 ? albedo.a : 0.6;
    vec3 r = reflect(-uSunDir, n);
    float spec = pow(max(dot(r, v), 0.0), max(uPhong.x, 1.0)) * uPhong.y * fres * mask;
    c += uSunColor * spec * step(0.0, ndl);
  }
  if (uRim.z > 0.5) {
    vec3 amb = tf2AmbientCube(v, uAmbientCube[0], uAmbientCube[1], uAmbientCube[2], uAmbientCube[3], uAmbientCube[4], uAmbientCube[5]);
    float rim = pow(1.0 - ndv, max(uRim.x, 1.0)) * uRim.y * max(n.y, 0.0);
    c += amb * rim * 0.5;
  }
#ifdef SELFILLUM
  c = mix(c, albedo.rgb * uSelfIllumTint, albedo.a);
#endif
#endif
  if (uSheen.a > 0.0) {
    // Killstreak sheen: a rim in the sheen's colour, and a bright band that sweeps along the
    // weapon (a diagonal of its own model space, metres) in 0.8 s, every 2.5 s.
    float sv = 1.0 - clamp(dot(n, v), 0.0, 1.0);
    float phase = fract(uSheenTime * 0.4) * 2.5;
    float along = dot(vObjPos, vec3(0.3, 0.45, 0.84));
    float band = exp(-pow((along - (-0.7 + phase * 1.75)) * 9.0, 2.0));
    float rimS = pow(sv, 2.5);
    // Brighter where the weapon is lit, never gone in the dark.
    float lit = clamp(0.3 + 2.5 * dot(c, vec3(0.3, 0.59, 0.11)), 0.3, 1.0);
    c += uSheen.rgb * uSheen.a * lit * (0.18 * rimS + band * (0.5 + 0.7 * rimS));
  }
  c *= uTint;
  c += uGlow * pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 2.0);
  if (uCloak > 0.0) c = mix(uCloakColor, c, edge);
#ifdef TRANSLUCENT
  float a = albedo.a;
#else
  float a = 1.0;
#endif
  if (uFogRange.y > uFogRange.x) {
    float fo = clamp((vDepth - uFogRange.x) / (uFogRange.y - uFogRange.x), 0.0, uFogColor.a);
    c = mix(c, uFogColor.rgb, fo);
  }
  oColor = vec4(c, a);
  oColor.rgb = mix(pow(oColor.rgb, vec3(0.41666)) * 1.055 - 0.055, oColor.rgb * 12.92, vec3(lessThanEqual(oColor.rgb, vec3(0.0031308))));
}

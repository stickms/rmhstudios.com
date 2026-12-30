uniform vec4 uColor, uUvAt;
uniform float uCutoff;
#ifdef MAP
uniform sampler2D uMap;
#endif
#ifdef GLOW_MAP
uniform sampler2D uGlowMap;
#endif
uniform vec3 uGlow;
#ifdef LIT
uniform vec2 uRoughMetal;
uniform vec4 uSheen;
uniform float uMirror;
uniform float uTakes;
uniform sampler2D uDfg;
#ifdef NORMAL_MAP
uniform sampler2D uNormalMap;
#endif
#ifdef BUMP_MAP
uniform sampler2D uBumpMap;
#endif
uniform float uBumps;
#ifdef ROUGH_MAP
uniform sampler2D uRoughMap;
#endif
#ifdef SHADE_MAP
uniform sampler2D uShadeMap;
#endif
#ifdef ENVIRONMENT
uniform samplerCube uEnvironment, uEnvironmentSoft;
#endif
#if defined(SUN_SHADOW) || defined(SPOT_SHADOW)
#ifdef SUN_SHADOW
uniform highp sampler2DShadow uShadow;
#endif
#ifdef SPOT_SHADOW
uniform highp sampler2DShadow uSpotShadow;
#endif
float shadowed(highp sampler2DShadow map, mat4 by, vec4 how, vec3 n) {
  vec4 at = by * vec4(vWorld + n * how.y, 1.0);
  at.xyz /= at.w;
  at.z += how.x;
  if (at.x < 0.0 || at.x > 1.0 || at.y < 0.0 || at.y > 1.0 || at.z > 1.0) return 1.0;
  float phi = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) * 6.283185307;
  float sum = 0.0;
  for (int i = 0; i < 5; i++) {
    float a = float(i) * 2.399963229728653 + phi;
    sum += texture(map, vec3(at.xy + vec2(cos(a), sin(a)) * sqrt((float(i) + 0.5) / 5.0) * how.z * how.w, at.z));
  }
  return sum * 0.2;
}
#endif

struct Surface {
  vec3 base, diffuse, f0;
  float rough, metal;
  vec3 more;
};
vec3 shineOf(vec3 l, vec3 v, vec3 n, Surface s) {
  float a = s.rough * s.rough, a2 = a * a;
  vec3 h = normalize(l + v);
  float nl = saturate(dot(n, l)), nv = saturate(dot(n, v)), nh = saturate(dot(n, h)), vh = saturate(dot(v, h));
  float gv = nl * sqrt(a2 + (1.0 - a2) * nv * nv), gl = nv * sqrt(a2 + (1.0 - a2) * nl * nl);
  float d = nh * nh * (a2 - 1.0) + 1.0;
  float f = exp2((-5.55473 * vh - 6.98316) * vh);
  return (s.f0 * (1.0 - f) + f) * (0.5 / max(gv + gl, 1e-6)) * (a2 / (PI * d * d));
}
#ifdef SHEEN
float sheenAt(float nv, float r) {
  float one = 1.0 / (r + 0.1);
  return saturate(exp((-1.9362 + 1.0678 * r + 0.4573 * r * r - 0.8469 * one) * nv
    - 0.6014 + 0.5538 * r - 0.4670 * r * r - 0.1255 * one));
}
#endif
void lit(vec3 l, vec3 color, vec3 v, vec3 n, Surface s, inout vec3 direct, inout vec3 shine) {
  float nl = saturate(dot(n, l));
  vec3 h = normalize(l + v);
  float vh = saturate(dot(v, h));
  vec3 light = nl * color;
#ifdef SHEEN
  float nv = saturate(dot(n, v)), nh = saturate(dot(n, h)), one = 1.0 / (uSheen.w * uSheen.w);
  float d = (2.0 + one) * pow(max(1.0 - nh * nh, 0.0078125), one * 0.5) / (2.0 * PI);
  shine += light * uSheen.rgb * d * saturate(1.0 / (4.0 * (nl + nv - nl * nv)));
  light *= 1.0 - max(uSheen.r, max(uSheen.g, uSheen.b)) * max(sheenAt(nv, uSheen.w), sheenAt(nl, uSheen.w));
#endif
  shine += light * shineOf(l, v, n, s) * s.more;
  float f = exp2((-5.55473 * vh - 6.98316) * vh);
  direct += light * s.diffuse / PI * (1.0 - (0.04 * (1.0 - f) + f));
}
float fades(float away, float most, float decay) {
  float k = 1.0 / max(pow(away, decay), 0.01);
  if (most > 0.0) { float r = away / most; r *= r; k *= pow(saturate(1.0 - r * r), 2.0); }
  return k;
}
void scatter(vec2 fab, vec3 f0, out vec3 once, out vec3 more) {
  once = f0 * fab.x + fab.y;
  float lost = 1.0 - fab.x - fab.y;
  vec3 mean = f0 + (1.0 - f0) * 0.047619;
  more = once * mean / (1.0 - lost * mean) * lost;
}
#endif
//HEAD
void main() {
#ifdef CUT
  if (dot(vec4(vWorld, 1.0), uCut) < 0.0) discard;
#endif
  vec2 uv = vUv * uUvAt.xy + uUvAt.zw;
  vec4 base = uColor * vTint;
#ifdef COLORS
  base *= vColor;
#endif
#ifdef MAP
  base *= texture(uMap, uv);
#endif
  vec3 glow = uGlow;
#ifdef GLOW_MAP
  glow *= texture(uGlowMap, uv).rgb;
#endif
  float rough = 1.0, metal = 0.0;
  float depth = vDepth;
  float side = gl_FrontFacing ? 1.0 : -1.0;
#ifdef FLAT
  vec3 normal = normalize(cross(dFdx(vTo), dFdy(vTo)));
#else
  vec3 normal = normalize(vNormal);
#ifdef BOTH
  normal *= side;
#endif
#endif
#ifdef LIT
  rough = uRoughMetal.x;
  metal = uRoughMetal.y;
#ifdef ROUGH_MAP
  vec4 roughAt = texture(uRoughMap, uv);
  rough *= roughAt.g;
  metal *= roughAt.b;
#endif
#endif
//COLOR
#ifdef CUTOFF
  if (base.a < uCutoff) discard;
#endif
//NORMAL
#ifndef LIT
  vec3 light = base.rgb;
#else
  vec3 plain = normal;
#ifdef NORMAL_MAP
  {
    vec3 q0 = dFdx(vTo), q1 = dFdy(vTo);
    vec2 s0 = dFdx(uv), s1 = dFdy(uv);
    vec3 p1 = cross(q1, normal), p0 = cross(normal, q0);
    vec3 t = p1 * s0.x + p0 * s1.x, b = p1 * s0.y + p0 * s1.y;
    float det = max(dot(t, t), dot(b, b)), k = det == 0.0 ? 0.0 : inversesqrt(det);
#ifdef BOTH
    k *= side;
#endif
    vec3 at = texture(uNormalMap, uv).xyz * 2.0 - 1.0;
    at.xy *= uBumps;
    normal = normalize(mat3(t * k, b * k, normal) * at);
  }
#endif
#ifdef BUMP_MAP
  {
    float here = uBumps * texture(uBumpMap, uv).x;
    float dx = uBumps * texture(uBumpMap, uv + dFdx(uv)).x - here, dy = uBumps * texture(uBumpMap, uv + dFdy(uv)).x - here;
    vec3 sx = normalize(dFdx(vTo)), sy = normalize(dFdy(vTo));
    vec3 r1 = cross(sy, normal), r2 = cross(normal, sx);
    float det = dot(sx, r1) * side;
    normal = normalize(abs(det) * normal - sign(det) * (dx * r1 + dy * r2));
  }
#endif
  Surface s;
  s.base = base.rgb;
  s.diffuse = base.rgb * (1.0 - metal);
  s.f0 = mix(vec3(0.04), base.rgb, metal);
  s.metal = metal;
  vec3 dxy = max(abs(dFdx(plain)), abs(dFdy(plain)));
  s.rough = min(max(rough, 0.045) + max(max(dxy.x, dxy.y), dxy.z), 1.0);
  vec3 v = uIsFlat > 0.5 ? vec3(uView[0].z, uView[1].z, uView[2].z) : normalize(-vTo);
  float nv = saturate(dot(normal, v));
  vec2 fab = texture(uDfg, vec2(s.rough, nv)).rg;
  s.more = 1.0 + s.f0 * (1.0 / (fab.x + fab.y) - 1.0);
  vec3 direct = vec3(0.0), shine = vec3(0.0);
#if defined(SUN_SHADOW) || defined(SPOT_SHADOW)
  vec3 off = normalize(vNormal);
#endif
#if SUNS > 0
  for (int i = 0; i < SUNS; i++) {
    vec3 color = uSunColor[i].rgb;
#ifdef SUN_SHADOW
    if (uSunColor[i].w > 0.5 && uTakes > 0.5) color *= shadowed(uShadow, uShadowAt, uShadowHow, off);
#endif
    lit(uSunWay[i].xyz, color, v, normal, s, direct, shine);
  }
#endif
#if LAMPS > 0
  for (int i = 0; i < LAMPS; i++) {
    vec3 to = uLampAt[i].xyz - vWorld;
    float away = length(to);
    lit(to / away, uLampColor[i].rgb * fades(away, uLampAt[i].w, uLampColor[i].w), v, normal, s, direct, shine);
  }
#endif
#if SPOTS > 0
  for (int i = 0; i < SPOTS; i++) {
    vec3 to = uSpotAt[i].xyz - vWorld;
    float away = length(to);
    to /= away;
    float cone = smoothstep(uSpotWay[i].w, uSpotEdge[i].x, dot(to, uSpotWay[i].xyz));
    if (cone <= 0.0) continue;
    vec3 color = uSpotColor[i].rgb * cone * fades(away, uSpotAt[i].w, uSpotColor[i].w);
#ifdef SPOT_SHADOW
    if (uSpotEdge[i].y > 0.5 && uTakes > 0.5) color *= shadowed(uSpotShadow, uSpotShadowAt, uSpotShadowHow, off);
#endif
    lit(to, color, v, normal, s, direct, shine);
  }
#endif
  vec3 once, more;
  scatter(fab, vec3(0.04), once, more);
  vec3 around = uAmbient.rgb + mix(uGround.rgb, uSky.rgb, 0.5 * normal.y + 0.5);
  vec3 left = s.diffuse * (1.0 - once - more) / PI;
  vec3 ambient = around * left, mirror = vec3(0.0);
#ifdef SHEEN
  float velvet = sheenAt(nv, uSheen.w);
  float kept = 1.0 - max(uSheen.r, max(uSheen.g, uSheen.b)) * velvet;
  ambient = ambient * kept;
  mirror += around * uSheen.rgb * velvet / PI;
#endif
#ifdef ENVIRONMENT
  {
    float power = uMirror * uEnvLight, r2 = s.rough * s.rough;
    vec3 soft = texture(uEnvironmentSoft, normal).rgb * power;
    vec3 way = normalize(mix(reflect(-v, normal), normal, r2 * r2));
    vec3 seen = textureLod(uEnvironment, way, s.rough * ENVIRONMENT).rgb * power;
    vec3 onceM, moreM;
    scatter(fab, s.base, onceM, moreM);
    vec3 there = seen * mix(once, onceM, s.metal) + mix(more, moreM, s.metal) * soft, here = soft * left * PI;
#ifdef SHEEN
    mirror += soft * uSheen.rgb * velvet;
    there *= kept;
    here *= kept;
#endif
    mirror += there;
    ambient += here;
  }
#endif
#ifdef SHADE_MAP
  float shade = texture(uShadeMap, uv).r;
  ambient *= shade;
  mirror *= saturate(pow(nv + shade, exp2(-16.0 * s.rough - 1.0)) - 1.0 + shade);
#endif
//LIGHT
  vec3 light = direct + shine + ambient + mirror + glow;
#endif
//OUTPUT
#ifdef TONED
  light = toneAndEncode(light);
#else
  light = encode(light);
#endif
#ifdef FOG
//FOGS
#ifndef OWN_FOG
  float thick = uFog.w > 1.5 ? 1.0 - exp(-uFog.x * uFog.x * depth * depth) : smoothstep(uFog.y, uFog.z, depth);
  light = mix(light, uFogColor, thick);
#endif
#endif
#ifdef SOLID
  outColor = vec4(light, 1.0);
#else
  outColor = vec4(light, base.a);
#endif
}

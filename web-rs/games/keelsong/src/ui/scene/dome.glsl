uniform vec3 uTop, uLow, uTint, uSun, uMoon; uniform float uNight, uSquall, uTime; in vec3 vDir;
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
  outColor = vec4(encode(col), 1.0);
}

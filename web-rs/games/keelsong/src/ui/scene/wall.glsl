uniform float uTime; uniform vec3 uCol, uLit, uHaze; in vec2 vUv; in float vD;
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
  c = mix(c, uHaze, 0.55 * (1.0 - exp(-vD * 0.0012)));
  outColor = vec4(encode(c), a * 0.8 * smoothstep(6.0, 70.0, vD));
}

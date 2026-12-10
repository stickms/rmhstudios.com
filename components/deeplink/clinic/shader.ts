/**
 * The clinic walk's shader: a raymarched, bright corridor of clinic rooms, one every `D` metres along z, each with a plinth
 * and a form on it (`form()`, by room id: 0 blob, 1 gyroscope, 2 orb, 3 eye, 4 spine, 5 blade, 6 lamp, 7 ball). One
 * full-screen triangle; every pixel marches up to 96 steps, so the cost is set by the canvas size (`ClinicScene.tsx`
 * clamps the pixel ratio and lowers its scale when frames run slow).
 *
 * Uniforms: `uR` canvas size in pixels, `uT` seconds, `uP` the walk (0 at the first room, `uN - 1` at the last), `uN` the
 * room count, `uSh` the sideways image shift (moves the form to its side on a wide screen), `uUp` the upward shift (on a
 * narrow screen the form rises and the words sit under it) and `uM` the pointer, -1 to 1, which turns the look.
 *
 * The camera basis must stay `rt = normalize(cross(vec3(0,1,0), fw)); up = cross(fw, rt);`.
 */

export const CLINIC_VERTEX = 'attribute vec2 a;void main(){gl_Position=vec4(a,0.,1.);}';

export const CLINIC_FRAGMENT = `
precision highp float;
uniform vec2 uR;uniform float uT,uP,uN,uSh,uUp;uniform vec2 uM;
const float D=9.;
const vec3 ACC=vec3(.1,.88,.78);
float smin(float a,float b,float k){float h=clamp(.5+.5*(b-a)/k,0.,1.);return mix(b,a,h)-k*h*(1.-h);}
mat2 rot(float a){float c=cos(a),s=sin(a);return mat2(c,-s,s,c);}
float tor(vec3 p,vec2 t){vec2 q=vec2(length(p.xy)-t.x,p.z);return length(q)-t.y;}
float rbox(vec3 p,vec3 b,float r){vec3 q=abs(p)-b;return length(max(q,0.))+min(max(q.x,max(q.y,q.z)),0.)-r;}
float blob(vec3 p){float d=length(p)-.7;for(int i=0;i<4;i++){float f=float(i);vec3 c=.72*vec3(sin(uT*.6+f*2.1),cos(uT*.47+f*1.7),sin(uT*.53+f*3.3));d=smin(d,length(p-c)-.4,.65);}return d;}
float orb(vec3 p){float r=length(p);return (r-.95+.05*sin(14.*r-uT*3.)+.04*sin(7.*p.y+uT*2.))*.7;}
float eye(vec3 p){p.xz*=rot(.6+.3*sin(uT*.4));float d=tor(p,vec2(1.08,.13));vec3 q=p;q.yz*=rot(uT*.5);d=min(d,tor(q.xzy,vec2(.74,.06)));d=min(d,tor(p,vec2(.52,.1)));return smin(d,length(p-vec3(0.,0.,.05))-.3,.08);}
float spine(vec3 p){p.xz*=rot(uT*.35);p.x+=.1*sin(p.y*2.+uT);float id=clamp(floor(p.y/.36+.5),-3.,3.);vec3 q=p;q.y-=id*.36;float w=.5-.06*abs(id);float d=rbox(q,vec3(w,.06,.2),.08);float col=max(length(p.xz)-.1,abs(p.y)-1.3);return smin(d,col,.12)*.8;}
float blade(vec3 p){p.xy*=rot(.5);p.xz*=rot(uT*.45);vec3 s=vec3(.34,1.45,.07);float d=(length(p/s)-1.)*.07;float g=rbox(p+vec3(0.,1.15,0.),vec3(.4,.05,.1),.04);return min(max(d,-(p.y+1.1)),g)*.9;}
float lamp(vec3 p){p.yz*=rot(1.05+.12*sin(uT*.5));p.xy*=rot(uT*.2);float d=max(length(p.xy)-1.,abs(p.z)-.05)-.05;d=min(d,tor(p,vec2(1.25,.035)));return smin(d,length(p-vec3(0.,0.,.22))-.2,.2)*.85;}
float gyro(vec3 p){
  vec3 a=p;a.xz*=rot(uT*.4);float d=tor(a,vec2(1.1,.04));
  vec3 b=p.yzx;b.xy*=rot(-uT*.55);d=min(d,tor(b,vec2(.84,.04)));
  vec3 c=p.zxy;c.xy*=rot(uT*.7);d=min(d,tor(c,vec2(.58,.04)));
  return min(d,length(p)-.2)*.85;}
float form(vec3 p,float id){p/=.5;float d;if(id<.5)d=blob(p);else if(id<1.5)d=gyro(p);else if(id<2.5)d=orb(p);else if(id<3.5)d=eye(p);else if(id<4.5)d=spine(p);else if(id<5.5)d=blade(p);else if(id<6.5)d=lamp(p);else d=length(p)-.9;return d*.5;}
float sd(float id){return mod(id,2.)<.5?1.:-1.;}
vec2 map(vec3 p){
  float wall=min(2.6-abs(p.x),2.1-p.y),fl=p.y+1.2;
  vec2 r=wall<fl?vec2(wall,0.):vec2(fl,1.);
  float zr=mod(p.z+1.5,3.)-1.5;
  float rib=max(abs(zr)-.07,wall-.14);if(rib<r.x)r=vec2(rib,2.);
  float zp=abs(mod(p.z+D*.5,D)-D*.5)-D*.5;
  float op=min(1.55-abs(p.x),1.8-p.y);
  float por=max(abs(zp)-.16,op);if(por<r.x)r=vec2(por,3.);
  float id=clamp(floor(p.z/D+.5),0.,uN-1.);
  vec3 q=p-vec3(sd(id)*1.25,0.,id*D);
  float pl=max(length(q.xz)-.46,abs(q.y+.9)-.3)-.02;if(pl<r.x)r=vec2(pl,4.);
  float f=form(q-vec3(0.,.42+.04*sin(uT*1.2+id),0.),id);if(f<r.x)r=vec2(f,5.);
  return r;
}
vec3 env(vec3 r){
  vec3 c=vec3(.9,.92,.94);
  c=mix(c,vec3(.1,.12,.14),smoothstep(.05,-.25,r.y));
  c=mix(c,vec3(.22,.25,.28),smoothstep(.55,.9,abs(r.x))*smoothstep(-.2,.3,r.y));
  c+=vec3(.9)*smoothstep(.2,.05,abs(r.x))*smoothstep(.25,.6,r.y);
  c+=ACC*1.2*smoothstep(.05,0.,abs(r.y+.06));
  return c;
}
void main(){
  vec2 uv=(gl_FragCoord.xy-.5*uR)/min(uR.x,uR.y);uv.x-=uSh;uv.y-=uUp;
  float i=min(floor(uP),uN-1.),f=uP-i,j=min(i+1.,uN-1.);
  vec3 ro=vec3(mix(-sd(i),-sd(j),smoothstep(.12,.88,f))*.75,.22+.025*sin(uP*D*2.4),uP*D-4.5);
  vec3 ta=mix(vec3(sd(i)*1.25,.3,i*D),vec3(sd(j)*1.25,.3,j*D),smoothstep(.18,.7,f));
  vec3 fw=normalize(ta-ro);fw.xz*=rot(-uM.x*.2);fw.y+=uM.y*.09;fw=normalize(fw);
  vec3 rt=normalize(cross(vec3(0.,1.,0.),fw)),up=cross(fw,rt);
  vec3 rd=normalize(fw*1.45+rt*uv.x+up*uv.y);
  float t=0.;vec2 h=vec2(0.);bool hit=false;
  for(int k=0;k<96;k++){h=map(ro+rd*t);if(h.x<.002*(1.+t*.3)){hit=true;break;}t+=h.x*.9;if(t>70.)break;}
  vec3 fog=vec3(.93,.95,.96),col=fog;
  if(hit){
    vec3 p=ro+rd*t;vec2 e=vec2(.004,0.);
    vec3 n=normalize(vec3(map(p+e.xyy).x-map(p-e.xyy).x,map(p+e.yxy).x-map(p-e.yxy).x,map(p+e.yyx).x-map(p-e.yyx).x));
    float ao=clamp(map(p+n*.3).x/.3,0.,1.);
    vec3 l=normalize(vec3(0.,2.1,p.z+.6)-p);float di=.72+.28*max(dot(n,l),0.);
    if(h.y>4.5){vec3 r=reflect(rd,n);float fr=pow(1.-max(dot(n,-rd),0.),3.);col=env(r);col=mix(col,vec3(1.),fr*.5);}
    else{
      vec3 base=vec3(.95,.96,.97);
      if(h.y>.5&&h.y<1.5){base=vec3(.8,.83,.86);base+=.16*smoothstep(.9,0.,abs(p.x));base+=ACC*.9*smoothstep(.05,.02,abs(abs(p.x)-2.48));}
      else if(h.y>1.5&&h.y<2.5)base=vec3(.9,.92,.94);
      else if(h.y>2.5&&h.y<3.5){float op=min(1.55-abs(p.x),1.8-p.y);base=vec3(.9,.92,.94);base=mix(base,ACC*1.25,smoothstep(-.05,-.01,op));}
      else if(h.y>3.5){base=vec3(.1,.12,.14);base=mix(base,ACC*1.3,smoothstep(-.635,-.6,p.y));}
      else if(p.y>2.08&&abs(p.x)<.28)base=vec3(1.5);
      col=base*di*(.7+.3*ao);
    }
    col=mix(col,fog,1.-exp(-t*.03));
  }
  col*=1.-.18*dot(uv,uv);
  gl_FragColor=vec4(pow(col,vec3(.95)),1.);
}
`;

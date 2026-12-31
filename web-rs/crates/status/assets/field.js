/* The field: every check, hour and day of every service as one lattice in the
   log-polar plane, the map the eye itself uses on its way to the brain. One
   fragment shader draws it, so its cost does not grow with the marks, and it
   draws only when something moved. The server draws the same lattice as SVG
   underneath; without WebGL, or before this runs, that is what shows.
   Geometry (the server's twin is field.go): N cells to a ring, rings a factor
   e^(H) apart, each ring half a cell on from the last. */
(function () {
  'use strict';
  var VERT = 'attribute vec2 p;void main(){gl_Position=vec4(p,0.,1.);}';
  var FRAG = [
    '#ifdef GL_FRAGMENT_PRECISION_HIGH', 'precision highp float;', '#else', 'precision mediump float;', '#endif',
    'uniform vec2 c;uniform float R,N,M,s,dpr,wave,amp,arms,on,onA,night;uniform vec2 pick;uniform sampler2D t;',
    'uniform vec3 bg,near,far,warn,down,speck;',
    'const float TAU=6.2831853;',
    'void main(){',
    ' vec2 q=(gl_FragCoord.xy-c)/dpr;q.y=-q.y;float r=length(q);',
    ' if(r<R*.98){gl_FragColor=vec4(0.);return;}',
    ' float H=.8660254*TAU/N;',
    ' float u0=log(r/R)/H;',
    /* A check arriving pushes the lattice outward as it passes, like a ripple. */
    ' float w=(u0-wave)/2.2;float push=amp*exp(-w*w);',
    ' float u=u0+s-push*.42;',
    ' float i=floor(u);',
    ' float a=atan(q.x,-q.y);if(a<0.)a+=TAU;',
    ' float v=a*N/TAU-.5*(i-s);',
    ' float j=floor(v);float jj=mod(j,N);',
    ' vec2 f=vec2((u-i-.5)*.8660254,v-j-.5);',
    ' float px=N/(TAU*r);',
    ' float d=length(f);',
    ' float arm=floor(jj*arms/N);',
    ' float lit=mix(1.,arm==on?1.:.34,onA);',
    ' vec4 k=i<0.||i>=M?vec4(1./255.,0.,0.,0.):texture2D(t,vec2((jj+.5)/N,(i+.5)/M));',
    ' float code=floor(k.r*255.+.5);',
    ' float depth=clamp(u0*H/1.75,0.,1.);',
    ' vec3 ink=mix(near,far,depth);',
    ' float sz=.27+.15*k.g+push*.1;',
    ' float pk=(i==pick.y&&jj==pick.x)?1.:0.;',
    ' sz=mix(sz,.47,pk);',
    ' float m=0.;',
    ' if(code==0.){m=0.;}',
    /* 1: nothing recorded. A speck, so the lattice goes on past what is known. */
    ' else if(code==1.){m=1.-smoothstep(.055-px,.055+px,d);ink=speck;}',
    /* 2: well. A solid dot. */
    ' else if(code==2.){m=1.-smoothstep(sz-px*.7,sz+px*.7,d);}',
    /* 3: well but for a stray failure. A dot with a pinhole. */
    ' else if(code==3.){m=(1.-smoothstep(sz-px*.7,sz+px*.7,d))*smoothstep(.1-px*.7,.1+px*.7,d);}',
    /* 4: trouble. An open ring, larger than any dot, in the opposite colour. */
    ' else if(code==4.){float o=.43+pk*.05;m=(1.-smoothstep(o-px*.7,o+px*.7,d))*smoothstep(o-.155-px*.7,o-.155+px*.7,d);ink=warn;}',
    /* 5: down. A slit pointing at the centre, with the dark around it. */
    ' else if(code==5.){float b=length(vec2(max(abs(f.x)-.34,0.),f.y));m=1.-smoothstep(.15-px*.7,.15+px*.7,b);ink=down;}',
    /* 6: planned work. A bar lying across. */
    ' else {float b=length(vec2(f.x,max(abs(f.y)-.24,0.)));m=1.-smoothstep(.11-px*.7,.11+px*.7,b);}',
    ' m*=smoothstep(R*.985,R*1.06,r);',
    ' ink=mix(ink,night>.5?vec3(1.):vec3(0.),(push*.55+pk*.5)*step(1.5,code));',
    ' m*=mix(lit,1.,pk);',
    ' gl_FragColor=vec4(ink*m,m);',
    '}'
  ].join('\n');

  function rgb(v) {
    var m = /(\d+)\D+(\d+)\D+(\d+)/.exec(v) || [0, 0, 0, 0];
    return [m[1] / 255, m[2] / 255, m[3] / 255];
  }

  /* make(host) draws into host; the host holds the still SVG. Returns null
     where there is no WebGL, and the SVG stays. */
  function make(host, opt) {
    var cv = document.createElement('canvas');
    cv.className = 'field__cv'; cv.setAttribute('aria-hidden', 'true');
    var gl = cv.getContext('webgl', { alpha: true, premultipliedAlpha: true, antialias: false, depth: false, stencil: false, powerPreference: 'low-power' });
    if (!gl) return null;
    var U = {}, tex, W = 0, Hh = 0, dpr = 1, raf = 0, dead = false, cw = 0, ch = 0, soft = 1, scale = 1, slow = 0, rest = 0;
    var g = { N: 99, M: 1, arms: 9, R: 100, s: 0 };
    var tau = 55, target = 0, wave = -9, waveAt = 0, onA = 0, onTo = 0, on = -1, pick = [-1, -1], last = 0, colours = null;
    function setup() {
      function sh(type, src) { var x = gl.createShader(type); gl.shaderSource(x, src); gl.compileShader(x); if (!gl.getShaderParameter(x, gl.COMPILE_STATUS) && !gl.isContextLost()) throw new Error(gl.getShaderInfoLog(x)); return x; }
      var pr = gl.createProgram();
      gl.attachShader(pr, sh(gl.VERTEX_SHADER, VERT)); gl.attachShader(pr, sh(gl.FRAGMENT_SHADER, FRAG));
      gl.bindAttribLocation(pr, 0, 'p'); gl.linkProgram(pr); gl.useProgram(pr);
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
      gl.enableVertexAttribArray(0); gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
      ['c', 'R', 'N', 'M', 's', 'dpr', 'wave', 'amp', 'arms', 'on', 'onA', 'night', 'pick', 'bg', 'near', 'far', 'warn', 'down', 'speck'].forEach(function (n) { U[n] = gl.getUniformLocation(pr, n); });
      tex = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, tex);
      [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER].forEach(function (k) { gl.texParameteri(gl.TEXTURE_2D, k, gl.NEAREST); });
      [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T].forEach(function (k) { gl.texParameteri(gl.TEXTURE_2D, k, gl.CLAMP_TO_EDGE); });
    }
    try { setup(); } catch (e) { return null; }
    function upload() {
      if (!g.cells) return;
      gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, g.N, g.M, 0, gl.RGBA, gl.UNSIGNED_BYTE, g.cells);
    }
    function paint() {
      if (dead || !g.cells || !W) return;
      if (!colours) {
        var cs = getComputedStyle(host); colours = {};
        ['bg', 'near', 'far', 'warn', 'down', 'speck'].forEach(function (n) { host.style.color = 'var(--f-' + n + ')'; colours[n] = rgb(cs.color); });
        host.style.color = '';
        colours.night = colours.bg[0] < 0.5 ? 1 : 0;
      }
      gl.viewport(0, 0, W, Hh);
      gl.uniform2f(U.c, W / 2, Hh / 2);
      gl.uniform1f(U.R, g.R); gl.uniform1f(U.N, g.N); gl.uniform1f(U.M, g.M); gl.uniform1f(U.s, g.s); gl.uniform1f(U.dpr, dpr);
      gl.uniform1f(U.wave, wave); gl.uniform1f(U.amp, waveAt ? 1 : 0); gl.uniform1f(U.arms, g.arms);
      gl.uniform1f(U.on, on); gl.uniform1f(U.onA, onA); gl.uniform1f(U.night, colours.night); gl.uniform2f(U.pick, pick[0], pick[1]);
      ['bg', 'near', 'far', 'warn', 'down', 'speck'].forEach(function (n) { gl.uniform3fv(U[n], colours[n]); });
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    }
    function frame(now) {
      raf = 0;
      var dt = Math.min(50, now - (last || now - 16)); last = now;
      var more = false, st = opt.still();
      if (g.s !== target) {
        /* Time follows the hand: a critically damped chase, the same at any frame rate. */
        g.s = st ? target : target + (g.s - target) * Math.exp(-dt / tau);
        if (Math.abs(g.s - target) < 0.002) { g.s = target; tau = 55; } else more = true;
      }
      if (onA !== onTo) { onA = st ? onTo : onTo + (onA - onTo) * Math.exp(-dt / 60); if (Math.abs(onA - onTo) < 0.01) onA = onTo; else more = true; }
      if (waveAt) {
        var a = (now - waveAt) / 2600;
        if (a >= 1 || st) { waveAt = 0; wave = -9; } else { wave = -3 + 36 * (1 - Math.pow(1 - a, 1.7)); more = true; }
      }
      setScale(more ? soft : scale);
      paint();
      if (more) {
        slow = dt > 24 ? slow + 1 : Math.max(0, slow - 0.5);
        if (slow > 3 && soft > 0.45) { soft *= 0.7; slow = 0; }
        want();
      } else {
        last = 0; slow = 0;
        if (scale !== 1) rest = setTimeout(function () { setScale(1); paint(); }, 100);
      }
    }
    /* A machine that cannot keep up while the picture moves gets fewer pixels
       to draw, and every one of them back the moment it stands still. */
    function setScale(x) { clearTimeout(rest); if (x !== scale) { scale = x; fit(); } }
    function fit() {
      /* Twice the pixels is where a dot's edge stops getting better. */
      dpr = Math.min(2, window.devicePixelRatio || 1) * scale;
      var nw = Math.round(cw * dpr), nh = Math.round(ch * dpr);
      if (nw !== W || nh !== Hh) { W = cv.width = nw; Hh = cv.height = nh; }
    }
    function want() { if (!raf && !dead) raf = requestAnimationFrame(frame); }
    cv.addEventListener('webglcontextlost', function (e) { e.preventDefault(); dead = true; host.classList.remove('is-live'); });
    cv.addEventListener('webglcontextrestored', function () { try { setup(); upload(); dead = false; paint(); host.classList.add('is-live'); } catch (e) {} });
    host.appendChild(cv);
    var api = {
      /* cells: N*M*4 bytes, row 0 the ring nearest the centre. */
      data: function (N, M, arms, cells) { g.N = N; g.M = M; g.arms = arms; g.cells = cells; upload(); want(); },
      size: function (w, h, R) {
        cw = w; ch = h; fit();
        g.R = R; if (raf) { cancelAnimationFrame(raf); raf = 0; } paint();
        if (!host.classList.contains('is-live') && g.cells) host.classList.add('is-live');
        want();
      },
      to: function (s, now) { target = s; if (now) { g.s = s; paint(); } else want(); },
      /* The page opens as an eye does: the rings come out from the centre. */
      open: function () { if (!opt.still()) { g.s = target - 7; tau = 170; want(); } },
      pulse: function () { if (!opt.still()) { waveAt = performance.now(); want(); } },
      light: function (arm) { if (arm >= 0) { on = arm; onTo = 1; } else onTo = 0; want(); },
      pick: function (j, i) { if (pick[0] !== j || pick[1] !== i) { pick = [j, i]; want(); } },
      recolour: function () { colours = null; want(); },
      /* Which cell is under (x, y), measured from the centre. */
      hit: function (x, y) {
        var r = Math.sqrt(x * x + y * y); if (r < g.R) return null;
        var T = Math.PI * 2, H = 0.8660254 * T / g.N, i = Math.floor(Math.log(r / g.R) / H + g.s);
        var a = Math.atan2(x, -y); if (a < 0) a += T;
        var j = Math.floor(a * g.N / T - 0.5 * (i - g.s)); j = ((j % g.N) + g.N) % g.N;
        return { i: i, j: j };
      }
    };
    return api;
  }
  window.RMHField = make;
})();

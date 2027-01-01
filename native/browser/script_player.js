// OP Nova Real-Time 3D WebGL2 + HiDPI 2D HUD + Web Audio + Persistence Runtime
// Zero external dependencies; 100% offline relative-path compliant (Bilibili Toy / static web).
(function () {
  "use strict";

  const M4 = {
    ident() {
      const m = new Float32Array(16);
      m[0] = m[5] = m[10] = m[15] = 1;
      return m;
    },
    mul(out, a, b) {
      const a00=a[0],a01=a[1],a02=a[2],a03=a[3],a10=a[4],a11=a[5],a12=a[6],a13=a[7],
            a20=a[8],a21=a[9],a22=a[10],a23=a[11],a30=a[12],a31=a[13],a32=a[14],a33=a[15];
      let b0=b[0],b1=b[1],b2=b[2],b3=b[3];
      out[0]=b0*a00+b1*a10+b2*a20+b3*a30; out[1]=b0*a01+b1*a11+b2*a21+b3*a31;
      out[2]=b0*a02+b1*a12+b2*a22+b3*a32; out[3]=b0*a03+b1*a13+b2*a23+b3*a33;
      b0=b[4];b1=b[5];b2=b[6];b3=b[7];
      out[4]=b0*a00+b1*a10+b2*a20+b3*a30; out[5]=b0*a01+b1*a11+b2*a21+b3*a31;
      out[6]=b0*a02+b1*a12+b2*a22+b3*a32; out[7]=b0*a03+b1*a13+b2*a23+b3*a33;
      b0=b[8];b1=b[9];b2=b[10];b3=b[11];
      out[8]=b0*a00+b1*a10+b2*a20+b3*a30; out[9]=b0*a01+b1*a11+b2*a21+b3*a31;
      out[10]=b0*a02+b1*a12+b2*a22+b3*a32; out[11]=b0*a03+b1*a13+b2*a23+b3*a33;
      b0=b[12];b1=b[13];b2=b[14];b3=b[15];
      out[12]=b0*a00+b1*a10+b2*a20+b3*a30; out[13]=b0*a01+b1*a11+b2*a21+b3*a31;
      out[14]=b0*a02+b1*a12+b2*a22+b3*a32; out[15]=b0*a03+b1*a13+b2*a23+b3*a33;
      return out;
    },
    perspective(out, fovy, aspect, near, far) {
      const f = 1.0 / Math.tan(fovy * 0.5);
      const nf = 1.0 / (near - far);
      out.fill(0);
      out[0] = f / aspect;
      out[5] = f;
      out[10] = (far + near) * nf;
      out[11] = -1;
      out[14] = 2 * far * near * nf;
      return out;
    },
    ortho(out, l, r, b, t, n, f) {
      const lr = 1 / (l - r), bt = 1 / (b - t), nf = 1 / (n - f);
      out.fill(0);
      out[0] = -2 * lr;
      out[5] = -2 * bt;
      out[10] = 2 * nf;
      out[12] = (l + r) * lr;
      out[13] = (t + b) * bt;
      out[14] = (f + n) * nf;
      out[15] = 1;
      return out;
    },
    lookAt(out, ex, ey, ez, tx, ty, tz, ux, uy, uz) {
      let zx = ex - tx, zy = ey - ty, zz = ez - tz;
      let len = Math.hypot(zx, zy, zz) || 1;
      zx /= len; zy /= len; zz /= len;
      let xx = uy * zz - uz * zy, xy = uz * zx - ux * zz, xz = ux * zy - uy * zx;
      len = Math.hypot(xx, xy, xz) || 1;
      xx /= len; xy /= len; xz /= len;
      const yx = zy * xz - zz * xy, yy = zz * xx - zx * xz, yz = zx * xy - zy * xx;
      out[0]=xx; out[1]=yx; out[2]=zx; out[3]=0;
      out[4]=xy; out[5]=yy; out[6]=zy; out[7]=0;
      out[8]=xz; out[9]=yz; out[10]=zz; out[11]=0;
      out[12]=-(xx*ex+xy*ey+xz*ez);
      out[13]=-(yx*ex+yy*ey+yz*ez);
      out[14]=-(zx*ex+zy*ey+zz*ez);
      out[15]=1;
      return out;
    },
    // Matches glam::Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll) + scale + translation
    compose(out, tx, ty, tz, sx, sy, sz, yaw, pitch, roll) {
      const cy = Math.cos(yaw || 0), sy0 = Math.sin(yaw || 0);
      const cp = Math.cos(pitch || 0), sp = Math.sin(pitch || 0);
      const cr = Math.cos(roll || 0), sr = Math.sin(roll || 0);
      // R = Ry(yaw) * Rx(pitch) * Rz(roll)
      const r00 = cy * cr + sy0 * sp * sr;
      const r01 = -cy * sr + sy0 * sp * cr;
      const r02 = sy0 * cp;
      const r10 = cp * sr;
      const r11 = cp * cr;
      const r12 = -sp;
      const r20 = -sy0 * cr + cy * sp * sr;
      const r21 = sy0 * sr + cy * sp * cr;
      const r22 = cy * cp;
      out[0] = r00 * sx; out[1] = r10 * sx; out[2] = r20 * sx; out[3] = 0;
      out[4] = r01 * sy; out[5] = r11 * sy; out[6] = r21 * sy; out[7] = 0;
      out[8] = r02 * sz; out[9] = r12 * sz; out[10] = r22 * sz; out[11] = 0;
      out[12] = tx; out[13] = ty; out[14] = tz; out[15] = 1;
      return out;
    },
    normalMat3(out, m) {
      // Inverse transpose of upper 3x3
      const a00=m[0],a01=m[1],a02=m[2],a10=m[4],a11=m[5],a12=m[6],a20=m[8],a21=m[9],a22=m[10];
      const b01 = a22*a11 - a12*a21, b11 = -a22*a10 + a12*a20, b21 = a21*a10 - a11*a20;
      let det = a00*b01 + a01*b11 + a02*b21;
      if (Math.abs(det) < 1e-8) {
        out[0]=1;out[1]=0;out[2]=0;out[3]=0;out[4]=1;out[5]=0;out[6]=0;out[7]=0;out[8]=1;
        return out;
      }
      det = 1 / det;
      out[0] = b01 * det;
      out[1] = b11 * det;
      out[2] = b21 * det;
      out[3] = (-a22*a01 + a02*a21) * det;
      out[4] = (a22*a00 - a02*a20) * det;
      out[5] = (-a21*a00 + a01*a20) * det;
      out[6] = (a12*a01 - a02*a11) * det;
      out[7] = (-a12*a00 + a02*a10) * det;
      out[8] = (a11*a00 - a01*a10) * det;
      return out;
    }
  };

  function parseHexRGBA(str) {
    if (typeof str !== "string") return [1, 1, 1, 1];
    let s = str.trim();
    if (s[0] === "#") s = s.slice(1);
    if (s.length === 3) s = s[0]+s[0]+s[1]+s[1]+s[2]+s[2];
    if (s.length === 4) s = s[0]+s[0]+s[1]+s[1]+s[2]+s[2]+s[3]+s[3];
    const n = parseInt(s, 16);
    if (Number.isNaN(n)) return [1, 1, 1, 1];
    if (s.length === 8) {
      return [((n >>> 24) & 255) / 255, ((n >>> 16) & 255) / 255, ((n >>> 8) & 255) / 255, (n & 255) / 255];
    }
    return [((n >>> 16) & 255) / 255, ((n >>> 8) & 255) / 255, (n & 255) / 255, 1];
  }

  function hexToCss(str) {
    const [r, g, b, a] = parseHexRGBA(str);
    return `rgba(${Math.round(r * 255)},${Math.round(g * 255)},${Math.round(b * 255)},${a.toFixed(3)})`;
  }

  // Procedural 3D primitive builders (positions + normals + indices)
  function buildBoxGeo() {
    const p = [], n = [], idx = [];
    const faces = [
      [[0,0,1], [-.5,-.5,.5],[.5,-.5,.5],[.5,.5,.5],[-.5,.5,.5]],
      [[0,0,-1], [.5,-.5,-.5],[-.5,-.5,-.5],[-.5,.5,-.5],[.5,.5,-.5]],
      [[0,1,0], [-.5,.5,.5],[.5,.5,.5],[.5,.5,-.5],[-.5,.5,-.5]],
      [[0,-1,0], [-.5,-.5,-.5],[.5,-.5,-.5],[.5,-.5,.5],[-.5,-.5,.5]],
      [[1,0,0], [.5,-.5,.5],[.5,-.5,-.5],[.5,.5,-.5],[.5,.5,.5]],
      [[-1,0,0], [-.5,-.5,-.5],[-.5,-.5,.5],[-.5,.5,.5],[-.5,.5,-.5]],
    ];
    let v = 0;
    for (const [norm, a, b, c, d] of faces) {
      for (const pt of [a, b, c, d]) { p.push(pt[0], pt[1], pt[2]); n.push(norm[0], norm[1], norm[2]); }
      idx.push(v, v+1, v+2, v, v+2, v+3);
      v += 4;
    }
    return { pos: new Float32Array(p), norm: new Float32Array(n), idx: new Uint16Array(idx) };
  }

  function buildSphereGeo(segU = 20, segV = 14) {
    const p = [], n = [], idx = [];
    for (let y = 0; y <= segV; y++) {
      const th = (Math.PI * y) / segV;
      const st = Math.sin(th), ct = Math.cos(th);
      for (let x = 0; x <= segU; x++) {
        const ph = (Math.PI * 2 * x) / segU;
        const nx = st * Math.cos(ph), ny = ct, nz = st * Math.sin(ph);
        p.push(nx, ny, nz); n.push(nx, ny, nz);
      }
    }
    for (let y = 0; y < segV; y++) {
      for (let x = 0; x < segU; x++) {
        const a = y * (segU + 1) + x, b = a + segU + 1;
        idx.push(a, a + 1, b, b, a + 1, b + 1);
      }
    }
    return { pos: new Float32Array(p), norm: new Float32Array(n), idx: new Uint16Array(idx) };
  }

  function buildCylinderGeo(seg = 20) {
    // Unit cylinder: radius 0.5, height 1.0 centered at y=0 (y in [-0.5, 0.5])
    const p = [], n = [], idx = [];
    let base = 0;
    for (let i = 0; i <= seg; i++) {
      const a = (Math.PI * 2 * i) / seg, ca = Math.cos(a), sa = Math.sin(a);
      p.push(ca * 0.5, 0.5, sa * 0.5); n.push(ca, 0, sa);
      p.push(ca * 0.5, -0.5, sa * 0.5); n.push(ca, 0, sa);
    }
    for (let i = 0; i < seg; i++) {
      const a = base + i * 2;
      idx.push(a, a + 2, a + 1, a + 1, a + 2, a + 3);
    }
    // Top cap
    const tc = p.length / 3;
    p.push(0, 0.5, 0); n.push(0, 1, 0);
    for (let i = 0; i <= seg; i++) {
      const a = (Math.PI * 2 * i) / seg;
      p.push(Math.cos(a) * 0.5, 0.5, Math.sin(a) * 0.5); n.push(0, 1, 0);
    }
    for (let i = 0; i < seg; i++) idx.push(tc, tc + 1 + i + 1, tc + 1 + i);
    // Bottom cap
    const bc = p.length / 3;
    p.push(0, -0.5, 0); n.push(0, -1, 0);
    for (let i = 0; i <= seg; i++) {
      const a = (Math.PI * 2 * i) / seg;
      p.push(Math.cos(a) * 0.5, -0.5, Math.sin(a) * 0.5); n.push(0, -1, 0);
    }
    for (let i = 0; i < seg; i++) idx.push(bc, bc + 1 + i, bc + 1 + i + 1);
    return { pos: new Float32Array(p), norm: new Float32Array(n), idx: new Uint16Array(idx) };
  }

  function buildConeGeo(seg = 18) {
    // Unit cone: base radius 0.5 at y=-0.5, apex at y=+0.5
    const p = [], n = [], idx = [];
    const slope = 0.5 / Math.hypot(0.5, 1.0);
    const up = 1.0 / Math.hypot(0.5, 1.0);
    for (let i = 0; i < seg; i++) {
      const a0 = (Math.PI * 2 * i) / seg, a1 = (Math.PI * 2 * (i + 1)) / seg;
      const am = (a0 + a1) * 0.5;
      const v = p.length / 3;
      p.push(0, 0.5, 0); n.push(Math.cos(am) * up, slope, Math.sin(am) * up);
      p.push(Math.cos(a1) * 0.5, -0.5, Math.sin(a1) * 0.5); n.push(Math.cos(a1) * up, slope, Math.sin(a1) * up);
      p.push(Math.cos(a0) * 0.5, -0.5, Math.sin(a0) * 0.5); n.push(Math.cos(a0) * up, slope, Math.sin(a0) * up);
      idx.push(v, v + 1, v + 2);
    }
    const bc = p.length / 3;
    p.push(0, -0.5, 0); n.push(0, -1, 0);
    for (let i = 0; i <= seg; i++) {
      const a = (Math.PI * 2 * i) / seg;
      p.push(Math.cos(a) * 0.5, -0.5, Math.sin(a) * 0.5); n.push(0, -1, 0);
    }
    for (let i = 0; i < seg; i++) idx.push(bc, bc + 1 + i, bc + 1 + i + 1);
    return { pos: new Float32Array(p), norm: new Float32Array(n), idx: new Uint16Array(idx) };
  }

  function buildRingGeo(seg = 28, innerRatio = 0.78) {
    // Flat extruded ring: outer radius 1.0, inner radius innerRatio, height 1.0 centered y=0
    const p = [], n = [], idx = [];
    const rO = 1.0, rI = innerRatio;
    // Top face
    const topStart = p.length / 3;
    for (let i = 0; i <= seg; i++) {
      const a = (Math.PI * 2 * i) / seg, ca = Math.cos(a), sa = Math.sin(a);
      p.push(ca * rO, 0.5, sa * rO); n.push(0, 1, 0);
      p.push(ca * rI, 0.5, sa * rI); n.push(0, 1, 0);
    }
    for (let i = 0; i < seg; i++) {
      const a = topStart + i * 2;
      idx.push(a, a + 1, a + 2, a + 2, a + 1, a + 3);
    }
    // Outer wall
    const outStart = p.length / 3;
    for (let i = 0; i <= seg; i++) {
      const a = (Math.PI * 2 * i) / seg, ca = Math.cos(a), sa = Math.sin(a);
      p.push(ca * rO, 0.5, sa * rO); n.push(ca, 0, sa);
      p.push(ca * rO, -0.5, sa * rO); n.push(ca, 0, sa);
    }
    for (let i = 0; i < seg; i++) {
      const a = outStart + i * 2;
      idx.push(a, a + 2, a + 1, a + 1, a + 2, a + 3);
    }
    return { pos: new Float32Array(p), norm: new Float32Array(n), idx: new Uint16Array(idx) };
  }

  // Stylized 3D Miniature WebGL2 / WebGL1 Renderer with real-time directional shadow map!
  function assetCache(files, load) {
    const entries = new Map();
    const exists = key => Object.prototype.hasOwnProperty.call(files, key);
    function request(key, retry = false) {
      const entry = entries.get(key);
      if (entry && !(retry && entry.state === "error")) return entry;
      if (!exists(key)) return null;
      const item = { state: "loading", value: null };
      entries.set(key, item);
      item.pending = load(files[key]).then(value => {
        item.value = value;
        item.state = "ready";
      }).catch(error => {
        item.state = "error";
        item.error = error;
        console.warn("OP Nova asset", key, error);
      });
      return item;
    }
    return {
      get: key => request(key)?.value,
      status: key => entries.get(key)?.state ?? (exists(key) ? "idle" : "missing"),
      async preload(keys) {
        await Promise.all(keys.map(async key => {
          const entry = request(key, true);
          if (!entry) throw new Error("Missing asset: " + key);
          await entry.pending;
          if (entry.error) throw entry.error;
        }));
      },
    };
  }

  function loadImage(url) {
    return new Promise((resolve, reject) => {
      const img = new Image();
      img.onload = () => resolve(img);
      img.onerror = () => reject(new Error("Cannot load " + url));
      img.src = url;
    });
  }

  function createRenderer3D(canvas, assets, images) {
    const gl = canvas.getContext("webgl2", { antialias: true, alpha: false, powerPreference: "high-performance" })
            || canvas.getContext("webgl", { antialias: true, alpha: false });
    if (!gl) throw new Error("此浏览器不支持 WebGL 3D 渲染");
    const isGL2 = typeof WebGL2RenderingContext !== "undefined" && gl instanceof WebGL2RenderingContext;

    function compile(type, src) {
      const s = gl.createShader(type);
      gl.shaderSource(s, src);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
        throw new Error("Shader compile error: " + gl.getShaderInfoLog(s));
      }
      return s;
    }
    function link(vsSrc, fsSrc) {
      const prog = gl.createProgram();
      gl.attachShader(prog, compile(gl.VERTEX_SHADER, vsSrc));
      gl.attachShader(prog, compile(gl.FRAGMENT_SHADER, fsSrc));
      gl.linkProgram(prog);
      if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
        throw new Error("Shader link error: " + gl.getProgramInfoLog(prog));
      }
      return prog;
    }

    // 24 instances × (4 + 3 + 1 + 1) vectors plus two view matrices fit WebGL2's 256-vector minimum.
    const batchSize = isGL2 ? 24 : 1;
    const instanceUniforms = `
      uniform mat4 uModel[${batchSize}];
      uniform mat3 uNormMat[${batchSize}];
      uniform vec4 uColor[${batchSize}];
      uniform vec2 uSurface[${batchSize}];
      flat out vec4 vColor;
      flat out vec2 vSurface;`;

    // Shadow depth shader (WebGL2 only for clean depth texture!)
    let shadowProg = null, shadowFBO = null, shadowTex = null;
    const SHADOW_SIZE = 2048;
    if (isGL2) {
      shadowProg = link(
        `#version 300 es
        layout(location=0) in vec3 aPos;
        uniform mat4 uLightVP;
        uniform mat4 uModel[${batchSize}];
        void main() { gl_Position = uLightVP * uModel[gl_InstanceID] * vec4(aPos, 1.0); }`,
        `#version 300 es
        precision mediump float;
        void main() {}`
      );
      shadowTex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, shadowTex);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.DEPTH_COMPONENT24, SHADOW_SIZE, SHADOW_SIZE, 0, gl.DEPTH_COMPONENT, gl.UNSIGNED_INT, null);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      shadowFBO = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, shadowFBO);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, gl.TEXTURE_2D, shadowTex, 0);
      gl.drawBuffers([gl.NONE]);
      gl.readBuffer(gl.NONE);
      if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE) {
        shadowFBO = null;
      }
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    }

    // GLB Vertex-Colored PBR + Subtle Hand-Inked Contour + 2048 PCF Soft Shadow Program
    const glbVS = isGL2 ? `#version 300 es
      layout(location=0) in vec3 aPos;
      layout(location=1) in vec3 aNorm;
      layout(location=2) in vec3 aCol;
      layout(location=3) in vec2 aMat;
      uniform mat4 uVP;
      ${instanceUniforms}
      uniform mat4 uLightVP;
      out vec3 vWorldPos;
      out vec3 vNorm;
      out vec3 vCol;
      out vec2 vMat;
      out vec4 vLightSpace;
      void main() {
        vColor = uColor[gl_InstanceID];
        vSurface = uSurface[gl_InstanceID];
        vec4 wp = uModel[gl_InstanceID] * vec4(aPos, 1.0);
        vWorldPos = wp.xyz;
        vNorm = normalize(uNormMat[gl_InstanceID] * aNorm);
        vCol = aCol;
        vMat = aMat;
        vLightSpace = uLightVP * wp;
        gl_Position = uVP * wp;
      }` : `
      attribute vec3 aPos;
      attribute vec3 aNorm;
      attribute vec3 aCol;
      attribute vec2 aMat;
      uniform mat4 uVP;
      uniform mat4 uModel;
      uniform mat3 uNormMat;
      varying vec3 vWorldPos;
      varying vec3 vNorm;
      varying vec3 vCol;
      varying vec2 vMat;
      void main() {
        vec4 wp = uModel * vec4(aPos, 1.0);
        vWorldPos = wp.xyz;
        vNorm = normalize(uNormMat * aNorm);
        vCol = aCol;
        vMat = aMat;
        gl_Position = uVP * wp;
      }`;

    const glbFS = isGL2 ? `#version 300 es
      precision highp float;
      in vec3 vWorldPos;
      in vec3 vNorm;
      in vec3 vCol;
      in vec2 vMat;
      in vec4 vLightSpace;
      flat in vec4 vColor;
      flat in vec2 vSurface;
      uniform vec3 uEyePos;
      uniform vec3 uLightDir;
      uniform float uAmbient;
      uniform vec3 uFogColor;
      uniform float uFogDist;
      uniform float uUseShadow;
      uniform sampler2D uShadowMap;
      out vec4 fragColor;

      float calcShadowG(vec4 ls, vec3 N, vec3 L) {
        if (uUseShadow < 0.5) return 0.0;
        vec3 p = ls.xyz / ls.w * 0.5 + 0.5;
        if (p.z > 1.0 || p.x < 0.002 || p.x > 0.998 || p.y < 0.002 || p.y > 0.998) return 0.0;
        float bias = max(0.0022 * (1.0 - dot(N, L)), 0.0006);
        float sh = 0.0;
        vec2 texel = vec2(1.0 / 2048.0);
        for (int x = -1; x <= 1; x++) {
          for (int y = -1; y <= 1; y++) {
            float d = texture(uShadowMap, p.xy + vec2(x, y) * texel).r;
            sh += (p.z - bias > d) ? 1.0 : 0.0;
          }
        }
        return (sh / 9.0) * 0.52;
      }

      void main() {
        vec3 N = normalize(vNorm);
        vec3 L = normalize(uLightDir);
        vec3 V = normalize(uEyePos - vWorldPos);
        vec3 H = normalize(L + V);

        float metal = clamp(vMat.x + vSurface.y * 0.55, 0.0, 1.0);
        float em = clamp(vMat.y, 0.0, 1.0);
        vec3 base = vCol * vColor.rgb;
        if (vSurface.y > 0.5 && em < 0.4) {
          float lum = dot(base, vec3(0.30, 0.59, 0.11));
          vec3 goldPal = mix(vec3(0.20, 0.16, 0.10), vec3(1.0, 0.80, 0.28), smoothstep(0.14, 0.72, lum));
          base = mix(base, goldPal, 0.82);
        }

        float ndl = max(dot(N, L), 0.0);
        // Hand-painted miniature stylized cel-wrap lighting
        float diff = mix(ndl, smoothstep(0.03, 0.72, ndl) * 0.90 + ndl * 0.10, 0.34);
        float sh = calcShadowG(vLightSpace, N, L);

        float hemi = N.y * 0.5 + 0.5;
        vec3 skyCol = vec3(0.70, 0.82, 1.00);
        vec3 gndCol = vec3(0.26, 0.25, 0.34);
        vec3 amb = mix(gndCol, skyCol, hemi) * (uAmbient * 0.92);

        vec3 sunCol = vec3(1.12, 1.04, 0.92);
        float specPow = mix(24.0, 76.0, metal);
        float specStr = mix(0.14, 0.72, metal);
        float spec = pow(max(dot(N, H), 0.0), specPow) * specStr * (1.0 - sh);
        float ndv = max(dot(N, V), 0.0);
        // Subtle hand-inked dark outline contour at grazing angles (matches concept art!)
        float ink = smoothstep(0.32, 0.06, ndv) * (1.0 - em) * 0.42;
        float rimLight = pow(1.0 - ndv, 3.0) * mix(0.08, 0.32, metal) * max(0.0, N.y + 0.35);

        vec3 shadowTint = mix(vec3(1.0), vec3(0.84, 0.88, 1.0), sh);
        vec3 lit = base * (amb * shadowTint + sunCol * diff * (1.0 - sh))
                 + mix(sunCol, base + vec3(0.35), metal) * spec
                 + vec3(0.80, 0.90, 1.0) * rimLight;
        lit *= (1.0 - ink);

        vec3 col = mix(lit, base * 1.28, em);
        col = mix(col, vec3(1.0, 0.98, 0.92), clamp(vSurface.x, 0.0, 1.0));

        if (uFogDist > 1.0) {
          float dist = length(uEyePos - vWorldPos);
          float f = smoothstep(uFogDist * 0.46, uFogDist, dist);
          col = mix(col, uFogColor, f * 0.65);
        }
        vec3 hi = max(col - vec3(0.86), vec3(0.0));
        col = min(col, vec3(0.86)) + hi / (vec3(1.0) + hi * 2.2) * 0.28;
        fragColor = vec4(clamp(col, 0.0, 1.0), vColor.a);
      }` : `
      precision mediump float;
      varying vec3 vWorldPos;
      varying vec3 vNorm;
      varying vec3 vCol;
      varying vec2 vMat;
      uniform vec4 uTint;
      uniform float uFlash;
      uniform float uGold;
      uniform vec3 uEyePos;
      uniform vec3 uLightDir;
      uniform float uAmbient;
      uniform vec3 uFogColor;
      uniform float uFogDist;
      void main() {
        vec3 N = normalize(vNorm);
        vec3 L = normalize(uLightDir);
        float ndl = max(dot(N, L), 0.0);
        vec3 base = vCol * uTint.rgb;
        vec3 col = mix(base * (uAmbient + 0.88 * ndl), base * 1.2, clamp(vMat.y, 0.0, 1.0));
        col = mix(col, vec3(1.0), clamp(uFlash, 0.0, 1.0));
        gl_FragColor = vec4(clamp(col, 0.0, 1.0), uTint.a);
      }`;

    // Textured Ground Plane Program (Hand-Painted Biome Maps + 2048 PCF Soft Shadows!)
    const texVS = isGL2 ? `#version 300 es
      layout(location=0) in vec3 aPos;
      layout(location=1) in vec2 aUV;
      uniform mat4 uVP;
      uniform mat4 uModel;
      uniform mat4 uLightVP;
      out vec3 vWorldPos;
      out vec2 vUV;
      out vec4 vLightSpace;
      void main() {
        vec4 wp = uModel * vec4(aPos, 1.0);
        vWorldPos = wp.xyz;
        vUV = aUV;
        vLightSpace = uLightVP * wp;
        gl_Position = uVP * wp;
      }` : `
      attribute vec3 aPos;
      attribute vec2 aUV;
      uniform mat4 uVP;
      uniform mat4 uModel;
      varying vec3 vWorldPos;
      varying vec2 vUV;
      void main() {
        vec4 wp = uModel * vec4(aPos, 1.0);
        vWorldPos = wp.xyz;
        vUV = aUV;
        gl_Position = uVP * wp;
      }`;

    const texFS = isGL2 ? `#version 300 es
      precision highp float;
      in vec3 vWorldPos;
      in vec2 vUV;
      in vec4 vLightSpace;
      uniform sampler2D uTex;
      uniform sampler2D uShadowMap;
      uniform float uUseShadow;
      uniform vec3 uEyePos;
      uniform vec3 uFogColor;
      uniform float uFogDist;
      out vec4 fragColor;
      float calcShadowT(vec4 ls) {
        if (uUseShadow < 0.5) return 0.0;
        vec3 p = ls.xyz / ls.w * 0.5 + 0.5;
        if (p.z > 1.0 || p.x < 0.002 || p.x > 0.998 || p.y < 0.002 || p.y > 0.998) return 0.0;
        float bias = 0.0012;
        float sh = 0.0;
        vec2 texel = vec2(1.0 / 2048.0);
        for (int x = -1; x <= 1; x++) {
          for (int y = -1; y <= 1; y++) {
            float d = texture(uShadowMap, p.xy + vec2(x, y) * texel).r;
            sh += (p.z - bias > d) ? 1.0 : 0.0;
          }
        }
        return (sh / 9.0) * 0.52;
      }
      void main() {
        vec3 base = texture(uTex, vUV).rgb;
        // Subtle tactile tabletop vignette + cool-tinted cast shadows from 3D tanks & trees!
        float sh = calcShadowT(vLightSpace);
        vec3 shCol = mix(vec3(1.0), vec3(0.42, 0.46, 0.58), sh);
        vec2 ec = abs(vUV - vec2(0.5)) * 2.0;
        float vig = 1.0 - smoothstep(0.76, 1.05, max(ec.x, ec.y)) * 0.14;
        vec3 col = base * shCol * vig;
        if (uFogDist > 1.0) {
          float dist = length(uEyePos - vWorldPos);
          float f = smoothstep(uFogDist * 0.55, uFogDist, dist);
          col = mix(col, uFogColor, f * 0.52);
        }
        fragColor = vec4(clamp(col, 0.0, 1.0), 1.0);
      }` : `
      precision mediump float;
      varying vec2 vUV;
      uniform sampler2D uTex;
      void main() {
        gl_FragColor = texture2D(uTex, vUV);
      }`;

    const glbProg = link(glbVS, glbFS);
    const gLoc = {};
    for (const name of ["uVP","uModel","uNormMat","uLightVP","uColor","uSurface","uTint","uFlash","uGold","uEyePos","uLightDir","uAmbient","uFogColor","uFogDist","uUseShadow","uShadowMap"]) {
      gLoc[name] = gl.getUniformLocation(glbProg, name);
    }
    const texProg = link(texVS, texFS);
    const tLoc = {};
    for (const name of ["uVP","uModel","uLightVP","uTex","uShadowMap","uUseShadow","uEyePos","uFogColor","uFogDist"]) {
      tLoc[name] = gl.getUniformLocation(texProg, name);
    }

    // Unit ground quad (XZ plane at y=0, UV 0..1)
    const quadVBuf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, quadVBuf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([
      -0.5, 0, -0.5, 0, 0,
       0.5, 0, -0.5, 1, 0,
       0.5, 0,  0.5, 1, 1,
      -0.5, 0,  0.5, 0, 1,
    ]), gl.STATIC_DRAW);
    const quadIBuf = gl.createBuffer();
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, quadIBuf);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array([0, 2, 1, 0, 3, 2]), gl.STATIC_DRAW);

    const glTextures = new Map();
    function getGlTex(key) {
      if (glTextures.has(key)) return glTextures.get(key);
      const image = images.get(key);
      if (!image) return null;
      const texture = gl.createTexture();
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, texture);
      try {
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image);
      } catch (error) {
        gl.deleteTexture(texture);
        if (location.protocol === "file:" && error.name === "SecurityError") {
          throw new Error('浏览器限制本地贴图。请在 web.json 启用 "preview":true，重新导出并打开 Preview.html，或通过 HTTP 预览 Web 目录。');
        }
        throw error;
      }
      const powerOf2 = n => (n & (n - 1)) === 0;
      const mip = isGL2 || (powerOf2(image.width) && powerOf2(image.height));
      if (mip) gl.generateMipmap(gl.TEXTURE_2D);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, mip ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      glTextures.set(key, texture);
      return texture;
    }

    function createWorldSprites() {
      const program = link(`
        attribute vec3 aFoot;
        attribute vec2 aOffset;
        attribute vec2 aUV;
        uniform mat4 uView;
        uniform mat4 uProjection;
        varying vec2 vUV;
        void main() {
          vec4 p = uView * vec4(aFoot, 1.0);
          p.xy += aOffset;
          gl_Position = uProjection * p;
          vUV = aUV;
        }`, `
        precision mediump float;
        uniform sampler2D uAtlas;
        varying vec2 vUV;
        void main() {
          vec4 c = texture2D(uAtlas, vUV);
          if (c.a < 0.5) discard;
          gl_FragColor = vec4(c.rgb, 1.0);
        }`);
      const view = gl.getUniformLocation(program, "uView");
      const projection = gl.getUniformLocation(program, "uProjection");
      const atlas = gl.getUniformLocation(program, "uAtlas");
      const attrs = ["aFoot","aOffset","aUV"].map(name => gl.getAttribLocation(program, name));
      const buffer = gl.createBuffer();
      const stride = 7;
      const data = new Float32Array(256 * 6 * stride);
      const corners = [[0,0],[1,0],[0,1],[0,1],[1,0],[1,1]];
      const fullImage = [0,0,1,1];
      let size = 0, texture;
      function flush() {
        if (!size) return;
        gl.bindTexture(gl.TEXTURE_2D, texture);
        gl.bufferData(gl.ARRAY_BUFFER, data.subarray(0, size), gl.DYNAMIC_DRAW);
        gl.drawArrays(gl.TRIANGLES, 0, size / stride);
        size = 0;
      }
      return function draw(list) {
        gl.useProgram(program);
        gl.uniformMatrix4fv(view, false, matV);
        gl.uniformMatrix4fv(projection, false, matP);
        gl.uniform1i(atlas, 0);
        gl.activeTexture(gl.TEXTURE0);
        gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
        for (let i = 0; i < attrs.length; i++) {
          gl.enableVertexAttribArray(attrs[i]);
          gl.vertexAttribPointer(attrs[i], i === 0 ? 3 : 2, gl.FLOAT, false, stride * 4, [0,12,20][i]);
        }
        for (const [,role,x,y,z,w,h,opt] of list) {
          if (!(w > 0 && h > 0) || !sphereVisible(viewPlanes, x, y, z, Math.hypot(w / 2, h))) continue;
          const next = getGlTex(role);
          if (!next) continue;
          if (texture !== next || size === data.length) flush();
          texture = next;
          const [u,v,du,dv] = opt?.uv || fullImage;
          for (const [cx, cy] of corners) {
            data[size++] = x;
            data[size++] = y;
            data[size++] = z;
            data[size++] = (cx - 0.5) * w;
            data[size++] = cy * h;
            data[size++] = u + (opt?.flipX ? 1-cx : cx) * du;
            data[size++] = v + (1-cy) * dv;
          }
        }
        flush();
        for (const i of attrs) gl.disableVertexAttribArray(i);
      };
    }
    let drawWorldSprites;

    function trsToMat4(t, r, s) {
      const m = M4.ident();
      const x = r[0], y = r[1], z = r[2], w = r[3];
      const x2 = x + x, y2 = y + y, z2 = z + z;
      const xx = x * x2, xy = x * y2, xz = x * z2;
      const yy = y * y2, yz = y * z2, zz = z * z2;
      const wx = w * x2, wy = w * y2, wz = w * z2;
      const sx = s[0], sy = s[1], sz = s[2];
      m[0] = (1 - (yy + zz)) * sx; m[1] = (xy + wz) * sx; m[2] = (xz - wy) * sx; m[3] = 0;
      m[4] = (xy - wz) * sy; m[5] = (1 - (xx + zz)) * sy; m[6] = (yz + wx) * sy; m[7] = 0;
      m[8] = (xz + wy) * sz; m[9] = (yz - wx) * sz; m[10] = (1 - (xx + yy)) * sz; m[11] = 0;
      m[12] = t[0]; m[13] = t[1]; m[14] = t[2]; m[15] = 1;
      return m;
    }
    function linToSrgb(c) {
      return c <= 0.0031308 ? c * 12.92 : 1.055 * Math.pow(Math.max(0, c), 1 / 2.4) - 0.055;
    }
    function readAccessor(gltf, bin, accIdx) {
      const acc = gltf.accessors[accIdx];
      const bv = gltf.bufferViews[acc.bufferView];
      const compCount = acc.type === "SCALAR" ? 1 : acc.type === "VEC2" ? 2 : acc.type === "VEC3" ? 3 : 4;
      const compBytes = acc.componentType === 5126 || acc.componentType === 5125 ? 4 : (acc.componentType === 5123 || acc.componentType === 5122 ? 2 : 1);
      const stride = bv.byteStride || (compCount * compBytes);
      const baseOff = (bv.byteOffset || 0) + (acc.byteOffset || 0);
      const dv = new DataView(bin.buffer, bin.byteOffset, bin.byteLength);
      const out = new Float32Array(acc.count * compCount);
      for (let i = 0; i < acc.count; i++) {
        const off = baseOff + i * stride;
        for (let k = 0; k < compCount; k++) {
          const p = off + k * compBytes;
          let v = 0;
          if (acc.componentType === 5126) v = dv.getFloat32(p, true);
          else if (acc.componentType === 5125) v = dv.getUint32(p, true);
          else if (acc.componentType === 5123) v = acc.normalized ? dv.getUint16(p, true) / 65535 : dv.getUint16(p, true);
          else if (acc.componentType === 5121) v = acc.normalized ? dv.getUint8(p) / 255 : dv.getUint8(p);
          out[i * compCount + k] = v;
        }
      }
      return { data: out, count: acc.count, compCount };
    }
    function parseGLBToGPU(arrayBuf) {
      const dv = new DataView(arrayBuf);
      if (dv.getUint32(0, true) !== 0x46546C67) throw new Error("Invalid GLB magic");
      const jsonLen = dv.getUint32(12, true);
      const gltf = JSON.parse(new TextDecoder("utf-8").decode(new Uint8Array(arrayBuf, 20, jsonLen)));
      const binOff = 20 + jsonLen;
      const binLen = dv.getUint32(binOff, true);
      const bin = new Uint8Array(arrayBuf, binOff + 8, binLen);

      const verts = [];
      const indices = [];
      let vCursor = 0, radiusSquared = 0;
      const mats = gltf.materials || [];
      const nodes = gltf.nodes || [];
      const childSet = new Set();
      for (const n of nodes) for (const c of (n.children || [])) childSet.add(c);
      const roots = [];
      for (let i = 0; i < nodes.length; i++) if (!childSet.has(i)) roots.push(i);

      function visit(nodeIdx, parentMat) {
        const node = nodes[nodeIdx];
        let local = M4.ident();
        if (node.matrix) local = new Float32Array(node.matrix);
        else local = trsToMat4(node.translation || [0, 0, 0], node.rotation || [0, 0, 0, 1], node.scale || [1, 1, 1]);
        const world = M4.mul(M4.ident(), parentMat, local);
        const nMat = M4.normalMat3(new Float32Array(9), world);

        if (node.mesh != null) {
          const mesh = gltf.meshes[node.mesh];
          for (const prim of mesh.primitives) {
            const posA = readAccessor(gltf, bin, prim.attributes.POSITION);
            const normA = prim.attributes.NORMAL != null ? readAccessor(gltf, bin, prim.attributes.NORMAL) : null;
            const colA = prim.attributes.COLOR_0 != null ? readAccessor(gltf, bin, prim.attributes.COLOR_0) : null;
            const mat = prim.material != null ? mats[prim.material] : null;
            const pbr = (mat && mat.pbrMetallicRoughness) || {};
            const bc = pbr.baseColorFactor || [1, 1, 1, 1];
            const ef = (mat && mat.emissiveFactor) || [0, 0, 0];
            const emMax = Math.max(ef[0], ef[1], ef[2]);
            const em = emMax > 0.08 ? Math.min(1.0, emMax * 1.15) : 0.0;
            const metal = pbr.metallicFactor != null ? pbr.metallicFactor : 0.15;
            const br = linToSrgb(em > 0.35 ? Math.max(bc[0], ef[0]) : bc[0]);
            const bg = linToSrgb(em > 0.35 ? Math.max(bc[1], ef[1]) : bc[1]);
            const bb = linToSrgb(em > 0.35 ? Math.max(bc[2], ef[2]) : bc[2]);

            for (let i = 0; i < posA.count; i++) {
              const px = posA.data[i * 3], py = posA.data[i * 3 + 1], pz = posA.data[i * 3 + 2];
              const wx = world[0] * px + world[4] * py + world[8] * pz + world[12];
              const wy = world[1] * px + world[5] * py + world[9] * pz + world[13];
              const wz = world[2] * px + world[6] * py + world[10] * pz + world[14];
              let nx = 0, ny = 1, nz = 0;
              if (normA) {
                const lx = normA.data[i * 3], ly = normA.data[i * 3 + 1], lz = normA.data[i * 3 + 2];
                nx = nMat[0] * lx + nMat[3] * ly + nMat[6] * lz;
                ny = nMat[1] * lx + nMat[4] * ly + nMat[7] * lz;
                nz = nMat[2] * lx + nMat[5] * ly + nMat[8] * lz;
                const nl = Math.hypot(nx, ny, nz) || 1;
                nx /= nl; ny /= nl; nz /= nl;
              }
              let cr = br, cg = bg, cb = bb;
              if (colA) {
                const cc = colA.compCount;
                // Blender COLOR_0 is linear -> gentle sqrt boost keeps AO crisp!
                cr *= Math.pow(colA.data[i * cc], 0.48);
                cg *= Math.pow(colA.data[i * cc + 1], 0.48);
                cb *= Math.pow(colA.data[i * cc + 2], 0.48);
              }
              radiusSquared = Math.max(radiusSquared, wx * wx + wy * wy + wz * wz);
              verts.push(wx, wy, wz, nx, ny, nz, cr, cg, cb, metal, em);
            }
            if (prim.indices != null) {
              const idxA = readAccessor(gltf, bin, prim.indices);
              for (let i = 0; i < idxA.count; i++) indices.push(vCursor + idxA.data[i]);
            } else {
              for (let i = 0; i < posA.count; i++) indices.push(vCursor + i);
            }
            vCursor += posA.count;
          }
        }
        for (const c of (node.children || [])) visit(c, world);
      }
      for (const r of roots) visit(r, M4.ident());

      const vBuf = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, vBuf);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(verts), gl.STATIC_DRAW);
      const iBuf = gl.createBuffer();
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, iBuf);
      const useU32 = isGL2 && vCursor > 65535;
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, useU32 ? new Uint32Array(indices) : new Uint16Array(indices), gl.STATIC_DRAW);
      return {
        vBuf, iBuf, count: indices.length, type: useU32 ? gl.UNSIGNED_INT : gl.UNSIGNED_SHORT,
        stride: 44, radius: Math.sqrt(radiusSquared)
      };
    }

    const models = assetCache(assets.models || {}, async url => {
      const response = await fetch(url);
      if (!response.ok) throw new Error(url + " HTTP " + response.status);
      return parseGLBToGPU(await response.arrayBuffer());
    });

    const mainVS = isGL2 ? `#version 300 es
      layout(location=0) in vec3 aPos;
      layout(location=1) in vec3 aNorm;
      uniform mat4 uVP;
      ${instanceUniforms}
      uniform mat4 uLightVP;
      out vec3 vWorldPos;
      out vec3 vNorm;
      out vec4 vLightSpace;
      void main() {
        vColor = uColor[gl_InstanceID];
        vSurface = uSurface[gl_InstanceID];
        vec4 wp = uModel[gl_InstanceID] * vec4(aPos, 1.0);
        vWorldPos = wp.xyz;
        vNorm = normalize(uNormMat[gl_InstanceID] * aNorm);
        vLightSpace = uLightVP * wp;
        gl_Position = uVP * wp;
      }` : `
      attribute vec3 aPos;
      attribute vec3 aNorm;
      uniform mat4 uVP;
      uniform mat4 uModel;
      uniform mat3 uNormMat;
      varying vec3 vWorldPos;
      varying vec3 vNorm;
      void main() {
        vec4 wp = uModel * vec4(aPos, 1.0);
        vWorldPos = wp.xyz;
        vNorm = normalize(uNormMat * aNorm);
        gl_Position = uVP * wp;
      }`;

    const mainFS = isGL2 ? `#version 300 es
      precision highp float;
      in vec3 vWorldPos;
      in vec3 vNorm;
      in vec4 vLightSpace;
      flat in vec4 vColor;
      uniform vec3 uEyePos;
      uniform vec3 uLightDir;
      uniform float uAmbient;
      uniform vec3 uFogColor;
      uniform float uFogDist;
      flat in vec2 vSurface;
      uniform float uUseShadow;
      uniform sampler2D uShadowMap;
      out vec4 fragColor;

      float calcShadow(vec4 ls, vec3 N, vec3 L) {
        if (uUseShadow < 0.5) return 0.0;
        vec3 p = ls.xyz / ls.w * 0.5 + 0.5;
        if (p.z > 1.0 || p.x < 0.002 || p.x > 0.998 || p.y < 0.002 || p.y > 0.998) return 0.0;
        float bias = max(0.0022 * (1.0 - dot(N, L)), 0.0006);
        float sh = 0.0;
        vec2 texel = vec2(1.0 / 2048.0);
        for (int x = -1; x <= 1; x++) {
          for (int y = -1; y <= 1; y++) {
            float d = texture(uShadowMap, p.xy + vec2(x, y) * texel).r;
            sh += (p.z - bias > d) ? 1.0 : 0.0;
          }
        }
        return (sh / 9.0) * 0.58;
      }

      void main() {
        vec3 N = normalize(vNorm);
        vec3 L = normalize(uLightDir);
        vec3 V = normalize(uEyePos - vWorldPos);
        vec3 H = normalize(L + V);

        float ndl = max(dot(N, L), 0.0);
        // Sculpted tabletop miniature lighting: rich key + subtle cel bevel
        float diff = mix(ndl, smoothstep(0.04, 0.78, ndl) * 0.88 + ndl * 0.12, 0.30);
        float sh = calcShadow(vLightSpace, N, L);

        // Cool studio sky bounce + darker grounded underside for tangible 3D form
        float hemi = N.y * 0.5 + 0.5;
        vec3 skyCol = vec3(0.64, 0.76, 0.96);
        vec3 gndCol = vec3(0.24, 0.23, 0.30);
        vec3 amb = mix(gndCol, skyCol, hemi) * (uAmbient * 0.84);

        vec3 sunCol = vec3(1.08, 1.01, 0.90);
        float specPow = mix(26.0, 72.0, vSurface.y);
        float specStr = mix(0.12, 0.62, vSurface.y);
        float spec = pow(max(dot(N, H), 0.0), specPow) * specStr * (1.0 - sh);
        float rim = pow(1.0 - max(dot(N, V), 0.0), 3.4) * mix(0.11, 0.32, vSurface.y);

        vec3 base = vColor.rgb;
        // Tint shadowed regions slightly cool-navy for rich miniature model depth
        vec3 shadowTint = mix(vec3(1.0), vec3(0.84, 0.88, 1.0), sh);
        vec3 lit = base * (amb * shadowTint + sunCol * diff * (1.0 - sh))
                 + mix(sunCol, base + vec3(0.32), vSurface.y) * spec
                 + vec3(0.72, 0.86, 1.0) * rim * (0.4 + 0.6 * hemi);

        vec3 col = mix(lit, base * 1.15, clamp(vSurface.x, 0.0, 1.0));

        if (uFogDist > 1.0) {
          float dist = length(uEyePos - vWorldPos);
          float f = smoothstep(uFogDist * 0.44, uFogDist, dist);
          col = mix(col, uFogColor, f * 0.68);
        }
        // Saturation-preserving soft highlight shoulder (keeps rich enamel miniature colors!)
        vec3 hi = max(col - vec3(0.82), vec3(0.0));
        col = min(col, vec3(0.82)) + hi / (vec3(1.0) + hi * 2.2) * 0.32;
        fragColor = vec4(clamp(col, 0.0, 1.0), vColor.a);
      }` : `
      precision mediump float;
      varying vec3 vWorldPos;
      varying vec3 vNorm;
      uniform vec4 uColor;
      uniform vec3 uEyePos;
      uniform vec3 uLightDir;
      uniform float uAmbient;
      uniform vec3 uFogColor;
      uniform float uFogDist;
      uniform float uEmissive;
      uniform float uMetal;
      void main() {
        vec3 N = normalize(vNorm);
        vec3 L = normalize(uLightDir);
        vec3 V = normalize(uEyePos - vWorldPos);
        vec3 H = normalize(L + V);
        float ndl = max(dot(N, L), 0.0);
        float spec = pow(max(dot(N, H), 0.0), 28.0) * mix(0.14, 0.5, uMetal);
        float rim = pow(1.0 - max(dot(N, V), 0.0), 3.0) * 0.18;
        vec3 lit = uColor.rgb * (uAmbient + 0.88 * ndl) + vec3(spec) + vec3(0.7, 0.85, 1.0) * rim;
        vec3 col = mix(lit, uColor.rgb * 1.15, clamp(uEmissive, 0.0, 1.0));
        if (uFogDist > 1.0) {
          float f = smoothstep(uFogDist * 0.38, uFogDist, length(uEyePos - vWorldPos));
          col = mix(col, uFogColor, f * 0.7);
        }
        gl_FragColor = vec4(clamp(col, 0.0, 1.0), uColor.a);
      }`;

    const mainProg = link(mainVS, mainFS);
    const uLoc = {};
    for (const name of ["uVP","uModel","uNormMat","uLightVP","uColor","uSurface","uEyePos","uLightDir","uAmbient","uFogColor","uFogDist","uEmissive","uMetal","uUseShadow","uShadowMap"]) {
      uLoc[name] = gl.getUniformLocation(mainProg, name);
    }
    const shLoc = shadowProg ? {
      uLightVP: gl.getUniformLocation(shadowProg, "uLightVP"),
      uModel: gl.getUniformLocation(shadowProg, "uModel"),
    } : null;

    function uploadMesh(geo) {
      const posBuf = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, posBuf);
      gl.bufferData(gl.ARRAY_BUFFER, geo.pos, gl.STATIC_DRAW);
      const normBuf = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, normBuf);
      gl.bufferData(gl.ARRAY_BUFFER, geo.norm, gl.STATIC_DRAW);
      const idxBuf = gl.createBuffer();
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, idxBuf);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, geo.idx, gl.STATIC_DRAW);
      return { posBuf, normBuf, idxBuf, count: geo.idx.length, type: gl.UNSIGNED_SHORT };
    }

    const meshes = {
      box: uploadMesh(buildBoxGeo()),
      sphere: uploadMesh(buildSphereGeo(18, 12)),
      cylinder: uploadMesh(buildCylinderGeo(18)),
      cone: uploadMesh(buildConeGeo(16)),
      ring3d: uploadMesh(buildRingGeo(28, 0.78)),
    };

    function bindMesh(m, needNorm) {
      if (m.vBuf) {
        gl.bindBuffer(gl.ARRAY_BUFFER, m.vBuf);
        gl.enableVertexAttribArray(0);
        gl.vertexAttribPointer(0, 3, gl.FLOAT, false, m.stride, 0);
        if (needNorm) {
          gl.enableVertexAttribArray(1);
          gl.vertexAttribPointer(1, 3, gl.FLOAT, false, m.stride, 12);
          gl.enableVertexAttribArray(2);
          gl.vertexAttribPointer(2, 3, gl.FLOAT, false, m.stride, 24);
          gl.enableVertexAttribArray(3);
          gl.vertexAttribPointer(3, 2, gl.FLOAT, false, m.stride, 36);
        }
        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.iBuf);
        return;
      }
      gl.bindBuffer(gl.ARRAY_BUFFER, m.posBuf);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
      if (needNorm) {
        gl.bindBuffer(gl.ARRAY_BUFFER, m.normBuf);
        gl.enableVertexAttribArray(1);
        gl.vertexAttribPointer(1, 3, gl.FLOAT, false, 0, 0);
      } else {
        gl.disableVertexAttribArray(1);
      }
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, m.idxBuf);
    }

    const matV = M4.ident(), matP = M4.ident(), matVP = M4.ident();
    const matLV = M4.ident(), matLP = M4.ident(), matLVP = M4.ident();
    const matM = M4.ident();
    const viewPlanes = new Float64Array(24), lightPlanes = new Float64Array(24);
    function extractPlanes(planes, vp) {
      for (let i = 0; i < 6; i++) {
        const k = i * 4, row = i >> 1, sign = (i & 1) ? -1 : 1;
        for (let j = 0; j < 4; j++) planes[k+j] = vp[4*j+3] + sign * vp[4*j+row];
        const len = Math.hypot(planes[k], planes[k+1], planes[k+2]);
        if (len > 0) for (let j = 0; j < 4; j++) planes[k+j] /= len;
      }
    }

    function sphereVisible(planes, x, y, z, radius) {
      const margin = radius + 1e-5 * (1 + Math.abs(x) + Math.abs(y) + Math.abs(z) + radius);
      for (let k = 0; k < 24; k += 4) {
        if (planes[k]*x + planes[k+1]*y + planes[k+2]*z + planes[k+3] < -margin) return false;
      }
      return true;
    }

    const transforms = new Float32Array(batchSize * 16);
    const normals = new Float32Array(batchSize * 9);
    const colors = new Float32Array(batchSize * 4);
    const surfaces = new Float32Array(batchSize * 2);
    const modelAt = Array.from({length: batchSize}, (_, i) => transforms.subarray(i * 16, i * 16 + 16));
    const normalAt = Array.from({length: batchSize}, (_, i) => normals.subarray(i * 9, i * 9 + 9));

    function flushBatch(mesh, loc, count, shadow) {
      if (isGL2) {
        gl.uniformMatrix4fv(loc.uModel, false, transforms, 0, count * 16);
        if (!shadow) {
          gl.uniformMatrix3fv(loc.uNormMat, false, normals, 0, count * 9);
          gl.uniform4fv(loc.uColor, colors, 0, count * 4);
          gl.uniform2fv(loc.uSurface, surfaces, 0, count * 2);
        }
        if (count > 1) {
          gl.drawElementsInstanced(gl.TRIANGLES, mesh.count, mesh.type, 0, count);
          return;
        }
      } else {
        gl.uniformMatrix4fv(loc.uModel, false, transforms);
        gl.uniformMatrix3fv(loc.uNormMat, false, normals);
        if (mesh.vBuf) {
          gl.uniform4fv(loc.uTint, colors);
          gl.uniform1f(loc.uFlash, surfaces[0]);
          gl.uniform1f(loc.uGold, surfaces[1]);
        } else {
          gl.uniform4fv(loc.uColor, colors);
          gl.uniform1f(loc.uEmissive, surfaces[0]);
          gl.uniform1f(loc.uMetal, surfaces[1]);
        }
      }
      gl.drawElements(gl.TRIANGLES, mesh.count, mesh.type, 0);
    }

    function drawMeshes(list, loc, limit = batchSize) {
      const shadow = loc === shLoc;
      const planes = shadow ? lightPlanes : viewPlanes;
      let bound = null, count = 0;
      for (let i = 0; i < list.length; i++) {
        const it = list[i];
        if (shadow && it.noShadow) continue;
        if (!sphereVisible(planes, it.x, it.y, it.z, it.radius)) continue;
        if (it.gpu !== bound || count === limit) {
          if (count) flushBatch(bound, loc, count, shadow);
          count = 0;
          if (it.gpu !== bound) bindMesh(bound = it.gpu, !shadow);
        }
        const model = modelAt[count];
        M4.compose(model, it.x, it.y, it.z, it.sx, it.sy, it.sz, it.yaw, it.pitch, it.roll);
        if (!shadow) {
          M4.normalMat3(normalAt[count], model);
          colors.set(it.rgba, count * 4);
          surfaces[2 * count] = it.gpu.vBuf ? it.flash : it.emissive;
          surfaces[2 * count + 1] = it.gpu.vBuf ? it.gold : it.metal;
        }
        count++;
      }
      if (count) flushBatch(bound, loc, count, shadow);
    }

    function render(commands, width, height) {
      let hasCamera = false;
      let eye = [0, 22, 24], target = [0, 0, 0], fov = 48;
      let lightDir = [-0.45, 0.88, 0.42], ambient = 0.46, fogCol = [0.09, 0.12, 0.19], fogDist = 0;

      const opaque = [];
      const translucent = [];
      const modelsList = [];
      const grounds = [];
      const worldSprites = [];

      for (let i = 0; i < commands.length; i++) {
        const c = commands[i];
        const k = c[0];
        if (k === "camera") {
          hasCamera = true;
          eye = [c[1], c[2], c[3]];
          target = [c[4], c[5], c[6]];
          fov = Math.max(18, Math.min(110, c[7] || 50));
        } else if (k === "light") {
          const lx = c[1] || 0, ly = c[2] || 1, lz = c[3] || 0;
          const l = Math.hypot(lx, ly, lz) || 1;
          lightDir = [lx / l, ly / l, lz / l];
          ambient = Math.max(0.08, Math.min(1.0, c[4] != null ? c[4] : 0.46));
          const fc = parseHexRGBA(c[5] || "#161e2e");
          fogCol = [fc[0], fc[1], fc[2]];
          fogDist = c[6] || 0;
        } else if (k === "sprite3d") {
          worldSprites.push(c);
        } else if (k === "groundTex") {
          grounds.push({ role: c[1], x: c[2], y: c[3], z: c[4], w: c[5], d: c[6] });
        } else if (k === "model") {
          const gpu = models.get(c[1]);
          if (gpu) {
            const opt = c[9] || null;
            const tint = opt && opt.tint ? parseHexRGBA(opt.tint) : [1, 1, 1, 1];
            const sc = c[5] || 1;
            modelsList.push({
              gpu, x: c[2], y: c[3], z: c[4], sx: sc, sy: sc, sz: sc,
              radius: gpu.radius * Math.abs(sc),
              yaw: c[6] || 0, pitch: c[7] || 0, roll: c[8] || 0,
              rgba: tint, flash: opt && opt.flash ? 1 : 0, gold: opt && opt.gold ? 1 : 0,
              noShadow: !!(opt && opt.noShadow),
            });
          }
        } else if (k === "box" || k === "sphere" || k === "cylinder" || k === "cone" || k === "ring3d") {
          let x, y, z, sx, sy, sz, yaw = 0, pitch = 0, roll = 0, colStr = "#ffffff", opt = null;
          if (k === "box") {
            x=c[1]; y=c[2]; z=c[3]; sx=c[4]; sy=c[5]; sz=c[6]; colStr=c[7];
            yaw=c[8]||0; pitch=c[9]||0; roll=c[10]||0; opt=c[11];
          } else if (k === "sphere") {
            x=c[1]; y=c[2]; z=c[3]; sx=sy=sz=c[4]; colStr=c[5]; opt=c[6];
          } else if (k === "cylinder") {
            x=c[1]; y=c[2]; z=c[3]; sx=sz=(c[4]||0.5)*2; sy=c[5]||1; colStr=c[6];
            yaw=c[7]||0; pitch=c[8]||0; roll=c[9]||0; opt=c[10];
          } else if (k === "cone") {
            x=c[1]; y=c[2]; z=c[3]; sx=sz=(c[4]||0.5)*2; sy=c[5]||1; colStr=c[6];
            yaw=c[7]||0; pitch=c[8]||0; roll=c[9]||0; opt=c[10];
          } else {
            x=c[1]; y=c[2]; z=c[3]; sx=sz=c[4]||1; sy=c[5]||0.08; colStr=c[6];
            yaw=c[7]||0; pitch=c[8]||0; roll=c[9]||0; opt=c[10];
          }
          if (sx <= 0 || sy <= 0 || sz <= 0) continue;
          const rgba = parseHexRGBA(colStr);
          const emissive = opt && opt.emissive ? opt.emissive : 0;
          const radius = k === "sphere" ? sx : k === "ring3d" ? Math.hypot(sx, sy / 2) : Math.hypot(sx, sy, sz) / 2;
          const item = {
            gpu: meshes[k], x, y, z, sx, sy, sz, yaw, pitch, roll, rgba, radius, emissive,
            metal: opt && opt.metal ? opt.metal : 0,
            noShadow: !!(opt && opt.noShadow) || emissive > 0.65,
          };
          if (rgba[3] < 0.99) translucent.push(item);
          else opaque.push(item);
        }
      }

      gl.viewport(0, 0, width, height);
      gl.clearColor(fogCol[0], fogCol[1], fogCol[2], 1.0);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      if (!hasCamera || (opaque.length === 0 && translucent.length === 0 && modelsList.length === 0 && grounds.length === 0 && !worldSprites.length)) return;

      const aspect = width / Math.max(1, height);
      const dx = target[0] - eye[0], dy = target[1] - eye[1], dz = target[2] - eye[2];
      const dl = Math.hypot(dx, dy, dz) || 1;
      const up = Math.abs(dy / dl) > 0.999 ? [0, 0, -1] : [0, 1, 0];
      M4.lookAt(matV, eye[0], eye[1], eye[2], target[0], target[1], target[2], up[0], up[1], up[2]);
      M4.perspective(matP, (fov * Math.PI) / 180, aspect, 0.1, 1200);
      M4.mul(matVP, matP, matV);
      extractPlanes(viewPlanes, matVP);

      // Shadow pass
      const useShadow = !!(isGL2 && shadowFBO && shadowProg);
      if (useShadow) {
        const scx = target[0], scz = target[2];
        const lDist = 48;
        M4.lookAt(matLV, scx + lightDir[0] * lDist, lightDir[1] * lDist, scz + lightDir[2] * lDist, scx, 0, scz, 0, 1, 0);
        // Adaptive frustum: ultra-crisp 2048 shadow texels on close-up turntable AND full battlefield!
        const span = Math.max(12, Math.min(26, dl * 0.96));
        M4.ortho(matLP, -span, span, -span, span, 4, 110);
        M4.mul(matLVP, matLP, matLV);
        extractPlanes(lightPlanes, matLVP);

        gl.bindFramebuffer(gl.FRAMEBUFFER, shadowFBO);
        gl.viewport(0, 0, SHADOW_SIZE, SHADOW_SIZE);
        gl.enable(gl.DEPTH_TEST);
        gl.depthMask(true);
        gl.disable(gl.BLEND);
        gl.clear(gl.DEPTH_BUFFER_BIT);
        gl.useProgram(shadowProg);
        gl.uniformMatrix4fv(shLoc.uLightVP, false, matLVP);
        gl.disableVertexAttribArray(1);
        gl.disableVertexAttribArray(2);
        gl.disableVertexAttribArray(3);
        drawMeshes(opaque, shLoc);
        drawMeshes(modelsList, shLoc);
        gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      }

      // Main color pass — Textured Hand-Painted Ground Planes first
      gl.viewport(0, 0, width, height);
      gl.enable(gl.DEPTH_TEST);
      gl.depthFunc(gl.LEQUAL);
      gl.depthMask(true);
      gl.disable(gl.BLEND);
      if (grounds.length > 0) {
        gl.useProgram(texProg);
        gl.uniformMatrix4fv(tLoc.uVP, false, matVP);
        if (tLoc.uLightVP) gl.uniformMatrix4fv(tLoc.uLightVP, false, matLVP);
        if (tLoc.uEyePos) gl.uniform3f(tLoc.uEyePos, eye[0], eye[1], eye[2]);
        if (tLoc.uFogColor) gl.uniform3f(tLoc.uFogColor, fogCol[0], fogCol[1], fogCol[2]);
        if (tLoc.uFogDist) gl.uniform1f(tLoc.uFogDist, fogDist);
        if (tLoc.uUseShadow) gl.uniform1f(tLoc.uUseShadow, useShadow ? 1.0 : 0.0);
        if (useShadow && tLoc.uShadowMap) {
          gl.activeTexture(gl.TEXTURE1);
          gl.bindTexture(gl.TEXTURE_2D, shadowTex);
          gl.uniform1i(tLoc.uShadowMap, 1);
        }
        gl.bindBuffer(gl.ARRAY_BUFFER, quadVBuf);
        gl.enableVertexAttribArray(0);
        gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 20, 0);
        gl.enableVertexAttribArray(1);
        gl.vertexAttribPointer(1, 2, gl.FLOAT, false, 20, 12);
        gl.disableVertexAttribArray(2);
        gl.disableVertexAttribArray(3);
        gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, quadIBuf);
        for (let i = 0; i < grounds.length; i++) {
          const gr = grounds[i];
          if (!sphereVisible(viewPlanes, gr.x, gr.y, gr.z, Math.hypot(gr.w, gr.d) / 2)) continue;
          const tex = getGlTex(gr.role);
          if (!tex) continue;
          gl.activeTexture(gl.TEXTURE0);
          gl.bindTexture(gl.TEXTURE_2D, tex);
          gl.uniform1i(tLoc.uTex, 0);
          M4.compose(matM, gr.x, gr.y, gr.z, gr.w, 1, gr.d, 0, 0, 0);
          gl.uniformMatrix4fv(tLoc.uModel, false, matM);
          gl.drawElements(gl.TRIANGLES, 6, gl.UNSIGNED_SHORT, 0);
        }
      }

      if (modelsList.length > 0) {
        gl.useProgram(glbProg);
        gl.uniformMatrix4fv(gLoc.uVP, false, matVP);
        if (gLoc.uLightVP) gl.uniformMatrix4fv(gLoc.uLightVP, false, matLVP);
        gl.uniform3f(gLoc.uEyePos, eye[0], eye[1], eye[2]);
        gl.uniform3f(gLoc.uLightDir, lightDir[0], lightDir[1], lightDir[2]);
        gl.uniform1f(gLoc.uAmbient, ambient);
        gl.uniform3f(gLoc.uFogColor, fogCol[0], fogCol[1], fogCol[2]);
        gl.uniform1f(gLoc.uFogDist, fogDist);
        if (gLoc.uUseShadow) gl.uniform1f(gLoc.uUseShadow, useShadow ? 1.0 : 0.0);
        if (useShadow && gLoc.uShadowMap) {
          gl.activeTexture(gl.TEXTURE0);
          gl.bindTexture(gl.TEXTURE_2D, shadowTex);
          gl.uniform1i(gLoc.uShadowMap, 0);
        }
        drawMeshes(modelsList, gLoc);
      }

      // Main color pass — Procedural Primitives & VFX
      gl.disableVertexAttribArray(2);
      gl.disableVertexAttribArray(3);
      gl.useProgram(mainProg);
      gl.uniformMatrix4fv(uLoc.uVP, false, matVP);
      if (uLoc.uLightVP) gl.uniformMatrix4fv(uLoc.uLightVP, false, matLVP);
      gl.uniform3f(uLoc.uEyePos, eye[0], eye[1], eye[2]);
      gl.uniform3f(uLoc.uLightDir, lightDir[0], lightDir[1], lightDir[2]);
      gl.uniform1f(uLoc.uAmbient, ambient);
      gl.uniform3f(uLoc.uFogColor, fogCol[0], fogCol[1], fogCol[2]);
      gl.uniform1f(uLoc.uFogDist, fogDist);
      if (uLoc.uUseShadow) gl.uniform1f(uLoc.uUseShadow, useShadow ? 1.0 : 0.0);
      if (useShadow && uLoc.uShadowMap) {
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, shadowTex);
        gl.uniform1i(uLoc.uShadowMap, 0);
      }

      drawMeshes(opaque, uLoc);
      if (worldSprites.length) {
        if (!drawWorldSprites) drawWorldSprites = createWorldSprites();
        drawWorldSprites(worldSprites);
        gl.useProgram(mainProg);
        if (useShadow) gl.bindTexture(gl.TEXTURE_2D, shadowTex);
      }

      if (translucent.length > 0) {
        gl.enable(gl.BLEND);
        gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
        gl.depthMask(false);
        drawMeshes(translucent, uLoc, 1);
        gl.depthMask(true);
        gl.disable(gl.BLEND);
      }
    }

    return { render, models };
  }

  // Crisp HiDPI 2D Overlay HUD Renderer
  function createRenderer2D(canvas, images) {
    const ctx = canvas.getContext("2d");
    function roundPath(x, y, w, h, r) {
      const rr = Math.max(0, Math.min(r || 0, Math.min(w, h) * 0.5));
      ctx.beginPath();
      if (rr <= 0.1) { ctx.rect(x, y, w, h); return; }
      ctx.moveTo(x + rr, y);
      ctx.arcTo(x + w, y, x + w, y + h, rr);
      ctx.arcTo(x + w, y + h, x, y + h, rr);
      ctx.arcTo(x, y + h, x, y, rr);
      ctx.arcTo(x, y, x + w, y, rr);
      ctx.closePath();
    }

    function render(commands, logW, logH, dpr) {
      const cw = canvas.width, ch = canvas.height;
      ctx.setTransform(1, 0, 0, 1, 0, 0);
      ctx.clearRect(0, 0, cw, ch);
      const sx = cw / logW, sy = ch / logH;
      ctx.setTransform(sx, 0, 0, sy, 0, 0);

      for (let i = 0; i < commands.length; i++) {
        const c = commands[i];
        const k = c[0];
        if (k === "rect") {
          const w = c[3], h = c[4];
          if (w <= 0 || h <= 0) continue;
          ctx.fillStyle = hexToCss(c[5]);
          roundPath(c[1], c[2], w, h, c[6] || 0);
          ctx.fill();
        } else if (k === "strokeRect") {
          const w = c[3], h = c[4];
          if (w <= 0 || h <= 0) continue;
          ctx.strokeStyle = hexToCss(c[5]);
          ctx.lineWidth = c[7] || 2;
          roundPath(c[1], c[2], w, h, c[6] || 0);
          ctx.stroke();
        } else if (k === "gradient") {
          const x = c[1], y = c[2], w = c[3], h = c[4];
          if (w <= 0 || h <= 0) continue;
          const ang = ((c[7] != null ? c[7] : 90) * Math.PI) / 180;
          const cx = x + w * 0.5, cy = y + h * 0.5;
          const rx = Math.cos(ang) * w * 0.5, ry = Math.sin(ang) * h * 0.5;
          const g = ctx.createLinearGradient(cx - rx, cy - ry, cx + rx, cy + ry);
          g.addColorStop(0, hexToCss(c[5]));
          g.addColorStop(1, hexToCss(c[6]));
          ctx.fillStyle = g;
          roundPath(x, y, w, h, c[8] || 0);
          ctx.fill();
        } else if (k === "glow") {
          const x = c[1], y = c[2], r = c[3];
          if (r <= 0) continue;
          const [rr, gg, bb, aa] = parseHexRGBA(c[4]);
          const g = ctx.createRadialGradient(x, y, 0, x, y, r);
          g.addColorStop(0, `rgba(${Math.round(rr*255)},${Math.round(gg*255)},${Math.round(bb*255)},${aa.toFixed(3)})`);
          g.addColorStop(0.45, `rgba(${Math.round(rr*255)},${Math.round(gg*255)},${Math.round(bb*255)},${(aa*0.4).toFixed(3)})`);
          g.addColorStop(1, `rgba(${Math.round(rr*255)},${Math.round(gg*255)},${Math.round(bb*255)},0)`);
          ctx.fillStyle = g;
          ctx.beginPath(); ctx.arc(x, y, r, 0, Math.PI * 2); ctx.fill();
        } else if (k === "circle") {
          if (c[3] <= 0) continue;
          ctx.fillStyle = hexToCss(c[4]);
          ctx.beginPath(); ctx.arc(c[1], c[2], c[3], 0, Math.PI * 2); ctx.fill();
        } else if (k === "ring") {
          if (c[3] <= 0) continue;
          ctx.strokeStyle = hexToCss(c[4]);
          ctx.lineWidth = c[5] || 2;
          ctx.beginPath(); ctx.arc(c[1], c[2], c[3], 0, Math.PI * 2); ctx.stroke();
        } else if (k === "line") {
          ctx.strokeStyle = hexToCss(c[5]);
          ctx.lineWidth = c[6] || 2;
          ctx.lineCap = "round";
          ctx.beginPath(); ctx.moveTo(c[1], c[2]); ctx.lineTo(c[3], c[4]); ctx.stroke();
        } else if (k === "poly") {
          const pts = c[1];
          if (!pts || pts.length < 6) continue;
          ctx.fillStyle = hexToCss(c[2]);
          ctx.beginPath();
          ctx.moveTo(pts[0], pts[1]);
          for (let j = 2; j < pts.length; j += 2) ctx.lineTo(pts[j], pts[j + 1]);
          ctx.closePath();
          ctx.fill();
        } else if (k === "text") {
          const size = Math.max(8, Math.min(96, c[4] || 18));
          const weight = c[7] || 700;
          ctx.font = `${weight} ${size}px "PingFang SC","Hiragino Sans GB","Microsoft YaHei",system-ui,sans-serif`;
          ctx.textAlign = c[6] || "left";
          ctx.textBaseline = "middle";
          const txt = String(c[1] != null ? c[1] : "");
          if (c[8]) {
            ctx.strokeStyle = hexToCss(c[8]);
            ctx.lineWidth = c[9] || Math.max(2, size * 0.16);
            ctx.lineJoin = "round";
            ctx.strokeText(txt, c[2], c[3]);
          }
          ctx.fillStyle = hexToCss(c[5] || "#ffffff");
          ctx.fillText(txt, c[2], c[3]);
        } else if (k === "sprite") {
          const img = images.get(c[1]);
          if (!img) continue;
          const x = c[2], y = c[3], w = c[4], h = c[5], ang = c[6] || 0;
          ctx.save();
          ctx.translate(x, y);
          if (ang) ctx.rotate(ang);
          ctx.drawImage(img, -w * 0.5, -h * 0.5, w, h);
          ctx.restore();
        }
      }
    }
    return { render };
  }

  // Offline Web Audio Synth + Bundled BGM/SFX Audio Engine
  function createAudio(audioFiles, scoped) {
    let ctx = null, bgmEl = null, curTrack = "";
    let bgmVol = 0.52, sfxVol = 0.72;
    let unlocked = false, paused = document.hidden, closed = false;
    const effects = new Set();
    const gain = v => Math.min(1, Math.max(0, v));

    function file(name) {
      if (typeof name !== "string" || !Object.prototype.hasOwnProperty.call(audioFiles, name)) return null;
      const url = audioFiles[name];
      if (typeof url !== "string") return null;
      if (url.startsWith("./audio/")) return "./audio/" + encodeURIComponent(url.slice(8));
      return url;
    }
    function play(el, onFail) {
      try { el.play().catch(onFail); } catch (_) { onFail(); }
    }
    function release(el) {
      el.onended = el.onerror = null;
      el.pause();
      el.removeAttribute("src");
      el.load();
    }
    function forget(voice) {
      if (!effects.delete(voice)) return;
      if (voice.el) release(voice.el);
      else {
        voice.osc.onended = null;
        try { voice.osc.stop(); } catch (_) {}
        voice.osc.disconnect();
        voice.bus.disconnect();
      }
    }
    function stopEffects() {
      for (const voice of effects) forget(voice);
    }
    function ensureCtx() {
      if (paused || closed) return null;
      try {
        if (!ctx) {
          const AC = window.AudioContext || window.webkitAudioContext;
          if (AC) ctx = new AC();
        }
        if (ctx?.state === "suspended") ctx.resume().catch(() => {});
        return ctx;
      } catch (_) { return null; }
    }
    function syncMusic() {
      if (!bgmEl) return;
      bgmEl.volume = bgmVol;
      if (!unlocked || paused || closed || bgmVol <= 0.001) {
        bgmEl.pause();
      } else if (bgmEl.paused) {
        play(bgmEl, () => {});
      }
    }
    function unlock() {
      if (closed || paused || document.hidden) return;
      unlocked = true;
      ensureCtx();
      syncMusic();
    }
    function playBgm(track, vol) {
      if (track == null) track = "";
      if (closed || typeof track !== "string") return false;
      const url = file(track);
      if (track && !url) return false;
      if (Number.isFinite(vol)) bgmVol = gain(vol);
      if (track !== curTrack) {
        if (bgmEl) release(bgmEl);
        bgmEl = null;
        curTrack = "";
        if (url) {
          try {
            bgmEl = new Audio(url);
            bgmEl.loop = true;
            curTrack = track;
          } catch (_) { return false; }
        }
      }
      syncMusic();
      return true;
    }

    function playSfx(name, vol, pitch) {
      if (closed || paused || !unlocked || typeof name !== "string" || !name) return false;
      const v = Number.isFinite(vol) ? gain(vol) : 1;
      if (v * sfxVol <= 0.001) return false;
      const p = Number.isFinite(pitch) ? Math.max(0.25, Math.min(4, pitch)) : 1;
      const url = scoped && file(name);
      if (scoped && !url && !/^(shot|rail|flame|boom|barrel|kill|pickup|upgrade|odReady|hurt|win|lose|click)$/.test(name)) return false;
      if (effects.size >= 12) forget(effects.values().next().value);
      if (url) {
        try {
          const el = new Audio(url), voice = {el, volume: v};
          el.volume = v * sfxVol;
          el.playbackRate = p;
          el.preservesPitch = false;
          effects.add(voice);
          el.onended = el.onerror = () => forget(voice);
          play(el, () => forget(voice));
          return true;
        } catch (_) { return false; }
      }
      const ac = ensureCtx();
      if (!ac) return false;
      const now = ac.currentTime;
      let voice;
      try {
        const bus = ac.createGain(), g = ac.createGain();
        bus.gain.value = sfxVol;
        bus.connect(ac.destination);
        g.connect(bus);
        const osc = ac.createOscillator();
        osc.connect(g);
        voice = {osc, bus};
        effects.add(voice);
        osc.onended = () => forget(voice);
        if (name === "shot") {
          osc.type = "sawtooth";
          osc.frequency.setValueAtTime(240 * p, now);
          osc.frequency.exponentialRampToValueAtTime(58, now + 0.11);
          g.gain.setValueAtTime(0.18 * v, now);
          g.gain.exponentialRampToValueAtTime(0.001, now + 0.12);
          osc.start(now); osc.stop(now + 0.12);
        } else if (name === "rail") {
          osc.type = "triangle";
          osc.frequency.setValueAtTime(980 * p, now);
          osc.frequency.exponentialRampToValueAtTime(140, now + 0.24);
          g.gain.setValueAtTime(0.24 * v, now);
          g.gain.exponentialRampToValueAtTime(0.001, now + 0.25);
          osc.start(now); osc.stop(now + 0.25);
        } else if (name === "flame") {
          osc.type = "sawtooth";
          osc.frequency.setValueAtTime(115 * p, now);
          osc.frequency.linearRampToValueAtTime(75, now + 0.08);
          g.gain.setValueAtTime(0.09 * v, now);
          g.gain.exponentialRampToValueAtTime(0.001, now + 0.09);
          osc.start(now); osc.stop(now + 0.09);
        } else if (name === "boom" || name === "barrel" || name === "kill") {
          osc.type = "square";
          osc.frequency.setValueAtTime((name === "barrel" ? 130 : 170) * p, now);
          osc.frequency.exponentialRampToValueAtTime(34, now + 0.26);
          g.gain.setValueAtTime(0.24 * v, now);
          g.gain.exponentialRampToValueAtTime(0.001, now + 0.28);
          osc.start(now); osc.stop(now + 0.28);
        } else if (name === "pickup" || name === "upgrade" || name === "odReady") {
          osc.type = "sine";
          osc.frequency.setValueAtTime(520 * p, now);
          osc.frequency.setValueAtTime(720 * p, now + 0.06);
          osc.frequency.setValueAtTime(960 * p, now + 0.12);
          g.gain.setValueAtTime(0.16 * v, now);
          g.gain.exponentialRampToValueAtTime(0.001, now + 0.22);
          osc.start(now); osc.stop(now + 0.22);
        } else if (name === "hurt") {
          osc.type = "sawtooth";
          osc.frequency.setValueAtTime(150, now);
          osc.frequency.exponentialRampToValueAtTime(48, now + 0.16);
          g.gain.setValueAtTime(0.20 * v, now);
          g.gain.exponentialRampToValueAtTime(0.001, now + 0.17);
          osc.start(now); osc.stop(now + 0.17);
        } else if (name === "win") {
          osc.type = "triangle";
          [523, 659, 784, 1046].forEach((f, idx) => osc.frequency.setValueAtTime(f, now + idx * 0.08));
          g.gain.setValueAtTime(0.18 * v, now);
          g.gain.exponentialRampToValueAtTime(0.001, now + 0.42);
          osc.start(now); osc.stop(now + 0.42);
        } else if (name === "lose") {
          osc.type = "sawtooth";
          [320, 260, 195].forEach((f, idx) => osc.frequency.setValueAtTime(f, now + idx * 0.12));
          g.gain.setValueAtTime(0.16 * v, now);
          g.gain.exponentialRampToValueAtTime(0.001, now + 0.44);
          osc.start(now); osc.stop(now + 0.44);
        } else {
          osc.type = "triangle";
          osc.frequency.setValueAtTime(640 * p, now);
          osc.frequency.exponentialRampToValueAtTime(420, now + 0.05);
          g.gain.setValueAtTime(0.10 * v, now);
          g.gain.exponentialRampToValueAtTime(0.001, now + 0.06);
          osc.start(now); osc.stop(now + 0.06);
        }
      } catch (_) {
        if (voice) forget(voice);
        return false;
      }
      return true;
    }

    function setVolumes(music, sounds) {
      if (closed) return false;
      if (Number.isFinite(music)) {
        bgmVol = gain(music);
        syncMusic();
      }
      if (Number.isFinite(sounds)) {
        sfxVol = gain(sounds);
        if (sfxVol <= 0.001) stopEffects();
        for (const voice of effects) {
          if (voice.el) voice.el.volume = voice.volume * sfxVol;
          else voice.bus.gain.value = sfxVol;
        }
      }
      return true;
    }

    function pause(value) {
      if (closed) return;
      paused = value;
      if (paused) {
        stopEffects();
        if (ctx?.state === "running") ctx.suspend().catch(() => {});
      } else if (unlocked && ctx) ensureCtx();
      syncMusic();
    }
    function stop() {
      if (closed) return;
      closed = true;
      stopEffects();
      curTrack = "";
      if (bgmEl) { release(bgmEl); bgmEl = null; }
      if (ctx && ctx.state !== "closed") ctx.close().catch(() => {});
      ctx = null;
    }
    return { unlock, playBgm, playSfx, setVolumes, pause, stop };
  }

  // Safe localStorage + Clipboard helpers
  const memStore = Object.create(null);
  function safeSave(key, val) {
    const k = "opnova_v1_" + key;
    const s = typeof val === "string" ? val : JSON.stringify(val);
    memStore[k] = s;
    try { window.localStorage.setItem(k, s); return true; } catch (_) { return false; }
  }
  function safeLoad(key) {
    const k = "opnova_v1_" + key;
    try {
      const v = window.localStorage.getItem(k);
      if (v != null) return v;
    } catch (_) {}
    return memStore[k] != null ? memStore[k] : null;
  }
  // Project/project-copy and preview/release boundaries are independent of
  // the hosting origin. Legacy games retain their exact 0.4 storage keys.
  function createSaves(profile, sessionOnly = false) {
    if (!profile) {
      let available;
      try { available = !!window.localStorage; } catch (_) { available = false; }
      return {save: safeSave, load: safeLoad, available, stationPrefix: ""};
    }
    const {projectId, saveVersion, mode} = profile;
    if (typeof projectId !== "string" || !/^[a-zA-Z0-9_-]{1,80}$/.test(projectId) || !Number.isSafeInteger(saveVersion) ||
        saveVersion <= 0 || !["preview", "release"].includes(mode)) {
      throw new TypeError("Invalid save identity");
    }
    const prefix = "opnova.05." + projectId + "." + mode + ".v" + saveVersion + ".";
    const name = prefix + "script";
    const bytes = new TextEncoder();
    const size = text => bytes.encode(text).length;
    const valid = (k, v) => k.trim() && size(k) <= 128 && typeof v === "string" && size(v) <= 262144;
    const slots = Object.create(null);
    let storage, expected = null, available = false;
    if (sessionOnly) return {save, load, available: false};
    try {
      storage = window.localStorage;
      expected = storage.getItem(name);
      if (expected !== null) {
        if (size(expected) > 1048576) throw new RangeError("Save too large");
        const data = JSON.parse(expected);
        if (!data || typeof data !== "object" || Array.isArray(data) ||
            Object.keys(data).length > 64 || !Object.entries(data).every(([k,v]) => valid(k, v))) {
          throw new TypeError("Invalid save data");
        }
        Object.assign(slots, data);
      }
      available = true;
    } catch (_) {
      // Denied storage and damaged data are session-only. Never attempt repair.
    }
    function load(key) {
      try { return slots[String(key)] ?? null; } catch (_) { return null; }
    }
    function save(key, value) {
      try {
        const k = String(key), v = typeof value === "string" ? value : JSON.stringify(value);
        if (!valid(k, v) || (!(k in slots) && Object.keys(slots).length >= 64)) return false;
        const next = JSON.stringify({...slots, [k]: v});
        if (size(next) > 1048576) return false;
        slots[k] = v;
        if (sessionOnly) return true;
        if (!available || storage.getItem(name) !== expected) return false;
        if (next !== expected) storage.setItem(name, next);
        expected = next;
        return true;
      } catch (_) { return false; }
    }
    return {save, load, available, stationPrefix: prefix + "station."};
  }

  function showResult(stage, result, language, retry, unsaved) {
    const zh = (language || navigator.language || "en").toLowerCase().startsWith("zh");
    const dialog = document.createElement("section");
    dialog.id = "nova-result";
    dialog.lang = zh ? "zh" : "en";
    dialog.setAttribute("role", "dialog");
    dialog.setAttribute("aria-modal", "true");
    dialog.setAttribute("aria-labelledby", "nova-ending");
    const panel = document.createElement("div");
    const title = document.createElement("h2");
    title.id = "nova-ending";
    title.textContent = result.won ? (zh ? "挑战成功" : "Victory") : (zh ? "本局结束" : "Game over");
    const message = document.createElement("p");
    message.textContent = result.message;
    const button = document.createElement("button");
    button.textContent = unsaved ? (zh ? "重玩（不保存）" : "Play again (unsaved)") : (zh ? "再玩一局" : "Play again");
    button.onclick = () => {
      if (!retry) return window.location.reload();
      if (!dialog.isConnected) return;
      dialog.remove();
      retry();
    };
    panel.append(title, message, button);
    dialog.append(panel);
    stage.append(dialog);
    button.focus({preventScroll: true});
    window.dispatchEvent(new CustomEvent("nova:finish", {detail: result}));
  }

  function safeCopy(text) {
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        navigator.clipboard.writeText(String(text)).catch(() => {});
        return true;
      }
    } catch (_) {}
    try {
      const ta = document.createElement("textarea");
      ta.value = String(text);
      ta.style.position = "fixed"; ta.style.opacity = "0";
      document.body.appendChild(ta); ta.select();
      document.execCommand("copy");
      document.body.removeChild(ta);
      return true;
    } catch (_) { return false; }
  }

  function createPlatform(enabled, onState) {
    const methods = new Set([
      "isSupport", "getContainerState", "getCloudStorage", "setCloudStorage", "getRankList",
      "submitScore", "getAuthorRelation", "getChargeUnlock", "openChargePanel", "navigate",
    ]);
    const listeners = new Map([
      ["onContainerChange", new Set([state => {
        needInitialState = false;
        revision++;
        onState(state);
      }])],
      ["onChargeUnlockChange", new Set()],
      ["onPageClose", new Set()],
    ]);
    const current = () => enabled ? window.toy : null;
    // Per-bridge identity without exposing the SDK or any account information.
    let lastHost, token;
    function identity() {
      const host = current();
      if (host !== lastHost) {
        lastHost = host;
        token = host ? Object.freeze({}) : null;
      }
      return token;
    }
    function available(method) {
      const sdk = current();
      return !!sdk && (method === undefined || ((methods.has(method) || listeners.has(method)) && typeof sdk[method] === "function"));
    }
    async function call(method, payload) {
      const sdk = current();
      if (!methods.has(method) || typeof sdk?.[method] !== "function") {
        throw new Error("Toy method unavailable: " + method);
      }
      let timer;
      const deadline = new Promise((_, reject) => {
        timer = setTimeout(() => reject(new Error("Toy request timed out: " + method)), 8000);
      });
      try {
        const result = payload === undefined ? sdk[method]() : sdk[method](payload);
        return await Promise.race([result, deadline]);
      } finally {
        clearTimeout(timer);
      }
    }

    const observed = new WeakMap();
    let connected, revision = 0, needInitialState = false;
    function subscribe(method, fn) {
      const group = listeners.get(method);
      if (!enabled || !group || typeof fn !== "function") {
        throw new TypeError("Unsupported Toy subscription: " + method);
      }
      group.add(fn);
      sync();
      return () => group.delete(fn);
    }
    function sync() {
      if (!enabled) return;
      const sdk = current();
      if (sdk !== connected) {
        if (connected) onState(null);
        connected = sdk;
        identity();
        needInitialState = true;
        revision++;
      }
      if (!sdk || (typeof sdk !== "object" && typeof sdk !== "function")) return;
      if (!observed.has(sdk)) observed.set(sdk, new Map());
      const registrations = observed.get(sdk);
      for (const [method, group] of listeners) {
        if (!group.size || typeof sdk[method] !== "function") continue;
        const previous = registrations.get(method);
        if (previous && (previous.retryAt === Infinity || previous.retryAt > performance.now())) continue;
        const ticket = {retryAt: Infinity};
        registrations.set(method, ticket);
        const failed = error => {
          ticket.retryAt = performance.now() + 3000;
          console.warn("Toy", method, error);
        };
        try {
          const result = sdk[method]((...args) => {
            if (current() !== sdk || registrations.get(method) !== ticket) return;
            for (const fn of group) {
              try { fn(...args); } catch (err) { console.error("Toy", method, err); }
            }
          });
          Promise.resolve(result).catch(failed);
        } catch (e) { failed(e); }
      }
      if (needInitialState && available("getContainerState")) {
        needInitialState = false;
        const initial = revision;
        call("getContainerState").then(state => {
          if (initial === revision && sdk === current()) onState(state);
        }).catch(() => {});
      }
    }
    return { api: Object.freeze({ available, call, subscribe, identity }), sync };
  }

  // Boot OP Nova Real-Time Script in the Browser
  window.__OP_NOVA_BOOT__ = function (config, initProgram) {
    const stageWrap = document.getElementById("stage-wrap");
    const stage = document.getElementById("stage");
    const glCanvas = document.getElementById("gl-canvas");
    const hudCanvas = document.getElementById("hud-canvas");
    const errBox = document.getElementById("err-box");
    const assets = window.OP_SCRIPT_ASSETS || { images: {}, audio: {}, models: {} };

    const designW = config.width || 1280, designH = config.height || 720;
    const responsive = config.web?.layout === "responsive";
    let W = designW, H = designH, viewport;
    if (config.title) document.title = config.title;

    const images = assetCache(assets.images || {}, loadImage);
    let r3d, r2d;
    try {
      r3d = createRenderer3D(glCanvas, assets, images);
      r2d = createRenderer2D(hudCanvas, images);
    } catch (e) {
      errBox.hidden = false;
      errBox.textContent = "渲染初始化失败：\n" + (e && e.message ? e.message : String(e));
      return;
    }

    const { models } = r3d;
    const resources = Object.freeze({
      status(type, role) {
        if (type === "images") return images.status(role);
        if (type === "models") return models.status(role);
        throw new TypeError("Expected images or models");
      },
      async preload(group = {}) {
        await Promise.all([images.preload(group.images || []), models.preload(group.models || [])]);
      },
    });
    if (config.web?.lazyAssets) {
      resources.preload(config.web.preload).catch(error => console.warn("OP Nova preload", error));
    } else {
      Object.keys(assets.images || {}).forEach(key => images.get(key));
      Object.keys(assets.models || {}).forEach(key => models.get(key));
    }

    const profile = config.runtime;
    let audio = createAudio(assets.audio || {}, !!profile);
    let saves = createSaves(profile);
    let result = null, resultLanguage = null, replayMode = null;

    const sides = ["top", "right", "bottom", "left"];
    for (const side of sides) {
      stageWrap.style.setProperty("--nova-" + side, "env(safe-area-inset-" + side + ", 0px)");
    }
    let sdkHalf, insets;
    const platform = createPlatform(config.web?.platform === "toy", state => {
      if (!state) sdkHalf = insets = undefined;
      if (state?.safeArea) insets = state.safeArea;
      const mode = state?.isHalfScreen ?? state?.halfScreen ?? state?.mode ?? state?.displayMode;
      if (typeof mode === "boolean") sdkHalf = mode;
      if (typeof mode === "string") sdkHalf = mode.toLowerCase().includes("half");
      resize();
    });
    function resize() {
      const vw = Math.min(window.innerWidth || designW, stageWrap.clientWidth || window.innerWidth || designW);
      const vh = Math.min(window.innerHeight || designH, stageWrap.clientHeight || window.innerHeight || designH);
      // Resizing a canvas discards its contents. Once gameplay is frozen,
      // fit the last frame to the new viewport using CSS only.
      if (result) {
        const fit = Math.min(vw / hudCanvas.width, vh / hudCanvas.height);
        stage.style.width = Math.max(1, Math.floor(hudCanvas.width * fit)) + "px";
        stage.style.height = Math.max(1, Math.floor(hudCanvas.height * fit)) + "px";
        return;
      }
      const scale = Math.min(vw / designW, vh / designH);
      const sw = responsive ? vw : Math.max(1, Math.floor(designW * scale));
      const sh = responsive ? vh : Math.max(1, Math.floor(designH * scale));
      if (responsive) {
        const short = Math.min(designW, designH);
        W = sw * short / Math.min(sw, sh);
        H = sh * short / Math.min(sw, sh);
      }
      stage.style.width = sw + "px";
      stage.style.height = sh + "px";
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const width = Math.max(1, Math.floor(sw * dpr)), height = Math.max(1, Math.floor(sh * dpr));
      for (const canvas of [glCanvas, hudCanvas]) {
        if (canvas.width !== width) canvas.width = width;
        if (canvas.height !== height) canvas.height = height;
      }
      const css = getComputedStyle(stageWrap);
      const safeArea = {};
      for (const side of sides) {
        const horizontal = side === "left" || side === "right";
        const margin = horizontal ? (vw - sw) / 2 : (vh - sh) / 2;
        const pixels = Math.max(parseFloat(css.getPropertyValue("--nova-" + side)) || 0,
          parseFloat(css.getPropertyValue("--toy-" + side)) || 0, Number(insets?.[side]) || 0);
        safeArea[side] = Math.max(0, pixels - margin) * (horizontal ? W / sw : H / sh);
      }
      const halfScreen = sdkHalf ?? (vw <= 520 && vh >= 250 && vh <= 490 && vh / vw < 1.38);
      if (!viewport || viewport.cssWidth !== sw || viewport.cssHeight !== sh || viewport.halfScreen !== halfScreen) {
        resetInput();
        input.mx = W / 2;
        input.my = H / 2;
      }
      viewport = Object.freeze({width: W, height: H, cssWidth: sw, cssHeight: sh, halfScreen, dpr,
        safeArea: Object.freeze(safeArea)});
    }

    // Unified Keyboard + Mouse + Touch input
    const input = {
      down: Object.create(null),
      hit: Object.create(null),
      mx: W * 0.5, my: H * 0.5,
      dx: 0, dy: 0,
      fire: false, click: false,
      touch: [],
      isTouch: false,
    };

    const KEY_MAP = {
      ArrowUp: "up", ArrowDown: "down", ArrowLeft: "left", ArrowRight: "right",
      " ": "space", Spacebar: "space", Escape: "escape", Enter: "enter",
      Backspace: "backspace", Tab: "tab",
    };
    function normKey(e) {
      if (KEY_MAP[e.key]) return KEY_MAP[e.key];
      if (e.key && e.key.length === 1) return e.key.toLowerCase();
      return (e.code || "").toLowerCase();
    }
    window.addEventListener("keydown", (e) => {
      if (result) return;
      audio.unlock();
      const k = normKey(e);
      if (["up","down","left","right","space","tab"].includes(k)) e.preventDefault();
      if (!input.down[k]) input.hit[k] = true;
      input.down[k] = true;
      if (k === "space") input.fire = true;
    });
    window.addEventListener("keyup", (e) => {
      const k = normKey(e);
      delete input.down[k];
      if (k === "space" && !input.down.mouse) input.fire = false;
    });
    function resetInput() {
      for (const k of Object.keys(input.down)) delete input.down[k];
      for (const k of Object.keys(input.hit)) delete input.hit[k];
      input.fire = input.click = false;
      input.dx = input.dy = 0;
      input.touch.length = 0;
    }
    let blurred = false, away = false;
    function syncActivity() {
      const inactive = blurred || away || document.hidden;
      if (inactive) resetInput();
      audio.pause(inactive);
    }
    window.addEventListener("blur", () => { blurred = true; syncActivity(); });
    window.addEventListener("focus", () => { blurred = false; syncActivity(); });
    window.addEventListener("pagehide", event => {
      away = true;
      if (event.persisted) syncActivity(); else audio.stop();
    });
    window.addEventListener("pageshow", () => { away = false; syncActivity(); });
    document.addEventListener("visibilitychange", syncActivity);
    window.addEventListener("resize", resize);
    if (typeof ResizeObserver !== "undefined") {
      new ResizeObserver(resize).observe(stageWrap);
    }
    resize();
    platform.sync();

    function toLogical(clientX, clientY) {
      const rect = hudCanvas.getBoundingClientRect();
      return [
        ((clientX - rect.left) / Math.max(1, rect.width)) * W,
        ((clientY - rect.top) / Math.max(1, rect.height)) * H,
      ];
    }

    hudCanvas.addEventListener("pointerdown", (e) => {
      audio.unlock();
      if (e.pointerType === "touch") input.isTouch = true;
      const [lx, ly] = toLogical(e.clientX, e.clientY);
      input.mx = lx; input.my = ly;
      input.click = true;
      input.down.mouse = true;
      input.fire = true;
      if (e.pointerType === "touch") {
        input.touch.push({ id: e.pointerId, sx: lx, sy: ly, x: lx, y: ly });
      }
    });
    hudCanvas.addEventListener("contextmenu", (e) => e.preventDefault());
    window.addEventListener("pointermove", (e) => {
      const [lx, ly] = toLogical(e.clientX, e.clientY);
      input.dx += lx - input.mx;
      input.dy += ly - input.my;
      input.mx = lx; input.my = ly;
      for (let i = 0; i < input.touch.length; i++) {
        if (input.touch[i].id === e.pointerId) {
          input.touch[i].x = lx; input.touch[i].y = ly;
        }
      }
    });
    function releasePointer(e) {
      for (let i = input.touch.length - 1; i >= 0; i--) {
        if (input.touch[i].id === e.pointerId) input.touch.splice(i, 1);
      }
      if (input.touch.length === 0) {
        delete input.down.mouse;
        if (!input.down.space) input.fire = false;
        if (e.type === "pointercancel") input.click = false;
      } else {
        const last = input.touch[input.touch.length - 1];
        input.mx = last.x; input.my = last.y;
      }
    }
    window.addEventListener("pointerup", releasePointer);
    window.addEventListener("pointercancel", releasePointer);

    // OP Nova immediate-mode graphics surface (matching game_bridge.js + 3D/Audio/Save extensions)
    const output = [];
    const artSet = new Set(Object.keys(assets.images || {}).concat(Object.keys(assets.models || {})));
    let cam = null;
    function camera(x, y, z, tx, ty, tz, fov = 50) {
      output.push(["camera", x, y, z, tx, ty, tz, fov]);
      const unit = (a, b, c) => { const d = Math.hypot(a, b, c) || 1; return [a/d, b/d, c/d]; };
      const cross = (a, b) => unit(a[1]*b[2]-a[2]*b[1], a[2]*b[0]-a[0]*b[2], a[0]*b[1]-a[1]*b[0]);
      const f = unit(tx - x, ty - y, tz - z);
      const r = cross(f, Math.abs(f[1]) > 0.999 ? [0, 0, -1] : [0, 1, 0]);
      cam = {
        x, y, z, f, r, u: cross(r, f),
        focal: 0.5 / Math.tan((Math.max(18, Math.min(110, fov)) * Math.PI) / 360),
      };
    }
    function project(x, y, z) {
      if (!cam) return { x: W * 0.5, y: H * 0.5, depth: 1, scale: 1 };
      const dot = (v) => (x - cam.x) * v[0] + (y - cam.y) * v[1] + (z - cam.z) * v[2];
      const depth = dot(cam.f);
      const scale = H * cam.focal / Math.max(0.05, depth);
      return { x: W * 0.5 + dot(cam.r) * scale, y: H * 0.5 - dot(cam.u) * scale, depth, scale };
    }
    function unprojectY(sx, sy, planeY = 0) {
      if (!cam) return { x: 0, z: 0 };
      const rx = (sx - W * 0.5) / (H * cam.focal);
      const ry = (H * 0.5 - sy) / (H * cam.focal);
      const dx = cam.f[0] + cam.r[0] * rx + cam.u[0] * ry;
      const dy = cam.f[1] + cam.r[1] * rx + cam.u[1] * ry;
      const dz = cam.f[2] + cam.r[2] * rx + cam.u[2] * ry;
      if (Math.abs(dy) < 1e-5) return { x: 0, z: 0 };
      const t = (planeY - cam.y) / dy;
      return { x: cam.x + dx * t, z: cam.z + dz * t };
    }

    let station;
    if (config.web?.contentJson) {
      try {
        if (!window.OPStation?.create) throw new Error("station.js 未加载");
        station = window.OPStation.create(JSON.parse(config.web.contentJson), platform.api, saves.stationPrefix);
      } catch (e) {
        errBox.hidden = false;
        errBox.textContent = "无法加载 Station 内容包 · " + (e?.message || String(e));
        return;
      }
    }
    let capabilities = Object.freeze({
      apiVersion: 1, host: "web", mode: profile?.mode || "legacy", saveVersion: profile?.saveVersion || 0,
      persistentSaves: saves.available, finish: !!profile, station: !!station,
      audio: !!(window.AudioContext || window.webkitAudioContext || window.Audio),
      clipboard: !!navigator.clipboard?.writeText, touch: navigator.maxTouchPoints > 0,
    });
    const gfx = Object.freeze({
      get capabilities() { return capabilities; },
      get width() { return W; },
      get height() { return H; },
      get viewport() { return viewport; },
      platform: platform.api, isWeb: true,
      ...(station ? {station} : {}),
      has: (role) => artSet.has(role),
      camera, project, unprojectY,
      light: (x, y, z, ambient = 0.46, fog = "#161e2e", distance = 0) => output.push(["light", x, y, z, ambient, fog, distance]),
      box: (x, y, z, w, h, d, color, yaw = 0, pitch = 0, roll = 0, opt = null) => output.push(["box", x, y, z, w, h, d, color, yaw, pitch, roll, opt]),
      sphere: (x, y, z, r, color, opt = null) => output.push(["sphere", x, y, z, r, color, opt]),
      cylinder: (x, y, z, r, h, color, yaw = 0, pitch = 0, roll = 0, opt = null) => output.push(["cylinder", x, y, z, r, h, color, yaw, pitch, roll, opt]),
      cone: (x, y, z, r, h, color, yaw = 0, pitch = 0, roll = 0, opt = null) => output.push(["cone", x, y, z, r, h, color, yaw, pitch, roll, opt]),
      ring3d: (x, y, z, r, h, color, yaw = 0, pitch = 0, roll = 0, opt = null) => output.push(["ring3d", x, y, z, r, h, color, yaw, pitch, roll, opt]),
      model: (role, x, y, z, size, yaw = 0, pitch = 0, roll = 0, opt = null) => output.push(["model", role, x, y, z, size, yaw, pitch, roll, opt]),
      assets: resources,
      modelReady: role => !!models.get(role),
      imageReady: role => !!images.get(role),
      groundTex: (role, x, y, z, w, d) => output.push(["groundTex", role, x, y, z, w, d]),
      rect: (x, y, w, h, color, r = 0) => output.push(["rect", x, y, w, h, color, r]),
      strokeRect: (x, y, w, h, color, r = 0, lw = 2) => output.push(["strokeRect", x, y, w, h, color, r, lw]),
      gradient: (x, y, w, h, a, b, angle = 90, r = 0) => output.push(["gradient", x, y, w, h, a, b, angle, r]),
      glow: (x, y, r, color) => output.push(["glow", x, y, r, color]),
      panel: (x, y, w, h, accent = "#00c6ff", r = 10) => {
        output.push(["rect", x, y + 3, w, h, "#04081470", r]);
        output.push(["gradient", x, y, w, h, "#131c33f0", "#0b1121e8", 92, r]);
        output.push(["strokeRect", x, y, w, h, accent + "66", r, 1.8]);
      },
      circle: (x, y, r, color) => output.push(["circle", x, y, r, color]),
      ring: (x, y, r, color, w = 2) => output.push(["ring", x, y, r, color, w]),
      line: (x, y, u, v, color, w = 2) => output.push(["line", x, y, u, v, color, w]),
      poly: (points, color) => output.push(["poly", points, color]),
      text: (label, x, y, size = 18, color = "#ffffff", align = "left", weight = 700, stroke = null, strokeW = 0) => output.push(["text", String(label), x, y, size, color, align, weight, stroke, strokeW]),
      sprite3d: (role, x, y, z, w, h = w, options) => output.push(["sprite3d", role, x, y, z, w, h, options]),
      sprite: (role, x, y, w, h = w, angle = 0) => output.push(["sprite", String(role), x, y, w, h, angle]),
      sfx: (name, vol, pitch) => audio.playSfx(name, vol, pitch),
      bgm: (track, vol) => audio.playBgm(track, vol),
      setVolumes: (bv, sv) => audio.setVolumes(bv, sv),
      save: (key,value) => saves.save(key,value),
      load: key => saves.load(key),
      copy: safeCopy,
      finish(won, message = "", language, restart) {
        if (profile && !result) {
          result = Object.freeze({won: !!won, message: Array.from(String(message).slice(0, 100)).slice(0, 50).join("")});
          if (language === "en" || language === "zh") resultLanguage = language;
          if (!station && (restart === "session" || restart === "snapshot")) replayMode = restart;
          if (capabilities.mode === "session") replayMode = "session";
        }
      },
    });

    let frameFn, last;
    function start() {
      try {
        frameFn = initProgram(gfx);
      } catch (e) {
        errBox.hidden = false;
        audio.stop();
        errBox.textContent = "游戏脚本初始化异常：\n" + (e && e.stack ? e.stack : String(e));
        return;
      }
      last = performance.now();
      requestAnimationFrame(loop);
    }
    // Keep a successful checkpoint with its original write guard. For an
    // unsaved retry, use new slots and never reopen another tab's progress.
    function retryInPlace() {
      if (replayMode === "session") {
        saves = createSaves(profile, true);
        capabilities = Object.freeze({...capabilities, mode:"session", saveVersion:0,
          persistentSaves:false, sessionLanguage:resultLanguage});
      }
      result = resultLanguage = replayMode = cam = null;
      resetInput();
      resize();
      audio = createAudio(assets.audio || {}, true);
      syncActivity();
      audio.unlock();
      start();
    }

    function loop(now) {
      const dt = Math.min(0.05, Math.max(0.001, (now - last) / 1000));
      last = now;
      if (profile && document.hidden) { requestAnimationFrame(loop); return; }
      output.length = 0;
      try {
        platform.sync();
        if (!result) frameFn(dt, input, gfx);
        r3d.render(output, glCanvas.width, glCanvas.height);
        r2d.render(output, W, H, window.devicePixelRatio || 1);
      } catch (e) {
        errBox.hidden = false;
        audio.stop();
        errBox.textContent = "运行异常：\n" + (e?.message || String(e));
        console.error(e);
        return;
      }
      if (result) {
        resetInput();
        audio.stop();
        showResult(stageWrap, result, resultLanguage, replayMode ? retryInPlace : null, replayMode === "session");
        return;
      }
      for (const k of Object.keys(input.hit)) delete input.hit[k];
      input.click = false;
      input.dx = 0;
      input.dy = 0;
      requestAnimationFrame(loop);
    }
    start();
  };
})();

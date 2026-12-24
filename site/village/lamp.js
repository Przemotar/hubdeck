// The lava lamp of HubDeck (`lavalamp.wgsl`) for a browser, taken apart: the same formulas, the balls worked out here once a
// picture, `step` says how much of the scene is switched on. One graphics context draws for every canvas of the page.
const TAU = Math.PI * 2, fr = (x) => x - Math.floor(x), mix = (a, b, k) => a + (b - a) * k, clamp = (x, a, b) => Math.min(b, Math.max(a, x)), ss = (a, b, x) => { const t = clamp((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
const W = 480, H = 272, MOST = 72;
const DROP = [[-78, 28, 12.5], [70, 36, 11.5], [-28, 58, 12.5], [108, 16, 10.5], [20, 66, 10.5], [-114, 12, 10], [46, 50, 8.5]];

function balls(t, drops, hands) {
  const cut = (s) => fr(t / s), wave = (s, a) => Math.sin(TAU * (cut(s) + a)), out = [];
  const way = (p) => { const q = fr(p), a = clamp((q - 0.02) / 0.49, 0, 1), b = clamp((q - 0.53) / 0.47, 0, 1); return mix(a, a * a * (3 - 2 * a), 0.55) * (1 - mix(b, b * b * (3 - 2 * b), 0.55)); };
  const add = (x, y, z, r, h, st) => {
    for (const [px, py, age] of hands) {
      const ex = px - x, ey = py - y, g = ss(0, 0.42, age) * (1 - ss(1.1, 3, age)) * Math.exp(-(ex * ex + ey * ey) / 4600);
      x += ex * 0.4 * g; y += ey * 0.4 * g; r *= 1 + 0.24 * g; h += 0.55 * g;
    }
    out.push([x, y, z, r, h, st]);
  };
  const base = cut(118);
  for (let n = 0; n < drops; n++) {
    const r1 = fr(n * 0.7548 + 0.31), r2 = fr(n * 0.5698 + 0.17), big = 12 + 22 * fr(n * 0.4142 + 0.62), col = n % 5;
    const p = base + col * 0.4667 + Math.floor(n / 5) / 3 + 0.045 * wave(171 + n * 23, r1), s = way(p), lag = 0.036 + 0.02 * r2 + (n < 8 ? 0.02 : 0), turn = Math.sin(TAU * p);
    const x = 40 + (W - 80) * col / 4 + (r2 - 0.5) * 26 + turn * (9 + 9 * r1) + 6 * wave(23 + 3 * n, r2), z = 24 * turn + (r1 - 0.5) * 16;
    const hot = mix(0.3 - 0.16 * s + 0.62 * (1 - ss(0, 0.22, s)), 0.98 - 0.72 * s, ss(-0.25, 0.35, turn)), st = 1 + 0.16 * Math.abs(turn) + 0.05 * wave(9 + n, r1);
    const at = (q) => mix(H + 12, -8, way(q));
    add(x, at(p), z, big, hot, st);
    if (n < 8) add(x + 2 * wave(17 + n, r2), at(p - lag * 0.62), z, big * 0.36, hot + 0.03, st);
    add(x + 5 * wave(17 + n, r2), at(p - lag), z, big * 0.56, hot + 0.05, st);
  }
  for (let n = 0; n < 5; n++) {
    const r1 = fr(n * 0.7548 + 0.52), p = cut(67) + n * 0.61803 + 0.05 * wave(97 + n * 13, r1), s = way(p);
    add(W * (0.12 + 0.19 * n) + 14 * wave(31 + 5 * n, r1), mix(H + 6, -6, s), 26 + 10 * Math.sin(TAU * p), 4.5 + 4.5 * r1, 0.92 - 0.62 * s, 1.1);
  }
  for (let n = 0; n < 6; n++) { const r1 = fr(n * 0.618 + 0.2); add(W * (n + 0.5) / 6 + 14 * wave(41 + 7 * n, r1), H + 11 + 9 * wave(29 + 4 * n, r1), -6 + 14 * r1, 32 + 13 * r1, 1.05, 1); }
  for (let n = 0; n < 5; n++) { const r1 = fr(n * 0.618 + 0.45); add(W * (n + 0.5) / 5 + 16 * wave(47 + 6 * n, r1), -13 + 7 * wave(37 + 5 * n, r1), -8 + 14 * r1, 20 + 15 * r1, 0.16, 1); }
  for (const [cx, cy, a] of hands) {
    const g = ss(-0.05, 0.36, a) * ss(0, 0.05, a) * (1 - ss(1, 2.7, a)), bob = Math.sin(a * 5.2) * Math.exp(-1.1 * a);
    const r = mix(-42, 27, g) + 3 * bob * g;
    if (r > 0) out.push([cx, cy + 4 - 9 * a, 14, r, 1.12 - 0.25 * a, 1 + 0.16 * bob]);
    DROP.forEach(([dx, dy, dr], k) => {
      const u = a - 0.26 - 0.12 * k;
      const q = u > 0 ? mix(-42, dr, ss(0, 0.3, u) * (1 - ss(1.5, 2.95, u))) : 0;
      if (q > 0) out.push([cx + dx * (1 - Math.exp(-1.7 * u)) + 4 * Math.sin(u * 2.7 + k) * Math.min(u, 1), cy - 1.45 * dy * u * u / (u + 0.45), 18, q, 1.12 - 0.27 * u, 1 + 0.22 * Math.exp(-1.5 * u)]);
    });
  }
  return out.slice(0, MOST);
}

const FRAG = `#version 300 es
precision highp float;
out vec4 frag;
uniform float t, K, heat, grain, block, calm;
uniform int stage, n, hands, all;
uniform vec4 B[${MOST}];
uniform vec2 Q[${MOST}];
uniform vec3 P[2];
const float TAU = 6.2831853;
const vec2 V = vec2(480.0, 272.0);
vec4 ball[${MOST}]; vec2 kind[${MOST}]; int count; vec2 span; vec3 halo; bool plain; float still; float work;
float cut(float s) { return fract(t / s); }
float wave(float s, float a) { return sin(TAU * (cut(s) + a)); }
vec3 wax(float h) {
  h += heat;
  vec3 a = mix(vec3(0.10, 0.004, 0.13), vec3(0.60, 0.012, 0.17), smoothstep(-0.25, 0.28, h));
  vec3 b = mix(a, vec3(1.02, 0.050, 0.018), smoothstep(0.22, 0.54, h));
  vec3 c = mix(b, vec3(1.25, 0.22, 0.010), smoothstep(0.48, 0.82, h));
  return mix(c, vec3(1.75, 0.66, 0.075), smoothstep(0.78, 1.25, h));
}
vec2 swell(float d, float a) {
  float s = (d - 14.0 - 92.0 * a) / 23.0, live = smoothstep(0.0, 0.18, a) * exp(-0.55 * a) * (1.0 - smoothstep(2.2, 3.7, a));
  return live * vec2(exp(-s * s) - 0.5 * exp(-(s + 2.1) * (s + 2.1)), exp(-s * s * 1.6));
}
void gather(vec2 q) {
  count = 0; span = vec2(99.0, -99.0); halo = vec3(0.0);
  for (int i = 0; i < n; i++) {
    vec4 b = B[i]; vec2 k = Q[i];
    float l = length((q - b.xy) * vec2(1.0, 1.0 / k.y));
    halo += wax(k.x * 0.8) * exp(-1.5 * max(l - b.w * 0.8, 0.0) / (b.w * 0.55 + 9.0)) * (0.035 + 0.085 * k.x) * min(b.w / 20.0, 1.0);
    if (all == 1 || l < b.w + 30.0) {
      ball[count] = b; kind[count] = k; count++;
      float m = max(l - 12.0, 0.0), deep = sqrt(max(b.w * b.w - m * m, 0.0)) + 9.0;
      span = vec2(min(span.x, b.z - deep), max(span.y, b.z + deep));
    }
  }
}
float dist(vec3 p) {
  float s = 1e-9;
  for (int i = 0; i < count; i++) s += exp((ball[i].w - length((p - ball[i].xyz) * vec3(1.0, 1.0 / kind[i].y, 1.0))) / K);
  work += float(count);
  return -K * log(s);
}
vec4 farWax(vec2 q) {
  float s = 1e-6, h = 0.0, g = 0.0;
  for (int i = 0; i < 12; i++) {
    float j = float(i), r1 = fract(j * 0.7548 + 0.11), p = fract(cut(173.0) + j * 0.61803 + 0.05 * wave(211.0 + 17.0 * j, r1));
    float a = clamp((p - 0.02) / 0.49, 0.0, 1.0), b = clamp((p - 0.53) / 0.47, 0.0, 1.0), w = mix(a, a * a * (3.0 - 2.0 * a), 0.55) * (1.0 - mix(b, b * b * (3.0 - 2.0 * b), 0.55));
    float r = 11.0 + 13.0 * fract(j * 0.4142 + 0.3);
    vec2 e = (q - vec2(V.x * fract(j * 0.3819 + 0.07) + 12.0 * wave(43.0 + 3.0 * j, r1), mix(V.y + 8.0, -8.0, w))) * vec2(1.0, 0.8);
    float k = exp((r - length(e)) / 8.0);
    s += k; h += k * (0.75 - 0.6 * w); g += k * e.y / (r + 4.0);
  }
  float m = clamp(g / s, -1.0, 1.0);
  return vec4(wax(h / s - 0.08 + 0.22 * m) * (0.17 + 0.17 * m), smoothstep(7.0, -7.0, -8.0 * log(s)));
}
vec3 liquid(vec2 q) {
  float y = q.y / V.y;
  vec3 c = mix(vec3(0.0045, 0.0040, 0.034), vec3(0.015, 0.0028, 0.046), smoothstep(0.0, 0.6, y));
  c = mix(c, vec3(0.066, 0.0030, 0.021), smoothstep(0.45, 1.0, y));
  float sx = q.x * 0.013 + 0.5 * sin(y * 2.3 + TAU * cut(61.0)), veil = 0.5 + 0.25 * sin(sx * 4.1 + TAU * cut(53.0)) + 0.25 * sin(sx * 7.3 - TAU * cut(37.0) + y * 1.5);
  c *= 0.72 + 0.62 * veil * smoothstep(0.0, 0.9, y);
  return c + vec3(0.25, 0.012, 0.004) * exp((y - 1.0) * 7.5) * (0.6 + 0.6 * veil);
}
vec3 ray(vec2 q, vec3 c) {
  plain = false;
  if (count == 0) return c;
  float z = span.y, best = 1e9, bz = 0.0;
  for (int i = 0; i < 30; i++) {
    float d = dist(vec3(q, z));
    if (d < best) { best = d; bz = z; }
    if (d < 0.12 || z < span.x) break;
    z -= max(d * 0.98, 0.3);
  }
  float a = smoothstep(0.8, 0.1, best);
  if (a <= 0.0) return c;
  if (stage == 2) return mix(c, vec3(0.62, 0.52, 0.72), a);
  vec3 p = vec3(q, bz), nn = vec3(0.0); float h = 0.0, s = 1e-9; vec2 o = vec2(0.0);
  for (int i = 0; i < count; i++) {
    vec3 e = (p - ball[i].xyz) * vec3(1.0, 1.0 / kind[i].y, 1.0);
    float l = max(length(e), 0.01), w = exp((ball[i].w - l) / K);
    nn += e / l * w; o += e.xy * w; h += kind[i].x * w; s += w;
  }
  nn = normalize(nn + vec3(0.0, 0.0, 0.0001)); h /= s; o /= s;
  float low = 0.5 + 0.5 * nn.y, nz = clamp(nn.z, 0.0, 1.0);
  if (stage == 3) return mix(c, vec3(0.05 + 0.75 * pow(max(dot(nn, normalize(vec3(-0.42, -0.5, 0.8))), 0.0), 1.4)), a);
  if (stage == 4) return mix(c, wax(h) * (0.30 + 0.45 * nz), a);
  float y0 = q.y / V.y, y = clamp(y0, 0.0, 1.0);
  float curl = sin(o.x * 0.13 + 1.9 * sin(o.y * 0.10 + TAU * cut(27.0)) + h * 5.0) * sin(o.y * 0.09 - 1.3 * sin(o.x * 0.11 - TAU * cut(33.0))) * (1.0 - 0.7 * still);
  h += 0.10 * curl + 1.5 * (y0 - 0.91) * smoothstep(0.76, 0.92, y0);
  plain = a > 0.99 && nz > 0.55;
  float core = pow(max(dot(nn, vec3(0.0, 0.42, 0.907)), 0.0), 2.2);
  vec3 w = wax(h + 0.62 * (low - 0.66)) * (0.05 + 1.85 * pow(low, 2.9) * mix(0.62, 1.50, y * y));
  w += wax(h + 0.12) * core * core * (0.14 + 0.62 * h * h) * (1.0 + 0.45 * curl) + wax(h - 0.45) * 0.30 * h + halo * 0.45;
  float edge = pow(1.0 - nz, 2.6);
  w += wax(h + 0.30) * edge * (0.15 + 1.1 * low * low) * 0.85 + vec3(0.30, 0.07, 0.55) * edge * (1.0 - low) * 0.60 * (1.0 - 0.75 * clamp(h, 0.0, 1.0));
  float hl = max(dot(nn, normalize(vec3(-0.42, -0.50, 0.80))), 0.0);
  w += wax(h + 0.12) * 0.22 * pow(hl, 12.0) + vec3(1.0, 0.70, 0.62) * 0.40 * pow(hl, 170.0) * (1.0 - still);
  return mix(c, w, a);
}
vec3 film(vec3 c) {
  float m = max(max(c.r, c.g), c.b);
  c = mix(c * (1.0 - exp(-m * 1.5)) / max(m, 0.0001), 1.0 - exp(-c * 1.5), 0.30);
  return pow(max(c, vec3(0.0)), vec3(1.0 / 2.2));
}
void main() {
  vec2 q0 = vec2(gl_FragCoord.x, V.y - gl_FragCoord.y);
  if (block > 1.0) q0 = (floor(q0 / block) + 0.5) * block;
  work = 0.0;
  vec2 mid = abs(q0 - (floor(q0 / vec2(100.0, 99.0)) * vec2(100.0, 99.0) + vec2(39.5, 37.5)));
  still = calm * (1.0 - smoothstep(6.0, 23.0, length(max(mid - 17.0, vec2(0.0)))));
  vec2 q = q0;
  vec3 warm = vec3(0.0);
  for (int i = 0; i < hands; i++) {
    vec2 e = q0 - P[i].xy; float d = length(e), a = P[i].z;
    if (stage >= 5) q -= e / max(d, 1.0) * smoothstep(0.0, 24.0, d) * 15.0 * swell(d, a).x;
    float on = smoothstep(0.0, 0.06, a) * exp(-1.35 * a) * (1.0 - smoothstep(2.0, 3.8, a));
    warm += wax(0.84 - 0.18 * a) * on * (0.52 * exp(-d * d / 1900.0) + 0.36 * exp(-d / 50.0)) + wax(0.86 - 0.30 * a) * 0.19 * smoothstep(0.1, 0.8, a) * swell(d, a).y;
  }
  if (stage >= 5) q += (1.0 - still) * vec2(3.4 * sin(q0.y * 0.047 + TAU * cut(19.0)) + 1.6 * sin(q0.y * 0.093 - TAU * cut(13.0)), 3.0 * sin(q0.x * 0.052 - TAU * cut(23.0)) + 1.5 * sin(q0.x * 0.101 + TAU * cut(17.0)));
  gather(q);
  vec3 c;
  if (stage <= 4) {
    c = vec3(0.030, 0.016, 0.050);
    if (stage == 1) for (int i = 0; i < n; i++) {
      float l = length((q - B[i].xy) * vec2(1.0, 1.0 / Q[i].y)) - B[i].w;
      c = mix(c, c + vec3(0.09, 0.07, 0.12), smoothstep(0.7, -0.7, l));
      c = mix(c, vec3(0.80, 0.62, 0.86), smoothstep(1.3, 0.3, abs(l)));
    } else c = ray(q, c);
    c = stage == 4 ? film(c) : pow(c, vec3(1.0 / 2.2));
  } else {
    vec3 water = liquid(q0);
    if (stage >= 6) {
      halo += warm;
      vec4 fw = stage == 10 ? vec4(0.0) : farWax(q);
      c = mix(water, water * 0.45 + fw.rgb, fw.a) + halo * (1.0 - 0.5 * fw.a);
    } else { halo += warm; c = vec3(0.012, 0.004, 0.030); }
    vec3 behind = c;
    for (int k = 0; k < 2; k++) {
      float o = 0.25 - 0.5 * float(k);
      vec3 one = ray(q + vec2(-o, o), behind);
      c = k == 0 ? one : 0.5 * (c + one);
      if (all == 0 && (plain || count == 0 || still > 0.5)) break;
    }
    c = mix(c, water + halo * 2.3, 0.92 * still);
    if (stage >= 6) {
      c += vec3(0.80, 0.30, 0.030) * exp((q0.y - V.y) / 10.0) * (0.55 + 0.45 * sin(q0.x * 0.021 + TAU * cut(71.0)));
      float gx = q0.x / V.x - 0.5;
      c *= 1.0 - 1.5 * gx * gx;
    }
    c = film(c);
  }
  if (stage == 9) {
    float w = work / 2000.0;
    c = mix(vec3(0.06, 0.03, 0.12), mix(vec3(0.75, 0.10, 0.35), vec3(1.0, 0.85, 0.35), smoothstep(0.12, 0.6, w)), smoothstep(0.0, 0.14, w));
    frag = vec4(c, 1.0);
    return;
  }
  c += grain * (fract(sin(dot(floor(q0) + fract(t) * 61.0, vec2(12.9898, 78.233))) * 43758.5453) - 0.5);
  frag = vec4(c, 1.0);
}`;

const Lamp = (() => {
  const gc = document.createElement("canvas");
  gc.width = W; gc.height = H;
  const gl = gc.getContext("webgl2", { antialias: false, preserveDrawingBuffer: true, powerPreference: "high-performance" });
  if (!gl) return { ok: false };
  const sh = (kind, src) => { const s = gl.createShader(kind); gl.shaderSource(s, src); gl.compileShader(s); return s; };
  const vs = sh(gl.VERTEX_SHADER, "#version 300 es\nvoid main(){vec2 p=vec2(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.);gl_Position=vec4(p,0.,1.);}"), fs = sh(gl.FRAGMENT_SHADER, FRAG);
  const pr = gl.createProgram(), par = gl.getExtension("KHR_parallel_shader_compile"), began = performance.now();
  gl.attachShader(pr, vs); gl.attachShader(pr, fs); gl.linkProgram(pr);
  const ready = new Promise((yes, no) => {
    const look = () => {
      if (par && !gl.getProgramParameter(pr, par.COMPLETION_STATUS_KHR)) return setTimeout(look, 40);
      if (!gl.getProgramParameter(pr, gl.LINK_STATUS)) return no(new Error(gl.getShaderInfoLog(fs) || "link"));
      yes(performance.now() - began);
    };
    look();
  });
  let U;
  const u = (k) => (U ??= {})[k] ??= gl.getUniformLocation(pr, k);
  const draw = (o) => {
    const list = o.stage === 10 ? [] : balls(o.t, o.drops ?? 15, o.hands ?? []), B = new Float32Array(MOST * 4), Q = new Float32Array(MOST * 2);
    list.forEach(([x, y, z, r, h, st], i) => { B.set([x, y, z, r], i * 4); Q.set([h, st], i * 2); });
    gl.viewport(0, 0, W, H);
    gl.useProgram(pr);
    gl.uniform4fv(u("B"), B); gl.uniform2fv(u("Q"), Q);
    gl.uniform1i(u("n"), list.length); gl.uniform1i(u("stage"), o.stage ?? 6); gl.uniform1i(u("all"), o.all ? 1 : 0);
    gl.uniform1f(u("t"), o.t); gl.uniform1f(u("K"), o.K ?? 7.2); gl.uniform1f(u("heat"), o.heat ?? 0); gl.uniform1f(u("grain"), o.grain ?? 0); gl.uniform1f(u("block"), o.block ?? 1); gl.uniform1f(u("calm"), o.calm ? 1 : 0);
    const h = (o.hands ?? []).slice(0, 2), hp = new Float32Array(6);
    h.forEach((x, i) => hp.set(x, i * 3));
    gl.uniform1i(u("hands"), h.length); gl.uniform3fv(u("P"), hp);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    return list.length;
  };
  return { ok: true, ready, draw, canvas: gc };
})();

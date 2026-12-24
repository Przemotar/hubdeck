// One gingerbread person of the village (`man2`, `man` and its icing in `gingerbread.wgsl`), for a browser: its hands and feet are
// four points anyone can pull. `stage`: 1 the parts, 2 melted together, 3 with thickness, 4 iced.
const Piernik = (canvas) => {
  const gl = canvas.getContext("webgl2", { antialias: true });
  if (!gl) return null;
  const F = `#version 300 es
precision highp float;
out vec4 frag;
uniform vec4 H, L; uniform float yaw, roll, asp; uniform int who, stage; uniform vec2 res;
const vec3 ICING = vec3(0.86, 0.87, 0.92), RED = vec3(0.62, 0.025, 0.03);
float h1(vec2 p) { vec2 q = fract(p * vec2(0.1031, 0.1030)); q += dot(q, q.yx + 33.33); return fract((q.x + q.y) * q.x); }
float vn(vec2 p) { vec2 i = floor(p), t = p - i, u = t * t * (3.0 - 2.0 * t); return mix(mix(h1(i), h1(i + vec2(1, 0)), u.x), mix(h1(i + vec2(0, 1)), h1(i + vec2(1, 1)), u.x), u.y); }
float smin(float a, float b, float k) { if (stage == 1) return min(a, b); float h = max(k - abs(a - b), 0.0) / k; return min(a, b) - h * h * k * 0.25; }
float seg(vec2 p, vec2 a, vec2 b) { vec2 q = p - a, s = b - a; return length(q - s * clamp(dot(q, s) / dot(s, s), 0.0, 1.0)); }
float man2(vec2 p) {
  float d = length(p - vec2(0.0, 0.78)) - 0.2;
  d = smin(d, seg(p, vec2(0.0, 0.36), vec2(0.0, 0.5)) - (who == 0 ? 0.185 : 0.145), 0.06);
  if (who == 1) d = smin(d, max(abs(p.x) - 0.11 - 0.62 * (0.50 - p.y), abs(p.y - 0.36) - 0.12) - 0.015, 0.03);
  d = smin(d, seg(p, vec2(0.1, 0.5), H.xy) - 0.08, 0.05);
  d = smin(d, seg(p, vec2(-0.1, 0.5), H.zw) - 0.08, 0.05);
  d = smin(d, seg(p, vec2(0.07, 0.3), L.xy) - 0.088, 0.05);
  d = smin(d, seg(p, vec2(-0.07, 0.3), L.zw) - 0.088, 0.05);
  if (who == 0 && stage > 1) d = max(d, 0.085 - min(length(p - vec2(0.10, 0.99)), length(p - vec2(0.19, 0.91))));
  return d;
}
float outline(vec2 p) {
  float e = 1e3;
  e = min(e, abs(length(p - vec2(0.0, 0.78)) - 0.2));
  e = min(e, abs(seg(p, vec2(0.0, 0.36), vec2(0.0, 0.5)) - (who == 0 ? 0.185 : 0.145)));
  if (who == 1) e = min(e, abs(max(abs(p.x) - 0.11 - 0.62 * (0.50 - p.y), abs(p.y - 0.36) - 0.12) - 0.015));
  e = min(e, abs(seg(p, vec2(0.1, 0.5), H.xy) - 0.08)); e = min(e, abs(seg(p, vec2(-0.1, 0.5), H.zw) - 0.08));
  e = min(e, abs(seg(p, vec2(0.07, 0.3), L.xy) - 0.088)); return min(e, abs(seg(p, vec2(-0.07, 0.3), L.zw) - 0.088));
}
float box3(vec3 p, vec3 h, float r) { vec3 q = abs(p) - h + r; return length(max(q, 0.0)) + min(max(q.x, max(q.y, q.z)), 0.0) - r; }
vec2 man(vec3 p) {
  vec2 w = vec2(man2(p.xy) + 0.035, abs(p.z) - 0.02), r = vec2(min(max(w.x, w.y), 0.0) + length(max(w, 0.0)) - 0.035, 1.0);
  if (who == 2) {
    float c = max(length((p - vec3(0.0, 0.84, 0.0)) * vec3(1.0, 0.9, 1.9)) - 0.215, 0.88 - p.y) * 0.75; if (c < r.x) r = vec2(c, 2.0);
    float b = min(box3(p - vec3(0.0, 0.895, 0.0), vec3(0.215, 0.036, 0.15), 0.034), length(p - vec3(0.0, 1.10, 0.0)) - 0.07); if (b < r.x) r = vec2(b, 3.0);
  } else if (who == 1) {
    vec3 q = p - vec3(0.10, 0.965, -0.03); float b = min(length(vec3(abs(q.x) - 0.068, q.y - abs(q.x) * 0.25, q.z)) - 0.056, length(q) - 0.034); if (b < r.x) r = vec2(b, 4.0);
  }
  return r;
}
float piped(float d, float w) { return smoothstep(w + 0.004, w - 0.004, abs(d)); }
vec3 skin(vec3 q, float mt, vec3 n) {
  vec3 wool = who == 0 ? vec3(0.04, 0.34, 0.13) : who == 1 ? vec3(0.80, 0.22, 0.32) : vec3(0.85, 0.42, 0.04);
  vec3 a = mix(vec3(0.27, 0.085, 0.022), vec3(0.42, 0.150, 0.042), vn(q.xy * 5.0 + q.z * 4.0) * 0.75 + vn(q.zy * 14.0 + q.x * 9.0) * 0.25) * (who == 0 ? 0.92 : who == 1 ? 1.18 : 1.45);
  if (stage < 4) return mt > 1.5 ? a * 1.3 : a;
  if (mt == 2.0) return RED * (0.85 + 0.35 * step(0.5, fract(q.x * 9.0)));
  if (mt == 3.0) return ICING;
  if (mt == 4.0) return wool;
  if (abs(n.z) > 0.35) {
    vec2 f = q.xy - vec2(0.0, 0.78); float ax = abs(f.x), ice = piped(man2(q.xy) + 0.045, 0.016) * smoothstep(0.1, 0.16, abs(q.y - 0.66) + 0.08);
    if (q.z < 0.0) {
      if (who == 0) {
        ice *= step(q.y, 0.6); ice = max(ice, smoothstep(0.034, 0.024, length(vec2(ax - 0.07, f.y - 0.040))));
        ice = max(ice, smoothstep(0.008, -0.004, abs(f.y + 0.055 - 4.5 * (ax - 0.045) * (ax - 0.045)) - 0.034 * (1.0 - ax * 6.2)) * step(ax, 0.15));
      } else if (who == 1) {
        ice = max(ice, smoothstep(0.018, 0.009, abs(length(vec2(ax - 0.075, f.y - 0.015)) - 0.035)) * step(0.015, f.y));
        ice = max(ice, smoothstep(0.018, 0.009, abs(length(f - vec2(0.0, -0.02)) - 0.065)) * step(f.y, -0.045));
        a = mix(a, vec3(0.75, 0.12, 0.12), 0.7 * smoothstep(0.045, 0.020, length(vec2(ax - 0.125, f.y + 0.035))));
      } else { ice *= step(q.y, 0.6); ice = max(ice, smoothstep(0.066, 0.054, length(vec2(ax - 0.078, f.y - 0.012)))); }
    }
    if (who == 1) { ice = max(ice, piped(q.y - 0.275 - 0.018 * sin(q.x * 42.0), 0.014)); ice = max(ice, piped(q.y - 0.43, 0.010) * step(abs(q.x), 0.14)); }
    a = mix(a * 1.15, ICING, ice);
    if (who == 2 && q.z < 0.0 && min(length(vec2(ax - 0.078, f.y - 0.016)) - 0.029, length((f + vec2(0.0, 0.092)) * vec2(1.0, 0.8)) - 0.030) < 0.0) a = vec3(0.05, 0.015, 0.01);
    if (min(length(q.xy - vec2(0.0, 0.48)), length(q.xy - vec2(0.0, 0.35))) < 0.033 && who != 1) a = who == 0 ? RED : wool;
  }
  if (who != 1) {
    vec2 e = abs(q.xy - vec2(-0.10, 0.50)) - vec2(0.038, 0.09); bool end = max(e.x, e.y) < 0.0 && q.z < 0.0;
    if ((abs(q.y - 0.592 - 0.02 * cos(q.x * 9.0)) < 0.045 && abs(q.x) < 0.17) || end) a = mix(wool, ICING, 0.75 * step(0.66, fract((q.x + (end ? q.y : 0.0)) * 14.0)));
  }
  return a;
}
vec3 turn(vec3 p) { float c = cos(yaw), s = sin(yaw); p = vec3(c * p.x - s * p.z, p.y, s * p.x + c * p.z); c = cos(roll); s = sin(roll); return vec3(c * p.x - s * p.y, s * p.x + c * p.y, p.z); }
void main() {
  vec2 v = (gl_FragCoord.xy / res - 0.5) * vec2(asp, 1.0) * 1.42 + vec2(0.0, 0.56);
  float gr = length(v - vec2(0.0, 0.55)); vec3 c = mix(vec3(0.075, 0.11, 0.25), vec3(0.028, 0.042, 0.115), smoothstep(0.0, 1.1, gr));
  if (stage <= 2) {
    float d = man2(v), px = 1.42 / res.y;
    if (stage == 1) { c = mix(c, vec3(0.30, 0.15, 0.06), 0.55 * smoothstep(px, -px, d)); c = mix(c, vec3(1.0, 0.86, 0.66), smoothstep(2.2 * px, 0.8 * px, outline(v))); }
    else {
      float w = abs(fract(d * 14.0 + 0.5) - 0.5) / 14.0;
      c = mix(c, vec3(0.42, 0.52, 0.82), 0.55 * smoothstep(1.6 * px, 0.4 * px, w) * step(0.0, d) * smoothstep(0.62, 0.1, d));
      c = mix(c, vec3(0.52, 0.27, 0.11), smoothstep(px, -px, d)); c = mix(c, vec3(1.0, 0.9, 0.74), smoothstep(2.4 * px, 0.8 * px, abs(d)));
    }
    frag = vec4(c, 1.0); return;
  }
  float t = 0.0; vec3 o = vec3(v, -1.0); vec2 r; bool hit = false;
  for (int i = 0; i < 70; i++) { r = man(turn(o + vec3(0, 0, t))); if (r.x < 0.0008) { hit = true; break; } t += r.x * 0.85; if (t > 2.2) break; }
  if (hit) {
    vec3 p = o + vec3(0, 0, t), q = turn(p); vec2 e = vec2(0.002, 0.0);
    vec3 n = normalize(vec3(man(turn(p + e.xyy)).x, man(turn(p + e.yxy)).x, man(turn(p + e.yyx)).x) - r.x), ln = normalize(vec3(man(q + e.xyy).x, man(q + e.yxy).x, man(q + e.yyx).x) - r.x);
    float df = max(dot(n, normalize(vec3(-0.5, 0.65, -0.7))), 0.0), rim = pow(1.0 - max(-n.z, 0.0), 3.0), sp = pow(max(dot(n, normalize(vec3(-0.25, 0.35, -0.9))), 0.0), 40.0);
    vec3 a = skin(q, r.y, ln); c = a * (vec3(0.30, 0.32, 0.46) + vec3(1.9, 1.45, 1.0) * df) + vec3(0.18, 0.26, 0.55) * rim * 0.55 + 0.10 * sp;
    c = c * (1.0 + c * 0.10) / (1.0 + c * 0.80); c = sqrt(max(c, 0.0));
  } else c = sqrt(c) * 0.86;
  frag = vec4(c, 1.0);
}`;
  const mk = (k, s) => { const x = gl.createShader(k); gl.shaderSource(x, s); gl.compileShader(x); return x; }, f = mk(gl.FRAGMENT_SHADER, F), pr = gl.createProgram();
  gl.attachShader(pr, mk(gl.VERTEX_SHADER, "#version 300 es\nvoid main(){vec2 p=vec2(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.);gl_Position=vec4(p,0.,1.);}")); gl.attachShader(pr, f); gl.linkProgram(pr);
  if (!gl.getProgramParameter(pr, gl.LINK_STATUS)) { console.error(gl.getShaderInfoLog(f)); return null; }
  const u = (k) => gl.getUniformLocation(pr, k), U = Object.fromEntries(["H", "L", "yaw", "roll", "asp", "who", "stage", "res"].map((k) => [k, u(k)]));
  const span = 1.42;
  return {
    // a place on the canvas (0..1, 0..1 down) in the person's own numbers, and back
    toOwn: (x, y) => [(x - 0.5) * span * canvas.width / canvas.height, (0.5 - y) * span + 0.56],
    toCanvas: (x, y) => [x / (span * canvas.width / canvas.height) + 0.5, 0.5 - (y - 0.56) / span],
    draw: (o) => {
      gl.viewport(0, 0, canvas.width, canvas.height); gl.useProgram(pr);
      gl.uniform4fv(U.H, o.hands); gl.uniform4fv(U.L, o.feet); gl.uniform1f(U.yaw, o.yaw); gl.uniform1f(U.roll, o.roll); gl.uniform1f(U.asp, canvas.width / canvas.height); gl.uniform1i(U.who, o.who); gl.uniform1i(U.stage, o.stage); gl.uniform2f(U.res, canvas.width, canvas.height);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    },
  };
};

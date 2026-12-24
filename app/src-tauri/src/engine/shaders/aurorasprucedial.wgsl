// x-aurora's dial: the same night from the cabin's yard, looking straight up. Spruces all round lean
// their tips together, the aurora's corona turns behind them, the cabin's gable stands in at the foot.
// Only a circle of radius 120 round (240, 136) is seen; always upright.

const TAU: f32 = 6.2831853;
fn hex(v: u32) -> vec3<f32> {
    return vec3<f32>(f32((v >> 16u) & 255u), f32((v >> 8u) & 255u), f32(v & 255u)) / 255.0;
}
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.299, 0.587, 0.114)); }
fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
// a turning phase at w radians a second, wrapped before it meets anything (a day is 86400 s)
fn turn(w: f32) -> f32 { return fract(f.time * f.speed * w / TAU) * TAU; }
// how far something has scrolled at v units a second, wrapped after `n` units
fn scroll(v: f32, n: f32) -> f32 { return fract(f.time * f.speed * v / n) * n; }
// value noise whose lattice repeats after 64 cells in x: what scrolls can wrap unseen
fn pnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let g = p - i;
    let u = g * g * (3.0 - 2.0 * g);
    let x0 = i.x - 64.0 * floor(i.x / 64.0);
    let x1 = (i.x + 1.0) - 64.0 * floor((i.x + 1.0) / 64.0);
    return mix(mix(hash(vec2<f32>(x0, i.y)), hash(vec2<f32>(x1, i.y)), u.x),
        mix(hash(vec2<f32>(x0, i.y + 1.0)), hash(vec2<f32>(x1, i.y + 1.0)), u.x), u.y);
}
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ta: f32, tb: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - mix(ta, tb, h);
}
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}
fn cap_light(c: vec3<f32>, knee: f32, top: f32) -> vec3<f32> {
    let l = luma(c);
    if (l <= knee) { return c; }
    let span = top - knee;
    return c * (knee + span * (1.0 - exp(-(l - knee) / span))) / l;
}


fn around(a: f32) -> f32 { return a - TAU * floor(a / TAU + 0.5); }

// a press sends a wave both ways round the sky from the key's side; x: the wave, y: how the tips swing
fn pressed(a: f32) -> vec2<f32> {
    var o = vec2<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let k = f.aux[i];
        let age = f.time - k.z;
        if (k.w < 0.5 || age < 0.0 || age > 4.5) { continue; }
        let c = k.xy - vec2<f32>(240.0, 137.0);
        let a0 = select(atan2(c.y, c.x), -TAU * 0.25, length(c) < 30.0);
        let da = abs(around(a - a0));
        let z = (da - age * 1.75) / (0.30 + 0.12 * age);
        o.x += smoothstep(0.0, 0.1, age) * (exp(-z * z) * exp(-age * 0.50) * 1.25 + 0.8 * exp(-da * da * 3.0) * exp(-age * 1.6));
        let late = max(age - da / 1.75, 0.0);
        o.y += sin(late * 10.0) * exp(-late * 2.0) * 3.0 * step(da, age * 1.75);
    }
    return min(o, vec2<f32>(1.5, 4.0));
}

// The corona: a ribbon that closes round the zenith, its rays all running in to it. Walked piece by
// piece like the curtain on the keys, by angle.
fn corona(q: vec2<f32>, surge: f32) -> vec3<f32> {
    let zc = q - vec2<f32>(5.0, -7.0);
    let r = max(length(zc), 0.5);
    let a = atan2(zc.y, zc.x);
    let tr = turn(0.030);
    let t2 = turn(0.11);
    let t3 = turn(0.071);
    let go = turn(1.25);
    let s1 = scroll(0.40, 64.0);
    let s2 = scroll(0.95, 64.0);
    var light = vec3<f32>(0.0);
    let w = 5.5 / max(r, 24.0) + 0.02;
    var prev = vec2<f32>(0.0);
    let n = 73;
    let du = TAU / 72.0;
    for (var i = 0; i < n; i++) {
        let u = f32(i) * du;
        let c = vec2<f32>(u + 0.27 * sin(3.0 * u + t3) + 0.10 * sin(7.0 * u - t2) + 0.03 * sin(17.0 * u + t2),
            92.0 + 6.0 * sin(2.0 * u - tr * 2.0 + 1.0) - 12.0 * cos(3.0 * u + t3) - 6.0 * cos(7.0 * u - t2) - 2.0 * cos(17.0 * u + t2));
        let b = prev;
        prev = c;
        if (i == 0) { continue; }
        let lo = min(b.x, c.x);
        let span = max(abs(c.x - b.x), 0.004);
        let at = around(a - tr - (lo + 0.5 * span));
        if (abs(at) > w + 0.5 * span) { continue; }
        let dens = min(du * (smoothstep(-w, w, 0.5 * span - at) - smoothstep(-w, w, -0.5 * span - at)) / span, 0.95);
        let k = clamp((at / span + 0.5) * select(-1.0, 1.0, c.x >= b.x) + select(1.0, 0.0, c.x >= b.x), 0.0, 1.0);
        let uu = (u - du * (1.0 - k)) / TAU * 64.0;
        let rc = (a - tr) / TAU * 64.0 + 64.0;
        // each whole turn brings every ray back to itself
        let r1 = pnoise(vec2<f32>(rc * 1.0 + 3.0 * sin(uu * 0.294) - s1, 1.5));
        let r2 = pnoise(vec2<f32>(rc * 3.0 + 4.0 * sin(uu * 0.294 + 2.0) + s2, 7.5));
        let r3 = pnoise(vec2<f32>(uu * 0.25, 12.5 + 0.8 * sin(t3)));
        let hem = mix(b.y, c.y, k) + 13.0 * (r1 - 0.5) + 6.0 * (r2 - 0.5) + surge * 7.0;
        let d = hem - r;
        if (d < -40.0) { continue; }
        let up = max(d, 0.0);
        let len = 13.0 + 20.0 * r3 + 16.0 * r1 + surge * 12.0;
        let edge = smoothstep(-2.0, 5.0 + 7.0 * (1.0 - r1), d);
        let body = edge * exp(-up / len) + 0.16 * exp(min(d, 0.0) / 12.0) * (1.0 - edge);
        let crown = smoothstep(len * 0.4, len * 1.5, up) * exp(-up / (len * 1.5));
        let str = (0.30 + 0.95 * smoothstep(0.25, 0.75, pnoise(vec2<f32>(uu * 0.125, 20.5 + sin(t2) * 0.7)))) * dens
            * (0.10 + 1.25 * r1 * r1 + 1.35 * r2 * r2 * r2) * (1.0 + 0.28 * sin(uu * 0.589 - go)) * (1.0 + 1.3 * surge);
        let seam = exp(-pow((d - 3.0) / 4.0, 2.0));
        light += str * (body * mix(vec3<f32>(0.10, 0.86, 0.46), vec3<f32>(0.08, 0.62, 0.52), smoothstep(0.0, len * 1.3, up))
            + crown * mix(vec3<f32>(0.56, 0.18, 0.84), vec3<f32>(0.95, 0.30, 0.72), clamp(surge, 0.0, 1.0)) * 1.2
            + seam * mix(vec3<f32>(0.30, 0.46, 0.30), vec3<f32>(0.85, 0.30, 0.55), clamp(0.12 + surge, 0.0, 1.0)) * (0.10 + 0.75 * r1 * r1 + 0.6 * surge));
    }
    let air = exp(-pow((r - 88.0) / 34.0, 2.0));
    return light * 1.25 * smoothstep(6.0, 60.0, r) + vec3<f32>(0.012, 0.105, 0.098) * air * (0.8 + 0.8 * surge);
}

// the sky's own turning, far slower than the light
fn stars(q: vec2<f32>) -> vec3<f32> {
    let w = turn(0.0045);
    let p = vec2<f32>(q.x * cos(w) - q.y * sin(w), q.x * sin(w) + q.y * cos(w)) + 300.0;
    let g = floor(p / 6.0);
    let h = hash(g + 3.1);
    let band = exp(-pow((p.x * 0.6 - p.y * 0.8 + 60.0 + 26.0 * vnoise(p * 0.03)) / 24.0, 2.0));
    if (h > 0.10 + 0.24 * band) { return vec3<f32>(0.012, 0.018, 0.034) * band; }
    let o = vec2<f32>(hash(g + 11.7), hash(g + 23.3)) * 4.0 + 1.0;
    let d = p - g * 6.0 - o;
    let r = length(d);
    let m = hash(g + 41.0);
    let mag = 0.18 + 0.9 * m * m * m * m;
    let tw = 0.70 + 0.30 * sin(turn(0.7 + floor(8.0 * hash(g + 5.5)) * 0.31) + h * 400.0);
    let tint = mix(vec3<f32>(0.70, 0.82, 1.0), vec3<f32>(1.0, 0.88, 0.72), step(0.8, hash(g + 61.0)));
    return tint * (exp(-r * r * 2.2) + 0.10 * mag * exp(-r * 0.9)) * mag * tw + vec3<f32>(0.012, 0.018, 0.034) * band;
}
fn meteor(p: vec2<f32>) -> f32 {
    let n = f.time * f.speed / 31.0 + 0.37;
    let k = floor(n) % 512.0;
    let a = fract(n) * 31.0;
    if (a > 1.2) { return 0.0; }
    let an = hash(vec2<f32>(k, 4.0)) * TAU;
    let s = vec2<f32>(cos(an), sin(an)) * 92.0;
    let dir = normalize(vec2<f32>(-s.y, s.x) - s * 0.35);
    let v = p - s - dir * (a * 95.0 - 20.0);
    let l = -dot(v, dir);
    let c = abs(v.x * dir.y - v.y * dir.x);
    return exp(-c * c * 1.6) * smoothstep(-1.0, 0.5, l) * exp(-max(l, 0.0) / 15.0) * sin(a / 1.2 * 3.14159);
}

// A spruce's top as one sees it from its foot: a dark herringbone of boughs, closer and closer
// toward the tip, each carrying a line of snow on the side of the sky. x across, s from the tip out.
fn firtop(p: vec2<f32>, slope: f32, seed: f32, lt: f32, side: f32) -> vec4<f32> {
    let s = p.y;
    let ax = abs(p.x);
    if (s < -3.0 || ax > slope * s * 1.5 + 5.0) { return vec4<f32>(0.0); }
    let sd = select(0.0, 1.0, p.x > 0.0);
    let lump = vnoise(p * vec2<f32>(0.42, 0.42) + seed * 31.0);
    let fine = vnoise(vec2<f32>(p.x * 1.3 + p.y * 0.5, p.y * 1.1) + seed * 17.0);
    // the boughs reach out and hang: away from the tip the farther out they get
    let t = s - ax * 0.50 - ax * ax * 0.016 + sd * 1.3 + (lump - 0.5) * 3.4 + (vnoise(vec2<f32>(s * 0.13, seed * 40.0 + sd * 5.0)) - 0.5) * ax * 0.55;
    let v = floor(4.6 * log(1.0 + max(t, 0.0) / 13.0));
    var acc = vec3<f32>(0.0);
    var left = 1.0;
    let face = 0.55 + 0.45 * select(-1.0, 1.0, p.x > 0.0) * side;
    for (var k = 2; k >= 0; k--) {
        let j = v - f32(k);
        if (j < 0.0) { continue; }
        let tj = 13.0 * (exp(j / 4.6) - 1.0);
        let sp = (13.0 + tj) / 4.6;
        let h = hash(vec2<f32>(j * 3.1 + sd * 17.0, seed * 91.0));
        let reach = slope * (tj + sp * 1.3) * (0.62 + 0.75 * h) + 1.4;
        let u = ax / reach;
        let lo = t - tj;
        let thick = sp * (1.25 - 0.95 * u * u) + (fine - 0.5) * sp * 0.75;
        let cov = clamp(0.5 - (ax - reach + (fine - 0.5) * 1.6) * 0.62, 0.0, 1.0) * clamp(0.5 - (lo - thick) * 0.55, 0.0, 1.0) * clamp(0.9 + lo * 0.8, 0.0, 1.0);
        if (cov < 0.004) { continue; }
        let st = sp * (0.62 - 0.22 * u) * (0.25 + 1.5 * lump) * step(0.10, h);
        let sn = clamp(0.5 - (lo - st) * 0.6, 0.0, 1.0) * smoothstep(0.02, 0.16, u + 0.05 * h);
        let round_ = clamp(1.0 - lo / max(st, 0.5), 0.0, 1.0);
        let nc = mix(vec3<f32>(0.006, 0.014, 0.022), vec3<f32>(0.030, 0.090, 0.084), fine * u) + vec3<f32>(0.03, 0.18, 0.12) * smoothstep(0.6, 1.0, u) * lt;
        let sc = mix(vec3<f32>(0.075, 0.150, 0.225), vec3<f32>(0.48, 0.98, 0.76), clamp((0.18 + 0.82 * round_) * lt * face * (0.45 + 0.55 * u), 0.0, 1.0));
        acc += mix(nc, sc, sn) * cov * left;
        left *= 1.0 - cov;
    }
    let core = clamp(0.5 - max(ax - 0.6 - slope * s * (0.40 + 0.25 * fine), -s - 2.0) * 0.7, 0.0, 1.0);
    acc += vec3<f32>(0.008, 0.018, 0.026) * core * left;
    return vec4<f32>(acc, 1.0 - left * (1.0 - core));
}

// the cabin's gable at the foot of the picture, its attic window lit
fn gable(c0: vec3<f32>, q0: vec2<f32>, lt: f32) -> vec3<f32> {
    let an = 0.10;
    let q = vec2<f32>(q0.x * cos(an) + q0.y * sin(an), -q0.x * sin(an) + q0.y * cos(an));
    let x = abs(q.x);
    let y = q.y - 84.0;                      // 0 at the apex, down is out
    var c = c0;
    let fl = 0.92 + 0.05 * sin(turn(2.3)) + 0.03 * sin(turn(5.1) + 1.0);
    if (y < -46.0 || x > 60.0) { return c; }
    // the glow of it in the frosty air
    let g = vec2<f32>(q.x, y - 22.0);
    c += vec3<f32>(1.0, 0.48, 0.15) * exp(-dot(g, g) / 520.0) * 0.16 * fl;
    // smoke from the chimney on the right, leaning over the yard
    let sh = 2.0 - y;
    if (sh > 0.0) {
        let sx = 14.0 + sh * 0.30 + (0.8 + sh * 0.09) * sin(sh * 0.12 - turn(0.7));
        let sk = exp(-pow((q.x - sx) / (1.8 + sh * 0.13), 2.0)) * exp(-sh / 15.0) * smoothstep(0.0, 4.0, sh);
        c = mix(c, vec3<f32>(0.16, 0.30, 0.30) + vec3<f32>(0.30, 0.15, 0.05) * exp(-sh / 7.0), sk * 0.5);
    }
    let brick = 0.7 + 0.3 * step(0.25, fract(y * 0.36)) * step(0.16, fract(q.x * 0.27 + 0.5 * floor(y * 0.36)));
    c = mix(c, vec3<f32>(0.16, 0.085, 0.070) * brick, aa(max(abs(q.x - 14.0) - 3.6, 3.0 - y)));
    c = mix(c, vec3<f32>(0.46, 0.80, 0.70) * (0.55 + 0.35 * lt), aa(length((vec2<f32>(q.x - 14.0, y - 3.2)) * vec2<f32>(0.62, 1.1)) - 2.9));
    let slope = y - 0.80 * x;                // > 0 under the roof line
    // boards
    let b = q.x / 4.6;
    let bn = hash(vec2<f32>(floor(b), 3.0));
    let grain = vnoise(vec2<f32>(q.x * 1.5, y * 0.13 + bn * 9.0));
    var w = vec3<f32>(0.120, 0.070, 0.048) * (0.65 + 0.4 * bn + 0.4 * grain);
    w *= 1.0 - 0.6 * smoothstep(0.36, 0.5, abs(fract(b) - 0.5));
    w *= 0.40 + 0.60 * smoothstep(3.0, 13.0, slope);
    w += vec3<f32>(0.55, 0.24, 0.07) * exp(-dot(g, g) / 95.0) * 0.55 * fl * (0.7 + 0.6 * grain);
    c = mix(c, w, aa((2.0 - slope) * 0.78));
    // the barge board, and the snow lying thick on it with a soft uneven lip
    let bd = abs(slope - 4.2) * 0.78 - 1.5;
    c = mix(c, vec3<f32>(0.20, 0.115, 0.075) * (0.7 + 0.5 * grain) + vec3<f32>(0.20, 0.09, 0.02) * exp(-dot(g, g) / 260.0), aa(bd));
    let lump = vnoise(vec2<f32>(q.x * 0.16 + 3.0, 1.0));
    let th = 3.2 + 2.6 * lump;
    let sd = max((slope - 2.6 - 1.2 * vnoise(vec2<f32>(q.x * 0.4, 8.0))) * 0.78, (-slope * 0.78 - th));
    let up = clamp((2.6 - slope) * 0.78 / (th + 2.0), 0.0, 1.0);
    let tex = vnoise(q * 0.5);
    c = mix(c, mix(vec3<f32>(0.07, 0.13, 0.21), vec3<f32>(0.40, 0.80, 0.64) * (0.45 + 0.50 * lt), up * up * (0.75 + 0.4 * tex)), aa(sd));
    // icicles
    let ic = q.x / 3.7;
    let il = hash(vec2<f32>(floor(ic), 14.0));
    let id = (abs(fract(ic) - 0.5) * 3.7 - 0.95 * (1.0 - (slope - 5.4) / (2.0 + 7.0 * il)));
    c = mix(c, vec3<f32>(0.34, 0.50, 0.46) + vec3<f32>(0.34, 0.16, 0.03) * exp(-dot(g, g) / 200.0), aa(id) * step(5.4, slope) * step(slope, 7.4 + 7.0 * il) * step(0.35, il) * 0.75);
    // the window: a frame, frost in the panes' corners, somebody still up
    let wq = vec2<f32>(q.x, y - 23.0);
    let wo = max(abs(wq.x) - 6.4, abs(wq.y) - 6.6);
    c = mix(c, vec3<f32>(0.26, 0.15, 0.09), aa(wo));
    let pane = max(abs(wq.x) - 5.0, abs(wq.y) - 5.2);
    let cell = abs(abs(wq) - vec2<f32>(2.7, 2.8));
    let frost = smoothstep(0.9, 2.6, max(cell.x, cell.y) + vnoise(wq * 0.9 + 20.0) * 1.1 - 0.4);
    var pc = mix(vec3<f32>(1.0, 0.70, 0.30), vec3<f32>(0.86, 0.42, 0.14), smoothstep(-5.0, 5.0, -wq.y + wq.x * 0.4));
    pc = mix(pc, vec3<f32>(0.96, 0.84, 0.62), frost * 0.35) * fl;
    c = mix(c, pc, aa(pane));
    c = mix(c, vec3<f32>(0.20, 0.11, 0.06), max(aa(abs(wq.x) - 0.35), aa(abs(wq.y + 0.4) - 0.35)) * aa(pane));
    c = mix(c, vec3<f32>(0.45, 0.72, 0.64) * (0.6 + 0.3 * lt), aa(length((wq - vec2<f32>(0.0, 6.9)) * vec2<f32>(0.2, 1.0)) - 1.35));
    return c;
}

// flakes fall away from the zenith, straight past us
fn falling(q: vec2<f32>, a: f32, r: f32) -> f32 {
    var v = 0.0;
    for (var l = 0; l < 2; l++) {
        let fl = f32(l);
        let n = 26.0 - 8.0 * fl;
        let s = a / TAU * n + 0.5 * n;
        let i = floor(s);
        let h = hash(vec2<f32>(i, 5.0 + fl * 9.0));
        let t = fract(f.time * f.speed * (0.075 + 0.05 * h + 0.03 * fl) + h * 7.0);
        let rr = 22.0 + 100.0 * t * t;
        let aa_ = (i + 0.3 + 0.4 * hash(vec2<f32>(i, 8.0 + fl)) + 0.12 * sin(turn(0.6) + h * 30.0) - 0.5 * n) / n * TAU;
        let d = q - vec2<f32>(cos(aa_), sin(aa_)) * rr;
        v += exp(-dot(d, d) / (0.35 + 1.5 * t)) * smoothstep(0.0, 0.35, t) * (0.35 + 0.65 * t);
    }
    return v;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let q = vec2<f32>(id.xy) + 0.5 - vec2<f32>(240.0, 136.0);
    let r = max(length(q), 0.01);
    if (r > 122.0) { put(id.xy, vec3<f32>(0.0)); return; }
    let a = atan2(q.y, q.x);
    let pr = pressed(a);
    let c4 = q * q / vec2<f32>(8100.0, 5000.0);
    let calm = smoothstep(1.22, 0.84, sqrt(sqrt(dot(c4, c4))));
    let lt = clamp(0.72 + 0.22 * sin(a * 2.0 - turn(1.25)) + 0.16 * sin(a * 3.0 + turn(0.9)) + 0.6 * pr.x, 0.0, 1.45);

    // spruces: the near ring, then a far, smaller one in the haze; the sky only where they leave it
    var trees = vec3<f32>(0.0);
    var left = 1.0;
    for (var i = 0; i < 4; i++) {
        let near = i < 2;
        let n = select(23.0, 13.0, near);
        let ph = select(0.4, 0.0, near);
        let at = (a / TAU + 0.5) * n - ph;
        let c = floor(at) + f32(i % 2);
        let ci = c - n * floor(c / n);
        let h1 = hash(vec2<f32>(ci + 3.0, n));
        let h2 = hash(vec2<f32>(ci + 8.0, n + 4.0));
        let ca = (c + ph + (h1 - 0.5) * 0.5) / n * TAU - TAU * 0.5 + 0.006 * sin(turn(0.33) + ci * 1.9);
        let da = around(a - ca);
        if (abs(da) > 0.9) { continue; }
        // the ones beside the cabin stand back
        let yard = exp(-pow(around(ca - 1.47) / 0.34, 2.0));
        let tip = select(92.0 + 10.0 * h2, 67.0 + 26.0 * h2 * h2 + 6.0 * h1, near) + 34.0 * yard;
        let sp = firtop(vec2<f32>(r * sin(da), r * cos(da) - tip - pr.y * select(0.5, 1.0, near)), select(0.30, 0.36, near),
            0.13 + ci * 0.081 + select(0.0, 1.7, near), lt * select(0.6, 1.0, near), select(-1.0, 1.0, h1 > 0.5));
        let rgb = select(mix(sp.rgb, vec3<f32>(0.020, 0.075, 0.085) * sp.a, 0.45), sp.rgb, near);
        trees += rgb * left;
        left *= 1.0 - sp.a;
        if (left < 0.01) { break; }
    }
    var col = vec3<f32>(0.0);
    if (left > 0.01) {
    col = mix(vec3<f32>(0.014, 0.020, 0.058), vec3<f32>(0.016, 0.050, 0.085), smoothstep(20.0, 118.0, r));
    col += stars(q) * (1.0 - 0.35 * calm) + vec3<f32>(0.75, 0.95, 0.90) * meteor(q);
    col += corona(q, pr.x);
    col = cap_light(col, 0.42, 0.66);
    }
    col = trees + col * left;
    // under the digits the light bows its head, its hue stays
    let lu = max(luma(col), 0.001);
    col = mix(col, col * min(lu, 0.09 + 0.15 * (1.0 - exp(-max(lu - 0.09, 0.0) / 0.22))) / lu, calm);

    col = gable(col, q, lt);
    col = mix(col, vec3<f32>(0.74, 0.92, 0.95), clamp(falling(q, a, r) * (1.0 - 0.6 * calm) * 0.7, 0.0, 1.0));
    // the round glass falls off a little at its edge
    col *= 1.0 - 0.45 * smoothstep(108.0, 121.0, r);
    let base = px(i32(id.x), i32(id.y)).rgb;
    put(id.xy, mix(col, base, keep_bg(base)));
}

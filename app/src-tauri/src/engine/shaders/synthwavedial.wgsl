// The drive: the same sunset from the road on the grid. The sun fills the round, dark behind the digits and burning at its rim;
// from the vanishing point the grid opens and palms come up and rush past on both sides, out under the chrome.
// q: pixels from the dial's middle, y down. A press on the keys arrives as a ring of light from the sun's middle; the tube and
// the chrome take it up when it reaches them.
const TAU: f32 = 6.2831853;
const SUN: vec2<f32> = vec2<f32>(0.0, -8.0);
const SUN_R: f32 = 89.0;
const HZ: f32 = 50.0;
const CYAN: vec3<f32> = vec3<f32>(0.16, 0.86, 1.0);
const PINK: vec3<f32> = vec3<f32>(1.0, 0.20, 0.62);

fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.299, 0.587, 0.114)); }
fn cyc(s: f32) -> f32 {
    let t = f.time * f.speed;
    return (t - s * floor(t / s)) / s;
}
fn drift(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let t = p - i;
    let u = t * t * (3.0 - 2.0 * t);
    let x0 = i.x - 64.0 * floor(i.x / 64.0);
    let x1 = (i.x + 1.0) - 64.0 * floor((i.x + 1.0) / 64.0);
    return mix(mix(hash(vec2<f32>(x0, i.y)), hash(vec2<f32>(x1, i.y)), u.x), mix(hash(vec2<f32>(x0, i.y + 1.0)), hash(vec2<f32>(x1, i.y + 1.0)), u.x), u.y);
}
fn middle(q: vec2<f32>) -> f32 {
    let b = abs(q - vec2<f32>(0.0, 2.0)) - vec2<f32>(84.0, 66.0) + 52.0;
    return 1.0 - smoothstep(-12.0, 9.0, length(max(b, vec2<f32>(0.0))) + min(max(b.x, b.y), 0.0) - 52.0);
}
fn sun_colour(v: f32) -> vec3<f32> {
    var c = mix(vec3<f32>(1.0, 0.76, 0.30), vec3<f32>(1.0, 0.40, 0.24), smoothstep(0.0, 0.22, v));
    c = mix(c, vec3<f32>(1.0, 0.15, 0.42), smoothstep(0.18, 0.50, v));
    return mix(c, vec3<f32>(0.66, 0.06, 0.56), smoothstep(0.48, 0.80, v));
}
fn sun_bars(y: f32) -> f32 {
    let per = 15.0;
    let s = y / per - cyc(5.0);
    let mid = (floor(s) + 0.5 + cyc(5.0)) * per;
    let gap = clamp((mid + 88.0) / 170.0, 0.0, 0.60) * per;
    let x = fract(s) * per;
    return 1.0 - aa(abs(x - per * 0.5) - gap * 0.5) * smoothstep(0.6, 1.6, gap);
}
fn lines(x: f32, w: f32, fp: f32) -> f32 {
    let a = x - fp * 0.5 + w * 0.5;
    let b = a + fp;
    let ia = floor(a) * w + min(fract(a), w);
    let ib = floor(b) * w + min(fract(b), w);
    return clamp((ib - ia) / fp, 0.0, 1.0);
}
// --- mountains
// the ridge at the mesh's own columns: every second one a summit, higher away from the road
fn near_height(i: f32) -> f32 {
    let k = abs(i);
    let odd = fract((k + select(0.0, 1.0, i > 0.0)) * 0.5) * 2.0;
    return 5.0 + 4.2 * max(k - 1.0, 0.0) + odd * 25.0 * smoothstep(1.0, 5.0, k) * (0.75 + 0.5 * hash(vec2<f32>(i, 15.0)));
}
struct Mount { on: f32, col: vec3<f32>, wire: f32, ridge: f32, over: f32 }
// a low-poly mesh: columns that lean to the vanishing point, four rows from foot to ridge, each cell two flat faces
fn mountains(q: vec2<f32>) -> Mount {
    var m: Mount;
    let h = -q.y;
    let w = 23.0;
    let xw = q.x * (1.0 + 0.0011 * h) / w;
    var i = floor(xw);
    let b0 = i + 0.44 * (hash(vec2<f32>(i, 11.0)) - 0.5);
    let b1 = i + 1.0 + 0.44 * (hash(vec2<f32>(i + 1.0, 11.0)) - 0.5);
    if (xw < b0) { i -= 1.0; } else if (xw > b1) { i += 1.0; }
    let xa = i + 0.44 * (hash(vec2<f32>(i, 11.0)) - 0.5);
    let xb = i + 1.0 + 0.44 * (hash(vec2<f32>(i + 1.0, 11.0)) - 0.5);
    let u = clamp((xw - xa) / (xb - xa), 0.0, 1.0);
    let ha = near_height(i);
    let hb = near_height(i + 1.0);
    let top = mix(ha, hb, u);
    let run = (xb - xa) * w;
    let slope = (hb - ha) / run;
    m.over = (h - top) / sqrt(1.0 + slope * slope);
    m.on = aa(m.over);
    if (m.over > 0.6) { return m; }
    var a = 0.0;
    var b = 0.0;
    for (var j = 1; j <= 4; j++) {
        let fj = f32(j) * 0.25;
        let k = select(0.24, 0.0, j == 4);
        let c = ha * (fj + k * (hash(vec2<f32>(i, f32(j) + 20.0)) - 0.5));
        let d = hb * (fj + k * (hash(vec2<f32>(i + 1.0, f32(j) + 20.0)) - 0.5));
        let y1 = mix(c, d, u);
        if (h <= y1 || j == 4) {
            let turn = hash(vec2<f32>(i, f32(j) + 40.0)) > 0.5;
            let dg = select(mix(b, c, 1.0 - u), mix(a, d, u), turn);
            let above = h > dg;
            var hx = 0.0;
            var hz = 0.0;
            if (turn) {
                hx = select(b - a, d - c, above);
                hz = select(d - b, c - a, above);
            } else {
                hx = select(b - a, d - c, above);
                hz = select(c - a, d - b, above);
            }
            let n = normalize(vec3<f32>(-hx / run, 0.9, -hz / 24.0));
            let l = normalize(vec3<f32>(-q.x, 70.0, 95.0));
            let lam = max(dot(n, l), 0.0);
            let bounce = max(-n.z, 0.0) * (1.0 - clamp(h / 90.0, 0.0, 1.0));
            m.col = vec3<f32>(0.060, 0.022, 0.150) + vec3<f32>(1.0, 0.22, 0.40) * pow(lam, 1.5) * 1.15 + vec3<f32>(0.04, 0.20, 0.42) * bounce;
            let y0 = mix(a, b, u);
            let sl = sqrt(1.0 + slope * slope);
            let e = min(min(abs(h - y0), abs(h - y1)) / sl, min(u, 1.0 - u) * run);
            let e2 = abs(h - dg) / sqrt(1.0 + pow(abs((d - a) / run), 2.0));
            m.wire = max(aa(e - 0.35) + 0.30 * exp(-e * 0.55), 0.55 * aa(e2 - 0.2));
            break;
        }
        a = c;
        b = d;
    }
    m.ridge = exp(-abs(m.over + 0.6) * 0.9);
    return m;
}

// the palm's crown of the keys' scene
fn crown(r: vec2<f32>, len: f32, leaves: f32, sway: f32, sun: f32) -> vec2<f32> {
    if (dot(r, r) > len * len * 1.8) { return vec2<f32>(0.0); }
    var cov = aa(length(r * vec2<f32>(1.0, 0.8)) - len * 0.06);
    var lit = 0.0;
    for (var i = 0; i < 14; i++) {
        let k = f32(i);
        let th = (k - 6.5) * 0.265 + sign(k - 6.5) * 0.16 + 0.09 * sin(k * 5.1) + sway * (0.6 + 0.5 * sin(k * 2.3));
        let far = len * (0.86 + 0.18 * sin(k * 7.7));
        let vx = sin(th) * far;
        let vy = -cos(th) * far * 1.05;
        let g = far * (0.70 + 0.20 * sin(k * 3.1));
        // the nearest place on the frond: a guess on its chord, then two steps along the curve
        let v0 = vec2<f32>(vx, vy);
        let ch = vec2<f32>(vx, vy + g);
        var s = clamp(dot(r, ch) / dot(ch, ch), 0.0, 1.0);
        for (var m = 0; m < 2; m++) {
            let tg = vec2<f32>(vx, vy + 2.0 * g * s);
            s = clamp(s + dot(r - v0 * s - vec2<f32>(0.0, g * s * s), tg) / dot(tg, tg), 0.0, 1.0);
        }
        let away = r - v0 * s - vec2<f32>(0.0, g * s * s);
        let tn = vec2<f32>(vx, vy + 2.0 * g * s);
        let dd = length(away) * sign((tn.x * away.y - tn.y * away.x) * vx);
        let reach = far * 0.30 * pow(s, 0.4) * (1.0 - s * s * 0.93) * select(0.08 + 0.02 * leaves, 1.0, dd > 0.0);
        let t = abs(dd) / max(reach, 0.1);
        if (t > 1.2) { continue; }
        let arc = far * 1.05 / leaves;
        let comb = abs(fract(s * leaves - t * 0.8) - 0.5) * arc;
        let leaf = aa(comb - arc * 0.5 * (1.12 - t * t)) * aa((t - 1.0) * reach);
        let spine = aa(abs(dd) - mix(len * 0.022, 0.4, s));
        cov = max(cov, max(leaf, spine));
        let to_sun = smoothstep(-0.3, 0.7, vx / far * sun);
        lit = max(lit, (aa(abs(dd + 0.3) - 0.45) * (1.0 - 0.5 * s) + 0.42 * leaf * t * s) * (0.35 + 0.65 * to_sun));
    }
    return vec2<f32>(cov, lit);
}
// what chrome sees in the direction d (y down, z to us): the night above, the burning horizon, the grid below
fn mirrored(d: vec3<f32>) -> vec3<f32> {
    let e = -d.y;
    var c = mix(vec3<f32>(0.95, 0.30, 0.55), vec3<f32>(0.20, 0.10, 0.46), smoothstep(0.0, 0.40, e));
    c = mix(c, vec3<f32>(0.55, 0.70, 0.98), smoothstep(0.55, 0.98, e));
    let below = mix(vec3<f32>(0.10, 0.02, 0.12), vec3<f32>(0.10, 0.42, 0.60), smoothstep(-0.25, -1.0, e));
    c = mix(below, c, smoothstep(-0.14, 0.10, e));
    return c + vec3<f32>(1.0, 0.74, 0.52) * exp(-abs(e) * 6.0) * 0.55;
}

// a press: (the ring's light here, what the rim has taken up, the lap of the light it sends round)
fn pressed(r: f32, a: f32) -> vec3<f32> {
    var e = vec3<f32>(0.0);
    for (var k = 0; k < 4; k++) {
        let b = f.aux[k];
        let t = f.time - b.z - 0.25;
        if (b.w < 0.5 || t < 0.0 || t > 3.4) { continue; }
        let x = r - 14.0 - 150.0 * t;
        let ring = select(exp(-x * x / 40.0), exp(x / 22.0), x < 0.0) * smoothstep(0.0, 0.1, t) * (1.0 - smoothstep(0.9, 1.7, t));
        let u = t - 0.62;
        let took = smoothstep(0.0, 0.08, u) * exp(-max(u, 0.0) * 1.0) * (1.0 - smoothstep(1.9, 2.7, u));
        // from the top both ways round, meeting at the foot
        let w = abs(a) - u * 2.6;
        let lap = select(exp(-w * w * 60.0), exp(w * 1.3), w < 0.0) * smoothstep(0.0, 0.05, u) * (1.0 - smoothstep(1.3, 2.6, u));
        e = max(e, vec3<f32>(ring, took, lap));
    }
    return e;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let q = vec2<f32>(id.xy) + 0.5 - vec2<f32>(240.0, 136.0);
    let r = max(length(q), 0.01);
    if (r > 122.0) { put(id.xy, vec3<f32>(0.0)); return; }
    let a = atan2(q.x, -q.y);                      // 0 at the top, clockwise
    let calm = middle(q);
    let e = pressed(r, a);
    var c = vec3<f32>(0.0);

    if (r < 112.0) {
        let h = HZ - q.y;
        let sv = q - SUN;
        let sr = length(sv);
        let sd = sr - SUN_R;
        if (h > 0.0) {
            // the sky's ring round the sun
            c = mix(vec3<f32>(0.42, 0.06, 0.38), vec3<f32>(0.10, 0.04, 0.27), smoothstep(10.0, 150.0, h));
            let an = atan2(sv.x, -sv.y);
            let ray = drift(vec2<f32>(an * 3.6 + 64.0 * cyc(128.0), 2.0)) * 0.6 + drift(vec2<f32>(an * 7.0 - 64.0 * cyc(96.0) + 40.0, 5.0)) * 0.4;
            c += vec3<f32>(0.95, 0.22, 0.50) * (0.16 + 0.40 * smoothstep(0.26, 0.80, ray)) * exp(-max(sd, 0.0) / 20.0);
            let cell = floor(q / 9.0);
            let sh = hash(cell + 33.0);
            let so = q - (cell + 0.2 + 0.6 * vec2<f32>(hash(cell + 7.0), hash(cell + 17.0))) * 9.0;
            let tw = 0.5 + 0.5 * sin(TAU * (cyc(3.0 + floor(sh * 57.0) % 4.0) + sh * 9.0));
            c += vec3<f32>(0.85, 0.85, 1.0) * step(0.45, sh) * exp(-dot(so, so) * 1.2) * tw * smoothstep(4.0, 12.0, sd);
            // the sun: a lamp behind glass, its light at the rim
            let v = (sv.y + SUN_R) / (2.0 * SUN_R);
            let lamp = smoothstep(46.0, 88.0, sr);
            var s = mix(vec3<f32>(0.40, 0.035, 0.15), sun_colour(v), lamp * (0.35 + 0.65 * lamp)) * mix(0.75, 1.0, lamp);
            s += vec3<f32>(1.0, 0.66, 0.36) * exp(sd / 2.2) * 0.45 * step(sd, 1.0);
            let gaps = (1.0 - sun_bars(q.y)) * mix(1.0, 0.34, calm);
            s = mix(s, vec3<f32>(0.11, 0.015, 0.17), gaps);
            c = mix(c, s, aa(sd));
            c += mix(vec3<f32>(1.0, 0.62, 0.35), PINK, smoothstep(0.05, 0.5, v)) * exp(-abs(sd) / 3.0) * 0.40;
            // haze low over the land
            let hz = drift(vec2<f32>(q.x * 0.020 + 64.0 * cyc(320.0), q.y * 0.085));
            c = mix(c, vec3<f32>(0.50, 0.08, 0.40), smoothstep(0.45, 0.9, hz) * 0.45 * smoothstep(80.0, 20.0, h));
            // the keys' mountains, opening before the road
            let m = mountains(q * 1.5 + vec2<f32>(0.0, -HZ * 1.5));
            let run = pow(0.5 + 0.5 * sin(TAU * (cyc(4.0) - abs(q.x) * 0.016 - h * 0.012)), 3.0);
            let mc = m.col + mix(PINK, vec3<f32>(0.55, 0.25, 1.0), 0.3) * m.wire * (0.34 + 0.6 * run) + mix(CYAN, vec3<f32>(1.0, 0.55, 0.60), smoothstep(90.0, 40.0, abs(q.x))) * m.ridge * (0.65 + 0.4 * run + e.x);
            c = mix(c, mix(mc, vec3<f32>(0.42, 0.06, 0.42), 0.35 * exp(-h / 12.0)), m.on);
        } else {
            // the floor and the road
            let y = max(-h, 0.35);
            let fp = 1.0 / (0.80 * y);
            let gx = q.x * fp;
            let gz = 82.0 / y;
            let fz = gz / y;
            let far = exp(-y / 18.0);
            c = mix(vec3<f32>(0.055, 0.022, 0.145), vec3<f32>(0.26, 0.03, 0.28), far);
            let rough = drift(vec2<f32>(q.x * 0.03 + 64.0 * cyc(97.0), gz * 1.6)) - 0.5;
            c += vec3<f32>(1.0, 0.16, 0.42) * smoothstep(70.0, 10.0, abs(q.x + rough * 30.0)) * (0.10 + 0.22 * far);
            let gr = gz + 9.0 * cyc(8.0);
            let fx1 = fp * length(vec2<f32>(1.0, q.x / y));
            let wx = 0.035 + min(fx1 * 0.6, 0.09);
            let wz = 0.035 + min(fz * 0.45, 0.10);
            let lx = mix(lines(gx + 0.5, wx, fx1), wx, smoothstep(0.12, 0.34, fx1));
            let lz = mix(lines(gr, wz, fz), wz, smoothstep(0.14, 0.34, fz));
            let nx = abs(fract(gx) - 0.5);
            let nz = abs(fract(gr + 0.5) - 0.5);
            let road = aa((abs(gx) - 0.5) / fp);
            let spill = 0.20 * exp(-nx * 7.0) * smoothstep(0.5, 0.12, fx1) + 0.20 * exp(-nz * 7.0) * smoothstep(0.42, 0.1, fz) * (1.0 - road);
            let neon = mix(CYAN, vec3<f32>(1.0, 0.24, 0.78), smoothstep(0.10, 0.75, far));
            let beat = pow(0.5 + 0.5 * sin(TAU * (gz * 0.16 + 3.0 * cyc(8.0))), 5.0);
            c += neon * (max(lx * (0.65 + 0.7 * beat), lz * 0.7 * (1.0 - road)) + spill) * (0.95 + 1.6 * max(e.x, e.y * 0.6)) * (1.0 - 0.75 * calm);
            // its broken middle line, warm in the sun
            let dash = step(fract(gr * 0.5), 0.45) * smoothstep(0.30, 0.10, fz);
            c += vec3<f32>(1.0, 0.72, 0.42) * aa((abs(gx) - 0.030) / fp) * dash * 0.85;
            c += vec3<f32>(1.0, 0.36, 0.62) * (exp(-y / 1.1) * 0.75 + 0.2 * exp(-y / 6.0));
        }
        // the palms: three to a side, far to near
        let side = select(-1.0, 1.0, q.x > 0.0);
        for (var k = 0; k < 3; k++) {
            // the farthest first: the slot order turns with the phase
            let ph = cyc(15.0) * 3.0 + select(0.0, 0.5, side > 0.0);
            let u = (f32(k) + fract(ph)) / 3.0;
            let z = mix(8.5, 1.55, u);
            let s = 1.0 / z;
            let n = floor(ph) - f32(k) + 9.0;
            let kind = hash(vec2<f32>(n - 3.0 * floor(n / 3.0), 3.0 + side));
            let g0 = vec2<f32>(side * 176.0 * s, HZ + 92.0 * s);
            let tall = (205.0 + 50.0 * kind) * s;
            let top = g0 + vec2<f32>(side * (6.0 - 22.0 * kind) * s, -tall);
            let come = smoothstep(0.0, 0.12, u) * (1.0 - 0.45 * calm);
            let w = clamp((q.y - top.y) / tall, 0.0, 1.0);
            let tx = mix(top.x, g0.x, w) - side * 9.0 * s * sin(w * 3.14159);
            let half = mix(4.0, 6.5, w) * s;
            let tn = (q.x - tx) / half;
            let trunk = aa((abs(tn) - 1.0) * half) * step(top.y, q.y) * step(q.y, g0.y);
            let cr = crown(q - top, 80.0 * s, clamp(floor(80.0 * s / 4.2), 4.0, 12.0), 0.06 * sin(TAU * (cyc(5.0) + kind)), -side);
            var bark = vec3<f32>(0.045, 0.014, 0.085) * (0.7 + 0.6 * fract((q.y - top.y) / (8.0 * s)));
            bark += vec3<f32>(1.0, 0.30, 0.42) * smoothstep(0.25, 1.0, -tn * side) * 0.75 * (1.0 - 0.7 * calm);
            c = mix(c, bark, trunk * come);
            c = mix(c, vec3<f32>(0.035, 0.010, 0.070) + vec3<f32>(1.0, 0.27, 0.46) * cr.y * 0.8 * (1.0 - 0.8 * calm), cr.x * come);
        }
        c += mix(CYAN, vec3<f32>(1.0, 0.55, 0.85), 0.4) * e.x * mix(0.46, 0.10, calm);
    }
    c = select(c, 1.0 - exp(-(c - 0.62) / 0.38) * 0.38, c > vec3<f32>(0.62));
    // behind the digits: the same sun, deep crimson, its shapes soft
    let lu = max(luma(c), 0.001);
    let low = min(lu * 1.25, 0.05 + 0.20 * (1.0 - exp(-lu * 1.5)));
    let deep = mix(c / lu, vec3<f32>(2.30, 0.30, 1.15), 0.80 * smoothstep(0.06, 0.30, lu));
    c = mix(c, deep * low, calm);

    // the rim: a neon tube in its groove, and chrome
    let n = q / r;
    let lap = fract(a / TAU - cyc(12.0));           // how far ahead of the running light
    let tail = exp(-(1.0 - lap) * 7.0) + exp(-lap * lap * 9000.0);
    c *= 1.0 - 0.75 * smoothstep(100.0, 107.5, r);
    let td = abs(r - 109.0);
    let tube = mix(PINK, CYAN, clamp(tail + e.z, 0.0, 1.0));
    let power = 0.34 + 0.95 * tail + 1.4 * e.z + 0.5 * e.y;
    let t = (r - 115.6) / 4.6;
    if (abs(t) < 1.15) {
        let tt = clamp(t, -1.0, 1.0);
        let nz = sqrt(max(1.0 - tt * tt, 0.0));
        let d = vec3<f32>(n * tt * 2.0 * nz, 2.0 * nz * nz - 1.0);
        var m = mirrored(normalize(d + vec3<f32>(0.0, 0.10, 0.0))) * (0.62 + 0.38 * nz);
        m += tube * power * 0.75 * smoothstep(-0.1, -0.9, tt);
        m += vec3<f32>(1.0) * e.y * 0.18;
        c = mix(c, m, aa((abs(t) - 1.0) * 4.6));
    }
    c += tube * power * (0.30 * exp(-td / 3.2));
    c = mix(c, tube * (0.45 + 0.6 * power) + vec3<f32>(0.5) * power * exp(-td * td * 1.6), aa(td - 1.1));
    c = select(c, 1.0 - exp(-(c - 0.7) / 0.3) * 0.3, c > vec3<f32>(0.7));
    let base = px(i32(id.x), i32(id.y)).rgb;
    put(id.xy, mix(c, base, keep_bg(base)));
}

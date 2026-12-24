const TAU: f32 = 6.2831853;
const SUN: vec3<f32> = vec3<f32>(-0.46, -0.55, 0.70);
const HALF: vec3<f32> = vec3<f32>(-0.249, -0.298, 0.921);

fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn soft(d: f32, w: f32) -> f32 { return 1.0 - smoothstep(-w, w, d); }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.299, 0.587, 0.114)); }
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0));
}
// a point seen from a frame whose x axis is `x`
fn loc(d: vec2<f32>, x: vec2<f32>) -> vec2<f32> { return vec2<f32>(dot(d, x), dot(d, vec2<f32>(-x.y, x.x))); }
fn unit(a: f32) -> vec2<f32> { return vec2<f32>(cos(a), sin(a)); }
// Every motion turns a whole number of times in two hours: the clock is wrapped there without a seam,
// and a day later nothing trembles. `cyc(T, n)`: n turns in the two hours.
// a loop's end the compiler cannot know: D3D12 else unrolls every loop and takes minutes
fn lim(n: i32) -> i32 { return min(n, i32(f.size.x)); }
fn wrap(t: f32) -> f32 { return t - floor(t / 7200.0) * 7200.0; }
fn cyc(T: f32, n: f32) -> f32 { return fract(T / 7200.0 * n) * TAU; }
// colour a (premultiplied, alpha in w) laid over b
fn over_(a: vec4<f32>, b: vec4<f32>) -> vec4<f32> { return a + b * (1.0 - a.w); }
fn ink(c: vec3<f32>, a: f32) -> vec4<f32> { return vec4<f32>(c * a, a); }

// --- water
// value noise on whole-number cells: the prelude's hash can round differently on the two sides of a cell
// and then tears a cliff into a wide, smooth field
fn cell(x: i32, y: i32) -> f32 {
    var h = u32(x) * 1597334677u ^ u32(y) * 3812015801u;
    h = (h ^ (h >> 15u)) * 2246822519u;
    h = h ^ (h >> 13u);
    return f32(h & 65535u) / 65535.0;
}
fn soft_noise(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p));
    let q = p - floor(p);
    let u = q * q * q * (q * (q * 6.0 - 15.0) + 10.0);
    return mix(mix(cell(i.x, i.y), cell(i.x + 1, i.y), u.x), mix(cell(i.x, i.y + 1), cell(i.x + 1, i.y + 1), u.x), u.y);
}
// the slope of the surface: six trains of small waves, bent so that no line runs straight
fn swell(p: vec2<f32>, T: f32) -> vec2<f32> {
    let q = p + 34.0 * vec2<f32>(soft_noise(p * 0.014 + 3.0), soft_noise(p * 0.014 + 41.0));
    var g = vec2<f32>(0.0);
    var lam = 96.0;
    var n = 820.0;
    for (var i = 0; i < lim(6); i++) {
        let d = unit(f32(i) * 2.4 + 0.6);
        g += d * cos(dot(q, d) * TAU / lam + cyc(T, floor(n)) + f32(i) * 1.7);
        lam *= 0.72;
        n *= 1.2;
    }
    return g * 0.34;
}
const NET = array<f32, 5>(-820.0, -290.0, -95.0, 72.0, 172.0);
// the net of light the waves throw on what lies below
fn net(p: vec2<f32>, T: f32) -> f32 {
    let q = p * 0.058;
    var i = q;
    var c = 1.0;
    for (var n = 0; n < lim(5); n++) {
        let a = cyc(T, NET[n]);
        i = q + vec2<f32>(cos(a - i.x) + sin(a + i.y), sin(a - i.y) + cos(a + i.x));
        let s = sin(i.x + a);
        let k = cos(i.y + a);
        c += 0.8 * abs(s * k) / sqrt(s * s + k * k + 1e-5);
    }
    c = 1.17 - pow(c / 5.0, 1.4);
    return clamp(1.25 * pow(abs(c), 6.0), 0.0, 1.6);
}
const OCT = array<vec3<f32>, 3>(vec3<f32>(1.0, 0.0, 0.55), vec3<f32>(2.1, 17.3, 0.28), vec3<f32>(4.7, 5.9, 0.17));
fn fbm3(p: vec2<f32>) -> f32 {
    var v = 0.0;
    for (var i = 0; i < lim(3); i++) { v += OCT[i].z * soft_noise(p * OCT[i].x + OCT[i].y); }
    return v;
}
const CROWN = array<vec3<f32>, 4>(vec3<f32>(0.0125, 0.0, 0.42), vec3<f32>(0.019, 31.0, 0.30), vec3<f32>(0.052, 7.0, 0.17), vec3<f32>(0.12, 3.0, 0.11));
// what the surface mirrors: a pale evening sky between the dark crowns of trees; 0 leaves .. 1 sky
fn sky(p: vec2<f32>, T: f32) -> f32 {
    let q = p + 1.0 * (26.0 * unit(cyc(T, 90.0)) + 15.0 * vec2<f32>(sin(p.y * 0.034 + 1.0) + sin(p.x * 0.021 + p.y * 0.013), sin(p.x * 0.029 + 2.0) + sin(p.y * 0.019 - p.x * 0.015)));
    // four sizes of leaves, each turned another way
    var n = 0.0;
    for (var i = 0; i < lim(4); i++) {
        let c = CROWN[i];
        let x = select(vec2<f32>(0.28, 0.96), vec2<f32>(0.8, 0.6), i % 2 == 0);
        n += c.z * soft_noise(vec2<f32>(q.x * x.x - q.y * x.y, q.x * x.y + q.y * x.x) * c.x + c.y);
    }
    return smoothstep(0.465, 0.63, n);
}
// a ring wave of a drop at c, `age` seconds old: the slope it adds
fn ring(p: vec2<f32>, c: vec2<f32>, age: f32, speed: f32, life: f32) -> vec2<f32> {
    if (age < 0.0 || age > life) { return vec2<f32>(0.0); }
    let d = p - c;
    let r = length(d) + 0.01;
    let x = r - speed * age;
    let e = exp(-x * x / (90.0 + 260.0 * age)) * smoothstep(0.0, 0.12, age) * (1.0 - smoothstep(life * 0.45, life, age));
    return d / r * cos(x * 0.44) * e;
}

// --- koi
struct Koi { at: vec2<f32>, dir: vec2<f32>, bend: f32 };
// from three moments of its way: where it is, where it looks, how its spine is bent
fn pose(a: vec2<f32>, b: vec2<f32>, c: vec2<f32>, len: f32) -> Koi {
    let v = c - a;
    let l = max(length(v), 0.001);
    let p = b - a;
    let q = c - b;
    let k = 2.0 * (p.x * q.y - p.y * q.x) / max(length(p) * length(q) * l, 0.01);
    let m = k * len / 2.4;
    return Koi(b, v / l, k / sqrt(sqrt(1.0 + m * m * m * m)));
}
// a point in a koi's own frame: .x from the nose (0) to the root of the tail (0.86) and on into it,
// .y across the bent, beating spine in px, .z the turn of the spine there
fn body_at(d: vec2<f32>, k: Koi, len: f32, ph: f32, beat: f32) -> vec3<f32> {
    let q = loc(d, k.dir);
    let sg = select(-1.0, 1.0, k.bend >= 0.0);
    let ra = 1.0 / max(abs(k.bend), 0.0002);
    let e = vec2<f32>(q.x, ra - q.y * sg);
    let an = atan2(e.x, e.y);
    let u = 0.5 - ra * an / len;
    let uc = clamp(u, 0.0, 1.35);
    let am = len * beat * (0.10 * (0.25 - uc) * (0.25 - uc) + 0.055 * uc * uc);
    let y = (ra - length(e)) * sg - am * sin(ph - uc * 4.6);
    return vec3<f32>(u, y, an * sg);
}
fn half_w(u: f32) -> f32 {
    let x = clamp(u / 0.34, 0.0, 1.0);
    let front = pow(x * (2.0 - x), 0.62);
    let back = mix(1.0, 0.24, smoothstep(0.32, 0.96, u));
    return 0.122 * front * back;
}
// a fin as a fan of rays from its root: .x distance to its edge (px), .y the angle in it (-1..1), .z out along it
fn fan(p: vec2<f32>, mid: f32, spread: f32, r: f32) -> vec3<f32> {
    let l = length(p) + 0.001;
    let a = (atan2(p.y, p.x) - mid) / spread;
    let rr = r * (1.0 - 0.42 * a * a + 0.03 * sin(a * 17.0));
    return vec3<f32>(max(l - rr, (abs(a) - 1.0) * spread * l), a, l / r);
}
const GRAIN = array<vec3<f32>, 5>(vec3<f32>(1.0, 1.0, 0.0), vec3<f32>(2.7, 2.7, 9.0), vec3<f32>(1.5, 1.7, 31.0), vec3<f32>(4.0, 4.0, 3.0), vec3<f32>(1.0, 1.0, 0.0));
// skin by kind; .w how strongly the scales show
fn skin(kind: i32, u: f32, v: f32, seed: f32, e: f32) -> vec4<f32> {
    let white = vec3<f32>(1.0, 0.965, 0.89);
    let red = vec3<f32>(0.95, 0.17, 0.03);
    let black = vec3<f32>(0.035, 0.04, 0.055);
    let q = vec2<f32>(u * 5.2 + seed * 7.3, v * 0.95 + seed * 3.1);
    // two sizes of red, two of black, the small spots: all from one loop
    var h = array<f32, 5>(0.0, 0.0, 0.0, 0.0, 0.0);
    for (var i = 0; i < lim(5); i++) {
        let g = GRAIN[i];
        h[i] = vnoise(select(q * g.xy + g.z, vec2<f32>(u * 17.0 + seed * 5.0, v * 2.3 + seed), i == 4));
    }
    let n = 0.72 * h[0] + 0.28 * h[1];
    let m = 0.7 * h[2] + 0.3 * h[3];
    let hi = smoothstep(0.46 - e, 0.46 + e, n) * smoothstep(0.93, 0.84, u) * smoothstep(0.045, 0.07, u);
    var c = mix(white, red * (0.9 + 0.25 * n), hi);
    var net_of = 0.55;
    if (kind == 1) { c = mix(c, black, max(smoothstep(0.51 - e, 0.51 + e, m), smoothstep(0.05, 0.0, abs(u - 0.13 - 0.12 * v)))); }
    if (kind == 2) { c = mix(c, black, smoothstep(0.73 - 2.0 * e, 0.73 + 2.0 * e, h[4]) * smoothstep(0.2, 0.26, u)); }
    if (kind == 3) { c = mix(vec3<f32>(0.98, 0.66, 0.16), vec3<f32>(0.80, 0.42, 0.06), smoothstep(0.2, 1.0, abs(v))); net_of = 0.9; }
    if (kind == 4) {
        c = mix(vec3<f32>(0.30, 0.43, 0.56), vec3<f32>(0.62, 0.70, 0.74), smoothstep(0.24, 0.12, u));
        c = mix(c, red, smoothstep(0.62, 0.86, abs(v) + 0.2 * (n - 0.5)));
        net_of = 1.5;
    }
    if (kind == 5) { c = mix(vec3<f32>(0.46, 0.27, 0.11), vec3<f32>(0.64, 0.42, 0.20), n); net_of = 1.4; }
    return vec4<f32>(c, net_of);
}
// one koi at a point of its frame, premultiplied. `ax` the spine's direction there in the world (towards
// the head), `deep` 0 at the surface .. 1 at the ground, `lit` the net of light on it
fn koi(b: vec3<f32>, ax: vec2<f32>, len: f32, kind: i32, seed: f32, ph: f32, deep: f32, lit: f32) -> vec4<f32> {
    let u = b.x;
    let y = b.y;
    let ay = abs(y);
    let blur = 0.75 + 1.6 * deep;
    var o = vec4<f32>(0.0);
    var fin = vec3<f32>(0.90, 0.86, 0.78);
    if (kind == 1) { fin = vec3<f32>(0.62, 0.62, 0.62); }
    if (kind == 3) { fin = vec3<f32>(1.0, 0.70, 0.24); }
    if (kind == 4) { fin = vec3<f32>(0.80, 0.50, 0.38); }
    if (kind == 5) { fin = vec3<f32>(0.62, 0.42, 0.22); }
    let x = u * len;
    // the tail: two long lobes of rays, thin as wet silk towards the tips
    let tp = vec2<f32>(x - 0.83 * len, ay);
    let tl = length(tp) + 0.001;
    let ta = atan2(tp.y, tp.x);
    let tr = len * (0.20 + 0.25 * smoothstep(0.02, 0.36, ta) - 0.16 * smoothstep(0.36, 0.62, ta) + 0.008 * sin(ta * 60.0));
    let td = max(tl - tr, (ta - 0.60) * tl);
    if (td < 3.0 && tp.x > -1.0) {
        let rays = 0.74 + 0.26 * sin(ta * 64.0 + 0.6 * sin(tl * 0.12));
        let thin = mix(0.80, 0.20, smoothstep(0.10, 1.0, tl / tr));
        let edge = 0.25 * soft(abs(td + 1.0), 1.1);
        o = ink(fin * (0.62 + 0.38 * rays) * (0.85 + 0.5 * lit), soft(td, blur) * clamp(thin * (0.42 + 0.55 * rays) + edge, 0.0, 1.0));
    }
    // the breast fins row, the belly fins follow
    let side = select(-1.0, 1.0, y > 0.0);
    let f1 = fan(vec2<f32>(x - 0.235 * len, ay - 0.085 * len), 0.86 + 0.22 * sin(ph * 0.5 + side * 0.7), 0.56, 0.205 * len);
    let f2 = fan(vec2<f32>(x - 0.54 * len, ay - 0.06 * len), 0.50 + 0.12 * sin(ph * 0.5 + 2.0), 0.42, 0.125 * len);
    let near1 = step(f1.x, f2.x);
    let fv = mix(f2, f1, near1);
    if (fv.x < 3.0) {
        let rays = 0.70 + 0.30 * sin(fv.y * mix(9.0, 17.0, near1));
        let a = soft(fv.x, blur) * clamp(mix(0.80, 0.24, smoothstep(0.1, 1.0, fv.z)) * (0.42 + 0.55 * rays) + 0.25 * soft(abs(fv.x + 1.0), 1.1), 0.0, 1.0);
        o = over_(ink(fin * (0.62 + 0.38 * rays) * (0.85 + 0.5 * lit), a), o);
    }
    // whiskers
    if (u < 0.08 && len > 70.0) {
        let wd = seg(vec2<f32>(x, ay), vec2<f32>(0.03, 0.045) * len, vec2<f32>(-0.025, 0.075) * len);
        o = over_(ink(fin * 0.75, 0.7 * soft(wd - 0.3, 0.7)), o);
    }
    let hw = max(half_w(u) * len, 0.3);
    let d = max(ay - hw, max(-x, (u - 0.9) * len)) * mix(0.62, 1.0, smoothstep(0.0, 0.14, u));
    if (d < blur) {
        let v = clamp(y / hw, -1.0, 1.0);
        let z = sqrt(max(1.0 - v * v, 0.0));
        let sw = vec2<f32>(-ax.y, ax.x);
        var n = vec3<f32>(sw * v * 0.92 + ax * 0.75 * smoothstep(0.17, 0.0, u) - ax * 0.12 * smoothstep(0.4, 0.9, u), z + 0.12);
        let sk = skin(kind, u, v, seed, 3.0 / len);
        var c = sk.rgb;
        // scales: rows of overlapping rounds wrapped over the back, each lit on its free edge
        let on = smoothstep(0.215, 0.26, u - 0.03 * v * v) * smoothstep(1.0, 0.75, abs(v)) * sk.w * smoothstep(40.0, 90.0, len);
        if (on > 0.01) {
            let ss = max(len * 0.034, 3.0);
            let g = vec2<f32>(x / ss, asin(v * 0.98) * 0.122 * len / ss * 1.25);
            let row = floor(g.y);
            let cell = vec2<f32>(fract(g.x + 0.5 * (row - 2.0 * floor(row * 0.5))), fract(g.y)) - vec2<f32>(0.25, 0.5);
            let r = length(cell * vec2<f32>(1.0, 1.25));
            let lip = smoothstep(0.40, 0.62, r);
            c *= 1.0 - 0.42 * on * lip;
            c += c * 0.30 * on * smoothstep(0.55, 0.30, r) * smoothstep(-0.1, 0.4, cell.x);
            n += vec3<f32>(-ax * cell.x * 0.35 * on, 0.0);
        }
        // the plates of the head, the gill's edge, the mouth
        c *= 1.0 - 0.38 * soft(abs(u - 0.205 - 0.035 * (1.0 - v * v)) * len - 0.4, 0.9) * smoothstep(0.25, 0.6, abs(v));
        c *= 1.0 - 0.35 * smoothstep(0.03, 0.0, u);
        n = normalize(n);
        let dif = max(dot(n, SUN), 0.0);
        let sp = max(dot(n, HALF), 0.0);
        let sheen = pow(sp, 14.0);
        let wet = pow(sp, 90.0);
        c = c * (vec3<f32>(0.16, 0.22, 0.25) + vec3<f32>(1.0, 0.95, 0.84) * dif * (0.78 + 1.0 * lit));
        c += vec3<f32>(0.72, 0.84, 0.86) * (0.13 * sheen + 0.55 * wet) * (1.0 - 0.8 * deep) * (0.6 + 0.6 * lit);
        if (kind == 3) { c += vec3<f32>(1.0, 0.75, 0.32) * 0.28 * sheen * (1.0 - deep); }
        // the back fin, folded by the water to one side
        let fu = clamp((u - 0.34) / 0.34, 0.0, 1.0);
        let lean = len * 0.028 * sin(ph - 2.2) * fu;
        let bd = abs(y - lean) - len * 0.021 * sin(fu * 3.14159);
        if (fu > 0.0 && fu < 1.0) {
            c = mix(c, c * 0.55, 0.45 * soft(bd - 0.5 - 0.008 * len, 1.6));
            c = mix(c, mix(sk.rgb, fin, 0.5) * (0.72 + 0.10 * sin(x * 1.25)) * (0.45 + 0.75 * dif), 0.7 * soft(bd, 0.9));
        }
        // eyes
        let ed = length(vec2<f32>(x - 0.105 * len, ay - 0.068 * len)) - max(0.0155 * len, 0.9);
        c = mix(c, vec3<f32>(0.70, 0.55, 0.25) * dif, 0.7 * soft(ed - 0.8, 0.7));
        c = mix(c, vec3<f32>(0.01, 0.012, 0.015), soft(ed, 0.6));
        o = over_(ink(c, soft(d, blur)), o);
    }
    return o;
}

// --- lily pads and water lilies
// a pad with its middle at the origin of p, radius r, its slit turned by a, `sd` its own number (never the time); premultiplied
fn pad(p: vec2<f32>, r: f32, a: f32, sd: f32, age: f32, tilt: vec2<f32>) -> vec4<f32> {
    let x = unit(a);
    let q = loc(p, x);
    let l = length(q) + 0.001;
    let an = atan2(q.y, q.x);
    let ro = r * (1.0 + 0.022 * sin(an * 3.0 + sd * 5.0) + 0.012 * sin(an * 8.0 + sd));
    var d = l - ro;
    if (q.x > -2.0) { d = max(d, 0.6 + 0.085 * q.x + 0.0035 * q.x * q.x - abs(q.y)); }
    if (d > 1.0) { return vec4<f32>(0.0); }
    let e = l / ro;
    let out = p / l;
    let tang = vec2<f32>(-out.y, out.x);
    // veins: thirteen from the middle, each forking on its way out; the leaf swells between them
    let cw = l * TAU / 13.0;
    let s = fract(an * 13.0 / TAU + 0.5 + 0.10 * sin(l * 0.16 + sd)) - 0.5;
    let fork = 0.25 * smoothstep(0.38, 0.95, e);
    let vd = abs(abs(s) - fork) * cw;
    let vein = soft(vd - 0.25 * (1.0 - e), 0.9) * smoothstep(1.5, 5.0, l);
    let rib = select(-1.0, 1.0, s > 0.0) * sin((abs(s) - fork) * TAU) * 0.22 * smoothstep(0.1, 0.4, e);
    let up = smoothstep(-0.17 * r, -1.2, d);
    var n = vec3<f32>(-out * (0.95 * up - 0.10 * e) + tang * rib + tilt, 1.0);
    let mott = vnoise(q * 0.16 + sd * 9.0) * 0.6 + vnoise(q * 0.5 + sd * 5.0) * 0.4;
    n = vec3<f32>(n.xy + (mott - 0.5) * 0.25, 1.0);
    n = normalize(n);
    let dif = max(dot(n, SUN), 0.0);
    var c = mix(vec3<f32>(0.055, 0.20, 0.075), vec3<f32>(0.17, 0.36, 0.09), 0.25 + 0.5 * e * e + 0.5 * (mott - 0.5));
    c = mix(c, vec3<f32>(0.46, 0.33, 0.08), age * smoothstep(0.35, 1.0, e + 0.5 * (mott - 0.5)));
    c = mix(c, vec3<f32>(0.36, 0.50, 0.20), 0.42 * vein);
    c *= vec3<f32>(0.20, 0.26, 0.28) + vec3<f32>(1.25, 1.18, 0.98) * dif;
    // the sky on its wax
    let sp = max(dot(n, HALF), 0.0);
    c += vec3<f32>(0.50, 0.66, 0.68) * (0.12 * pow(sp, 10.0) + 0.24 * pow(sp, 60.0)) * (0.55 + 0.7 * mott);
    // the rim's edge: thick, red below, catching the light on the far side
    let lee = dot(out, SUN.xy);
    c = mix(c, vec3<f32>(0.40, 0.13, 0.10) * (0.55 + 0.6 * dif), 0.75 * soft(-d - 1.1, 0.8) * smoothstep(0.25, -0.35, lee) + 0.35 * soft(-d - 0.8, 0.7));
    c += vec3<f32>(0.42, 0.52, 0.30) * 0.55 * soft(abs(d + 2.3) - 0.3, 0.9) * smoothstep(-0.1, -0.6, lee);
    // drops: a dark lens, the light gathered on its lower side, one bright point above
    for (var k = 0; k < lim(4); k++) {
        let h = hash(vec2<f32>(f32(k) + 1.3, sd * 17.0));
        let rd = r * 0.045 + 1.5 * hash(vec2<f32>(sd * 31.0, f32(k)));
        let dp = q - unit(1.0 + f32(k) * 1.35 + h) * r * (0.28 + 0.45 * h);
        let dw = vec2<f32>(dp.x * x.x - dp.y * x.y, dp.x * x.y + dp.y * x.x);
        c *= 1.0 - 0.45 * soft(length(dw - vec2<f32>(0.9, 1.1)) - rd, 1.0);
        let dd = length(dw) - rd;
        if (dd < 1.0) {
            let k2 = dot(dw / rd, SUN.xy * 1.35);
            var w = c * 0.75 + vec3<f32>(0.42, 0.56, 0.36) * smoothstep(0.1, -0.9, k2) * 0.75;
            w += vec3<f32>(0.95, 1.0, 1.0) * soft(length(dw - SUN.xy * rd * 0.75) - rd * 0.12, 0.7);
            c = mix(c, w, aa(dd));
        }
    }
    return ink(c, aa(d));
}
// a water lily open towards the viewer: three crowns of pointed, hollow petals and a heart of gold
fn lily(p: vec2<f32>, r: f32, tint: vec3<f32>, turn: f32) -> vec4<f32> {
    let l = length(p) + 0.001;
    if (l > r * 1.1) { return vec4<f32>(0.0); }
    var o = vec4<f32>(0.0);
    for (var i = 0; i < lim(4); i++) {
        let fi = f32(i);
        let cnt = 9.0 - fi;
        let len = r * (1.0 - 0.19 * fi);
        let sec = TAU / cnt;
        let an = atan2(p.y, p.x) - turn - fi * 0.37;
        let id = floor(an / sec + 0.5);
        let ca = id * sec + turn + fi * 0.37;
        let h = 0.5 + 0.5 * sin(floor(ca * 3.0) * 2.3 + fi * 4.0);
        let ux = unit(ca);
        let q = loc(p, ux);
        let ln = len * (0.92 + 0.12 * h);
        let s = clamp(q.x / ln, 0.0, 1.0);
        let wd = ln * 0.31 * pow(max(sin(3.14159 * pow(s, 1.22)), 0.0), 0.72) + 0.05;
        let d = max(abs(q.y) - wd, q.x - ln);
        let v = clamp(q.y / wd, -1.0, 1.0);
        // hollow like a spoon: the side away from the lamp catches it
        let sw = vec2<f32>(-ux.y, ux.x);
        let n = normalize(vec3<f32>(-sw * v * 0.65 - ux * (0.55 + 0.16 * fi) * (0.3 + s), 1.0));
        let dif = max(dot(n, SUN), 0.0);
        var c = mix(vec3<f32>(0.98, 0.95, 0.90), tint, smoothstep(0.05, 0.85, s) * (0.95 - 0.16 * fi));
        c *= vec3<f32>(0.47, 0.48, 0.53) + vec3<f32>(0.88, 0.85, 0.76) * dif;
        c *= 1.0 - 0.13 * soft(abs(q.y) - 0.1, 0.8) * smoothstep(1.0, 0.4, s);
        c *= 0.62 + 0.38 * smoothstep(0.12, 0.62, s + 0.06 * fi);
        c *= 1.0 - 0.30 * smoothstep(0.80, 1.0, abs(fract(an / sec + 0.5) - 0.5) * 2.0);
        // the crown above throws its shade
        let sh = soft(length(p + SUN.xy * 1.6) - len * 0.70, r * 0.16);
        c *= 1.0 - 0.28 * sh * step(fi, 2.5);
        o = over_(ink(c, aa(d)), vec4<f32>(o.rgb * (1.0 - 0.45 * soft(d - 0.8, 1.2)), o.w));
    }
    let g = atan2(p.y, p.x) * 15.0 / TAU;
    let st = length(vec2<f32>((fract(g) - 0.5) * l * TAU / 15.0, l - r * 0.21)) - r * 0.045;
    o = over_(ink(vec3<f32>(0.50, 0.24, 0.02), soft(l - r * 0.24, 1.0)), o);
    o = over_(ink(vec3<f32>(1.0, 0.76, 0.20), soft(st, 0.8)), o);
    o = over_(ink(vec3<f32>(0.98, 0.84, 0.34) * (0.75 - 0.4 * dot(p, SUN.xy) / -r), soft(l - r * 0.11, 0.8)), o);
    return o;
}
// The koi pond from above, one picture in the 480x480 world square: dark green water with a mirrored evening
// sky on it, the net of light below, eight koi of six kinds whose spines bend along their way, lily pads
// at the crossings of the grille, three water lilies, a dragonfly that goes from pad to pad.
// A press is food: rings, and the koi close a wreath round that key.
// koi: kind, length, depth (0 surface .. 1 ground), size of its round; the deep ones come first
const FISH = array<vec4<f32>, 8>(
    vec4<f32>(5.0, 112.0, 0.80, 0.62), vec4<f32>(4.0, 96.0, 0.62, 0.70), vec4<f32>(3.0, 50.0, 0.50, 0.50), vec4<f32>(2.0, 104.0, 0.36, 0.66),
    vec4<f32>(0.0, 54.0, 0.28, 0.42), vec4<f32>(1.0, 126.0, 0.18, 0.60), vec4<f32>(3.0, 122.0, 0.08, 0.72), vec4<f32>(0.0, 138.0, 0.0, 0.58),
);
// their rounds: turns in two hours of the round, of its breathing, of its middle; the start
const WAY = array<vec4<f32>, 8>(
    vec4<f32>(97.0, 61.0, -41.0, 0.6), vec4<f32>(-131.0, 83.0, 37.0, 2.9), vec4<f32>(191.0, 113.0, -59.0, 4.4), vec4<f32>(-113.0, 71.0, 47.0, 5.6),
    vec4<f32>(-203.0, 127.0, 67.0, 1.4), vec4<f32>(103.0, 79.0, -53.0, 3.6), vec4<f32>(-109.0, 67.0, 43.0, 1.0), vec4<f32>(107.0, 73.0, -31.0, 5.2),
);
// pads: middle, radius, slit
const PADS = array<vec4<f32>, 15>(
    vec4<f32>(92.0, 189.0, 37.0, 0.5), vec4<f32>(131.0, 207.0, 14.0, 3.9), vec4<f32>(391.0, 293.0, 38.0, 3.6), vec4<f32>(362.0, 262.0, 15.0, 1.0),
    vec4<f32>(190.0, 291.0, 31.0, 2.3), vec4<f32>(287.0, 104.0, 30.0, 1.9), vec4<f32>(479.0, 168.0, 35.0, 2.6), vec4<f32>(6.0, 303.0, 37.0, 5.6),
    vec4<f32>(296.0, 380.0, 33.0, 4.9), vec4<f32>(322.0, 194.0, 13.0, 5.4), vec4<f32>(108.0, 66.0, 36.0, 0.9), vec4<f32>(372.0, 432.0, 38.0, 3.9),
    vec4<f32>(186.0, 470.0, 33.0, 5.0), vec4<f32>(292.0, 14.0, 34.0, 1.3), vec4<f32>(106.0, 384.0, 24.0, 0.2),
);
const BLOOM = array<vec4<f32>, 4>(
    vec4<f32>(212.0, 311.0, 19.0, 0.0), vec4<f32>(308.0, 112.0, 19.0, 1.0), vec4<f32>(69.0, 212.0, 19.0, 1.0), vec4<f32>(370.0, 408.0, 19.0, 0.0),
);
const REST = array<vec2<f32>, 7>(
    vec2<f32>(269.0, 213.0), vec2<f32>(362.0, 262.0), vec2<f32>(210.0, 167.0), vec2<f32>(311.0, 314.0), vec2<f32>(168.0, 268.0), vec2<f32>(368.0, 168.0), vec2<f32>(112.0, 312.0),
);
fn way(j: i32, t: f32) -> vec2<f32> {
    let T = wrap(t);
    let k = WAY[j];
    let h = view_size() * 0.5;
    let fj = f32(j);
    let r = FISH[j].w + 0.20 * sin(cyc(T, k.y) + fj * 2.1);
    let c = 0.20 * unit(cyc(T, k.z) + fj * 1.9) + 0.04 * unit(cyc(T, k.x * 3.0) + fj);
    var p = vec2<f32>(240.0) + h * (c + r * unit(cyc(T, k.x) + k.w));
    // food: a wreath round the key, the great ones outside, the small inside; the far ones come half the way
    var sum = vec2<f32>(0.0);
    var w = 0.0;
    var free = 1.0;
    for (var i = 0; i < lim(4); i++) {
        let b = f.aux[i];
        let age = t - b.z;
        if (b.w < 0.5 || age < 0.0 || age > 6.4) { continue; }
        let at = world(b.xy);
        let far = smoothstep(150.0, 330.0, length(p - at));
        let pull = smoothstep(0.42, 2.1 + 0.8 * far, age) * (1.0 - smoothstep(3.3, 6.4, age)) * (1.0 - 0.5 * far);
        let big = step(70.0, FISH[j].y);
        let a = fj * mix(3.14, 1.10, big) + age * mix(0.95, 0.52, big);
        let o = at + unit(a) * mix(26.0, select(49.0, 70.0, j % 2 == 0), big);
        sum += o * pull;
        w += pull;
        free *= 1.0 - pull;
    }
    if (w > 0.0001) { p = mix(p, sum / w, 1.0 - free); }
    return p;
}
fn dragonfly(q: vec2<f32>, fly: f32, T: f32) -> vec4<f32> {
    if (length(q) > 34.0) { return vec4<f32>(0.0); }
    let ay = abs(q.y);
    var o = vec4<f32>(0.0);
    let beat = (0.05 + 0.10 * fly) * sin(cyc(T, 9000.0));
    for (var i = 0; i < lim(2); i++) {
        let hind = f32(i);
        let a = mix(1.40, 1.86, hind) + beat * (1.0 - 2.0 * hind);
        let ln = mix(27.0, 25.0, hind);
        let w = loc(vec2<f32>(q.x - 3.5 + 4.5 * hind, ay - 1.0), unit(a));
        let s = clamp(w.x / ln, 0.0, 1.0);
        let wd = mix(2.7, 3.5, hind) * pow(s + 0.02, 0.45) * pow(1.0 - s, 0.28) + 0.2;
        let d = max(abs(w.y) - wd, max(-w.x, w.x - ln));
        if (d > 1.5) { continue; }
        let cells = 0.5 + 0.5 * sin(w.x * 2.1) * sin(w.y * 2.6);
        var c = mix(vec3<f32>(0.62, 0.86, 0.92), vec3<f32>(0.98, 0.86, 0.66), s) * (0.75 + 0.35 * cells);
        var al = 0.34 + 0.12 * cells + 0.42 * soft(abs(d + 0.4) - 0.1, 0.7);
        let spot = soft(length((w - vec2<f32>(ln * 0.86, -wd * 0.4 * (1.0 - 2.0 * hind))) / vec2<f32>(2.0, 0.9)) - 1.0, 0.5);
        c = mix(c, vec3<f32>(0.05, 0.04, 0.05), spot);
        al = max(al, spot * 0.9);
        o = over_(ink(c, al * aa(d) * (1.0 - 0.35 * fly)), o);
    }
    // the body: a long ringed tail, a strong chest, two great eyes
    let s = clamp((-q.x - 2.0) / 25.0, 0.0, 1.0);
    let tw = 1.25 + 0.55 * smoothstep(0.6, 0.9, s) - 0.35 * sin(s * 3.14);
    let dt = max(ay - tw, max(q.x + 2.0, -q.x - 27.0));
    let dc = (length((q - vec2<f32>(1.5, 0.0)) / vec2<f32>(5.2, 3.0)) - 1.0) * 3.0;
    let dh = length(vec2<f32>(q.x - 7.6, ay - 1.45)) - 1.75;
    let v = q.y / 2.6;
    var c = mix(vec3<f32>(0.05, 0.55, 0.78), vec3<f32>(0.02, 0.05, 0.08), smoothstep(0.62, 0.85, fract(s * 7.0)));
    c = mix(c, vec3<f32>(0.08, 0.40, 0.42) * (0.8 + 0.4 * sin(q.x * 1.6)), aa(dc));
    c = c * (0.75 + 0.45 * sqrt(max(1.0 - v * v, 0.0))) + vec3<f32>(0.5, 0.65, 0.7) * soft(abs(q.y + 0.6) - 0.1, 0.6) * 0.6;
    o = over_(ink(c, aa(min(dt, dc))), o);
    let ec = vec3<f32>(0.42, 0.13, 0.06) + vec3<f32>(0.9, 0.8, 0.7) * soft(length(vec2<f32>(q.x - 8.2, ay - 1.7)) - 0.4, 0.6);
    return over_(ink(ec, aa(dh)), o);
}

// where the fish are this moment: worked out by one pixel for its 256 neighbours
var<workgroup> at3: array<vec2<f32>, 24>;
var<workgroup> ks: array<Koi, 8>;
@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) li: u32) {
    let t = f.time;
    if (li == 0u) {
        for (var j = 0; j < lim(24); j++) { at3[j] = way(j / 3, t + 0.4 * f32(j % 3 - 1)); }
        for (var j = 0; j < lim(8); j++) { ks[j] = pose(at3[j * 3], at3[j * 3 + 1], at3[j * 3 + 2], FISH[j].y); }
    }
    workgroupBarrier();
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let pp = vec2<f32>(f32(id.x), f32(id.y)) + 0.5;
    let w = world(pp);
    let T = wrap(t);
    // how near the middle of a key: there everything keeps quiet
    let kc = abs(vec2<f32>(pp.x - 40.0 - 100.0 * clamp(round((pp.x - 40.0) / 100.0), 0.0, 4.0), pp.y - 37.0 - 99.0 * clamp(round((pp.y - 37.0) / 99.0), 0.0, 2.0)));
    let kd = length(max(kc - vec2<f32>(12.0), vec2<f32>(0.0)));
    let calm = (1.0 - smoothstep(6.0, 27.0, kd)) * filled(pp);

    // --- the surface: its slope from the wind, the food's rings, the backs that part it
    var g = swell(w, T) * mix(1.0, 0.28, calm);
    var splash = 0.0;
    var push = vec2<f32>(0.0);
    for (var i = 0; i < lim(4); i++) {
        let b = f.aux[i];
        let age = t - b.z;
        if (b.w < 0.5 || age < 0.0 || age > 4.0) { continue; }
        let at = world(b.xy);
        push += ring(w, at, age, 46.0, 3.4) * 2.4 + ring(w, at, age - 0.45, 40.0, 2.8) * 1.5;
        splash += exp(-pow(length(w - at) / 26.0, 2.0)) * smoothstep(0.0, 0.08, age) * exp(-age * 3.2);
    }
    for (var j = 5; j < lim(8); j++) {
        let q = loc(w - ks[j].at, ks[j].dir);
        let L = FISH[j].y;
        let back = L * 0.46 - q.x;
        let e = abs(q.y) - 0.40 * back - 3.0;
        push += vec2<f32>(-ks[j].dir.y, ks[j].dir.x) * sign(q.y) * cos(e * 0.42) * exp(-e * e / 60.0) * smoothstep(-6.0, 10.0, back) * smoothstep(L * 1.0, L * 0.2, back) * 0.85 * (1.0 - 4.0 * FISH[j].z);
    }
    g += push;

    // --- below: soft dark ground, a shallower bank, sunken weed, the net of light
    let u = w + g * 2.1;
    let bank = 0.5 * soft_noise(u * 0.0085 + 11.0) + 0.5 * soft_noise(vec2<f32>(u.x * 0.6 + u.y * 0.8, u.y * 0.6 - u.x * 0.8) * 0.011 + 3.0);
    let silt = fbm3(u * 0.045 + 7.0);
    var c = mix(vec3<f32>(0.004, 0.042, 0.058), vec3<f32>(0.026, 0.150, 0.112), smoothstep(0.25, 0.85, bank));
    c *= 0.62 + 0.75 * silt;
    let weed = soft_noise(vec2<f32>(u.x * 0.030 + 2.2 * soft_noise(u * 0.02), u.y * 0.030) * vec2<f32>(1.0, 1.0) + 60.0);
    let blades = 0.5 + 0.5 * sin(u.x * 0.55 + u.y * 0.21 + 5.0 * soft_noise(u * 0.035 + 0.6 * unit(cyc(T, 610.0))));
    c = mix(c, vec3<f32>(0.020, 0.115, 0.050) * (0.65 + 0.4 * blades), 0.45 * smoothstep(0.56, 0.78, weed));
    let lit = net(u, T) * mix(1.0, 0.40, calm);
    let shaft = 0.35 + 0.65 * smoothstep(0.3, 0.7, soft_noise(w * 0.011 + 0.4 * unit(cyc(T, 140.0)) + 5.0));
    c += vec3<f32>(0.148, 0.305, 0.204) * lit * shaft * (0.5 + 0.7 * bank);
    // shadows on the ground: far from the deep water's surface swimmers, close under the deep ones
    for (var j = 0; j < lim(8); j++) {
        let F = FISH[j];
        let h = 1.0 - F.z;
        let p = u - ks[j].at - vec2<f32>(9.0, 13.0) * (0.35 + 1.25 * h);
        if (dot(p, p) > F.y * F.y * 0.62) { continue; }
        let b = body_at(p, ks[j], F.y, cyc(T, 1000.0 - F.y * 4.0) + f32(j) * 1.7, 1.0);
        let tail = 0.12 * smoothstep(0.86, 1.02, b.x) * smoothstep(1.24, 1.05, b.x);
        let hw = (half_w(clamp(b.x, 0.0, 1.0)) + tail) * F.y;
        let d = max(abs(b.y) - hw, max(-b.x, b.x - 1.2) * F.y);
        c *= 1.0 - 0.66 * soft(d, 3.0 + 6.0 * h);
    }
    // --- the koi, deep ones first
    for (var j = 0; j < lim(8); j++) {
        let F = FISH[j];
        let p = w + g * (0.5 + 1.5 * F.z) - ks[j].at;
        if (dot(p, p) > F.y * F.y * 0.66) { continue; }
        let ph = cyc(T, 1000.0 - F.y * 4.0) + f32(j) * 1.7;
        let b = body_at(p, ks[j], F.y, ph, 1.0);
        if (b.x < -0.08 || b.x > 1.34 || abs(b.y) > F.y * 0.36) { continue; }
        let ca = cos(b.z);
        let sa = sin(b.z);
        let d = ks[j].dir;
        let k = koi(b, vec2<f32>(d.x * ca - d.y * sa, d.x * sa + d.y * ca), F.y, i32(F.x), f32(j) + 0.37, ph, F.z, lit * shaft);
        let murk = 1.0 - exp(-1.55 * F.z);
        let body = mix(k.rgb, vec3<f32>(0.010, 0.066, 0.070) * k.w, murk);
        c = body + c * (1.0 - k.w * (1.0 - 0.25 * F.z));
    }
    // --- the shade of the pads and flowers on all that is below
    var shade = 0.0;
    for (var i = 0; i < lim(15); i++) {
        let P = PADS[i];
        shade = max(shade, soft(length(w + g * 1.2 - P.xy - vec2<f32>(7.0, 10.0)) - P.z, 6.0));
    }
    c *= 1.0 - 0.62 * shade;
    // --- the mirror: sky between dark crowns, broken by the slopes; glints where a slope meets the sun
    let m = w + g * 13.0;
    let s = sky(m, T);
    c = mix(c, vec3<f32>(0.32, 0.53, 0.62), s * 0.25 * mix(1.0, 0.78, calm));
    c *= 1.0 - 0.18 * (1.0 - s);
    let tilt = dot(g, SUN.xy);
    c += vec3<f32>(0.60, 0.78, 0.78) * (0.10 * smoothstep(0.42, 1.15, tilt) * (0.35 + s) + 0.6 * smoothstep(0.80, 1.35, tilt) * (0.25 + 0.75 * s)) * mix(1.0, 0.3, calm);
    let pt = dot(push, SUN.xy);
    c += vec3<f32>(0.50, 0.72, 0.70) * 0.34 * smoothstep(0.12, 1.3, pt);
    c *= 1.0 - 0.35 * smoothstep(0.1, 1.2, -pt);
    c += vec3<f32>(0.35, 0.50, 0.46) * splash;

    // --- food: floating grains, eaten one after another
    for (var i = 0; i < lim(4); i++) {
        let b = f.aux[i];
        let age = t - b.z;
        if (b.w < 0.5 || age < 0.0 || age > 4.5) { continue; }
        let at = world(b.xy);
        if (length(w - at) > 48.0) { continue; }
        for (var k = 0; k < lim(11); k++) {
            let h = hash(vec2<f32>(f32(k) + 0.7, floor(b.x) + 3.0));
            let o = unit(f32(k) * 2.4 + h) * (12.0 + 24.0 * h) * (1.0 - exp(-age * 5.0)) + g * 1.6;
            let on = smoothstep(0.02 * f32(k), 0.02 * f32(k) + 0.06, age) * (1.0 - smoothstep(0.0, 0.25, age - 1.7 - 0.24 * f32(k)));
            let q = w - at - o;
            c *= 1.0 - 0.45 * on * soft(length(q - vec2<f32>(1.5, 2.0)) - 1.6, 1.3);
            let n = clamp(dot(q, SUN.xy) / 2.0, -1.0, 1.0);
            c = mix(c, vec3<f32>(0.62, 0.36, 0.13) * (0.9 + 0.6 * n), on * aa(length(q) - 2.0));
        }
    }
    // --- pads and water lilies ride on the slope under them
    for (var i = 0; i < lim(15); i++) {
        let P = PADS[i];
        let d0 = w - P.xy;
        if (dot(d0, d0) > (P.z + 7.0) * (P.z + 7.0)) { continue; }
        let fi = f32(i);
        var rock = 0.10 * vec2<f32>(sin(cyc(T, 960.0) + fi * 2.0), cos(cyc(T, 780.0) + fi));
        for (var k = 0; k < lim(4); k++) {
            let b = f.aux[k];
            if (b.w < 0.5) { continue; }
            rock += ring(P.xy, world(b.xy), t - b.z, 46.0, 3.4) * 0.75;
        }
        for (var k = 5; k < lim(8); k++) {
            let dk = P.xy - ks[k].at;
            rock += normalize(dk + 0.01) * 0.22 * exp(-dot(dk, dk) / 1400.0);
        }
        let p = d0 - rock * 3.2;
        // the water climbs a little at its edge
        c += vec3<f32>(0.14, 0.24, 0.22) * soft(abs(length(p) - P.z - 1.4) - 0.2, 1.2) * (0.35 + 0.5 * s);
        let k = pad(p, P.z, P.w + 0.05 * sin(cyc(T, 330.0) + fi), P.w, hash(vec2<f32>(fi, 4.0)) * 0.75, rock * 0.55);
        c = k.rgb + c * (1.0 - k.w);
    }
    for (var i = 0; i < lim(4); i++) {
        let B = BLOOM[i];
        let p = w - B.xy - 0.9 * vec2<f32>(sin(cyc(T, 960.0) + f32(i) * 2.0), cos(cyc(T, 780.0) + f32(i)));
        if (dot(p, p) > 1100.0) { continue; }
        c *= 1.0 - 0.55 * soft(length(p - vec2<f32>(4.0, 6.0)) - B.z * 0.80, 4.5);
        let k = lily(p, B.z, mix(vec3<f32>(0.93, 0.30, 0.50), vec3<f32>(0.99, 0.86, 0.80), B.w), f32(i) * 1.3);
        c = k.rgb + c * (1.0 - k.w);
    }
    // --- the dragonfly: some seconds here, then a dart to another place
    {
        // 798 stays in the two hours, a whole number of rounds of the seven places
        let n = min(floor(T / 9.0225564), 797.0);
        let x = T - n * 9.0225564;
        let i1 = i32(n) % 7;
        let a = REST[(i1 * 3) % 7];
        let b = REST[((i1 + 1) * 3) % 7];
        let z = REST[((i1 + 6) * 3) % 7];
        let go = smoothstep(6.6, 8.8, x);
        let h0 = normalize(a - z);
        let h1 = normalize(b - a);
        let turn = smoothstep(5.2, 6.6, x);
        let a0 = atan2(h0.y, h0.x);
        var da = atan2(h1.y, h1.x) - a0;
        da -= TAU * round(da / TAU);
        let dir = unit(a0 + da * turn + 0.05 * sin(cyc(T, 2100.0)));
        let fly = smoothstep(5.0, 6.4, x) * (1.0 - smoothstep(8.6, 9.0, x));
        var at = mix(a, b, go) + vec2<f32>(sin(cyc(T, 1700.0)), cos(cyc(T, 1300.0))) * (0.5 + 1.6 * fly);
        // a press near it frightens it up for a moment
        for (var i = 0; i < lim(4); i++) {
            let e = f.aux[i];
            let age = t - e.z;
            if (e.w < 0.5 || age < 0.0 || age > 3.0) { continue; }
            let away = at - world(e.xy);
            at += normalize(away + vec2<f32>(0.1, 0.2)) * 34.0 * exp(-dot(away, away) / 6000.0) * smoothstep(0.0, 0.3, age) * (1.0 - smoothstep(1.2, 3.0, age));
        }
        let hi = 0.35 + 0.65 * fly;
        for (var i = 0; i < lim(2); i++) {
            let under_it = f32(1 - i);
            let k = dragonfly(loc(w - at - vec2<f32>(6.0, 9.0) * (0.5 + 1.2 * hi) * under_it, dir), fly, T);
            c = k.rgb * (1.0 - under_it) + c * (1.0 - k.w * mix(1.0, 0.42, under_it));
        }
    }
    // --- quiet behind the icons: what is bright there bows, the dark water stays as it is
    let lu = max(luma(c), 0.001);
    let low = min(lu, 0.12 + max(lu - 0.12, 0.0) * 0.26);
    c = mix(c, mix(c * low / lu, vec3<f32>(0.018, 0.082, 0.084), 0.50), calm);
    c = select(c, 1.0 - exp(-(c - 0.7) / 0.3) * 0.3, c > vec3<f32>(0.7));
    let base = px(i32(id.x), i32(id.y)).rgb;
    c = mix(base, c, clamp(f.strength / 0.6 * 0.97, 0.0, 1.0) * (1.0 - keep_bg(base)));
    put(id.xy, c);
}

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
// The koi pond at another place, for the round dial (radius 120 round (240,136), always upright): one great
// kohaku circles just inside the rim round dark calm water, a golden one deeper across from it, a small one
// between; pads and a lily hang in from the edge, a frog sits on the largest. Food falls into the middle and
// the great koi turns in to take it.
const MID: vec2<f32> = vec2<f32>(240.0, 136.0);
const DFISH = array<vec4<f32>, 3>(vec4<f32>(3.0, 98.0, 0.55, 2.7), vec4<f32>(4.0, 60.0, 0.22, 4.5), vec4<f32>(0.0, 164.0, 0.0, 0.0));
const DPADS = array<vec4<f32>, 5>(
    vec4<f32>(-79.0, 72.0, 43.0, 5.5), vec4<f32>(92.0, -70.0, 33.0, 2.3), vec4<f32>(58.0, -97.0, 15.0, 1.1), vec4<f32>(-34.0, 107.0, 16.0, 4.4), vec4<f32>(99.0, 62.0, 21.0, 3.4),
);
fn dway(j: i32, t: f32) -> vec2<f32> {
    let T = wrap(t);
    let F = DFISH[j];
    var r = select(select(82.0, 92.0, j == 1), 88.0, j == 2) + 4.0 * sin(cyc(T, 531.0) + F.w);
    var a = cyc(T, 271.0) + F.w + select(0.35 * sin(cyc(T, 157.0) + F.w), 0.0, j == 2);
    var pull = 0.0;
    for (var i = 0; i < lim(4); i++) {
        let b = f.aux[i];
        let age = t - b.z;
        if (b.w < 0.5 || age < 0.0 || age > 5.6) { continue; }
        pull = max(pull, smoothstep(0.42, 2.0, age) * (1.0 - smoothstep(2.9, 5.6, age)));
        // one whole turn more, so that it comes out where it would have been
        a += TAU * smoothstep(0.42, 5.6, age);
    }
    r = mix(r, select(70.0, 46.0, j == 2), pull);
    return r * unit(a);
}
const LIMB = array<vec4<f32>, 7>(
    vec4<f32>(-9.0, 4.0, 0.5, 11.0), vec4<f32>(0.5, 11.5, -10.5, 10.5), vec4<f32>(-10.5, 10.5, -4.5, 15.5), vec4<f32>(-10.5, 10.5, -9.0, 17.0),
    vec4<f32>(5.0, 5.5, 7.5, 11.0), vec4<f32>(7.5, 11.0, 12.5, 11.5), vec4<f32>(7.5, 11.0, 10.5, 14.5),
);
const THICK = array<f32, 7>(3.0, 2.0, 1.1, 0.8, 1.7, 1.0, 0.8);
// a frog from above, looking along +x, about 34 px long
fn frog(q: vec2<f32>, T: f32) -> vec4<f32> {
    let ay = abs(q.y);
    let breath = 0.5 + 0.5 * sin(cyc(T, 2900.0));
    // legs: thigh and shin folded beside the body, long toes; the arms in front
    let p = vec2<f32>(q.x, ay);
    var limb = 99.0;
    for (var i = 0; i < lim(7); i++) { limb = min(limb, seg(p, LIMB[i].xy, LIMB[i].zw) - THICK[i]); }
    // the body: an egg, the snout blunt
    let x = clamp((q.x + 13.5) / 28.5, 0.0, 1.0);
    let hw = (7.6 + 0.5 * breath) * pow(max(sin(3.14159 * pow(x, 0.86)), 0.0), 0.62) * (1.0 - 0.10 * smoothstep(0.55, 0.75, x)) + 0.05;
    let d = max(ay - hw, max(-13.5 - q.x, q.x - 15.0));
    var o = vec4<f32>(0.0);
    let green = vec3<f32>(0.33, 0.62, 0.10);
    let bars = smoothstep(0.45, 0.65, vnoise(q * 0.42 + 4.0));
    if (limb < 1.0) {
        let c = mix(green * 0.80, vec3<f32>(0.13, 0.25, 0.05), 0.65 * bars) * (0.62 + 0.55 * smoothstep(0.0, -2.2, limb));
        o = ink(c, aa(limb));
    }
    if (d < 2.5) {
        let v = clamp(q.y / hw, -1.0, 1.0);
        let z = sqrt(max(1.0 - v * v, 0.0));
        var c = mix(green, vec3<f32>(0.14, 0.28, 0.05), 0.75 * smoothstep(0.60, 0.74, vnoise(q * 0.36 + 11.0)));
        c = mix(c, vec3<f32>(0.80, 0.78, 0.28), 0.85 * soft(abs(q.y) - 0.35, 0.7) * smoothstep(11.0, 6.0, q.x));
        c = mix(c, vec3<f32>(0.72, 0.66, 0.24), 0.7 * soft(abs(ay - hw * 0.66) - 0.25, 0.7) * smoothstep(5.0, 1.0, q.x));
        c *= 0.42 + 0.72 * z;
        c += vec3<f32>(0.75, 0.9, 0.75) * 0.40 * exp(-pow((q.y + 2.6) / 1.4, 2.0)) * smoothstep(-10.0, 0.0, q.x) * smoothstep(12.0, 6.0, q.x);
        o = vec4<f32>(o.rgb * (1.0 - 0.5 * soft(d - 1.0, 1.4)), o.w);
        o = over_(ink(c, aa(d)), o);
    }
    // eyes stand up beside the head; they close for a moment now and then
    let e = p - vec2<f32>(7.8, 5.0);
    let de = length(e) - 2.9;
    if (de < 1.0) {
        let shut = step(0.965, fract(T / 5.0)) ;
        var c = green * (0.9 - 0.12 * de);
        let iris = length(e - vec2<f32>(0.4, 0.5)) - 2.0;
        var ey = mix(vec3<f32>(0.95, 0.72, 0.16), vec3<f32>(0.02), soft(length((e - vec2<f32>(0.4, 0.5)) / vec2<f32>(1.5, 0.75)) - 1.0, 0.4));
        ey += vec3<f32>(0.9) * soft(length(e - vec2<f32>(-0.2, 0.0)) - 0.35, 0.5);
        c = mix(c, ey, aa(iris) * (1.0 - shut));
        o = over_(ink(c, aa(de)), o);
    }
    return o;
}
@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let w = vec2<f32>(f32(id.x), f32(id.y)) + 0.5 - MID;
    let rr = length(w);
    if (rr > 121.0) { put(id.xy, vec3<f32>(0.0)); return; }
    let t = f.time;
    let T = wrap(t);
    let calm = 1.0 - smoothstep(0.0, 24.0, length(max(abs(w - vec2<f32>(0.0, 2.0)) - vec2<f32>(60.0, 42.0), vec2<f32>(0.0))) - 8.0);
    var ks = array<Koi, 3>();
    var at3 = array<vec2<f32>, 9>();
    for (var j = 0; j < lim(9); j++) { at3[j] = dway(j / 3, t + 0.4 * f32(j % 3 - 1)); }
    for (var j = 0; j < lim(3); j++) { ks[j] = pose(at3[j * 3], at3[j * 3 + 1], at3[j * 3 + 2], DFISH[j].y); }
    // the surface; from the great koi's tail a ring now and then
    var push = vec2<f32>(0.0);
    var splash = 0.0;
    var feast = 0.0;
    for (var i = 0; i < lim(4); i++) {
        let b = f.aux[i];
        let age = t - b.z;
        if (b.w < 0.5 || age < 0.0 || age > 4.0) { continue; }
        push += ring(w, vec2<f32>(0.0), age, 44.0, 3.6) * 2.2 + ring(w, vec2<f32>(0.0), age - 0.45, 38.0, 3.0) * 1.4;
        feast = max(feast, smoothstep(0.6, 1.4, age) * (1.0 - smoothstep(3.0, 4.0, age)));
        splash += exp(-rr * rr / 700.0) * smoothstep(0.0, 0.08, age) * exp(-age * 3.2);
    }
    for (var i = 0; i < lim(2); i++) {
        let n = floor(T / 5.0 + 0.5 * f32(i));
        let age = T - (n - 0.5 * f32(i)) * 5.0;
        let a = cyc((n - 0.5 * f32(i)) * 5.0, 271.0) - 0.95;
        push += ring(w, 85.0 * unit(a), age, 17.0, 4.8) * 0.8;
    }
    {
        let q = loc(w - ks[2].at, ks[2].dir);
        let back = 75.0 - q.x;
        let e = abs(q.y) - 0.40 * back - 3.0;
        push += vec2<f32>(-ks[2].dir.y, ks[2].dir.x) * sign(q.y) * cos(e * 0.42) * exp(-e * e / 60.0) * smoothstep(-6.0, 10.0, back) * smoothstep(110.0, 30.0, back) * 0.8;
    }
    let g = swell(w + 900.0, T) * mix(1.0, 0.5, calm) + push * mix(1.0, 0.7, calm);
    // the ground: a deep basin in the middle, weed and a paler bank toward the rim
    let u = w + g * 2.1 + 700.0;
    let bank = smoothstep(30.0, 125.0, rr) * (0.55 + 0.6 * soft_noise(u * 0.02));
    var c = mix(vec3<f32>(0.004, 0.040, 0.056), vec3<f32>(0.026, 0.150, 0.112), bank);
    c *= 0.62 + 0.75 * fbm3(u * 0.045);
    let lit = net(u, T);
    c += vec3<f32>(0.130, 0.270, 0.180) * lit * (0.16 + 0.75 * bank);
    for (var j = 0; j < lim(3); j++) {
        let F = DFISH[j];
        let h = 1.0 - F.z;
        let p = w + g * 2.1 - ks[j].at - vec2<f32>(9.0, 13.0) * (0.35 + 1.1 * h);
        if (dot(p, p) > F.y * F.y * 0.62) { continue; }
        let b = body_at(p, ks[j], F.y, cyc(T, 980.0 - F.y * 3.0) + f32(j) * 1.7, 0.9);
        let tail = 0.12 * smoothstep(0.86, 1.02, b.x) * smoothstep(1.24, 1.05, b.x);
        let d = max(abs(b.y) - (half_w(clamp(b.x, 0.0, 1.0)) + tail) * F.y, max(-b.x, b.x - 1.2) * F.y);
        c *= 1.0 - 0.66 * soft(d, 3.0 + 6.0 * h);
    }
    for (var j = 0; j < lim(3); j++) {
        let F = DFISH[j];
        let p = w + g * (0.5 + 1.5 * F.z) - ks[j].at;
        if (dot(p, p) > F.y * F.y * 0.66) { continue; }
        let ph = cyc(T, 980.0 - F.y * 3.0) + f32(j) * 1.7;
        let b = body_at(p, ks[j], F.y, ph, 0.9);
        if (b.x < -0.08 || b.x > 1.34 || abs(b.y) > F.y * 0.36) { continue; }
        let ax = unit(atan2(ks[j].dir.y, ks[j].dir.x) + b.z);
        let k = koi(b, ax, F.y, i32(F.x), select(2.37, 7.37, j == 2), ph, F.z, lit * 0.9);
        let body = mix(k.rgb, vec3<f32>(0.010, 0.066, 0.070) * k.w, 1.0 - exp(-1.55 * F.z));
        c = body + c * (1.0 - k.w * (1.0 - 0.25 * F.z));
    }
    var shade = 0.0;
    for (var i = 0; i < lim(5); i++) {
        let P = DPADS[i];
        shade = max(shade, soft(length(w + g * 1.2 - P.xy - vec2<f32>(7.0, 10.0)) - P.z, 6.0));
    }
    c *= 1.0 - 0.62 * shade;
    let s = sky(w + g * 13.0 + 330.0, T);
    let quiet = mix(1.0, 0.65, calm);
    c = mix(c, vec3<f32>(0.34, 0.56, 0.62), s * 0.27 * quiet);
    let tl = dot(g, SUN.xy);
    c += vec3<f32>(0.60, 0.78, 0.78) * (0.10 * smoothstep(0.42, 1.15, tl) * (0.35 + s) + 0.5 * smoothstep(0.82, 1.6, tl) * (0.25 + 0.75 * s)) * quiet;
    let pt = dot(push, SUN.xy);
    c += vec3<f32>(0.50, 0.72, 0.70) * 0.24 * smoothstep(0.12, 1.4, pt) * mix(1.0, 0.5, calm);
    c *= 1.0 - 0.35 * smoothstep(0.1, 1.2, -pt);
    c += vec3<f32>(0.35, 0.50, 0.46) * splash;
    for (var i = 0; i < lim(4); i++) {
        let b = f.aux[i];
        let age = t - b.z;
        if (b.w < 0.5 || age < 0.0 || age > 4.0 || rr > 44.0) { continue; }
        for (var k = 0; k < lim(9); k++) {
            let h = hash(vec2<f32>(f32(k) + 0.7, 5.0));
            let on = smoothstep(0.02 * f32(k), 0.02 * f32(k) + 0.06, age) * (1.0 - smoothstep(0.0, 0.25, age - 1.4 - 0.2 * f32(k)));
            let q = w - unit(f32(k) * 2.4 + h) * (8.0 + 24.0 * h) * (1.0 - exp(-age * 5.0)) - g * 1.6;
            c = mix(c, vec3<f32>(0.62, 0.36, 0.13) * (0.9 + 0.6 * clamp(dot(q, SUN.xy) / 2.0, -1.0, 1.0)), on * aa(length(q) - 2.1));
        }
    }
    for (var i = 0; i < lim(5); i++) {
        let P = DPADS[i];
        let d0 = w - P.xy;
        if (dot(d0, d0) > (P.z + 7.0) * (P.z + 7.0)) { continue; }
        let fi = f32(i);
        let dk = P.xy - ks[2].at;
        var rock = 0.10 * vec2<f32>(sin(cyc(T, 960.0) + fi * 2.0), cos(cyc(T, 780.0) + fi)) + normalize(dk + 0.01) * 0.28 * exp(-dot(dk, dk) / 1800.0);
        for (var k = 0; k < lim(4); k++) {
            let b = f.aux[k];
            if (b.w > 0.5) { rock += ring(P.xy, vec2<f32>(0.0), t - b.z, 44.0, 3.6) * 0.7; }
        }
        let p = d0 - rock * 3.2;
        c += vec3<f32>(0.14, 0.24, 0.22) * soft(abs(length(p) - P.z - 1.4) - 0.2, 1.2) * (0.35 + 0.5 * s);
        let k = pad(p, P.z, P.w + 0.05 * sin(cyc(T, 330.0) + fi), P.w, hash(vec2<f32>(fi, 9.0)) * 0.6, rock * 0.55);
        c = k.rgb + c * (1.0 - k.w);
        if (i == 0) {
            let q = p - vec2<f32>(-1.0, -7.0);
            let fr = frog(loc(q, unit(-0.85)) / 1.25, T);
            c *= 1.0 - 0.6 * soft(length((loc(q - vec2<f32>(3.0, 4.5), unit(-0.85))) / vec2<f32>(19.0, 16.0)) - 0.9, 0.22) * k.w;
            c = fr.rgb + c * (1.0 - fr.w);
        }
    }
    {
        let p = w - vec2<f32>(82.0, 66.0) - 0.9 * vec2<f32>(sin(cyc(T, 960.0)), cos(cyc(T, 780.0)));
        c *= 1.0 - 0.55 * soft(length(p - vec2<f32>(4.0, 6.0)) - 17.0, 4.5);
        let k = lily(p, 22.0, vec3<f32>(0.93, 0.30, 0.50), 0.4);
        c = k.rgb + c * (1.0 - k.w);
    }
    // calm under the digits
    let lu = max(luma(c), 0.001);
    c = mix(c, c * min(lu, 0.10 + max(lu - 0.10, 0.0) * (0.19 + 0.04 * feast)) / lu, calm);
    c *= 1.0 - 0.45 * smoothstep(104.0, 121.0, rr);
    c = select(c, 1.0 - exp(-(c - 0.7) / 0.3) * 0.3, c > vec3<f32>(0.7));
    let base = px(i32(id.x), i32(id.y)).rgb;
    c = mix(c, base, keep_bg(base)) * aa(rr - 120.0);
    put(id.xy, c);
}

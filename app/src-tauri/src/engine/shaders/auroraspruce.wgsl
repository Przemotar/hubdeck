// x-aurora: northern lights over a frozen lake, snowy spruces, one lit cabin, a fox who watches
// Drawn in the 480x480 world square: landscape sees y 104..376, upright x 104..376.
// The windows both turns share: x and y 203..278; strips beside the icons: 300..319, 262..278.

const TAU: f32 = 6.2831853;
const SHORE: f32 = 270.0;      // the far shore: above it the world, below it its mirror
const VANISH: f32 = 258.0;     // where the ice's plane would meet the sky
const HERO_X: f32 = 232.0;

fn hex(v: u32) -> vec3<f32> {
    return vec3<f32>(f32((v >> 16u) & 255u), f32((v >> 8u) & 255u), f32(v & 255u)) / 255.0;
}
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.299, 0.587, 0.114)); }
// a loop's length the compiler cannot know, so it keeps the loop (D3D12 would write it out in full)
fn len_(n: i32) -> i32 { return n + i32(f.size.x >> 16u); }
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

// ---------------------------------------------------------------- a press
// x: the wave in the aurora at this x; y: the light at the finger itself; z: how the boughs near
// the finger swing (pixels); w: the ring running out over the ice at p
fn pressed(p: vec2<f32>) -> vec4<f32> {
    var o = vec4<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let a = f.aux[i];
        let age = f.time - a.z;
        if (a.w < 0.5 || age < 0.0 || age > 4.5) { continue; }
        let c = world(a.xy);
        let dx = abs(p.x - c.x);
        let rise = smoothstep(0.0, 0.10, age);
        let z = (dx - age * 170.0) / (26.0 + 22.0 * age);
        o.x += rise * (1.25 * exp(-dx * dx / 2600.0) * exp(-age * 1.1) + 1.0 * exp(-z * z) * exp(-age * 0.75));
        let r = length(p - c);
        o.y += rise * exp(-r * r / 3000.0) * exp(-age * 1.8);
        o.z += exp(-r * r / 5200.0) * exp(-age * 1.7) * sin(age * 11.0) * 7.0;
        // on the ice the ring lies flat, seen in perspective
        let e = vec2<f32>(p.x - c.x, (p.y - max(c.y, 300.0)) * 2.3);
        let zr = (length(e) - age * 105.0) / (9.0 + 9.0 * age);
        o.w += rise * exp(-zr * zr) * exp(-age * 0.85);
    }
    return min(o, vec4<f32>(1.7, 1.0, 6.0, 1.4));
}

// ---------------------------------------------------------------- the aurora
// how strong the curtain is along its own length: a hero stretch left of the middle, slow patches
fn strength(u: f32, n: f32) -> f32 {
    let z = (u - HERO_X - 16.0 * sin(turn(0.05))) / 78.0;
    return 0.15 + 0.85 * smoothstep(0.30, 0.78, n) + 1.0 * exp(-z * z);
}
fn along(u: f32) -> f32 { return strength(u, pnoise(vec2<f32>(u * 0.013 - scroll(0.03, 64.0), 3.5))); }
// Two ribbons of light hanging in the sky, walked piece by piece: where a ribbon folds back on
// itself its pieces overlap in the eye and their light adds up, as in the real thing.
// `soft` blurs it (the mirror in the ice).
fn aurora(q: vec2<f32>, soft_: f32, surge: f32, calm: f32) -> vec3<f32> {
    // rays lean to a point high overhead
    let xb = 240.0 + (q.x - 240.0) * (1090.0 / (q.y + 890.0));
    // the great fold sways about the middle and never leaves it; the small ones run along
    let a1 = -2.15 + 0.75 * sin(turn(0.047)) + 0.25 * sin(turn(0.113));
    let a2 = turn(0.085);
    let a3 = turn(0.16);
    let go = turn(1.25);
    let s1 = scroll(0.42, 64.0);
    let s2 = scroll(1.05, 64.0);
    let s3 = scroll(0.03, 64.0);
    var light = vec3<f32>(0.0);
    let w = 7.5 + soft_ * 5.0;
    var prev = vec2<f32>(-999.0, 0.0);
    let n = len_(112);
    for (var i = 0; i < n; i++) {
        let far = i >= 86;
        let du = select(8.0, 22.0, far);
        let u = select(-100.0 + f32(i) * 8.0, -50.0 + f32(i - 86) * 22.0, far);
        var c: vec2<f32>;
        if (far) {
            // a faint one, higher and nearer, over the upper left
            c = vec2<f32>(u + 24.0 * sin(u * 0.017 - a1 + 2.0), 126.0 - 0.10 * u + 8.0 * sin(u * 0.012 + a1) + 10.0 * cos(u * 0.017 - a1 + 2.0));
        } else {
            // the great one comes up from behind the left spruces, folds over the lake and leaves to the right
            let ez = (u - 245.0) / 135.0;
            let env = 0.38 + 0.62 * exp(-ez * ez);
            c = vec2<f32>(u + 60.0 * env * sin(u * 0.0225 + a1) + 10.0 * sin(u * 0.052 - a2 + 1.0) + 3.0 * sin(u * 0.13 + a3),
                219.0 - 0.115 * u + 6.0 * sin(u * 0.0115 + 0.4 + a2) - 31.0 * env * cos(u * 0.0225 + a1) - 7.0 * cos(u * 0.052 - a2 + 1.0) - 2.0 * cos(u * 0.13 + a3));
        }
        let b = prev;
        prev = c;
        if (i == 0 || i == 86) { continue; }
        let lo = min(b.x, c.x);
        let hi = max(b.x, c.x);
        if (xb + w < lo || xb - w > hi) { continue; }
        // how much of this piece the eye meets here (a soft kernel, so a fold has no hard side)
        let span = max(hi - lo, 0.5);
        let mid_ = 0.5 * (lo + hi);
        let dens = min(du * (smoothstep(-w, w, mid_ + 0.5 * span - xb) - smoothstep(-w, w, mid_ - 0.5 * span - xb)) / span, 0.80);
        let k = clamp((xb - b.x) / (c.x - b.x + select(-0.01, 0.01, c.x >= b.x)), 0.0, 1.0);
        let uu = u - du * (1.0 - k);
        let hem = mix(b.y, c.y, k);
        // rays are counted partly along the ribbon, partly across the eye: packed in a fold they stay rays
        let rc = xb * 0.90 + uu * 0.13 + select(0.0, 300.0, far);
        var rn = vec4<f32>(0.0);
        for (var j = 0; j < 4; j++) {
            var np = vec2<f32>(rc * 0.15 - s1, 1.5);
            var on = vec4<f32>(1.0, 0.0, 0.0, 0.0);
            if (j == 1) { np = vec2<f32>(rc * 0.42 + s2, 7.5); on = vec4<f32>(0.0, 1.0, 0.0, 0.0); }
            if (j == 2) { np = vec2<f32>(uu * 0.05 + s1, 12.5); on = vec4<f32>(0.0, 0.0, 1.0, 0.0); }
            if (j == 3) { np = vec2<f32>(uu * 0.013 - s3, 3.5); on = vec4<f32>(0.0, 0.0, 0.0, 1.0); }
            rn += on * pnoise(np);
        }
        let r1 = mix(rn.x, 0.52, 0.96 * calm);
        let r2 = mix(rn.y, 0.52, 0.98 * calm);
        let r3 = rn.z;
        let ray = 0.10 + 1.25 * r1 * r1 + 1.35 * r2 * r2 * r2;
        let d = hem + 15.0 * (r1 - 0.5) + 9.0 * (r2 - 0.5) + surge * 12.0 - q.y;
        if (d < -60.0) { continue; }
        let len = (20.0 + 44.0 * r3 + 30.0 * r1) * select(1.0, 0.7, far) * (1.0 + 0.7 * soft_) + surge * 34.0;
        let edge = smoothstep(-2.0 - soft_ * 20.0 - select(0.0, 14.0, far), 5.0 + soft_ * 16.0 + 9.0 * (1.0 - r1), d);
        let up = max(d, 0.0);
        let body = edge * exp(-up / len) + 0.17 * exp(min(d, 0.0) / 17.0) * (1.0 - edge);
        let crown = smoothstep(len * 0.45, len * 1.5, up) * exp(-up / (len * 1.25));
        let str = strength(uu, rn.w) * (1.0 + 0.32 * (1.0 - calm) * sin(uu * 0.05 - go)) * dens * ray * select(1.0, 0.30, far) * (1.0 + 1.1 * surge);
        let seam = exp(-pow(abs(d - 3.0) / (4.2 + soft_ * 5.0), 2.0));
        light += str * (body * mix(vec3<f32>(0.10, 0.86, 0.46), vec3<f32>(0.08, 0.62, 0.52), smoothstep(0.0, len * 1.3, up))
            + crown * mix(vec3<f32>(0.56, 0.18, 0.84), vec3<f32>(0.95, 0.30, 0.72), clamp(surge, 0.0, 1.0)) * 1.05
            + seam * mix(vec3<f32>(0.30, 0.46, 0.30), vec3<f32>(0.95, 0.16, 0.55), clamp(0.12 + surge, 0.0, 1.0)) * (0.10 + 0.75 * r1 * r1 + 0.6 * surge));
    }
    // the air round the curtain glows, too
    let hy = 216.0 - 0.115 * q.x - q.y;
    let air = exp(-pow(abs(hy + 6.0) / select(75.0, 85.0, hy > -6.0), 2.0)) * 0.82;
    // and through all its sheets together, the finest rays
    let fr = mix(pnoise(vec2<f32>(xb * 0.27 - s1, 31.5)) * 0.6 + pnoise(vec2<f32>(xb * 0.10 + s1, 35.5)) * 0.4, 0.5, 0.93 * calm + 0.07 * soft_);
    return light * (0.42 + 1.55 * smoothstep(0.18, 0.85, fr)) + vec3<f32>(0.012, 0.105, 0.098) * air * (1.0 + 0.8 * surge);
}

fn stars(p: vec2<f32>) -> vec3<f32> {
    let g = floor(p / 6.0);
    let h = hash(g + 3.1);
    // a faint river of them from the upper left
    let band = exp(-pow((p.x * 0.55 + p.y - 210.0 + 30.0 * vnoise(p * 0.02)) / 46.0, 2.0));
    if (h > 0.07 + 0.20 * band) { return vec3<f32>(0.0); }
    let o = vec2<f32>(hash(g + 11.7), hash(g + 23.3)) * 4.0 + 1.0;
    let r = length(p - g * 6.0 - o);
    let m = hash(g + 41.0);
    let mag = 0.16 + 0.95 * m * m * m * m;
    let tw = 0.72 + 0.28 * sin(turn(0.7 + floor(8.0 * hash(g + 5.5)) * 0.31) + h * 400.0);
    let tint = mix(vec3<f32>(0.70, 0.82, 1.0), vec3<f32>(1.0, 0.88, 0.72), step(0.8, hash(g + 61.0)));
    return tint * (exp(-r * r * 2.2) + 0.10 * mag * exp(-r * 0.9)) * mag * tw;
}
// now and then a star falls, in another place each time
fn meteor(p: vec2<f32>) -> f32 {
    let n = f.time * f.speed / 23.0;
    let k = floor(n) % 512.0;
    let a = fract(n) * 23.0;
    if (a > 1.3) { return 0.0; }
    let s = vec2<f32>(130.0 + 250.0 * hash(vec2<f32>(k, 4.0)), 100.0 + 40.0 * hash(vec2<f32>(k, 9.0)));
    let dir = normalize(vec2<f32>(select(-1.0, 1.0, hash(vec2<f32>(k, 2.0)) > 0.5), 0.42));
    let hd = s + dir * a * 95.0;
    let v = p - hd;
    let l = -dot(v, dir);
    let c = abs(v.x * dir.y - v.y * dir.x);
    return exp(-c * c * 1.6) * smoothstep(-1.0, 0.5, l) * exp(-max(l, 0.0) / 17.0) * sin(a / 1.3 * 3.14159);
}

// ---------------------------------------------------------------- the far land
fn crest(n: f32) -> f32 { let c = n * 2.0 - 1.0; return 1.0 - sqrt(c * c + 0.012); }
fn ridge(x: f32, k: f32) -> f32 {
    return vnoise(vec2<f32>(x * 0.0095 + k, k)) * 0.62 + crest(vnoise(vec2<f32>(x * 0.021 + k * 2.0, k + 5.0))) * 0.30
        + crest(vnoise(vec2<f32>(x * 0.062 + k, k + 7.0))) * 0.11 + vnoise(vec2<f32>(x * 0.19, k + 9.0)) * 0.05;
}
// a mountain face: x coverage, y its light. Gullies run down from the crest, one side of each lit
fn peak(q: vec2<f32>, k: f32, foot: f32, high: f32) -> vec2<f32> {
    var rs = vec3<f32>(0.0);
    for (var i = 0; i < 3; i++) {
        rs += select(select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(0.0, 1.0, 0.0), i == 1), vec3<f32>(1.0, 0.0, 0.0), i == 0) * ridge(q.x - 3.0 + 3.0 * f32(i), k);
    }
    let d = q.y - foot + high * rs.y;
    if (d < -1.0) { return vec2<f32>(0.0); }
    let e = d + 2.0;
    let wx = q.x + 12.0 * vnoise(q * 0.075 + k);
    var g = vec2<f32>(0.0);
    for (var i = 0; i < 2; i++) {
        let o = f32(i) * 2.2;
        let at = select(vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), i == 1);
        g += at * (vnoise(vec2<f32>((wx + o) * 0.085 + k, e * 0.062)) + 0.5 * vnoise(vec2<f32>((wx + o + e * 0.35) * 0.23, e * 0.13 + 4.0)));
    }
    let s = (rs.z - rs.x) * high / 6.0;
    let facing = select(1.0, -1.0, q.x > HERO_X + 10.0);
    // rock shows where it is steep
    var lit = clamp(0.44 + (-(g.y - g.x) * 2.6 + s * 0.42) * -facing, 0.0, 1.0);
    let rock = vnoise(vec2<f32>(q.x * 0.55 + e * 0.2, e * 0.42 + k));
    lit = smoothstep(0.16, 0.86, lit + (rock - 0.5) * 0.36);
    return vec2<f32>(clamp(d / sqrt(1.0 + s * s) + 0.5, 0.0, 1.0), lit);
}
// a row of far spruces on `base`: x coverage, y snow and light on them
fn forest(p: vec2<f32>, base: f32, cw: f32, hmin: f32, hmax: f32, seed: f32) -> vec2<f32> {
    if (p.y < base - hmax * 1.1 - 2.0) { return vec2<f32>(0.0); }
    let c = floor(p.x / cw);
    var best = vec2<f32>(0.0);
    for (var k = -2; k < 3; k++) {
        let ci = c + f32(k);
        let r = hash(vec2<f32>(ci, seed));
        let cx = (ci + 0.5 + (hash(vec2<f32>(ci, seed + 7.0)) - 0.5) * 0.9) * cw;
        let clump = smoothstep(0.2, 0.8, vnoise(vec2<f32>(cx * 0.035, seed * 3.0)));
        // the clearing where the cabin stands
        let gx = (cx - 312.0) / 15.0;
        let h = mix(hmin, hmax, clump * (0.4 + 0.6 * r)) * (1.0 - 0.75 * exp(-gx * gx));
        let s = p.y - base + h;
        if (s < 0.0) { continue; }
        let step_ = 2.6 + 1.6 * r;
        let sk = fract((s - abs(p.x - cx) * 0.75) / step_ + r * 3.0);
        let w = 0.25 + s * 0.16 + sk * sk * (0.5 + s * 0.09) + (vnoise(p * vec2<f32>(0.9, 1.3) + r * 40.0) - 0.5) * min(s * 0.22, 2.4);
        let e = w - abs(p.x - cx);
        let cov = clamp(e + 0.5, 0.0, 1.0);
        let lit = (1.0 - sk) * (0.35 + 0.65 * smoothstep(-w, w, (p.x - cx) * sign(HERO_X - cx))) * (0.6 + 0.4 * r);
        best = mix(best, vec2<f32>(1.0, lit), cov);
    }
    return vec2<f32>(max(best.x, clamp(p.y - base + 2.5, 0.0, 1.0)), best.y);
}

// ---------------------------------------------------------------- a snow-laden spruce
// Whorls of boughs, each bough its own bent paw of needles with a pillow of snow on it. Walked from
// the nearest (the upper whorl, the bough that points at us) to the farthest, so what is in front
// covers and shades what is behind. Out: its light, already covered, and how much it covers.
fn spruce(p: vec2<f32>, cx: f32, ty: f32, high: f32, sl: f32, n: f32, seed: f32, lt: f32, side: f32) -> vec4<f32> {
    let s = p.y - ty;
    let dx = p.x - cx;
    if (s < -5.0 || s > high + 4.0 || abs(dx) > sl * s * 1.12 + 9.0) { return vec4<f32>(0.0); }
    let lump = vnoise(p * 0.36 + seed * 50.0);
    let sd = select(-1.0, 1.0, dx > 0.0);
    let fine = vnoise(vec2<f32>(p.x * 1.05 - sd * p.y * 0.55, p.y * 0.34 + sd * p.x * 0.2) + seed * 9.0);
    let comb = abs(fract((p.x - sd * p.y * 0.42) * 0.27 + fine * 0.6 + seed) - 0.5) * 2.0;
    // whorls stand close at the tip and wider toward the foot
    let i0 = floor(n * log(1.0 + max(s + 4.0, 0.0) / (n * 4.7)));
    var acc = vec3<f32>(0.0);
    var left = 1.0;
    var close = 12.0;
    let toward = vec3<f32>(side * 0.52, -0.76, 0.38);
    for (var k = 0; k < len_(15); k++) {
        let i = i0 - 2.0 + f32(k / 5);
        if (i < 0.0) { continue; }
        let m = k % 5;
        // 0: at us, 1 2: between, 3 4: out to the sides
        let j = select(f32((m + 1) / 2) * select(-1.0, 1.0, m % 2 == 0), 0.0, m == 0);
        let h1 = hash(vec2<f32>(i * 5.3 + j + 2.0, seed * 91.0));
        let h2 = hash(vec2<f32>(i * 3.7 + j * 2.0 + 9.0, seed * 57.0));
        let a0 = n * 4.7 * (exp((i + 0.1) / n) - 1.0) + (h2 - 0.5) * min(3.0, 0.8 + i * 0.25);
        let rr = sl * (a0 + 6.0) + 1.5;
        let az = j * 0.60 + (h1 - 0.5) * 0.42;
        let en = vec2<f32>(rr * (0.84 + 0.30 * h2) * sin(az), rr * (0.40 + 0.34 * cos(az)) * (0.82 + 0.34 * h1));
        let w0 = rr * 0.165 + 1.2;
        let q = vec2<f32>(dx, s - a0);
        if (abs(q.x - en.x * 0.5) > abs(en.x) * 0.5 + w0 * 1.7 || q.y > en.y + w0 * 1.8 || q.y < -w0 * 1.7) { continue; }
        let ct = vec2<f32>(en.x * 0.58, en.y * 0.06);
        var u = clamp(dot(q, en) / dot(en, en), 0.0, 1.0);
        let b0 = 2.0 * u * (1.0 - u) * ct + u * u * en;
        let tg = 2.0 * (1.0 - u) * ct + 2.0 * u * (en - ct);
        u = clamp(u + dot(q - b0, tg) / max(dot(tg, tg), 0.01), 0.0, 1.0);
        let off = q - (2.0 * u * (1.0 - u) * ct + u * u * en);
        let w = w0 * (0.42 + 1.5 * u - 1.22 * u * u);
        let under_ = smoothstep(-0.4, 0.7, off.y / w);
        let d = length(off) - w;
        let dn = d - under_ * (0.62 * w0 * (1.0 - comb) - 0.3 * w0) * (0.55 + 0.9 * fine) - 0.4;
        let load = select(0.80, 0.44, h2 < 0.2);
        let so = off + vec2<f32>(0.0, w * 0.34);
        let ws = max(w * (load + 0.36 * lump) * (1.0 - 0.35 * smoothstep(0.8, 1.0, u)), 0.6);
        let ds = length(so * vec2<f32>(1.0, 1.12)) - ws;
        let cn = clamp(0.5 - dn * 0.6, 0.0, 1.0);
        let cs = aa(ds) * smoothstep(1.2, 1.9, w0);
        let cov = max(cn, cs);
        if (cov > 0.004) {
            let shade = smoothstep(-1.5, 6.5, close) * (0.45 + 0.55 * smoothstep(0.0, 0.55, u));
            // the pillow is round: its normal, roughened by its lumps
            let mm = so / ws;
            let nz = sqrt(max(1.0 - dot(mm, mm), 0.0));
            let dif = clamp(dot(vec3<f32>(mm.x, mm.y + (lump - 0.5) * 0.5, nz), toward), 0.0, 1.0);
            let edge = pow(1.0 - nz, 2.0) * clamp(0.3 - mm.y, 0.0, 1.0);
            var sc = mix(vec3<f32>(0.030, 0.062, 0.125), vec3<f32>(0.105, 0.205, 0.300), shade * (0.35 + 0.65 * nz));
            sc += vec3<f32>(0.50, 1.08, 0.80) * ((0.35 * dif + 0.65 * dif * dif) * (0.60 + 0.40 * smoothstep(-0.6, 0.8, side * dx / (sl * s + 6.0))) + edge * 0.8) * (0.25 + 0.75 * shade) * lt;
            // crystals in it that catch the light in turn
            let gg = floor(p / 4.0);
            let gh = hash(gg + 191.0);
            if (gh < 0.13) {
                let gr = p - gg * 4.0 - 0.8 - 2.4 * vec2<f32>(hash(gg + 13.0), hash(gg + 29.0));
                let bl = max(sin(turn(1.0 + 0.4 * floor(5.0 * hash(gg + 7.0))) + gh * 900.0), 0.0);
                sc += vec3<f32>(0.60, 1.0, 0.86) * exp(-dot(gr, gr) * 1.8) * bl * bl * shade * lt * 0.75;
            }
            // needles: dark, their tips catching the green
            let tip = smoothstep(-2.6, 0.4, dn) * (0.35 + 0.65 * fine);
            var nc = mix(vec3<f32>(0.010, 0.026, 0.036), vec3<f32>(0.040, 0.105, 0.105), fine * shade);
            nc += vec3<f32>(0.05, 0.24, 0.17) * tip * shade * lt * (0.45 + 0.55 * step(0.0, dx * side));
            let col = mix(nc, sc, cs / max(cov, 0.001));
            acc += col * cov * left;
            left *= 1.0 - cov;
            if (left < 0.02) { break; }
        }
        close = min(close, d + max(0.0, -off.y) * 0.6);
    }
    // the dark heart behind the boughs, and the leader at the top
    let core = abs(dx) - sl * s * (0.50 + 0.16 * comb) + 1.0;
    let lead = max(abs(dx) - 0.7 - s * 0.10, -s - 4.0);
    let cc = max(aa(core) * step(0.0, s), aa(lead) * step(s, 14.0));
    acc += mix(vec3<f32>(0.008, 0.020, 0.030), vec3<f32>(0.25, 0.50, 0.46) * lt, step(s, 5.0) * 0.8) * cc * left;
    left *= 1.0 - cc;
    return vec4<f32>(acc, 1.0 - left);
}

// ---------------------------------------------------------------- the cabin on the far shore
fn cabin(c0: vec3<f32>, p: vec2<f32>, lt: f32) -> vec3<f32> {
    var c = c0;
    let q = p - vec2<f32>(302.0, SHORE - 1.5);
    if (abs(q.x - 10.0) > 60.0 || q.y < -70.0 || q.y > 14.0) { return c; }
    let fl = 0.90 + 0.06 * sin(turn(2.3)) + 0.04 * sin(turn(5.1) + 1.0);
    // the knoll it stands on
    let kn = q.y + 1.0 - 4.5 * smoothstep(30.0, 6.0, abs(q.x - 10.0)) * 0.0 - 3.0 * smoothstep(26.0, 60.0, abs(q.x - 10.0));
    // smoke: a thin rope from the chimney that widens and leans, lit by the sky
    let sh = -14.0 - q.y;
    if (sh > 0.0) {
        let sx = 14.5 + sh * 0.16 + (0.6 + sh * 0.07) * sin(sh * 0.13 - turn(0.7)) + sh * 0.05 * sin(sh * 0.31 - turn(1.13));
        let sw = 0.9 + sh * 0.075;
        let sk = exp(-pow((q.x - sx) / sw, 2.0)) * exp(-sh / 24.0) * smoothstep(0.0, 3.0, sh);
        c = mix(c, vec3<f32>(0.20, 0.36, 0.36) + vec3<f32>(0.25, 0.13, 0.05) * exp(-sh / 6.0), sk * 0.55);
    }
    let gable = max(max(-q.x, q.x - 9.5), max(q.y, -q.y - 11.5 + 1.15 * abs(q.x - 4.75)));
    let wall = max(max(9.0 - q.x, q.x - 20.0), max(q.y, -q.y - 6.5));
    let plank = 0.75 + 0.25 * step(0.35, fract(q.y * 0.5));
    c = mix(c, vec3<f32>(0.075, 0.050, 0.045) * plank, aa(wall));
    c = mix(c, vec3<f32>(0.125, 0.078, 0.058) * plank, aa(gable));
    // chimney, then the roof: a thick slab of snow, its edge toward us in the shade
    c = mix(c, vec3<f32>(0.10, 0.07, 0.07), aa(max(abs(q.x - 14.5) - 1.3, abs(q.y + 12.0) - 2.6)));
    c = mix(c, vec3<f32>(0.42, 0.66, 0.62), aa(max(abs(q.x - 14.5) - 1.6, abs(q.y + 14.6) - 0.6)));
    let ry = (q.y + 11.8) / 6.0;
    let roof = max(max(-q.y - 12.8, q.y + 5.4), max(4.4 + ry * 5.0 - q.x, q.x - 18.0 - ry * 3.4));
    c = mix(c, mix(vec3<f32>(0.42, 0.70, 0.62) * (0.65 + 0.5 * lt), vec3<f32>(0.16, 0.27, 0.36), clamp(ry * 1.05, 0.0, 1.0)), aa(roof));
    let eave = abs(-q.y - 12.4 + 1.15 * abs(q.x - 4.75)) - 1.0;
    c = mix(c, vec3<f32>(0.44, 0.70, 0.64) * (0.6 + 0.4 * lt), aa(max(eave, max(abs(q.x - 4.75) - 6.0, -q.y - 13.6))));
    // the windows, each with its cross, and the light they throw on the snow
    let w1 = max(abs(q.x - 4.75) - 1.8, abs(q.y + 4.4) - 2.0);
    let w2 = max(abs(q.x - 14.6) - 2.2, abs(q.y + 3.3) - 1.6);
    let cr = min(abs(q.x - 4.75), abs(q.x - 14.6));
    let g1 = vec2<f32>(q.x - 4.75, q.y + 4.4);
    let g2 = vec2<f32>(q.x - 14.6, q.y + 3.3);
    c += vec3<f32>(1.0, 0.50, 0.16) * fl * (exp(-dot(g1, g1) / 42.0) * 0.30 + exp(-dot(g2, g2) / 42.0) * 0.24);
    c = mix(c, mix(vec3<f32>(1.0, 0.74, 0.34), vec3<f32>(0.62, 0.32, 0.12), 0.7 * aa(cr - 0.1)) * fl, max(aa(w1), aa(w2)));
    return c;
}

// ---------------------------------------------------------------- the fox on the near bank
// seen from behind, a little from the left: it sits and looks at the sky. Its feet at (0, 0).
fn fox(c0: vec3<f32>, p: vec2<f32>, lt: f32) -> vec3<f32> {
    let q = p - vec2<f32>(268.5, 361.5);
    if (abs(q.x) > 22.0 || q.y < -32.0 || q.y > 9.0) { return c0; }
    var c = c0;
    // it looks round now and then, an ear turns, the tail's tip never quite rests
    let look = smoothstep(0.55, 0.8, sin(turn(0.21))) - smoothstep(0.6, 0.85, sin(turn(0.13) + 2.0));
    let ear = smoothstep(0.93, 1.0, sin(turn(0.9)));
    let sw = sin(turn(0.8)) * 1.2 + sin(turn(1.7)) * 0.5;
    c *= 1.0 - 0.55 * exp(-pow(q.x / 10.0, 2.0) - pow((q.y - 1.5) / 2.6, 2.0));
    let body = smin(smin(seg(q, vec2<f32>(0.6, -4.8), vec2<f32>(0.2, -12.0), 5.2, 3.5), seg(q, vec2<f32>(0.2, -12.0), vec2<f32>(0.1 + look * 0.5, -17.0), 3.3, 2.5), 2.0),
        seg(q, vec2<f32>(3.2, -2.6), vec2<f32>(4.6, -0.8), 2.6, 1.2), 1.5);
    let hc = vec2<f32>(0.1 + look * 1.3, -19.4);
    let h = q - hc;
    var head = length(h * vec2<f32>(0.92, 1.05)) - 3.4;
    head = smin(head, seg(h, vec2<f32>(look * 1.4, 0.2), vec2<f32>(look * 4.9, 1.0), 2.0, 0.7), 1.2);
    let e1 = seg(h, vec2<f32>(-2.0 + look * 0.4, -1.8), vec2<f32>(-3.2 + look * 0.6 - ear, -6.3), 1.55, 0.15);
    let e2 = seg(h, vec2<f32>(2.0 + look * 0.4, -1.8), vec2<f32>(3.0 + look * 0.6, -6.3), 1.55, 0.15);
    let ears = min(e1, e2);
    let fur = smin(smin(body, head, 1.4), ears, 0.6) + 0.5 * (vnoise(q * vec2<f32>(1.6, 0.7)) - 0.5);
    let tail = smin(seg(q, vec2<f32>(3.8, -1.8), vec2<f32>(-2.5, 0.6), 1.8, 2.7), seg(q, vec2<f32>(-2.5, 0.6), vec2<f32>(-9.0, -0.8 - sw), 2.7, 0.8), 1.6);
    // coat: russet in the night, darker down the back; the sky's green on every upper edge
    let vol = clamp(-fur / 3.6, 0.0, 1.0);
    var fc = mix(vec3<f32>(0.40, 0.185, 0.085), vec3<f32>(0.23, 0.095, 0.050), vol);
    fc *= 0.82 + 0.36 * vnoise(vec2<f32>(q.x * 1.7, q.y * 0.6));
    fc = mix(fc, vec3<f32>(0.030, 0.022, 0.026), smoothstep(-3.6, -5.2, h.y) * aa(ears + 0.2));
    let rim = smoothstep(-1.5, 0.0, fur) * smoothstep(-2.0, -16.0, q.y) * (0.45 + 0.55 * smoothstep(1.5, -2.5, q.x)) * 0.8;
    fc += vec3<f32>(0.20, 0.56, 0.40) * rim * (0.35 + 0.65 * lt);
    c = mix(c, fc, aa(fur));
    var tc = mix(vec3<f32>(0.36, 0.165, 0.075), vec3<f32>(0.70, 0.74, 0.72), smoothstep(-4.6, -6.4, q.x));
    tc *= 0.62 + 0.45 * smoothstep(1.5, -2.5, q.y) + 0.12 * vnoise(q * vec2<f32>(0.8, 1.9));
    c = mix(c, c * 0.45, aa(tail - 0.9) * 0.7);
    return mix(c, tc, aa(tail));
}

// ---------------------------------------------------------------- snow in the air
fn flakes(p: vec2<f32>, cell: f32, fall: f32, sway: f32, rad: f32, dens: f32, seed: f32) -> f32 {
    let q = vec2<f32>(p.x, p.y - scroll(fall, cell * 64.0) + cell * 64.0);
    let c = floor(q / cell);
    let id = vec2<f32>(c.x, c.y % 64.0) + seed;
    let h = hash(id);
    if (h > dens) { return 0.0; }
    let m = 2.0 + sway;
    var o = vec2<f32>(hash(id + 13.1), hash(id + 29.7)) * (cell - 2.0 * m) + m;
    o.x += sway * sin(turn(0.5 + 0.17 * floor(4.0 * hash(id + 5.3))) + h * 60.0);
    let r = q - c * cell - o;
    return exp(-dot(r, r) / rad) * (0.5 + 0.5 * hash(id + 3.3));
}
// a press shakes snow loose where the finger is: powder that bursts, hangs and sifts down, glinting
fn powder(p: vec2<f32>) -> f32 {
    var v = 0.0;
    for (var i = 0; i < 4; i++) {
        let a = f.aux[i];
        let age = f.time - a.z;
        if (a.w < 0.5 || age < 0.0 || age > 3.2) { continue; }
        let q = p - world(a.xy);
        if (abs(q.x) > 74.0 || q.y < -66.0 || q.y > 110.0) { continue; }
        let go = 1.0 - exp(-age * 3.2);
        for (var k = 0; k < len_(22); k++) {
            let fk = f32(k) + a.z % 61.0;
            let an = f32(k) * 2.39996;
            let sp = 27.0 + 40.0 * hash(vec2<f32>(fk, 1.7));
            let w = 0.7 + 0.9 * hash(vec2<f32>(fk, 7.1));
            let c = vec2<f32>(cos(an) * sp * go + 2.5 * sin(age * 3.0 + an), sin(an) * sp * 0.82 * go + w * age * age * 6.0);
            let e = q - c;
            v += exp(-dot(e, e) / (1.1 + 1.3 * w)) * (0.55 + 0.45 * sin(age * (7.0 + 5.0 * w) + an * 3.0));
        }
        v *= 1.0;
        let r = length(q);
        v += 0.16 * exp(-pow((r - 62.0 * go) / 13.0, 2.0)) * exp(-age * 2.2);
        v *= smoothstep(0.0, 0.08, age) * (1.0 - smoothstep(1.7, 3.2, age));
    }
    return min(v, 1.0);
}

// the seams between the plates of ice: how many pixels away the nearest is (px_: a pixel's size there,
// far smaller across than along, the ice being seen so low)
fn seams(p: vec2<f32>, px_: vec2<f32>) -> f32 {
    let i = floor(p);
    var a = vec3<f32>(9.0, 0.0, 0.0);
    var b = vec3<f32>(9.0, 0.0, 0.0);
    for (var k = 0; k < len_(9); k++) {
        let c = i + vec2<f32>(f32(k % 3) - 1.0, f32(k / 3) - 1.0);
        let o = c + vec2<f32>(hash(c), hash(c + 31.7)) - p;
        let v = vec3<f32>(dot(o, o), o);
        if (v.x < a.x) { b = a; a = v; } else if (v.x < b.x) { b = v; }
    }
    let e = b.yz - a.yz;
    return dot(0.5 * (a.yz + b.yz), e) / max(length(e * px_), 0.0001);
}
// the near bank's edge at x: high at both corners, a low saddle in the middle
fn bank(x: f32) -> f32 {
    let l = smoothstep(196.0, 20.0, x);
    let r = smoothstep(300.0, 470.0, x);
    return 362.0 - 42.0 * l * l - 40.0 * r * r + 3.0 * sin(x * 0.045 + 1.0) + 1.5 * sin(x * 0.11);
}

fn fir1(i: i32) -> vec4<f32> {
    if (i == 0) { return vec4<f32>(94.0, 172.0, 178.0, 0.27); }
    if (i == 1) { return vec4<f32>(394.0, 184.0, 166.0, 0.28); }
    if (i == 2) { return vec4<f32>(14.0, 92.0, 268.0, 0.255); }
    if (i == 3) { return vec4<f32>(470.0, 64.0, 300.0, 0.25); }
    if (i == 4) { return vec4<f32>(124.0, 386.0, 112.0, 0.33); }
    return vec4<f32>(360.0, 381.0, 122.0, 0.32);
}
fn fir2(i: i32) -> f32 {
    if (i == 0) { return 11.5; }
    if (i == 1) { return 11.0; }
    if (i == 2) { return 13.0; }
    if (i == 3) { return 13.5; }
    if (i == 4) { return 10.0; }
    return 10.5;
}
// how much a pixel lies behind an icon: 1 in the middle of a window, 0 in the strips round it
fn quiet(s: vec2<f32>) -> f32 {
    let c = vec2<f32>(39.5, 36.0) + floor((s + vec2<f32>(10.5, 12.0)) / vec2<f32>(100.0, 99.0)) * vec2<f32>(100.0, 99.0);
    let d = abs(s - c);
    return smoothstep(39.0, 17.0, pow(d.x * d.x * d.x + d.y * d.y * d.y, 0.3333));
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let p = world(vec2<f32>(id.xy) + 0.5);
    let pr = pressed(p);
    let calm = quiet(vec2<f32>(id.xy) + 0.5) * filled(vec2<f32>(id.xy));
    let bk = bank(p.x);
    // how much of the curtain's light falls here
    let lt = clamp(0.42 + 0.42 * along(p.x) + 0.55 * pr.x + 0.5 * pr.y, 0.0, 1.5) * (1.0 + 0.46 * (1.0 - 0.9 * calm) * sin(p.x * 0.05 - p.y * 0.012 - turn(1.7)));
    var col = vec3<f32>(0.0);

    if (p.y < bk + 1.0) {
        // the far world, or its picture in the ice: the same code, seen at the mirrored place
        let ice = p.y > SHORE;
        let dep = max(p.y - VANISH, 1.0);
        let gp = vec2<f32>((p.x - 240.0) * 46.0 / dep, 900.0 / dep);       // a place on the ice
        var q = p;
        var soft_ = 0.0;
        if (ice) {
            q.y = 2.0 * SHORE - p.y;
            soft_ = clamp((p.y - SHORE) / 60.0, 0.15, 1.0);
            q.x += (vnoise(vec2<f32>(p.x * 0.05, p.y * 0.20)) - 0.5) * 3.0 * soft_;
        }
        let up = clamp(q.y / SHORE, 0.0, 1.0);
        col = mix(vec3<f32>(0.012, 0.020, 0.062), vec3<f32>(0.022, 0.070, 0.098), up * up);
        if (!ice) { col += stars(p) + vec3<f32>(0.75, 0.95, 0.90) * meteor(p); }
        col += aurora(q, soft_, pr.x, calm);
        col = cap_light(col, 0.40, 0.62);
        if (q.y > 188.0) {
            for (var i = 0; i < 2; i++) {
                let b = f32(i);
                let m = peak(q, 3.7 + 4.6 * b, 270.0 + 2.0 * b, 72.0 - 32.0 * b);
                col = mix(col, mix(mix(vec3<f32>(0.045, 0.095, 0.150), vec3<f32>(0.030, 0.066, 0.112), b), mix(vec3<f32>(0.20, 0.41, 0.44), vec3<f32>(0.17, 0.35, 0.38), b), m.y * (0.45 + 0.45 * lt)), m.x * (0.94 + 0.06 * b));
            }
            // cold air lies at their feet
            col = mix(col, vec3<f32>(0.050, 0.150, 0.165), 0.55 * smoothstep(236.0, 270.0, q.y));
            for (var i = 0; i < 2; i++) {
                let b = f32(i);
                let w = forest(q, SHORE - 1.0 + 1.5 * b, 5.2 + 2.2 * b, 7.0 - 4.0 * b, 25.0 + 5.0 * b, 3.0 + 8.0 * b);
                col = mix(col, mix(mix(vec3<f32>(0.020, 0.050, 0.066), vec3<f32>(0.010, 0.026, 0.036), b), vec3<f32>(0.13, 0.31, 0.28), w.y * lt * 0.8), w.x);
            }
        }
        if (!ice) {
            // a white line of shore, then the cabin on it
            col = mix(col, vec3<f32>(0.20, 0.38, 0.40) * (0.6 + 0.4 * lt), aa(SHORE - 2.4 + 1.2 * vnoise(vec2<f32>(p.x * 0.12, 2.0)) - p.y));
            col = cabin(col, p, lt);
        } else {
            // the ice: black and clear, so the sky lies in it, weaker where we look down into it
            let look = clamp((p.y - SHORE) / 105.0, 0.0, 1.0);
            let grain = vnoise(vec2<f32>(p.x * 0.055, p.y * 0.62 + 11.0)) * 0.6 + vnoise(vec2<f32>(p.x * 0.40, p.y * 0.13)) * 0.4;
            col = col * (0.62 + 0.80 * grain) + vec3<f32>(0.006, 0.022, 0.036);
            // the cabin's light, drawn out toward us
            let wx = p.x + 2.2 * (vnoise(vec2<f32>(p.x * 0.10, p.y * 0.55)) - 0.5);
            let far = p.y - SHORE;
            let wa = exp(-pow((wx - 306.75) / (1.8 + far * 0.03), 2.0)) + 0.75 * exp(-pow((wx - 316.6) / (2.0 + far * 0.03), 2.0));
            col += vec3<f32>(0.95, 0.46, 0.15) * wa * exp(-far / 42.0) * (0.45 + 0.55 * vnoise(vec2<f32>(p.x * 0.2, p.y * 0.7 + 5.0))) * 0.75;
            // cracks: long pale seams, each with its wall going down into the dark
            let cg = gp * vec2<f32>(0.0140, 0.160) + 0.10 * vec2<f32>(vnoise(gp * vec2<f32>(0.06, 0.9)), vnoise(gp * vec2<f32>(0.07, 0.8) + 9.0));
            let pxl = vec2<f32>(0.76 / dep, 166.0 / (dep * dep));
            var cd = vec2<f32>(0.0);
            for (var i = 0; i < 2; i++) {
                let z = mix(vec2<f32>(1.0), vec2<f32>(2.1, 2.6), f32(i));
                cd += select(vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), i == 1) * seams(cg * z + vec2<f32>(3.3, 1.7) + f32(i) * vec2<f32>(5.8, 3.5), pxl * z);
            }
            // some seams are healed: only here and there a finer one runs between the great ones
            cd += vec2<f32>(2.2 * smoothstep(0.42, 0.28, vnoise(cg * 1.3 + 21.0)), 4.0 * smoothstep(0.72, 0.58, vnoise(cg * 1.7 + 4.0)));
            let near = smoothstep(16.0, 62.0, dep);
            let crack = (exp(-cd.x * cd.x * 2.2) * (0.45 + 0.55 * vnoise(cg * 5.0)) + 0.40 * exp(-cd.y * cd.y * 1.6)) * near;
            let wall = exp(-cd.x / (1.5 + dep * 0.07)) * near;
            col += vec3<f32>(0.21, 0.42, 0.40) * crack * (0.45 + 0.5 * lt) + vec3<f32>(0.012, 0.050, 0.050) * wall;
            // the press runs through the ice and lights its cracks
            col += vec3<f32>(0.20, 0.85, 0.58) * pr.w * (crack * 0.75 + wall * 0.32 + 0.07);
            // snow the wind has left on it, in long low tongues
            let sn = vnoise(gp * vec2<f32>(0.045, 0.62) + 31.0) * 0.62 + vnoise(gp * vec2<f32>(0.14, 1.7) + 7.0) * 0.26 + vnoise(p * vec2<f32>(0.35, 0.8)) * 0.12;
            let sm = mix(0.30, smoothstep(0.56, 0.75, sn), smoothstep(8.0, 48.0, far));
            col = mix(col, mix(vec3<f32>(0.075, 0.145, 0.215), vec3<f32>(0.21, 0.43, 0.42), clamp(lt * (0.35 + 2.4 * (sn - 0.60)), 0.0, 1.0)), sm * 0.52);
        }
        // a veil of cold drifts along the shore
        let vy = p.y - SHORE - 2.0;
        let veil = exp(-vy * vy / 110.0) * smoothstep(0.35, 0.8, pnoise(vec2<f32>(p.x * 0.017 - scroll(0.05, 64.0), 4.5 + p.y * 0.05)));
        col = mix(col, vec3<f32>(0.13, 0.33, 0.33), veil * 0.30);
    }

    // the near bank
    var bed = vec3<f32>(0.08, 0.16, 0.24);
    if (p.y > 290.0) {
        let g = max(p.y - bk, 0.0);
        let z = vec2<f32>(p.x * 0.014 + g * 0.006, g * 0.034 + 2.0);
        let zs = z + vec2<f32>(0.03, -0.075);
        let rip = vnoise(vec2<f32>(p.x * 0.06 - g * 0.10, p.x * 0.03 + g * 0.30));
        let h0 = vnoise(z) + 0.30 * vnoise(z * 2.6 + 5.0);
        let h1 = vnoise(zs) + 0.30 * vnoise(zs * 2.6 + 5.0);
        let lit = clamp(0.40 + (h0 - h1) * 4.2 + (rip - 0.5) * 0.14, 0.0, 1.0);
        let lip = exp(-max(g, 0.0) / 3.2);
        var sc = mix(vec3<f32>(0.045, 0.090, 0.165), vec3<f32>(0.145, 0.300, 0.365), lit);
        sc += vec3<f32>(0.13, 0.40, 0.29) * lt * (lit * lit * 0.9 + 0.75 * lip);
        // where the fox came from: two by two
        let tv = clamp((p.y - 366.0) / 114.0, 0.0, 1.0);
        let tx = 270.0 + 46.0 * tv * tv - 22.0 * sin(tv * 3.6);
        let sp = 7.0 + 8.0 * tv;
        let row = floor((p.y - 366.0) / sp);
        let sx = select(-1.0, 1.0, row % 2.0 > 0.5) * (1.6 + 2.0 * tv);
        let fp = vec2<f32>(p.x - tx - sx, (fract((p.y - 366.0) / sp) - 0.5) * sp * 1.25);
        let fr = length(fp) - (0.9 + 1.7 * tv);
        let pit = aa(fr) * step(367.0, p.y);
        sc = mix(sc, vec3<f32>(0.030, 0.060, 0.120), pit * 0.75);
        sc += vec3<f32>(0.08, 0.20, 0.17) * aa(abs(fr - 0.8) - 0.2) * step(fp.y, 0.0) * step(367.0, p.y) * lt;
        // still crystals that blink as the light walks by
        let gg = floor(p / 5.0);
        let gh = hash(gg + 91.0);
        if (gh < 0.10) {
            let r = p - gg * 5.0 - 1.0 - 3.0 * vec2<f32>(hash(gg + 13.0), hash(gg + 29.0));
            let bl = max(sin(turn(0.6 + 0.23 * floor(5.0 * hash(gg + 7.0))) + gh * 900.0), 0.0);
            sc += vec3<f32>(0.62, 1.0, 0.88) * exp(-dot(r, r) * 2.2) * bl * bl * 0.55;
        }
        col = mix(col, sc, aa(bk - p.y));
        bed = sc;
    }
    if (p.y > SHORE) {
        let dz = p.y - VANISH;
        let gx = (p.x - 240.0) / dz * 60.0;
        let gz = 900.0 / dz + 0.5 * sin(gx * 0.02);
        let d1 = pnoise(vec2<f32>(gx * 0.034 - scroll(1.2, 64.0), gz * 0.55 + 5.0));
        let d2 = pnoise(vec2<f32>(gx * 0.085 - scroll(2.6, 64.0), gz * 1.5 + 40.0));
        let drift = smoothstep(0.52, 0.92, d1 * 0.6 + d2 * 0.5) * smoothstep(4.0, 24.0, dz);
        col = mix(col, vec3<f32>(0.32, 0.62, 0.58) * (0.5 + 0.5 * lt), drift * 0.42 * (1.0 - 0.95 * calm));
    }
    col = fox(col, p, lt);

    // the near spruces, the farther ones first
    let sway = vec2<f32>(0.0, -pr.z);
    for (var i = 0; i < len_(6); i++) {
        let p1 = fir1(i);
        let p2 = fir2(i);
        let foot = p.y - p1.y - p1.z;
        let ex = (p.x - p1.x) / (p1.w * p1.z * 1.02);
        let lean = (p.y - p1.y - p1.z) * 0.006 * sin(turn(0.33) + f32(i) * 1.9);
        let sp = spruce(p + sway + vec2<f32>(lean, 0.0), p1.x, p1.y, p1.z, p1.w, p2, f32(i) * 0.37 + 0.11, min(lt, 1.35), sign(HERO_X - p1.x));
        col = col * (1.0 - sp.a) + sp.rgb;
        // its lowest boughs lie in the drift
        let dr = p1.y + p1.z - 11.0 + 7.0 * vnoise(vec2<f32>(p.x * 0.085, f32(i))) + 6.0 * ex * ex;
        if (abs(ex) < 1.5 && foot > -30.0) {
            let dd = p.y - dr;
            // it stands in its own shadow: the light is behind it
            let sh = 1.0 - 0.45 * exp(-ex * ex * 2.0) * smoothstep(-1.0, 5.0, dd) * exp(-max(dd, 0.0) / 13.0);
            col = mix(col, bed * sh + vec3<f32>(0.05, 0.15, 0.11) * lt * exp(-abs(dd) / 1.8), aa(-dd * 0.8) * smoothstep(1.5, 1.25, abs(ex)));
        }
    }

    var fl = 0.0;
    for (var i = 0; i < 2; i++) {
        let b = f32(i);
        fl += flakes(p, 17.0 + 6.0 * b, 7.0 + 11.0 * b, 1.0 + 3.0 * b, 0.55 + 0.6 * b, 0.30 + 0.36 * b, 5.0 + 12.0 * b) * (0.42 + 0.26 * b);
    }
    col = mix(col, vec3<f32>(0.74, 0.92, 0.95), clamp(fl * (1.0 - 0.94 * calm), 0.0, 1.0));
    col *= 1.0 - 0.30 * calm;
    col += vec3<f32>(0.66, 1.0, 0.86) * powder(p) * 0.85;

    let base = px(i32(id.x), i32(id.y)).rgb;
    put(id.xy, mix(col, base, keep_bg(base)));
}

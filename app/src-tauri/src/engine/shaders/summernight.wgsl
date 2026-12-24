// Summer night: a meadow at the edge of a wood, just after dusk. A scene to work on: a press is a breath over the meadow,
// and it is calm behind the icons (`CALM`).
// Far to near: sky, moon, two lines of trees (all of it mirrored once in the pond), mist, the oak's branch with an
// owl, the bank, the meadow, flowers, fireflies, the nearest blades out of focus.
// X is the world's x (upright the middle 272 of it); yt counts from the top, yb from the bottom edge (272 there).
const TAU: f32 = 6.2831853;
const FLY: vec3<f32> = vec3<f32>(1.0, 0.80, 0.27);
const MOONC: vec3<f32> = vec3<f32>(0.62, 0.74, 0.86);

fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn soft(d: f32, w: f32) -> f32 { return 1.0 - smoothstep(-w, w, d); }
fn taper(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, ta: f32, tb: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h) - mix(ta, tb, h);
}
fn fbm(p: vec2<f32>) -> f32 {
    return 0.55 * vnoise(p) + 0.29 * vnoise(p * 2.03 + vec2<f32>(17.3, 9.1)) + 0.16 * vnoise(p * 4.1 + vec2<f32>(3.1, 41.7));
}
fn now_t() -> f32 { return f.time + 9.0; }
// a wave with period s, its phase cut before it is multiplied
fn wave(s: f32, ph: f32) -> f32 { return sin(TAU * (fract(now_t() / s) + ph)); }
fn wv(s: f32, ph: f32) -> f32 { return wave(s, ph) * (1.0 - 0.88 * CALM); }
// a slow drift there and back over 16 cells of noise, v its speed: never a jump, never a large number the hash could not take
fn run(v: f32) -> f32 { return 8.0 + 8.0 * sin(TAU * fract(now_t() * v / 50.0)); }

// --- a press: a breath over the meadow. It runs out from the finger as a ring; whatever it reaches answers when it gets there
const LAST: f32 = 4.0;
struct Breath { at: vec2<f32>, a: f32, end: f32 }          // its place in the scene's x and yb, its age (-1: none)
var<private> CALM: f32 = 0.0;                              // 1 in the middle of a key with an icon
var<private> STARS: f32 = 1.0;
fn breath(i: i32) -> Breath {
    let e = f.aux[i];
    let a = f.time - e.z;
    if (e.w < 0.5 || a < 0.0 || a >= LAST) { return Breath(vec2<f32>(0.0), -1.0, 0.0); }
    let vs = view_size();
    let v = to_view(e.xy);
    return Breath(vec2<f32>(v.x + select(0.0, 104.0, vs.y > 300.0), v.y - (vs.y - 272.0)), a, 1.0 - smoothstep(LAST - 1.1, LAST, a));
}
// how long ago the ring passed a place d away (negative: not yet)
fn since(d: f32, a: f32) -> f32 { return a + log(max(1.0 - d / 215.0, 0.02)) / 1.5; }
fn lamp_of(a: f32) -> f32 { return smoothstep(0.0, 0.17, a) * exp(-1.7 * a) * (1.0 - smoothstep(2.4, 3.6, a)); }
// one seed under its parasol; o from the parasol's root, the seed hangs below
fn seed_at(o0: vec2<f32>, tilt: f32, k: f32) -> f32 {
    let o = vec2<f32>(o0.x + o0.y * tilt, o0.y - o0.x * tilt) / k;
    if (dot(o, o) > 100.0) { return 0.0; }
    let l = length(o);
    let an = atan2(o.x, -o.y + 0.01);
    let hair = (0.35 + 0.65 * pow(0.5 + 0.5 * cos(an * 7.0), 2.0)) * (1.0 - smoothstep(1.15, 1.45, abs(an))) * (1.0 - smoothstep(5.0, 6.4, l));
    let stalk = 0.75 * aa((abs(o.x) - 0.15) * k) * step(0.0, o.y) * step(o.y, 7.0);
    return clamp(hair + stalk + aa((length((o - vec2<f32>(0.0, 7.4)) / vec2<f32>(0.8, 1.7)) - 1.0) * k), 0.0, 1.0);
}
// everything the presses do at this pixel, gathered in one loop (D3D12 compiles a loop slowly, seven of them for a minute)
var<private> BOW: vec2<f32>;                               // what grows goes over at once and swings back
var<private> STRAY: vec2<f32>;                             // a fly is blown away, circles and comes back (1 the whole way)
var<private> FLARE: f32;                                   // the light that runs out with the ring
var<private> LAMP: vec3<f32>;                              // the light under the finger, as `li`
var<private> RIPPLE: vec2<f32>;                            // the pond's rings: height, crest
var<private> OWL: vec2<f32>;                               // where it looks, how much it heeds
var<private> THIN: f32;                                    // how many seeds the dandelion has given away
var<private> SEED: vec2<f32> = vec2<f32>(99.0);            // from the nearest flying seed
var<private> SEEDK: vec3<f32> = vec3<f32>(0.0, 1.0, 0.0);  // its tilt, size, how much of it is there
var<private> GLOW: vec4<f32>;                              // the flies out of the grass: glow, core; the finger's glow; mist
const PUFF: vec2<f32> = vec2<f32>(340.0, 226.0);
fn gather(p: vec2<f32>, dp: f32, hz: f32, down: f32) {
    for (var i = 3; i >= 0; i--) {
        let br0 = breath(i);
        let a = br0.a;
        if (a >= 0.0) {
            let q = p - br0.at;
            let d = length(q);
            let s = max(since(d, a), 0.0);
            let n = q / (d + 36.0);
            let reach = 1.0 - smoothstep(60.0, 195.0, d);
            BOW += n * 32.0 * smoothstep(0.0, 0.20, s) * exp(-1.35 * s) * cos(4.4 * s) * reach * br0.end;
            STRAY += (n + vec2<f32>(-n.y, n.x) * 0.55 * sin(s * 2.6)) * smoothstep(0.0, 0.7, s) * (1.0 - smoothstep(1.3, 3.9, a)) * reach;
            FLARE = max(FLARE, 1.25 * smoothstep(0.0, 0.14, s) * exp(-s) * (1.0 - smoothstep(90.0, 205.0, d)) * br0.end);
            let g = lamp_of(a);
            LAMP += vec3<f32>(-q / (d + 9.0), 1.0) * g * 1.7 / (1.0 + d * d / 3000.0) * (1.0 - smoothstep(90.0, 165.0, d));
            let w = (d - 150.0 * (1.0 - exp(-1.9 * a))) / (13.0 + 16.0 * a);
            GLOW.w = max(GLOW.w, 0.34 * exp(-w * w) * smoothstep(0.0, 0.18, a) * (1.0 - smoothstep(0.4, 1.9, a)));
            GLOW.z += g * (0.50 * exp(-d / 17.0) + 0.38 * exp(-d * d / 2600.0));
            // the breath touches the water below or above the finger
            let sw = max(a - 0.10, 0.0);
            let wr = length(vec2<f32>(q.x, (dp - clamp(br0.at.y + down - hz, 15.0, 52.0)) * 2.5));
            let e = sin((wr - sw * 52.0) * 0.40) * exp(-abs(wr - sw * 44.0) / 20.0) * smoothstep(0.0, 0.18, sw) * (1.0 - smoothstep(1.2, 3.6, sw)) * (1.0 - 0.5 * CALM);
            RIPPLE += vec2<f32>(e * 2.4, max(e, 0.0));
            // the owl turns to the newest
            let ow = smoothstep(0.08, 0.36, a) * (1.0 - smoothstep(2.7, 3.7, a));
            OWL = vec2<f32>(mix(OWL.x, clamp((br0.at.x - 139.0) / 50.0, -1.0, 1.0) * 5.4, ow), max(OWL.y, ow));
            // the dandelion, when it stands near, gives the seeds; else some lay in the grass
            let near = length(br0.at - PUFF);
            let own = near < 125.0;
            let s0 = select(a - 0.05, since(near, a), own);
            THIN = max(THIN, select(0.0, smoothstep(0.0, 0.5, s0) * (1.0 - smoothstep(2.0, 3.9, a)), own));
            let O = select(br0.at, PUFF, own);
            for (var j = 0; j < 15; j++) {
                let fj = f32(j);
                let r = hash(vec2<f32>(fj + 1.0, 21.0));
                let an = fj * 2.39996 + r + 0.9 * a * (1.0 - 2.0 * f32(j % 2)) * (0.4 + r);
                let l = length(q - vec2<f32>(cos(an), sin(an) * 0.82) * (4.0 + (28.0 + 88.0 * r) * (1.0 - exp(-1.9 * a))) + vec2<f32>(0.0, 9.0 * a));
                let b = smoothstep(0.0, 0.16, a) * (0.30 + 0.70 * smoothstep(0.05, 0.45, a)) * (0.62 + 0.38 * cos(a * (4.0 + 3.0 * r) + fj)) * (1.0 - smoothstep(1.7 + 0.7 * r, 3.0 + 0.9 * r, a));
                GLOW += vec4<f32>(b * (0.75 * exp(-l / 3.4) + 0.22 * exp(-l / 9.0)) * (1.0 - smoothstep(20.0, 30.0, l)), b * soft(l - 1.7, 0.8), 0.0, 0.0);
                let t0 = s0 - 0.05 * f32(j % 5);
                let t1 = max(t0, 0.0);
                let r2 = fract(r * 57.0);
                let sa = -1.5708 + (fj - 5.0) * 0.42 + 0.3 * (r - 0.5);
                let run1 = 1.0 - exp(-1.25 * t1);
                let o = p - O - vec2<f32>(cos(sa) * 1.15, sin(sa) * 0.80) * (12.0 + (52.0 + 62.0 * r) * run1) - vec2<f32>(6.0 * sin(t1 * 2.1 + r * 9.0) * run1, -7.0 * t1);
                if (j < 11 && t0 > 0.0 && dot(o, o) < dot(SEED, SEED)) {
                    SEED = o;
                    SEEDK = vec3<f32>(0.35 * sin(t1 * 1.9 + r2 * 6.0) + 0.45 * cos(sa) * exp(-t1), 1.0 + 0.35 * r2, smoothstep(0.0, 0.2, t1) * (1.0 - smoothstep(2.0 + 0.5 * r2, 3.1 + 0.7 * r2, a)));
                }
            }
        }
    }
    BOW /= 1.0 + dot(BOW, BOW) / 1600.0;
}
// what flies up at a press: a thin mist, the finger's glow, fireflies out of the grass, the dandelion's seeds
fn flown(below: vec3<f32>, p: vec2<f32>) -> vec3<f32> {
    var c = mix(below, vec3<f32>(0.50, 0.60, 0.60), GLOW.w * (0.35 + 0.90 * smoothstep(0.25, 0.75, vnoise(p * 0.055 + 7.0))));
    c += FLY * GLOW.z;
    c = mix(c, vec3<f32>(0.80, 0.88, 0.92) + FLY * 0.5 * min(GLOW.z, 1.0), seed_at(SEED, SEEDK.x, SEEDK.y) * SEEDK.z * 0.92);
    return mix(c + FLY * GLOW.x, vec3<f32>(1.0, 0.96, 0.66), min(GLOW.y, 1.0));
}

// --- the fireflies' light: a quick rise, a slow fall; their beats run over the meadow as a wave
fn flash(at: vec2<f32>, id: f32) -> f32 {
    let per = 5.2 + 1.9 * fract(id * 7.31);
    let u = fract(now_t() / per - at.x / 760.0 + at.y / 900.0 + id * 0.42) * per;
    let own = smoothstep(0.0, 0.45, u) * (1.0 - smoothstep(1.3, 3.9, u));
    // now and then a whole part of the meadow answers: a ring that runs out from one place
    let big = now_t() / 26.0;
    let k = floor(big) % 97.0;
    let o = vec2<f32>(80.0 + 320.0 * hash(vec2<f32>(k, 3.0)), 190.0);
    let w = (length((at - o) * vec2<f32>(1.0, 1.4)) - fract(big) * 26.0 * 62.0) / 46.0;
    let rest = max(own, exp(-w * w) * 1.15 * (1.0 - smoothstep(6.0, 9.0, fract(big) * 26.0)));
    return max(mix(rest, 0.28, CALM * 0.94), FLARE * (1.0 - 0.4 * CALM));
}
fn near_fly(i: i32) -> vec2<f32> {
    var home = array<vec2<f32>, 9>(vec2<f32>(118.0, 122.0), vec2<f32>(56.0, 196.0), vec2<f32>(178.0, 190.0), vec2<f32>(246.0, 128.0),
        vec2<f32>(306.0, 206.0), vec2<f32>(398.0, 196.0), vec2<f32>(432.0, 146.0), vec2<f32>(32.0, 116.0), vec2<f32>(226.0, 226.0));
    let h = home[i];
    if (i == 8) { return h; }
    let k = f32(i);
    let o = h + vec2<f32>(19.0 * wave(17.0 + 2.3 * k, k * 0.37) + 7.0 * wave(7.1 + 0.7 * k, k * 0.61), 12.0 * wave(13.0 + 1.9 * k, k * 0.23) + 5.0 * wave(5.3 + 0.6 * k, k * 0.83));
    return o;
}
// fine points over the pond: one in a cell, it never leaves it
fn far_flies(p: vec2<f32>, st: f32) -> f32 {
    let cs = vec2<f32>(23.0, 15.0);
    let c = vec2<f32>(floor(p.x / cs.x + 3.7 * hash(vec2<f32>(floor(p.y / cs.y), 71.0))), floor(p.y / cs.y));
    let id = hash(c + 5.3);
    let shift = vec2<f32>(3.7 * hash(vec2<f32>(c.y, 71.0)), 0.0);
    if (id < 0.36) { return 0.0; }
    let mid = (c + 0.5 - shift) * cs;
    let o = mid + vec2<f32>(6.0 * wv(9.0 + 6.0 * id, id * 3.0), 3.0 * wv(7.0 + 5.0 * id, id * 9.0));
    let d = length((p - o) * vec2<f32>(1.0, st));
    return (exp(-d * d * 0.75) + 0.28 * exp(-d * 0.62)) * (0.10 + flash(o, id)) * smoothstep(0.0, 3.0, 11.5 - abs(p.x - mid.x));
}

// --- the far picture: sky, stars, moon, trees. `h` is the height over the far bank in pixels, `top` the sky's height
fn far_view(x: f32, h: f32, top: f32, moon: vec2<f32>, ts: f32) -> vec3<f32> {
    let v = clamp(h / top, 0.0, 1.2);
    var c = mix(vec3<f32>(0.70, 0.53, 0.33), vec3<f32>(0.37, 0.47, 0.45), smoothstep(0.10, 0.42, v));
    c = mix(c, vec3<f32>(0.115, 0.255, 0.40), smoothstep(0.30, 0.72, v));
    c = mix(c, vec3<f32>(0.035, 0.085, 0.215), smoothstep(0.60, 1.12, v));
    c *= 1.0 - 0.32 * smoothstep(60.0, 330.0, abs(x - 215.0));
    // long thin clouds, lit from below by what is left of the day
    let cl = fbm(vec2<f32>(x * 0.011 + run(0.010), h * 0.062 + 0.5 * vnoise(vec2<f32>(x * 0.02, 4.0))));
    let cm = smoothstep(select(0.46, 0.40, top > 200.0), select(0.74, 0.70, top > 200.0), cl) * smoothstep(0.25, 0.5, v);
    c = mix(c, mix(vec3<f32>(0.52, 0.43, 0.42), vec3<f32>(0.13, 0.20, 0.33), smoothstep(0.35, 0.95, v)), cm * 0.75);
    // stars
    let sg = floor(vec2<f32>(x, h) / 17.0);
    let sr = hash(sg + 2.7);
    if (sr > 0.52) {
        let so = (sg + 0.2 + 0.6 * vec2<f32>(hash(sg + 9.1), hash(sg + 4.4))) * 17.0;
        let sd = length(vec2<f32>(x, h) - so);
        c += vec3<f32>(0.80, 0.88, 1.0) * exp(-sd * sd * 1.3) * (0.25 + 0.75 * fract(sr * 37.0)) * (0.75 + 0.25 * wv(3.0 + 4.0 * fract(sr * 91.0), sr)) * smoothstep(0.42, 0.85, v) * (1.0 - cm) * STARS;
    }
    // the moon, low, a little warm
    let m = vec2<f32>(x, h) - moon;
    let ml = length(m);
    c += vec3<f32>(0.30, 0.29, 0.22) * exp(-max(ml - 22.0, 0.0) / 15.0) * 0.8 + vec3<f32>(0.12, 0.15, 0.17) * exp(-max(ml - 22.0, 0.0) / 60.0);
    if (ml < 24.0) {
        let s = m / 22.0;
        let maria = smoothstep(0.40, 0.66, fbm(s * 1.7 + vec2<f32>(11.2, 5.9)));
        let rays = vnoise(s * 9.0 + 31.0);
        var mc = mix(vec3<f32>(1.0, 0.95, 0.80), vec3<f32>(0.70, 0.69, 0.64), maria * 0.85) * (0.94 + 0.08 * rays);
        mc *= 0.80 + 0.20 * sqrt(max(1.0 - dot(s, s), 0.0));
        c = mix(c, mix(mc, c, cm * 0.35), aa(ml - 22.0));
    }
    let x0 = x;
    let h0 = h;
    // two lines of trees: a broad-leaved wood with spruces in groups; it closes in on both sides
    for (var l = 0; l < 2; l++) {
        let fl = f32(l);
        let k0 = mix(ts, 1.0 + (ts - 1.0) * 0.45, fl);
        let x = 240.0 + (x0 - 240.0) / k0;
        let h = h0 / k0;
        let cw = 13.0 - 3.0 * fl;
        let side = smoothstep(230.0, 20.0, x0) * 20.0 + smoothstep(385.0, 480.0, x0) * 16.0;
        let hill = mix(35.0 + 8.0 * sin(x * 0.017 + 1.0) + select(0.0, 19.0, top > 200.0) * smoothstep(300.0, 120.0, x0), 15.0 + side * 1.05 + 5.0 * sin(x * 0.031), fl);
        let bx = x + fl * 137.0;
        // the crowns: big, middle and small bumps on one another
        let q1 = fract(bx / 27.0) - 0.5;
        let q2 = fract(bx / 11.3 + 0.3) - 0.5;
        let canopy = hill * (0.50 + 0.52 * vnoise(vec2<f32>(bx * 0.043, 2.0))) + 7.0 * (1.0 - 4.0 * q1 * q1) * vnoise(vec2<f32>(floor(bx / 27.0), 5.0))
            + 3.2 * sqrt(max(1.0 - 4.0 * q2 * q2, 0.0)) + 2.6 * vnoise(vec2<f32>(bx * 0.42, h * 0.3)) + 1.6 * vnoise(vec2<f32>(bx * 1.1, h * 0.7));
        var cov = aa((h - canopy) * 0.8 * k0);
        let leaf = fbm(vec2<f32>(bx * 0.13, h * 0.17 + fl * 9.0));
        var lit = smoothstep(0.42, 0.72, leaf) * 0.55 + 0.5 * smoothstep(5.0, 0.0, canopy - h);
        let g = floor(x / cw);
        for (var i = -1; i <= 1; i++) {
            let id = g + f32(i);
            let r = hash(vec2<f32>(id, 11.0 + fl * 7.0));
            let r2 = hash(vec2<f32>(id, 23.0 + fl * 7.0));
            if (vnoise(vec2<f32>(id * 0.36, 30.0 + fl * 9.0)) + 0.25 * r2 < 0.56) { continue; }
            let ox = x - (id + 0.2 + 0.6 * r2) * cw;
            let ht = hill * (0.88 + 0.62 * r);
            let u = clamp(h / ht, 0.0, 1.0);
            let k = fract((1.0 - u) * ht / 4.2 + 0.18 * sign(ox) + 0.05 * ox);
            let hw = (1.0 - u) * ht * 0.21 * (0.60 + 0.50 * k) + 0.35;
            let e = aa(max(abs(ox) - hw, h - ht) * k0);
            if (e > 0.0) { cov = max(cov, e); lit = mix(lit, clamp(ox / max(hw, 1.0) * sign(moon.x - x0), 0.0, 1.0) * (0.4 + 0.6 * k), e); }
        }
        let near_moon = exp(-abs(x0 - moon.x) / 60.0);
        var tc = mix(vec3<f32>(0.125, 0.225, 0.270), vec3<f32>(0.022, 0.058, 0.068), fl);
        tc += vec3<f32>(0.11, 0.14, 0.13) * lit * (0.30 + 0.8 * near_moon) * mix(0.8, 0.45, fl);
        tc = mix(tc, vec3<f32>(0.24, 0.32, 0.33), (1.0 - smoothstep(0.0, 26.0, h)) * mix(0.55, 0.34, fl));
        c = mix(c, tc, cov);
    }
    return c;
}

// --- one row of grass. p: x and yb; li: the flies' light here (its direction and sum)
struct Row { base: f32, cell: f32, h0: f32, h1: f32, w: f32, lean: f32, seed: f32, blur: f32 }
fn grass(below: vec3<f32>, p: vec2<f32>, r: Row, dark: vec3<f32>, tip: vec3<f32>, li: vec3<f32>, k: f32) -> vec3<f32> {
    var c = below;
    if (p.y < r.base - r.h1 - 6.0) { return c; }
    let g = floor(p.x / r.cell);
    for (var i = -3; i <= 3; i++) {
        let id = g + f32(i);
        let a = hash(vec2<f32>(id, r.seed));
        let b = hash(vec2<f32>(id, r.seed + 5.1));
        let e = hash(vec2<f32>(id, r.seed + 9.7));
        let h = mix(r.h0, r.h1, a * a * 0.7 + 0.3 * e);
        let t = (r.base - p.y) / h;
        if (t > 1.0) { continue; }
        let tt = max(t, 0.0);
        let root = (id + 0.5 + 0.8 * (b - 0.5)) * r.cell;
        let sway = (1.5 * wv(4.7 + 1.6 * b, root / 260.0) + 1.1 * wv(7.9 + e, root / 170.0)) * h / 60.0;
        let bend = (e - 0.5) * 2.0 * r.lean + sway;
        let hw = r.w * (0.7 + 0.6 * b) * pow(1.0 - tt, 0.65) * (0.75 + 0.5 * tt * (1.6 - tt));
        let ox = p.x - root - bend * tt * (0.42 + 0.58 * tt);
        let sl = bend * (0.42 + 1.16 * tt) / h;
        let d = (abs(ox) - hw) / sqrt(1.0 + sl * sl);
        let cov = clamp(0.5 - d / r.blur, 0.0, 1.0) * clamp((1.0 - t) * h / r.blur, 0.0, 1.0);
        if (cov <= 0.0) { continue; }
        let s = clamp(ox / max(hw, 0.5), -1.0, 1.0);
        var bc = mix(dark, tip, tt * (0.35 + 0.65 * tt) * (0.35 + 0.95 * e)) * (0.62 + 0.62 * b) * (0.90 + 0.22 * s);
        bc += tip * 0.75 * smoothstep(0.35, 1.0, s) * smoothstep(0.15, 0.8, tt);
        let lam = max(0.60 * li.z + 0.75 * (s * li.x - 0.30 * li.y), 0.0);
        bc += mix(vec3<f32>(0.42, 0.62, 0.13), vec3<f32>(0.72, 0.70, 0.22), b) * lam * k;
        c = mix(c, bc, cov);
    }
    return c;
}

struct Lit { c: vec3<f32>, a: f32 }
// an ox-eye daisy, tilted; o from its middle, R its radius
fn daisy(o0: vec2<f32>, R: f32, tilt: f32, sd: f32, li: vec3<f32>) -> Lit {
    var res: Lit;
    let cs = cos(tilt);
    let sn = sin(tilt);
    var o = vec2<f32>(o0.x * cs + o0.y * sn, -o0.x * sn + o0.y * cs);
    let up = o;
    o.y = (o.y - dot(o0, o0) / R * 0.10) / 0.66;
    let r = length(o);
    let a = atan2(o.y, o.x) / TAU + 0.5;
    var c = vec3<f32>(0.0);
    var al = 0.0;
    for (var l = 0; l < 2; l++) {
        let n = 13.0;
        let u = a * n + f32(l) * 0.5 + sd;
        let id = floor(u) - n * floor((floor(u) + 0.5) / n);
        let q = hash(vec2<f32>(id + sd * 31.0, f32(l) + 2.0));
        let len = R * (0.86 + 0.18 * q);
        let w = (fract(u) - 0.5 + 0.10 * (q - 0.5)) * TAU / n * r;
        let s = clamp(r / len, 0.0, 1.0);
        let hw = R * 0.155 * sqrt(max(1.0 - pow(abs(s - 0.58) / 0.44, 2.4), 0.0));
        let cov = aa(max(abs(w) - hw, r - len)) * step(0.10, s);
        let e = w / max(hw, 0.5);
        var pc = mix(vec3<f32>(0.20, 0.27, 0.41), vec3<f32>(0.49, 0.58, 0.71), s) * (0.72 + 0.28 * f32(l));
        pc *= 0.88 - 0.14 * e - 0.10 * cos(e * 9.0) * s - 0.20 * up.y / R;
        let n2 = o / max(r, 1.0);
        let lam = max(0.60 * li.z + 0.55 * dot(n2 * 0.7 + vec2<f32>(-0.4 * e, 0.0), li.xy), 0.0);
        pc += vec3<f32>(1.0, 0.86, 0.50) * lam * (0.75 + 0.25 * f32(l)) * (0.9 - 0.1 * cos(e * 9.0));
        c = mix(c, pc, cov);
        al = max(al, cov);
    }
    let dr = length(vec2<f32>(up.x, (up.y + R * 0.05) / 0.72));
    let rd = R * 0.30;
    let q2 = up / rd;
    let bump = vnoise(up * 1.15 + sd * 20.0);
    var dc = vec3<f32>(0.44, 0.30, 0.07) * (0.62 + 0.5 * bump - 0.34 * q2.y + 0.15 * q2.x);
    dc += vec3<f32>(1.0, 0.62, 0.12) * max(0.55 * li.z + 0.6 * dot(q2, li.xy), 0.0) * (0.6 + 0.6 * bump);
    c = mix(c * (1.0 - 0.45 * soft(dr - rd - 1.0, 2.5)), dc, aa(dr - rd));
    res.c = c;
    res.a = max(al, aa(dr - rd));
    return res;
}
// a dandelion's clock: three shells of little parasols on stalks round a dark heart
fn clock_head(o: vec2<f32>, R: f32, li: vec3<f32>) -> Lit {
    var res: Lit;
    let r = length(o);
    if (r > R * 1.12) { return res; }
    let a = atan2(o.y, o.x) / TAU + 0.5;
    let n0 = o / max(r, 0.5);
    let face = 0.60 + 0.40 * dot(n0, vec2<f32>(0.35, -0.93));
    var br = 0.0;
    for (var l = 0; l < 3; l++) {
        let fl = f32(l);
        let n = 21.0 - 5.0 * fl;
        let u = a * n + fl * 0.41;
        let b0 = floor(u);
        for (var i = -1; i <= 1; i++) {
            let k = b0 + f32(i);
            let id = k - n * floor((k + 0.5) / n);
            let q = hash(vec2<f32>(id, fl + 40.0));
            let ee = R * (0.79 - 0.25 * fl) * (0.87 + 0.19 * q);
            let w = (u - k - 0.5 + 0.22 * (q - 0.5)) * TAU / n * r;
            // the stalk
            br += 0.24 * exp(-w * w * 1.6) * step(r, ee) * smoothstep(R * 0.12, R * 0.30, r);
            // the parasol: hairs that open outwards from the stalk's end
            let q1 = vec2<f32>(w, r - ee);
            let ql = length(q1);
            let an = atan2(q1.x, q1.y + 0.01);
            let hair = 0.42 + 0.50 * pow(0.5 + 0.5 * cos(an * 6.0), 2.0);
            br += (0.80 - 0.28 * fl) * hair * (1.0 - smoothstep(1.15, 1.6, abs(an))) * (1.0 - smoothstep(R * 0.17, R * 0.235, ql)) * (0.55 + 0.45 * smoothstep(0.0, R * 0.2, ql));
            br += (0.7 - 0.2 * fl) * exp(-ql * ql * 1.5);
        }
    }
    let ball = 1.0 - smoothstep(R * 1.00, R * 1.09, r);
    var c = mix(vec3<f32>(0.30, 0.40, 0.52), vec3<f32>(0.84, 0.92, 0.97), face * face);
    let lam = max(0.75 * li.z + 0.5 * dot(n0, li.xy), 0.0);
    c = c * (0.55 + 0.38 * face) + vec3<f32>(1.0, 0.80, 0.40) * lam;
    // behind the hairs the ball is a soft, dim mist
    let al = clamp(br * 0.80, 0.0, 0.95);
    let mistc = vec3<f32>(0.090, 0.140, 0.165) * (0.6 + 0.8 * face) + vec3<f32>(0.42, 0.34, 0.15) * lam * 0.8;
    let hd = r - R * 0.15;
    let hc = vec3<f32>(0.13, 0.105, 0.075) * (1.2 - o.y / R * 2.5) + vec3<f32>(0.5, 0.36, 0.14) * lam;
    res.a = max(1.0 - (1.0 - al) * (1.0 - 0.62 * ball), aa(hd)) * ball;
    res.c = mix(mix(mistc, c, al / max(1.0 - (1.0 - al) * 0.38, 0.01)), hc, aa(hd));
    return res;
}
// a harebell hanging from (0,0); `lamp`: a firefly sits in it
fn bell(o0: vec2<f32>, R: f32, tilt: f32, lamp: f32, li: vec3<f32>) -> Lit {
    var res: Lit;
    let cs = cos(tilt);
    let sn = sin(tilt);
    let o = vec2<f32>(o0.x * cs + o0.y * sn, -o0.x * sn + o0.y * cs);
    let L = R * 1.85;
    let u = clamp(o.y / L, 0.0, 1.0);
    let hw = R * (0.80 * sqrt(clamp(u * 2.4, 0.0, 1.0)) * (1.0 - 0.08 * u) + 0.36 * u * u * u * u);
    let s = clamp(o.x / max(hw, 0.6), -1.0, 1.0);
    let lob = L * (0.90 + 0.13 * abs(cos(s * 1.45 * 2.1)));
    let d = max((abs(o.x) - hw) * 0.92, max(o.y - lob, -o.y));
    let ns = sqrt(max(1.0 - s * s, 0.0));
    let vein = 1.0 - 0.16 * smoothstep(0.75, 1.0, abs(cos(asin(s * 0.98) * 5.0)));
    var c = mix(vec3<f32>(0.10, 0.12, 0.34), vec3<f32>(0.34, 0.37, 0.74), clamp(0.30 + 0.38 * ns + 0.28 * s - 0.15 * u, 0.0, 1.0)) * vein;
    c += vec3<f32>(0.20, 0.24, 0.32) * smoothstep(0.70, 0.98, s) * 0.8;
    c += vec3<f32>(0.75, 0.55, 0.62) * max(0.5 * li.z + 0.6 * s * li.x, 0.0);
    // the light inside shines through the petals
    let q = vec2<f32>(o.x / R, (o.y - L * 0.66) / R);
    c += (vec3<f32>(1.0, 0.62, 0.34) * exp(-dot(q, q) * 1.5) + vec3<f32>(0.42, 0.22, 0.34) * exp(-dot(q, q) * 0.35)) * lamp * vein;
    // the dark mouth's edge
    c *= 1.0 - 0.35 * smoothstep(lob - 3.0, lob, o.y) * (1.0 - 0.7 * lamp);
    let cal = min(length((o - vec2<f32>(0.0, -0.5)) / vec2<f32>(1.0, 0.8)) - R * 0.24, min(taper(o, vec2<f32>(0.0), vec2<f32>(-R * 0.62, R * 0.36), 1.1, 0.2), taper(o, vec2<f32>(0.0), vec2<f32>(R * 0.62, R * 0.36), 1.1, 0.2)));
    res.c = mix(c, vec3<f32>(0.06, 0.13, 0.10) + vec3<f32>(0.3, 0.4, 0.1) * li.z, aa(cal));
    res.a = max(aa(d), aa(cal));
    return res;
}

// a pale moth; o from its middle, w how far its wings are open
fn moth(below: vec3<f32>, o0: vec2<f32>, w: f32, k: f32, li: f32) -> vec3<f32> {
    let o = vec2<f32>(o0.x * 0.94 + o0.y * 0.34, -o0.x * 0.34 + o0.y * 0.94) / k;
    if (dot(o, o) > 190.0) { return below; }
    let x = abs(o.x) / max(w, 0.12);
    let a = vec2<f32>(x - 5.4, o.y + 2.6);
    let fw = vec2<f32>(a.x * 0.88 - a.y * 0.47, a.x * 0.47 + a.y * 0.88) / vec2<f32>(6.2, 3.1);
    let hw = (vec2<f32>(x - 3.7, o.y - 3.0)) / vec2<f32>(3.7, 3.4);
    let d1 = (length(fw) - 1.0) * 3.0 * min(1.0, w + 0.3);
    let d2 = (length(hw) - 1.0) * 3.0 * min(1.0, w + 0.3);
    let vein = 0.86 + 0.14 * cos(atan2(o.y + 1.0, x) * 13.0);
    var hc = vec3<f32>(0.50, 0.53, 0.50) * vein * (1.0 - 0.25 * smoothstep(0.55, 0.9, length(hw)));
    var fc = vec3<f32>(0.66, 0.67, 0.58) * vein;
    fc *= 1.0 - 0.38 * smoothstep(0.10, 0.0, abs(fract(length(vec2<f32>(x, o.y)) * 0.27) - 0.5));
    fc = mix(fc, vec3<f32>(0.22, 0.16, 0.12), aa((length(a - vec2<f32>(0.8, 0.2)) - 0.9) * 1.2) * 0.8);
    let l = 0.80 + 0.25 * w + 0.8 * li;
    var c = mix(below, hc * l, aa(d2 * k));
    c = mix(c, fc * l, aa(d1 * k));
    let bd = (length(o / vec2<f32>(1.3, 4.2)) - 1.0) * 1.6;
    return mix(c, vec3<f32>(0.42, 0.38, 0.31) * l, aa(bd * k));
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let vs = view_size();
    let tall = vs.y > 300.0;
    let vp = to_view(vec2<f32>(id.xy) + 0.5);
    let x = vp.x + select(0.0, 104.0, tall);
    let yt = vp.y;
    let yb = vp.y - (vs.y - 272.0);
    let p = vec2<f32>(x, yb);
    let hz = select(113.0, 247.0, tall);                   // the far bank
    // calm in the middle of a key that has an icon; the window's edges stay alive
    let pp = vec2<f32>(id.xy) + 0.5;
    let kc = abs(pp - clamp(floor(pp / vec2<f32>(100.0, 99.0)), vec2<f32>(0.0), vec2<f32>(4.0, 2.0)) * vec2<f32>(100.0, 99.0) - vec2<f32>(39.5, 37.5));
    CALM = filled(pp) * (1.0 - smoothstep(26.0, 37.0, max(kc.x, kc.y)));
    let own_look = clamp(2.2 * wave(23.0, 0.05), -1.0, 1.0) * 3.0;
    OWL = vec2<f32>(own_look, 0.0);
    gather(p, yt - hz, hz, vs.y - 272.0);
    let u0 = BOW;
    let fl0 = FLARE;
    STARS = (1.0 - 0.6 * CALM) * (1.0 + 2.2 * fl0);
    // what grows is looked up where it stood before the breath: its foot stays, its top goes over and down
    let sway0 = clamp((286.0 - yb) / 62.0, 0.0, 1.0);
    let gp = p - (u0 * vec2<f32>(1.0, 0.45) + vec2<f32>(0.0, 0.22 * length(u0))) * sway0;
    let sq = select(1.95, 1.18, tall);                     // how much the mirror is pressed together
    let moon = vec2<f32>(341.0, select(75.0, 121.0, tall));

    // --- the light of the near flies at this place, and what one sees of them
    var li = vec3<f32>(0.0);
    var halo = 0.0;
    var body = vec4<f32>(0.0);
    var core = 0.0;
    for (var i = 0; i < 9; i++) {
        let a = near_fly(i) + STRAY * 24.0;
        let q = p - a;
        let d2 = dot(q, q);
        if (d2 > 9000.0) { continue; }
        let b = flash(a, f32(i) * 0.37 + 0.11) * 0.92 + 0.08;
        let d = sqrt(d2);
        let w = b * (1.35 / (1.0 + d2 / 620.0)) * (1.0 - smoothstep(50.0, 94.0, d));
        li += vec3<f32>(-q / (d + 5.0), 1.0) * w;
        if (i < 8) {
            halo += b * (0.85 * exp(-d / 6.5) + 0.30 * exp(-d / 25.0) * (1.0 - smoothstep(60.0, 94.0, d)));
            // the beetle: lantern below, dark back, two wings that blur
            let dir = select(-1.0, 1.0, i % 2 == 0);
            let o = vec2<f32>(q.x * dir * 0.88 + q.y * 0.47, -q.x * dir * 0.47 + q.y * 0.88);
            core += b * soft(length(o / vec2<f32>(3.6, 2.3)) - 1.0, 0.42);
            let bk = soft(length((o - vec2<f32>(4.4, -1.0)) / vec2<f32>(3.4, 1.7)) - 1.0, 0.35);
            body.x = max(body.x, bk * smoothstep(0.15, 0.6, b) * 0.5);
        }
    }
    li += LAMP;
    li.z += 0.16 * fl0;
    li = min(li, vec3<f32>(1.5));
    halo *= 1.0 - 0.70 * CALM;
    core *= 1.0 - 0.85 * CALM;
    body.x *= 1.0 - 0.85 * CALM;

    // --- the far view, in the pond upside down
    let dp = yt - hz;
    let water = dp > 0.0;
    var vx = x;
    var h = -dp;
    var rip = 0.0;
    var crest = 0.0;
    if (water) {
        let z = dp / 70.0;
        rip = 0.6 * wv(3.7, dp * 0.115 / (0.5 + z) + 0.7 * vnoise(vec2<f32>(x * 0.018, dp * 0.09))) + 0.4 * wv(2.6, dp * 0.21 / (0.6 + z) + x * 0.004);
        // a fish now and then: rings that go out
        let k = now_t() / 19.0;
        let kk = floor(k) % 61.0;
        let ft = fract(k) * 19.0;
        let fo = vec2<f32>(150.0 + 160.0 * hash(vec2<f32>(kk, 8.0)), select(36.0, 70.0, tall));
        let fr = length((vec2<f32>(x, dp) - fo) * vec2<f32>(1.0, 2.7));
        let ring = sin((fr - ft * 11.0) * 0.55) * exp(-abs(fr - ft * 9.0) / 11.0) * (1.0 - smoothstep(3.0, 7.0, ft));
        rip += ring * 2.2 * (1.0 - 0.8 * CALM);
        rip += RIPPLE.x;
        crest = RIPPLE.y;
        let sl2 = (vnoise(vec2<f32>(x * 0.022 + run(0.11), dp * 0.62 - run(0.42))) - 0.5) * (1.0 - 0.85 * CALM);
        vx += rip * (0.7 + 2.6 * z) + sl2 * 17.0 * min(z, 1.2);
        h = dp * sq + rip * (0.6 + 2.2 * z);
    }
    var c = far_view(vx, max(h, 0.0), hz, moon, select(1.0, 2.35, tall));
    if (water) {
        let z = clamp(dp / 75.0, 0.0, 1.0);
        c = mix(c * vec3<f32>(0.70, 0.80, 0.88), vec3<f32>(0.030, 0.085, 0.135), 0.16 + 0.26 * z);
        let md = length(vec2<f32>(vx, h) - moon) - 21.0;
        c += vec3<f32>(0.36, 0.32, 0.20) * soft(md, 3.0) * (0.10 + 0.90 * mix(smoothstep(0.25, 0.62, vnoise(vec2<f32>(x * 0.035 - run(0.13), dp * 0.55 + run(0.37)))), 0.45, CALM * 0.88)) + vec3<f32>(0.10, 0.10, 0.075) * exp(-max(md, 0.0) / 16.0);
        // glitter on the moon's road
        let road = exp(-pow(abs(x - moon.x) / (10.0 + 16.0 * z), 2.0));
        let gl2 = mix(smoothstep(0.55, 0.95, vnoise(vec2<f32>(x * 0.10 + run(0.35), dp * 0.75 - run(0.5))) * 0.75 + rip * 0.25), 0.12, CALM * 0.88);
        c += vec3<f32>(0.95, 0.86, 0.62) * road * (gl2 * 0.70 + 0.13);
        c += vec3<f32>(0.05, 0.07, 0.08) * rip * (0.3 + 0.7 * road) * 0.7;
        c += vec3<f32>(0.17, 0.19, 0.17) * crest * (0.7 + 0.8 * road);
    }
    // mist over the pond, in two sheets that pass each other
    let mb = exp(-pow(abs(dp - 5.0) / select(17.0, 26.0, tall), 2.0));
    let m1 = fbm(vec2<f32>(x * 0.012 - run(0.045), dp * 0.050 + 3.0));
    let m2 = fbm(vec2<f32>(x * 0.021 + run(0.070), dp * 0.085 + 20.0));
    let mist = clamp(mb * (0.25 + 0.95 * smoothstep(0.30, 0.75, m1)) + 0.42 * smoothstep(0.42, 0.80, m2) * exp(-pow(abs(dp - 24.0) / 26.0, 2.0)), 0.0, 1.0);
    let mcol = mix(vec3<f32>(0.23, 0.35, 0.40), vec3<f32>(0.55, 0.61, 0.60), exp(-abs(x - moon.x) / 85.0) * 0.8 + 0.18 * exp(-abs(x - 200.0) / 90.0));
    c = mix(c, mcol, mist * select(0.66, 0.80, tall));
    // the far fireflies and their sparks in the water
    {
        let few = 1.0 - 0.80 * CALM;
        for (var k = 0; k < 2; k++) {
            var at = vec2<f32>(x, yt) - STRAY * 15.0;
            var st = 1.0;
            var amt = 1.05 * smoothstep(hz - 50.0, hz - 26.0, yt) * (1.0 - smoothstep(180.0, 200.0, yb));
            if (k == 1) {
                at = vec2<f32>(x + rip * 0.35, hz - dp * 0.9);
                st = 0.36;
                amt = 0.34 * smoothstep(1.0, 8.0, dp) * (1.0 - smoothstep(26.0, 52.0, dp)) * (0.85 + 0.15 * sin(dp * 1.3 + x));
            }
            if (amt > 0.0) { c += FLY * far_flies(at, st) * amt * few; }
        }
    }

    // --- the oak at the left: trunk, a branch, leaves, the owl
    if (x < 262.0 && yt < 116.0 || x < 34.0) {
        let by = 61.0 + 5.0 * sin(x * 0.026 + 0.5) - 0.00055 * (x - 139.0) * (x - 139.0) * step(139.0, x) + 0.5 * wv(6.3, 0.0) * x / 240.0;
        let bw = mix(6.2, 0.7, clamp(x / 238.0, 0.0, 1.0)) + 0.9 * (vnoise(vec2<f32>(x * 0.16, 2.0)) - 0.5);
        var bd = max(abs(yt - by) - bw, x - 240.0);
        bd = min(bd, taper(vec2<f32>(x, yt), vec2<f32>(60.0, 62.0), vec2<f32>(104.0, 20.0), 3.2, 0.7));
        bd = min(bd, taper(vec2<f32>(x, yt), vec2<f32>(182.0, 58.0), vec2<f32>(214.0, 34.0), 1.7, 0.4));
        bd = min(bd, taper(vec2<f32>(x, yt), vec2<f32>(20.0, 64.0), vec2<f32>(46.0, -6.0), 5.0, 2.4));
        let tw = 15.0 + 5.0 * smoothstep(110.0, 40.0, yt) * step(yt, 110.0) + 11.0 * smoothstep(150.0, 262.0, yb) + 1.6 * sin(yt * 0.09);
        bd = min(bd, x - tw);
        let bark = vnoise(vec2<f32>(x * 0.55, yt * 0.10)) * 0.6 + vnoise(vec2<f32>(x * 1.1, yt * 0.23)) * 0.4;
        var wc = mix(vec3<f32>(0.022, 0.036, 0.045), vec3<f32>(0.080, 0.105, 0.115), bark * smoothstep(-15.0, 0.0, bd));
        wc += vec3<f32>(0.11, 0.14, 0.15) * smoothstep(-2.4, 0.0, bd) * select(step(yt, by), 1.0, x < tw + 1.0) * 0.7;
        wc += FLY * 0.40 * li.z * bark;
        c = mix(c, wc, aa(bd));
        // leaves: one in a cell, two sheets, thick over the branch and at its end
        for (var l = 0; l < 2; l++) {
            let fl = f32(l);
            let cw = 8.4 - 1.0 * fl;
            let wind = vec2<f32>(1.1 * wv(5.1 + fl, x / 190.0), 0.7 * wv(4.3, x / 130.0 + 0.3));
            let q = (vec2<f32>(x, yt) + wind - u0 * 0.5) / cw + fl * 0.5;
            let base = floor(q);
            for (var j = 0; j < 4; j++) {
                let g = base + vec2<f32>(f32(j % 2), f32(j / 2)) - step(fract(q), vec2<f32>(0.5));
                let r = hash(g + 3.0 + fl * 50.0);
                let gp = (g - fl * 0.5 + 0.5) * cw;
                let crown = 25.0 + 30.0 * vnoise(vec2<f32>(gp.x * 0.030 + 3.0, 7.0)) - gp.x * 0.16 - gp.y;
                let end = 5.5 - abs(gp.y - 53.0 + 0.16 * (gp.x - 170.0) - 5.0 * sin(gp.x * 0.13)) * 0.62 - max(172.0 - gp.x, 0.0) * 0.7 - max(gp.x - 236.0, 0.0) * 0.9;
                if (max(crown, end) + 13.0 * (r - 0.55) - 6.0 * step(crown, -8.0) * fract(r * 13.0) < 0.0) { continue; }
                let o = (q - g - 0.5) * cw + vec2<f32>(r - 0.5, fract(r * 17.0) - 0.5) * 3.0;
                let an = r * 19.0;
                let e = vec2<f32>(o.x * cos(an) + o.y * sin(an), -o.x * sin(an) + o.y * cos(an));
                let u = clamp((e.x + 5.2) / 10.4, 0.0, 1.0);
                let hw = 2.9 * sin(u * 3.0) * (0.72 + 0.28 * abs(cos(u * 11.0)));     // an oak's lobes
                let d = max(abs(e.y) - hw, abs(e.x) - 5.1);
                var lc = mix(vec3<f32>(0.018, 0.045, 0.050), vec3<f32>(0.050, 0.110, 0.095), fract(r * 7.0)) * (1.0 + 0.5 * fl);
                lc += vec3<f32>(0.08, 0.11, 0.10) * smoothstep(0.0, 1.0, e.y / 2.6) * fl;
                lc *= 1.0 - 0.3 * aa(abs(e.y) - 0.2);
                lc += vec3<f32>(0.55, 0.60, 0.15) * li.z * 0.5;
                c = mix(c, lc, aa(d));
            }
        }
        // the owl: it sleeps, wakes, looks round, blinks
        let o = vec2<f32>(x, yt) - vec2<f32>(139.0, 43.0);
        if (abs(o.x) < 22.0 && abs(o.y) < 38.0) {
            // a press wakes it: it turns its head to the finger, all eyes
            let look = OWL.x;
            let heed = OWL.y;
            let ho = o - vec2<f32>(look * 0.35, -13.5);
            var d = length((o - vec2<f32>(0.0, 3.0)) / vec2<f32>(11.0, 16.5)) * 12.5 - 12.5;
            let hd = length(ho / vec2<f32>(1.12, 0.95)) - 9.2;
            d = min(d, hd);
            let ears = min(taper(ho, vec2<f32>(-6.5, -5.0), vec2<f32>(-9.8, -13.5), 2.8, 0.3), taper(ho, vec2<f32>(6.5, -5.0), vec2<f32>(9.8, -13.5), 2.8, 0.3));
            d = min(d, ears);
            d = min(d, taper(o, vec2<f32>(0.0, 14.0), vec2<f32>(-2.0, 29.0), 5.0, 3.4));
            let feather = vnoise(vec2<f32>(o.x * 0.9, o.y * 0.42)) * 0.6 + 0.4 * vnoise(o * 1.3);
            var oc = mix(vec3<f32>(0.040, 0.050, 0.062), vec3<f32>(0.150, 0.145, 0.140), feather * feather * 1.2);
            let belly = soft(length((o - vec2<f32>(1.0, 5.0)) / vec2<f32>(6.0, 11.0)) - 1.0, 0.35);
            oc = mix(oc, vec3<f32>(0.21, 0.20, 0.19) * (0.55 + 0.75 * step(0.55, vnoise(vec2<f32>(o.x * 1.1, o.y * 0.55 + 9.0)))), belly * 0.65);
            let wing = abs(o.x) - 6.6 - 0.012 * (o.y - 2.0) * (o.y - 2.0);     // folded wings
            oc *= 1.0 - 0.45 * aa(abs(wing) - 0.5) * step(-9.0, o.y) * step(o.y, 16.0);
            oc += vec3<f32>(0.055, 0.050, 0.045) * step(0.0, wing) * step(-8.0, o.y) * step(0.5, fract(o.y * 0.23 + abs(o.x) * 0.12));
            // the two discs of its face
            let fx = vec2<f32>(abs(ho.x - look * 0.5) - 4.1, ho.y - 0.6);
            let fd = length(fx) - 4.7;
            oc = mix(oc, vec3<f32>(0.40, 0.35, 0.29) * (0.8 + 0.2 * cos(atan2(fx.y, fx.x) * 14.0)), aa(fd) * 0.85);
            oc *= 1.0 - 0.5 * aa(abs(fd) - 0.5);
            let wake0 = smoothstep(0.02, 0.05, fract(now_t() / 31.0 + 0.72)) * (1.0 - smoothstep(0.62, 0.66, fract(now_t() / 31.0 + 0.72)));
            let bl = 1.0 - smoothstep(0.06, 0.10, abs(fract(now_t() / 5.3) - 0.5) * 5.3 / 2.0);
            let wake = max(wake0, heed);
            let open = wake * (1.0 - bl * (1.0 - heed) * (1.0 - CALM));
            let ed = max(length(fx) - 2.9 - 0.8 * heed, abs(fx.y) - (3.0 + 0.8 * heed) * open);
            oc = mix(oc, vec3<f32>(1.0, 0.66, 0.14), aa(ed) * step(0.03, open));
            oc = mix(oc, vec3<f32>(0.02), aa(max(length(fx - vec2<f32>(0.0)) - 1.45, ed)) * step(0.03, open));
            oc = mix(oc, vec3<f32>(0.42, 0.38, 0.32), aa(taper(ho - vec2<f32>(look * 0.5, 0.0), vec2<f32>(0.0, 1.6), vec2<f32>(0.0, 4.4), 1.2, 0.3)));
            oc *= (0.72 + 0.62 * smoothstep(-9.0, 10.0, o.x)) * 1.12;
            oc += MOONC * 0.10 * smoothstep(2.0, 11.0, o.x) * (0.4 + 0.6 * feather);
            oc += MOONC * 0.46 * smoothstep(-2.0, 0.0, d) * smoothstep(-2.0, 7.0, o.x);
            c = mix(c, oc, aa(d));
            c = mix(c, vec3<f32>(0.24, 0.20, 0.13), aa(length((vec2<f32>(abs(o.x) - 4.0, o.y - 17.5)) / vec2<f32>(1.3, 1.0)) - 2.3) * 0.8);
        }
    }

    // --- the bank and the meadow
    if (yb > 128.0) {
        let edge = 183.0 + 4.0 * sin(x * 0.021) + 3.0 * vnoise(vec2<f32>(x * 0.06, 5.0));
        let fog = fbm(vec2<f32>(x * 0.016 + run(0.05), yb * 0.045));
        var gc = mix(vec3<f32>(0.075, 0.150, 0.150), vec3<f32>(0.020, 0.052, 0.050), smoothstep(182.0, 240.0, yb));
        gc += vec3<f32>(0.07, 0.10, 0.10) * fog * (1.0 - smoothstep(180.0, 236.0, yb));
        gc += vec3<f32>(0.22, 0.32, 0.07) * li.z * 0.8;
        c = mix(c, gc, soft(edge + 4.0 - yb, 7.0));
    }
    // --- the meadow's far row with the middle fireflies, its middle row, then a few long blades that bow over
    if (yb > 128.0) {
        for (var k = 0; k < 3; k++) {
            var row = Row(208.0, 3.7, 17.0, 44.0, 0.95, 9.0, 3.0, 1.0);
            var dark = vec3<f32>(0.020, 0.057, 0.056);
            var tip = vec3<f32>(0.165, 0.285, 0.235);
            if (k == 0) { dark = vec3<f32>(0.050, 0.115, 0.118); }
            if (k == 1) { row = Row(262.0, 6.4, 34.0, 86.0, 1.75, 17.0, 14.0, 1.0); tip = vec3<f32>(0.095, 0.205, 0.160); }
            if (k == 2) { row = Row(284.0, 27.0, 62.0, 138.0, 2.3, 50.0, 57.0, 1.0); tip = vec3<f32>(0.130, 0.270, 0.200); }
            c = grass(c, gp, row, dark, tip, li, select(0.78, 0.50, k == 0));
            if (k > 0) { continue; }
        // the middle fireflies: one in a cell, they light the haze round them
        let cs = vec2<f32>(58.0, 40.0);
        let g = floor(vec2<f32>(x + 29.0 * f32(i32(floor(yb / cs.y)) % 2), yb) / cs);
        let mid = hash(g + 77.7);
        if (mid > 0.22) {
            let mo = (g + 0.5) * cs - vec2<f32>(29.0 * f32(i32(g.y) % 2), 0.0) + vec2<f32>(12.0 * wv(12.0 + 7.0 * mid, mid * 5.0), 6.0 * wv(8.0 + 6.0 * mid, mid * 11.0));
            let q = p - STRAY * 13.0 - mo;
            let d = length(q);
            let b = 0.08 + 0.92 * flash(mo, mid);
            let e = 1.0 - smoothstep(9.0, 15.0, d);
            c += FLY * (exp(-d * d * 0.22) * 1.1 + 0.40 * exp(-d / 3.6)) * b * e * (1.0 - 0.80 * CALM);
            li += vec3<f32>(-q / (d + 4.0), 1.0) * b * 0.55 * exp(-d / 6.0) * e;
        }
        }
    }

    if (yb > 128.0) {
        // small flowers further off in the grass
        let fcs = vec2<f32>(16.0, 13.0);
        let fg = floor(gp / fcs);
        let fr2 = hash(fg + 61.0);
        if (fr2 > 0.74 && length(p - vec2<f32>(340.0, 226.0)) > 25.0 && yb > 182.0 && yb < 247.0) {
            let fo = gp - (fg + vec2<f32>(0.25 + 0.5 * fract(fr2 * 31.0), 0.32 + 0.36 * fract(fr2 * 57.0))) * fcs - vec2<f32>(0.7 * wv(5.0 + fr2, x / 260.0), 0.0);
            let fz = 1.2 + 1.5 * smoothstep(187.0, 235.0, fg.y * fcs.y);
            let fd = length(fo / vec2<f32>(1.0, 0.82));
            let pet = 0.84 + 0.16 * cos(atan2(fo.y * 1.6, fo.x) * 7.0);
            let warm = step(0.86, fr2);
            let bc = mix(vec3<f32>(0.36, 0.45, 0.55), vec3<f32>(0.36, 0.30, 0.60), warm) + vec3<f32>(1.0, 0.80, 0.40) * li.z * 0.6;
            c = mix(c, bc, aa(fd - fz * 1.25 * pet) * 0.9);
            c = mix(c, vec3<f32>(0.62, 0.42, 0.10), aa(fd - fz * 0.34) * (1.0 - warm) * 0.9);
        }
    }
    let before = c;
    // --- the hedgehog crosses the meadow, stops, sniffs, goes on
    let hk = fract(now_t() / 58.0 + 0.045);
    let hs = hk * 58.0;
    let hx = -34.0 + hs * 15.0 + 9.0 * sin(hs * 0.9);
    let ho = p - vec2<f32>(hx, 261.0);
    if (abs(ho.x) < 34.0 && yb > 228.0) {
        let q = ho / vec2<f32>(19.5, 17.0);
        let r = length(q);
        let an = atan2(q.y, q.x);
        let sp = abs(fract(an * 7.6 + r * 0.6) - 0.5) * 2.0;
        let dome = max((r - 0.92 - 0.11 * sp) * 16.0, ho.y - 3.0);
        let face = min(taper(ho, vec2<f32>(13.0, -2.5), vec2<f32>(25.5, 0.5 + 0.6 * wv(0.9, 0.0)), 7.0, 1.5), length((ho - vec2<f32>(13.5, -9.0)) / vec2<f32>(0.9, 1.1)) - 2.7);
        var fc = vec3<f32>(0.25, 0.20, 0.155) * (0.85 - ho.y * 0.05) + vec3<f32>(0.9, 0.66, 0.36) * li.z * 0.5;
        fc = mix(fc, vec3<f32>(0.01), aa(length(ho - vec2<f32>(18.0, -3.6)) - 1.35));
        fc = mix(fc, vec3<f32>(0.9), aa(length(ho - vec2<f32>(18.5, -4.1)) - 0.3));
        fc = mix(fc, vec3<f32>(0.01), aa(length(ho - vec2<f32>(26.2, 0.2)) - 1.7));
        let step1 = sin(hs * 5.0) * 2.0;
        let feet = min(taper(ho, vec2<f32>(-9.0, 1.0), vec2<f32>(-9.0 + step1, 5.5), 2.4, 1.6), taper(ho, vec2<f32>(11.0, 1.0), vec2<f32>(11.0 - step1, 5.5), 2.4, 1.6));
        c = mix(c, vec3<f32>(0.10, 0.08, 0.07), aa(feet));
        c = mix(c, fc, aa(face));
        let st = 0.5 + 0.5 * cos(an * 48.0 + floor(r * 5.0) * 2.4);
        var sc = mix(vec3<f32>(0.055, 0.050, 0.055), vec3<f32>(0.33, 0.29, 0.25), st * (0.25 + 0.75 * fract(r * 5.0)) * (0.55 - 0.5 * q.y));
        sc += FLY * 0.55 * max(0.5 * li.z + 0.6 * dot(q, li.xy), 0.0) * (0.35 + 0.65 * st);
        c = mix(c, sc, aa(max(dome, (ho.x - 13.5 - ho.y * 0.35) * 0.9)));
        c = mix(c, before, 0.75 * CALM);
    }

    {
    let p = gp;
    let x = gp.x;
    let yb = gp.y;
    // --- the flowers: root x, head x, head y, kind (0 daisy, 1 umbel, 2 clock, 3 harebell, 4 timothy); size, tilt
    if (yb > 20.0) {
        var ha = array<vec4<f32>, 17>(
            vec4<f32>(196.0, 187.0, 118.0, 4.0), vec4<f32>(276.0, 270.0, 134.0, 4.0), vec4<f32>(384.0, 375.0, 126.0, 4.0), vec4<f32>(12.0, 24.0, 134.0, 4.0),
            vec4<f32>(306.0, 314.0, 150.0, 4.0), vec4<f32>(476.0, 463.0, 48.0, 1.0), vec4<f32>(448.0, 432.0, 108.0, 1.0), vec4<f32>(78.0, 62.0, 146.0, 0.0),
            vec4<f32>(112.0, 137.0, 138.0, 0.0), vec4<f32>(420.0, 425.0, 226.0, 0.0), vec4<f32>(258.0, 226.0, 200.0, 3.0), vec4<f32>(262.0, 256.0, 214.0, 3.0),
            vec4<f32>(332.0, 340.0, 226.0, 2.0), vec4<f32>(176.0, 160.0, 218.0, 0.0), vec4<f32>(22.0, 36.0, 226.0, 0.0), vec4<f32>(460.0, 463.0, 214.0, 3.0), vec4<f32>(112.0, 113.0, 238.0, 0.0));
        var hb = array<vec2<f32>, 17>(
            vec2<f32>(1.0, 0.0), vec2<f32>(0.85, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 0.0),
            vec2<f32>(0.8, 0.0), vec2<f32>(0.78, 0.0), vec2<f32>(1.12, 0.0), vec2<f32>(11.0, 0.5),
            vec2<f32>(20.0, -0.25), vec2<f32>(16.5, 0.25), vec2<f32>(13.0, 0.10), vec2<f32>(10.5, -0.12),
            vec2<f32>(23.0, 0.0), vec2<f32>(15.0, 0.30), vec2<f32>(18.0, -0.22), vec2<f32>(9.5, -0.10), vec2<f32>(9.5, -0.35));
        var puff = vec2<f32>(-99.0);
        var um1 = vec2<f32>(-99.0);
        var um2 = vec2<f32>(-99.0);
        for (var i = 0; i < 17; i++) {
            let A = ha[i];
            let B = hb[i];
            let kind = i32(A.w);
            let fi = f32(i);
            if (abs(x - (A.x + A.y) * 0.5) > 52.0 || yb < A.z - 34.0) { continue; }
            let hgt = 290.0 - A.z;
            let sw = (1.7 * wv(5.3 + 0.37 * fi, A.y / 260.0) + 1.0 * wv(8.7 + 0.2 * fi, A.y / 170.0)) * hgt / 90.0;
            var head = vec2<f32>(A.y + sw * f32(i != 10), A.z);
            // the stem
            var top = head;
            let dir = sign(A.y - A.x);
            if (kind == 3) { top = head + vec2<f32>(-dir * B.x * 0.95, -1.0); }
            if (kind == 1) { top = head + vec2<f32>(0.0, 27.0 * B.x); }
            let t = clamp((290.0 - yb) / (290.0 - top.y), 0.0, 1.0);
            let cx = mix(A.x, top.x, t * (0.45 + 0.55 * t));
            let sl = (top.x - A.x) * (0.45 + 1.1 * t) / (290.0 - top.y);
            let hw = mix(1.7, 0.95, t);
            let sd = (abs(x - cx) - hw) / sqrt(1.0 + sl * sl);
            var sc = mix(vec3<f32>(0.030, 0.075, 0.070), vec3<f32>(0.080, 0.150, 0.125), t) * (1.0 + 0.5 * clamp((x - cx) / hw, -1.0, 1.0));
            sc += vec3<f32>(0.55, 0.66, 0.18) * max(0.5 * li.z + 0.6 * clamp((x - cx) / hw, -1.0, 1.0) * li.x, 0.0) * 0.75;
            c = mix(c, sc, aa(max(sd, top.y - yb)));
            // two leaves on the stem of daisies and bells
            if (kind == 0 || kind == 3) {
                for (var j = 0; j < 2; j++) {
                    let lt = 0.36 + 0.26 * f32(j);
                    let ly = 290.0 - lt * (290.0 - top.y);
                    let lx = mix(A.x, top.x, lt * (0.45 + 0.55 * lt));
                    let sg = select(-1.0, 1.0, (i + j) % 2 == 0);
                    let o = (p - vec2<f32>(lx, ly)) * vec2<f32>(sg, 1.0);
                    let u = clamp(o.x / 19.0, 0.0, 1.0);
                    let mid2 = -15.0 * u * (1.5 - u);
                    let lw = 2.7 * sin(3.1416 * pow(u, 0.75)) * (0.8 + 0.2 * abs(sin(u * 16.0)));
                    let ld = max(abs(o.y - mid2) * 0.8 - lw, max(-o.x, o.x - 19.0));
                    let up2 = clamp((mid2 - o.y) / 2.5, -1.0, 1.0);
                    var lc = vec3<f32>(0.045, 0.105, 0.090) * (1.1 + 0.6 * up2) + vec3<f32>(0.50, 0.64, 0.16) * max(0.5 * li.z - 0.5 * up2 * li.y, 0.0) * 0.8;
                    c = mix(c, lc, aa(ld));
                }
            }
            if (kind == 0) {
                if (length(p - head) > B.x * 1.6) { continue; }     // its droop folds back far away
                let e = daisy(p - head, B.x, B.y + 0.03 * sw, fi * 0.173, li);
                c = mix(c, e.c, e.a);
            } else if (kind == 1) {
                if (i == 5) { um1 = top; } else { um2 = top; }
            } else if (kind == 2) {
                puff = head;
            } else if (kind == 3) {
                let o = p - head - vec2<f32>(-dir * B.x * 0.475, -1.0);
                let rr = vec2<f32>(B.x * 0.475, B.x * 0.5);
                c = mix(c, sc, aa(max((abs(length(o / rr) - 1.0)) * rr.x - 0.8, o.y)));
                var lamp = 0.0;
                if (i == 10) { lamp = 0.14 + 0.86 * flash(vec2<f32>(226.0, 226.0), 3.07); }
                let e = bell(p - head, B.x, B.y + 0.03 * sw, lamp, li * select(1.0, 0.0, i == 10));
                c = mix(c, e.c, e.a);
            } else {
                // timothy: a close spike with fine bristles
                let L = 33.0 * B.x;
                let u = (yb - head.y) / L;
                if (u > -0.12 && u < 1.0) {
                    let ox = x - cx - select(0.0, 0.0, u < 0.0);
                    let br = abs(fract(yb * 0.42 + abs(ox) * 0.30) - 0.5) * 2.0;
                    let w = 3.6 * B.x * sqrt(max(1.0 - pow(abs(u - 0.47) / 0.55, 2.6), 0.0));
                    let d = abs(ox) - w - 1.5 * br * step(0.5, w);
                    let s = clamp(ox / max(w, 0.8), -1.0, 1.0);
                    var tc = mix(vec3<f32>(0.060, 0.100, 0.095), vec3<f32>(0.24, 0.27, 0.22), br * 0.6 + 0.3 * s) + vec3<f32>(0.10, 0.12, 0.12) * smoothstep(0.4, 1.0, s);
                    tc += vec3<f32>(0.95, 0.80, 0.34) * max(0.5 * li.z + 0.6 * s * li.x, 0.0) * (0.5 + 0.5 * br);
                    c = mix(c, tc, aa(d));
                }
            }
        }
        // cow parsley: rays from one point, each with its own small umbel of two rows of florets
        if (um1.x > 0.0 || um2.x > 0.0) {
            for (var n = 0; n < 18; n++) {
                let second = n > 8;
                let top = select(um1, um2, second);
                let sz = select(0.78, 1.12, second);
                let fi = select(5.0, 6.0, second);
                let j = f32(n % 9);
                let a = (j - 4.0) * 0.255 + 0.06 * sin(j * 5.0);
                let len = (30.0 + 2.5 * sin(j * 2.6 + fi)) * sz;
                let e = top + vec2<f32>(sin(a) * 1.12, -cos(a) * 0.93) * len;
                let ray = vec3<f32>(0.066, 0.130, 0.112) + vec3<f32>(0.41, 0.50, 0.14) * li.z * 0.5;
                c = mix(c, ray, aa(taper(p, top, e, 0.65, 0.35)));
                let o = p - e;
                if (abs(o.x) > 11.0 || abs(o.y) > 9.0) { continue; }
                c = mix(c, ray * 0.85, 0.6 * aa(taper(vec2<f32>(abs(o.x), o.y), vec2<f32>(0.0, 3.5), vec2<f32>(5.0 * sz, -1.0), 0.3, 0.2)));
                for (var w = 0; w < 2; w++) {
                    let row = f32(w);
                    let m = clamp(round((o.x / (1.28 * sz) + 5.0 - row) * 0.5) * 2.0 + row, row, 10.0 - row);
                    let r = hash(vec2<f32>(m + 3.0, j * 3.7 + fi));
                    let fx = (m - 5.0) * 1.28 * sz;
                    let fo = o - vec2<f32>(fx + (r - 0.5) * 0.7, -2.9 * sz * (1.0 - fx * fx / 62.0) + row * 2.3 + (fract(r * 9.0) - 0.5) * 1.0);
                    let fd = length(fo) - (1.15 + 0.45 * r) * sz;
                    let fc = mix(vec3<f32>(0.25, 0.34, 0.42), vec3<f32>(0.66, 0.74, 0.78), clamp(0.45 * r + 0.55 * (1.0 - row) - 0.25 * fo.y + 0.12 * fo.x * sign(341.0 - x), 0.0, 1.0)) + vec3<f32>(1.0, 0.84, 0.42) * li.z * 0.75;
                    c = mix(c, fc, aa(fd) * 0.92);
                }
            }
        }
        if (puff.x > 0.0) {
            let e = clock_head(p - puff, 23.0, li);
            // it gives some seeds away and is full again at the end
            c = mix(c, e.c, e.a * (1.0 - 0.55 * THIN * smoothstep(5.0, 14.0, length(p - puff))));
        }
    }

    }

    // --- a moth comes to the cow parsley and leaves again
    let mt = fract(now_t() / 47.0 + 0.71) * 47.0;
    if (mt < 20.0) {
        let far = pow(1.0 - smoothstep(0.0, 6.0, mt), 2.0) + pow(smoothstep(14.0, 20.0, mt), 2.0);
        let mp = vec2<f32>(384.0 + 34.0 * sin(mt * 0.61) + 7.0 * sin(mt * 2.3), 62.0 + 25.0 * cos(mt * 0.83) + 5.0 * sin(mt * 3.1)) + vec2<f32>(120.0, -60.0) * far;
        c = mix(moth(c, p - mp - STRAY * 12.0, 0.22 + 0.78 * abs(sin(mt * 9.0)), 1.05, li.z), c, 0.88 * CALM);
    }

    // --- the near fireflies themselves
    c = mix(c, vec3<f32>(0.10, 0.06, 0.03) + FLY * 0.30 * halo, body.x);
    c += FLY * halo * (1.0 - 0.6 * body.x);
    c = mix(c, vec3<f32>(1.0, 0.96, 0.66), clamp(core, 0.0, 1.0));

    let lit0 = c;
    c = mix(flown(c, p), lit0, 0.35 * CALM);

    // --- the nearest blades, out of focus: the eye looks between them
    if (yb > 168.0) {
        c = grass(c, gp, Row(286.0, 17.0, 26.0, 82.0, 3.1, 30.0, 31.0, 2.6), vec3<f32>(0.008, 0.026, 0.028), vec3<f32>(0.028, 0.074, 0.064), li, 0.50);
    }
    // no hard white
    let l = dot(c, vec3<f32>(0.299, 0.587, 0.114));
    c = c * (1.0 - 0.18 * smoothstep(0.75, 1.4, l));
    put(id.xy, c);
}

// The round attic window of one of the town's own houses, seen from inside: a hole cut in baked dough, royal
// icing piped round it, twelve sweets and forty-eight sugar pearls, a candle on the sill. Outside, at dusk: the
// pond with its three skaters, the houses, the train, the cookie moon, and a kid who has climbed up to look in.
// 240 px round (240,136), always upright. All light is linear until the last lines (the grade of the keys).
const TAU: f32 = 6.2831853;
const GLASS: f32 = 89.5;                       // where the pane ends and the cut edge of the dough begins
const LIP: f32 = 93.2;                         // the front edge of the hole
const FOC: f32 = 300.0;
const HOR: f32 = 12.0;                          // the horizon, px under the middle
const CAMH: f32 = 2.05;
const GLOW = vec3<f32>(1.0, 0.43, 0.085);
const ICING = vec3<f32>(0.86, 0.85, 0.86);
const RED = vec3<f32>(0.62, 0.025, 0.03);
const GREEN = vec3<f32>(0.04, 0.34, 0.13);
const MOON_L = vec3<f32>(0.46, 0.66, -0.59);
const MOON_C = vec3<f32>(0.21, 0.37, 0.80);

var<private> T: f32;
var<private> eye_x: f32;
var<private> flame: vec2<f32>;                 // where the flame stands
var<private> bright: f32;                      // how strongly it burns
var<private> keep: f32;                        // what of the kid the shade leaves alone: its eyes
var<private> hop: f32;                         // the start a press gives: 0..1
var<private> since: f32;                       // seconds since the last press, 99 without one

fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn soft(d: f32, w: f32) -> f32 { return 1.0 - smoothstep(-w, w, d); }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.299, 0.587, 0.114)); }
// a loop length the compiler cannot know: DirectX would write each round out (keys: 7.5 s against 2)
fn upto(n: u32) -> i32 { return i32(min(f.size.x, n)); }
// `step` is the name of the first program here, so its namesake is written out
fn past(e: f32, x: f32) -> f32 { return select(0.0, 1.0, x >= e); }
fn wrap(t: f32, s: f32) -> f32 { return t - s * floor(t / s); }
fn wave(period: f32, ph: f32) -> f32 { return sin((fract(f.time / period) + ph) * TAU); }
fn rot(p: vec2<f32>, a: f32) -> vec2<f32> { let c = cos(a); let s = sin(a); return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y); }
fn smin(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}
fn box3(p: vec3<f32>, h: vec3<f32>, r: f32) -> f32 {
    let d = abs(p) - h + vec3<f32>(r);
    return length(max(d, vec3<f32>(0.0))) + min(max(d.x, max(d.y, d.z)), 0.0) - r;
}
fn box2(p: vec2<f32>, h: vec2<f32>, r: f32) -> f32 {
    let d = abs(p) - h + vec2<f32>(r);
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - r;
}
fn seg2(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0));
}

// ------------------------------------------------------------------ the town outside
// x, z, turn, size (a house: 1; a tree: its height); the first three are houses
const NO = 7;
const OBS = array<vec4<f32>, 7>(
    vec4<f32>(-2.55, 11.6, -0.50, 1.0), vec4<f32>(0.10, 16.2, 0.10, 1.0), vec4<f32>(3.0, 13.2, 0.52, 1.0),
    vec4<f32>(-1.45, 15.2, 0.3, 1.7), vec4<f32>(1.55, 15.0, 0.9, 1.45), vec4<f32>(-3.7, 14.4, 0.0, 2.0), vec4<f32>(-1.42, 12.75, 1.7, 1.0));
const HB = vec4<f32>(0.85, 0.85, 0.95, 0.85); // half width, half depth, wall, roof

fn house(p: vec3<f32>) -> vec2<f32> {
    let top = HB.z + HB.w;
    let len = length(vec2<f32>(HB.x, HB.w));
    let sl = vec2<f32>(HB.x, -HB.w) / len;
    let nn = vec2<f32>(-sl.y, sl.x);
    let q = vec2<f32>(abs(p.x), p.y - top);
    let e = dot(q, nn);
    let s = dot(q, sl);
    var r = vec2<f32>(max(max(q.x - HB.x, abs(p.z) - HB.y), e), 1.0);
    let l2 = (len + 0.16) * 0.5;
    let slab = box3(vec3<f32>(s - l2, e - 0.035, p.z), vec3<f32>(l2, 0.04, HB.y + 0.12), 0.02);
    if (slab < r.x) { r = vec2<f32>(slab, 2.0); }
    let run = 0.045 * sin(p.z * 9.0) + 0.02 * sin(p.z * 17.0);
    var ice = box3(vec3<f32>(s - l2, e - 0.12, p.z), vec3<f32>(l2 + 0.03 + run, 0.07, HB.y + 0.16), 0.06);
    let sc = clamp(round(s / 0.15), 0.0, floor(len / 0.15) + 1.0) * 0.15;
    ice = min(ice, length(vec3<f32>(s - sc, e - 0.04, p.z + HB.y + 0.13)) - 0.068);
    let cp = p - vec3<f32>(HB.x * 0.45, top - 0.02, 0.17);
    let ch = box3(cp, vec3<f32>(0.13, 0.32, 0.13), 0.02);
    if (ch < r.x) { r = vec2<f32>(ch, 4.0); }
    ice = min(ice, box3(cp - vec3<f32>(0.0, 0.33, 0.0), vec3<f32>(0.17, 0.06, 0.17), 0.05));
    if (ice < r.x) { r = vec2<f32>(ice, 3.0); }
    return r;
}
fn tree(p: vec3<f32>) -> vec2<f32> {
    let y = clamp(p.y, 0.0, 0.999);
    let k = y * 5.0;
    let ft = fract(k);
    let a = atan2(p.z, p.x);
    let cnt = 10.0 - floor(k);
    let sc = abs(sin(a * cnt * 0.5 + floor(k) * 1.7));
    let rr = 0.42 * (1.04 - y) * (1.0 - 0.46 * ft * ft) + 0.05 * (sc - 0.5) * (1.0 - ft) * (1.15 - y);
    return vec2<f32>(max((length(p.xz) - rr) * 0.6, max(p.y - 1.0, 0.03 - p.y)), 5.0);
}
fn thing(i: i32, q: vec3<f32>) -> vec2<f32> {
    if (i < 3) { return house(q); }
    return tree(q);
}
fn piped(d: f32, w: f32, px1: f32) -> f32 { return smoothstep(w + px1, w - px1, abs(d)); }
fn pane(q: vec2<f32>, seed: f32) -> vec3<f32> {
    let g = 1.0 - 14.0 * dot(q, q) + 1.2 * q.y;
    return GLOW * vec3<f32>(1.0, 0.95 + 0.2 * g, 0.9 + 0.8 * g) * g * (0.94 + 0.06 * wave(5.0 + seed, seed * 0.3)) * 1.1;
}
fn doughy(p: vec3<f32>) -> vec3<f32> {
    return mix(vec3<f32>(0.25, 0.080, 0.022), vec3<f32>(0.43, 0.155, 0.044), vnoise(p.xy * 5.0 + p.z * 4.0));
}
// the gable end with its icing: colour in rgb; the light of the windows is added
struct Paint { alb: vec3<f32>, emi: vec3<f32> }
fn front(uv: vec2<f32>, side: bool, seed: f32, px1: f32) -> Paint {
    var r = Paint(doughy(vec3<f32>(uv, seed)), vec3<f32>(0.0));
    var ice = 0.0;
    let q = vec2<f32>(abs(uv.x) - HB.x * 0.58, uv.y - 0.60);
    let win = box2(q, vec2<f32>(0.145, 0.155), 0.03);
    if (win < 0.0) { r.emi = pane(q, seed); }
    ice = max(piped(win - 0.012, 0.026, px1), past(win, 0.0) * max(piped(q.x, 0.010, px1), piped(q.y, 0.010, px1)));
    if (!side) {
        let door = box2(uv - vec2<f32>(0.0, 0.2), vec2<f32>(0.165, 0.35), 0.15);
        if (door < 0.0) { r.alb = mix(RED, vec3<f32>(0.03, 0.2, 0.08), past(0.5, fract(seed * 1.7))); }
        ice = max(ice, piped(door - 0.012, 0.026, px1));
        let gq = uv - vec2<f32>(0.0, HB.z + HB.w * 0.30);
        let rw = length(gq) - 0.14;
        if (rw < 0.0) { r.emi = pane(gq, seed + 2.0); }
        ice = max(ice, max(piped(rw - 0.012, 0.026, px1), past(rw, 0.0) * max(piped(gq.x, 0.010, px1), piped(gq.y, 0.010, px1))));
        ice = max(ice, piped(uv.y - HB.z + 0.02 - 0.035 * sin(uv.x * 22.0), 0.018, px1));
    }
    ice = max(ice, piped(abs(uv.x) - HB.x + 0.035, 0.026, px1) * past(uv.y, HB.z));
    r.alb = mix(r.alb, ICING, ice);
    r.emi *= 1.0 - ice * 0.9;
    return r;
}

fn hill(x: f32, k: f32) -> f32 {
    let u = x + k * 133.0;
    return HOR - 9.0 + k * 6.0 - 6.0 * sin(u * 0.028 + k * 2.1) - 2.4 * sin(u * 0.067 + k);
}
const BITES = array<vec3<f32>, 5>(vec3<f32>(14.5, -8.0, 8.5), vec3<f32>(14.0, 6.5, 9.0), vec3<f32>(8.5, -1.5, 9.0), vec3<f32>(6.0, -12.0, 8.5), vec3<f32>(5.5, 10.5, 9.0));
fn moon_state() -> vec2<f32> {
    let u = wrap(T + 76.0, 238.0);             // the clock of the moon on the keys: both lose the same bites
    return vec2<f32>(u, smoothstep(203.0, 213.0, u) * (1.0 - smoothstep(216.0, 229.0, u)));
}
fn sky(q: vec2<f32>) -> vec3<f32> {
    let up = clamp((HOR - q.y) / 88.0, 0.0, 1.0);
    var c = mix(vec3<f32>(0.075, 0.085, 0.215), vec3<f32>(0.007, 0.015, 0.060), pow(up, 0.55));
    c += vec3<f32>(0.115, 0.045, 0.035) * exp(-max(HOR - q.y, 0.0) / 13.0);
    // the thin veils of high cloud
    let vq = rot(q, 0.22) * vec2<f32>(0.021, 0.062);
    let v = vnoise(vq + vec2<f32>(3.0, 7.0) + 0.5 * sin(vq.yx * 3.0));
    c += vec3<f32>(0.022, 0.026, 0.060) * v * v * v * 1.5;
    let g = floor(q / 11.0);
    let h = hash(g + 3.0);
    if (h > 0.45) {
        let d = length(q - (g + 0.2 + 0.6 * vec2<f32>(hash(g + 11.0), hash(g + 23.0))) * 11.0);
        c += vec3<f32>(0.65, 0.75, 1.0) * exp(-d * d * 1.7) * (h - 0.35) * (0.72 + 0.28 * wave(3.0 + floor(h * 40.0) * 0.21, h * 7.0)) * smoothstep(0.1, 0.45, up);
    }
    // the moon, a butter cookie somebody is slowly eating
    let ms = moon_state();
    let at = vec2<f32>(25.0, mix(-61.0, 34.0, ms.y));
    let m = (q - at) * 1.14;
    let md = length(m);
    c += vec3<f32>(0.30, 0.27, 0.30) * exp(-max(md - 14.0, 0.0) / 9.0) * 0.26 * (1.0 - ms.y);
    if (md < 22.0) {
        let a = atan2(m.y, m.x);
        let rim = md - 14.6 - 0.6 * cos(a * 20.0);
        var d = rim;
        for (var i = 0; i < upto(5u); i++) {
            let t = ms.x - 34.0 * f32(i + 1);
            if (t < 0.0 || ms.x > 214.0) { break; }
            let b = BITES[i];
            let w = m - b.xy;
            d = max(d, b.z * smoothstep(0.0, 0.16, t) - 0.8 * abs(sin(atan2(w.y, w.x) * 3.0 + f32(i))) - length(w));
        }
        let cr = vnoise(m * 0.25 + 40.0) * 0.6 + vnoise(m * 0.7 + 60.0) * 0.4;
        var alb = mix(vec3<f32>(0.86, 0.62, 0.33), vec3<f32>(0.60, 0.29, 0.085), smoothstep(-5.0, 0.0, rim)) * (0.74 + 0.44 * cr);
        alb *= 1.0 + 0.30 * dot(m / 14.0, vec2<f32>(-0.55, -0.75)) * smoothstep(5.0, 14.0, md);
        alb *= 1.0 - 0.22 * soft(abs(md - 10.6) - 0.5, 0.7);
        let sa = TAU / 6.0;
        let a1 = a - (floor(a / sa) + 0.5) * sa;
        let hole = min(length(md * vec2<f32>(cos(a1), sin(a1)) - vec2<f32>(6.3, 0.0)), md);
        alb *= 1.0 - 0.6 * soft(hole - 0.9, 0.7);
        alb *= mix(vec3<f32>(1.0), vec3<f32>(0.66, 0.46, 0.28), smoothstep(-2.2, -0.3, d) * past(rim, d - 0.01));
        c = mix(c, alb * 0.80, smoothstep(0.45, -0.45, d));
    }
    // two lines of hills under icing, with small trees
    for (var k = 0; k < upto(2u); k++) {
        let fk = f32(k);
        let hy = hill(q.x, fk);
        let w = 7.0 + fk * 4.0;
        let air = mix(vec3<f32>(0.085, 0.085, 0.205), vec3<f32>(0.050, 0.058, 0.155), fk);
        let cx = floor((q.x + fk * 133.0) / w);
        let r = hash(vec2<f32>(cx, fk * 7.0 + 2.0));
        let tx = (cx + 0.5 + (r - 0.5) * 0.5) * w - fk * 133.0;
        let th = (6.0 + 7.0 * r) * (0.75 + fk * 0.4);
        let ty = hy + 1.5 - q.y;
        let ft = fract(ty / th * 4.0);
        let tr = abs(q.x - tx) - (1.0 - ty / th) * th * 0.36 * (1.0 - 0.3 * ft);
        if (r > 0.42 && ty > 0.0 && ty < th) {
            c = mix(c, mix(vec3<f32>(0.018, 0.034, 0.075), vec3<f32>(0.12, 0.15, 0.31), smoothstep(0.5, 0.0, ft) * smoothstep(-1.0, 1.5, q.x - tx) * 0.7), smoothstep(0.7, -0.3, tr));
        }
        c = mix(c, air + vec3<f32>(0.045, 0.060, 0.105) * exp(-max(q.y - hy, 0.0) / 2.6), smoothstep(-0.6, 0.6, q.y - hy));
    }
    return c;
}

// --- the pond, the three on it
const POND = vec4<f32>(-0.15, 10.3, 1.95, 1.75);
fn pond_e(p: vec2<f32>) -> f32 {
    let d = (p - POND.xy) / POND.zw;
    let a = atan2(d.y, d.x);
    return length(d) * (1.0 + 0.05 * sin(a * 3.0 + 1.0) + 0.03 * sin(a * 5.0));
}
struct Pose { at: vec3<f32>, turn: f32, lean: f32, h: vec4<f32>, l: vec4<f32>, size: f32 }
fn pose(i: i32) -> Pose {
    let fi = f32(i);
    let a = (fract(f.time / 31.0) + fi / 3.0) * TAU + 0.35 * wave(47.0, fi * 0.33);
    let rr = 0.60 + 0.10 * wave(37.0, fi * 0.27);
    var o: Pose;
    let vx = -sin(a);
    o.at = vec3<f32>(POND.x + POND.z * rr * cos(a), 0.0, POND.y + POND.w * rr * sin(a));
    o.size = 0.98 - 0.09 * fi - 0.03 * fi * fi;
    let s = wave(4.2 - 0.6 * fi, 0.2 * fi);
    if (i == 1) {
        let u = wrap(T + 11.0, 47.0);
        let sp = smoothstep(0.0, 2.6, u);
        let inn = smoothstep(0.0, 0.3, u) * smoothstep(2.9, 2.4, u);
        o.turn = 18.84956 * sp - 0.6 * vx;
        o.lean = -0.08 * vx + 0.03 * s;
        o.h = mix(vec4<f32>(0.34, 0.66 + 0.05 * s, -0.36, 0.48 - 0.05 * s), vec4<f32>(0.24, 0.94, -0.24, 0.94), inn);
        o.l = mix(vec4<f32>(0.10 + 0.05 * s, 0.1, -0.12 - 0.04 * s, 0.1), vec4<f32>(0.0, 0.1, -0.17, 0.20), inn);
    } else {
        o.turn = 0.45 * vx;
        o.lean = 0.24 * vx + (0.05 + 0.04 * fi) * s;
        o.h = vec4<f32>(0.37, 0.52 - (0.10 + 0.05 * fi) * s, -0.37, 0.52 + (0.10 + 0.05 * fi) * s);
        o.l = vec4<f32>(0.11 + 0.16 * max(s, 0.0), 0.1 + 0.07 * max(s, 0.0), -0.11 - 0.16 * max(-s, 0.0), 0.1 + 0.07 * max(-s, 0.0));
    }
    o.at.y = hop * (0.30 + 0.10 * fi);
    return o;
}
fn person(p: vec2<f32>, o: Pose, i: i32) -> f32 {
    var d = length(p - vec2<f32>(0.0, 0.78)) - 0.205;
    d = smin(d, seg2(p, vec2<f32>(0.0, 0.36), vec2<f32>(0.0, 0.5)) - select(0.145, 0.18, i == 0), 0.06);
    if (i == 1) { d = smin(d, max(abs(p.x) - 0.11 - 0.62 * (0.50 - p.y), abs(p.y - 0.36) - 0.12) - 0.015, 0.03); }
    d = smin(d, seg2(p, vec2<f32>(0.1, 0.5), o.h.xy) - 0.08, 0.05);
    d = smin(d, seg2(p, vec2<f32>(-0.1, 0.5), o.h.zw) - 0.08, 0.05);
    d = smin(d, seg2(p, vec2<f32>(0.07, 0.3), o.l.xy) - 0.088, 0.05);
    return smin(d, seg2(p, vec2<f32>(-0.07, 0.3), o.l.zw) - 0.088, 0.05);
}
// one look at each: over the ice itself, under it, folded up, its soft picture in the ice
fn skaters(q: vec2<f32>, c0: vec3<f32>, on_ice: f32) -> vec3<f32> {
    var c = c0;
    for (var i = 0; i < upto(3u); i++) {
        let o = pose(i);
        let k = FOC / o.at.z * o.size;
        var p = (q - vec2<f32>((o.at.x - eye_x) * FOC / o.at.z, HOR + CAMH * FOC / o.at.z)) / k;
        let own = p.y < 0.02;
        c *= 1.0 - 0.45 * exp(-dot(p * vec2<f32>(4.0, 11.0), p * vec2<f32>(4.0, 11.0))) * (1.0 - 0.6 * hop);
        p.y = abs(p.y) - o.at.y / o.size;
        if (abs(p.x) < 0.75 && p.y > -0.1 && p.y < 1.35 && (own || on_ice > 0.01)) {
        p = rot(p, o.lean);
        let tc = cos(o.turn);
        p.x /= sign(tc) * max(abs(tc), 0.16);
        let d = person(p, o, i);
        let w = select(0.05 + 0.12 * p.y, 0.6 / k, own);
        let bake = 0.95 + 0.23 * f32(i);
        var alb = mix(vec3<f32>(0.27, 0.085, 0.022), vec3<f32>(0.42, 0.150, 0.042), vnoise(p * 9.0 + 4.0)) * bake;
        let f2 = p - vec2<f32>(0.0, 0.78);
        let ax = abs(f2.x);
        var ice = smoothstep(0.036, 0.012, abs(d + 0.045)) * smoothstep(0.1, 0.16, abs(p.y - 0.66) + 0.08) * 0.9;
        let eye = length(vec2<f32>(ax - 0.078, f2.y - 0.02));
        ice = max(ice, smoothstep(0.052, 0.026, eye));
        ice = max(ice, smoothstep(0.030, 0.012, abs(length(f2 - vec2<f32>(0.0, -0.01)) - 0.085)) * past(f2.y, -0.05));
        alb = mix(alb, ICING, ice);
        let wool = select(select(RED, vec3<f32>(0.80, 0.16, 0.26), i == 1), GREEN, i == 0);
        let sc = abs(p.y - 0.592) - 0.05;
        if (i != 1) { alb = mix(alb, mix(wool, ICING, 0.6 * past(0.6, fract(p.x * 9.0))), smoothstep(0.02, -0.02, sc) * past(ax, 0.17)); }
        // edges turn away: lit by the town from behind and by the window from here
        let edge = smoothstep(-0.07, 0.0, d);
        var lit = alb * (vec3<f32>(1.0, 0.56, 0.27) * 0.80 + MOON_C * 0.20) * (1.0 - 0.45 * edge) + vec3<f32>(0.30, 0.19, 0.14) * edge * smoothstep(-0.2, 0.3, f2.x * 0.7 + f2.y + 0.1) * 0.5;
        var cov = smoothstep(w, -w, d);
        // a red cap with its wool for the smallest, a bow for the dancer
        if (i == 2) {
            let cap = max(length(f2 - vec2<f32>(0.0, 0.05)) - 0.215, 0.10 - f2.y);
            let wl = min(box2(f2 - vec2<f32>(0.0, 0.105), vec2<f32>(0.22, 0.04), 0.04), length(f2 - vec2<f32>(0.0, 0.31)) - 0.075);
            lit = mix(lit, RED * 0.75, smoothstep(w, -w, cap));
            lit = mix(lit, ICING * 0.62, smoothstep(w, -w, wl));
            cov = max(cov, smoothstep(w, -w, min(cap, wl)));
        } else if (i == 1) {
            let b = f2 - vec2<f32>(0.09, 0.20);
            let bow = min(length(vec2<f32>(abs(b.x) - 0.075, b.y - abs(b.x) * 0.25)) - 0.065, length(b) - 0.035);
            lit = mix(lit, wool * 0.8, smoothstep(w, -w, bow));
            cov = max(cov, smoothstep(w, -w, bow));
        }
        c = mix(c, lit, cov * select(on_ice * 0.55 * (1.0 - 0.6 * clamp(p.y, 0.0, 1.0)), 1.0, own));
        }
    }
    return c;
}

// --- the train: five boxes of gingerbread and sweets between the houses and the pond
const RAIL: f32 = 12.55;
fn train(q: vec2<f32>, c0: vec3<f32>, mirror: f32) -> vec3<f32> {
    var c = c0;
    let S = FOC / RAIL;
    let head = -5.4 + 19.0 * wrap(T + 9.0, 52.0) / 20.0;  // passes in some eight seconds, a new one every 52
    if (head > 12.0) { return c; }
    let y0 = (HOR + CAMH * S - q.y) / S;
    let x0 = q.x / S + eye_x;
    let hd = x0 - head;
    if (hd > 0.0) { c += vec3<f32>(0.75, 0.45, 0.16) * exp(-hd / 0.55) * soft(abs(y0 - 0.20) - 0.03 - hd * 0.16, 0.12) * 0.55; }
    let bi = floor(-(hd + 0.45) / 0.98 + 0.5);
    let p = vec2<f32>(hd + 0.45 + bi * 0.98, y0);
    if (bi > -0.5 && bi < 5.5 && p.y < 1.0 && p.y > -0.1) {
        let eng = bi < 0.5;
        let w = 0.55 / S;
        var d = box2(p - vec2<f32>(0.0, 0.34), vec2<f32>(0.42, 0.20), 0.05);
        if (eng) {
            d = min(box2(p - vec2<f32>(0.05, 0.29), vec2<f32>(0.42, 0.15), 0.12), box2(p - vec2<f32>(-0.24, 0.42), vec2<f32>(0.19, 0.29), 0.04));
            d = min(d, box2(p - vec2<f32>(0.26, 0.50), vec2<f32>(0.065 + 0.2 * max(p.y - 0.5, 0.0), 0.14), 0.02));
        }
        let paint = select(select(vec3<f32>(0.035, 0.20, 0.085), vec3<f32>(0.52, 0.028, 0.03), bi % 2.0 < 0.5), vec3<f32>(0.40, 0.145, 0.04), abs(bi - 3.0) < 0.5);
        var b = paint * (0.55 + 1.1 * clamp(p.y, 0.0, 0.7));
        b = mix(b, ICING * 0.62, piped(d + 0.055, 0.018, w) * select(0.8, 0.0, eng));
        c = mix(c, b, smoothstep(w, -w, d));
        let e1 = select(vec4<f32>(0.0, 0.565, 0.46, 0.36), vec4<f32>(-0.24, 0.73, 0.24, 0.52), eng);
        c = mix(c, vec3<f32>(0.46, 0.44, 0.58), smoothstep(w, -w, box2(p - e1.xy, vec2<f32>(e1.z, 0.045), 0.04)));
        let wl = length(vec2<f32>(abs(p.x) - 0.24, p.y - 0.10)) - 0.105;
        c = mix(c, mix(vec3<f32>(0.60, 0.56, 0.55), RED * 0.7, past(0.0, sin(atan2(p.y - 0.10, abs(p.x) - 0.24) * 3.0 + p.x * 9.0 - hd * 9.0))), smoothstep(w, -w, wl));
        let wd = box2(vec2<f32>(select(abs(p.x) - 0.19, p.x + 0.24, eng), p.y - e1.w), vec2<f32>(0.105, 0.09), 0.03);
        c = mix(c, vec3<f32>(1.10, 0.60, 0.17), smoothstep(w, -w, wd));
        c += GLOW * 0.16 * exp(-max(wd, 0.0) * 9.0);
    }
    let hl = vec2<f32>(hd - 0.01, y0 - 0.30);
    c += vec3<f32>(1.1, 0.8, 0.4) * exp(-dot(hl, hl) * 160.0);
    for (var i = 0; i < upto(5u); i++) {
        let age = fract(T * 0.5 + f32(i) / 5.0);
        let p = vec2<f32>(hd + 0.19 + age * 3.1, y0 - 0.75 - 0.55 * sqrt(age));
        c = mix(c, mix(vec3<f32>(0.42, 0.32, 0.32), vec3<f32>(0.20, 0.21, 0.36), min(age * 2.5, 1.0)), 0.60 * (1.0 - age) * smoothstep(0.0, 0.08, age) * exp(-dot(p, p) / (0.012 + 0.11 * age)));
    }
    return c;
}

fn town(q: vec2<f32>) -> vec3<f32> {
    let ro = vec3<f32>(eye_x, CAMH, 0.0);
    let rd = normalize(vec3<f32>(q.x, HOR - q.y, FOC));
    var best = 60.0;
    var id = -1;
    if (rd.y < -0.004) { best = min(-CAMH / rd.y, 60.0); if (best < 24.0) { id = -2; } }
    var mt = 0.0;
    let land = best;
    for (var i = 0; i < upto(7u); i++) {
        let o = OBS[i];
        let bd = select(vec2<f32>(0.52, 0.70) * o.w, vec2<f32>(1.05, 1.62), i < 3);
        let c = vec3<f32>(o.x, bd.x, o.y) - ro;
        let tc = dot(c, rd);
        let h2 = bd.y * bd.y - dot(c, c) + tc * tc;
        if (h2 <= 0.0) { continue; }
        let hh = sqrt(h2);
        var t = tc - hh;
        let te = min(tc + hh, best);
        let s = select(o.w, 1.0, i < 3);
        for (var j = 0; j < upto(34u); j++) {
            if (t > te) { break; }
            let p = ro + rd * t;
            let h = rot(p.xz - o.xy, o.z);
            let d = thing(i, vec3<f32>(h.x, p.y, h.y) / s);
            let was = d.x * s;
            if (was < 0.0009 * t) { best = t; id = i; mt = d.y; break; }
            t += was * 0.9;
        }
    }
    var c = vec3<f32>(0.0);
    var on_ice = 0.0;
    let p = ro + rd * best;
    if (id == -1) { c = sky(q); }
    else if (id == -2) {
        // the snow: blue where only the sky sees it, gold before the doors
        let dr = vnoise(p.xz * vec2<f32>(1.3, 2.6)) - vnoise((p.xz + vec2<f32>(0.12, -0.10)) * vec2<f32>(1.3, 2.6));
        let sm = vnoise(p.xz * vec2<f32>(7.0, 5.0)) - 0.5;
        var w = 0.0;
        var foot = 1.0;
        for (var i = 0; i < upto(7u); i++) {
            let o = OBS[i];
            let r = rot(p.xz - o.xy, o.z);
            let d = select(max(length(r) - 0.34 * o.w, 0.0), max(box2(r, HB.xy, 0.05), 0.0), i < 3);
            foot *= 1.0 - 0.58 * exp(-d * 6.0);
            let v = r + vec2<f32>(0.0, HB.y + 0.35);
            w += select(0.0, 1.0 / (1.0 + 1.5 * dot(v, v)), i < 3);
        }
        c = vec3<f32>(0.46, 0.53, 0.68) * (MOON_C * (0.26 + 0.55 * dr + 0.05 * sm) + vec3<f32>(0.030, 0.042, 0.095)) + vec3<f32>(0.46, 0.53, 0.68) * vec3<f32>(1.0, 0.45, 0.17) * (0.34 * w * (1.0 + 1.1 * dr) + 0.02);
        c *= foot;
        // the rails of liquorice
        let rl = min(abs(p.z - RAIL + 0.10), abs(p.z - RAIL - 0.14));
        c = mix(c, vec3<f32>(0.020, 0.017, 0.030), smoothstep(0.075, 0.025, rl) * 0.75);
        c = mix(c, vec3<f32>(0.10, 0.045, 0.028), soft(abs(p.z - RAIL) - 0.22, 0.05) * smoothstep(0.30, 0.38, abs(fract(p.x * 3.4) - 0.5)) * 0.5);
        // the ice: dark and blue, the lit windows laid in it as long soft strokes
        let e = pond_e(p.xz);
        on_ice = smoothstep(1.0, 0.93, e + 0.10 * sm);
        if (on_ice > 0.0) {
            let g = vec2<f32>(rd.x, -rd.y) / rd.z;
            let far = (p.z - POND.y) / POND.w;
            var k = vec3<f32>(0.012, 0.030, 0.075) + vec3<f32>(0.045, 0.085, 0.185) * (0.35 + 0.65 * smoothstep(-0.9, 1.0, far)) * (0.7 + 0.5 * vnoise(p.xz * vec2<f32>(1.2, 2.6)));
            for (var i = 0; i < upto(3u); i++) {
                let o = OBS[i];
                let at = o.xy + vec2<f32>(sin(o.z), -cos(o.z)) * HB.y;
                let dz = at.y - p.z;
                let v = vec2<f32>(p.x + g.x * dz - at.x, g.y * dz);
                let x = v.x / cos(o.z);
                let s = 0.05 + 0.03 * dz;
                let d = max(abs(x) - HB.x, (v.y - HB.z - HB.w * (1.0 - abs(x) / HB.x)) * 0.7);
                k = mix(k, vec3<f32>(0.13, 0.055, 0.032), smoothstep(s * 2.0, -s * 2.0, d) * 0.8);
                let a = vec2<f32>(abs(x) - HB.x * 0.58, v.y - 0.60) / vec2<f32>(0.13 + 0.02 * dz, 0.22 + 0.10 * dz);
                k += GLOW * 0.50 * exp(-dot(a, a));
            }
            // scores of the blades
            let cc = p.xz - POND.xy;
            for (var i = 0; i < upto(4u); i++) {
                let fi = f32(i);
                let l = abs(length((cc - vec2<f32>(sin(fi * 2.4), cos(fi * 1.7)) * 0.5) / vec2<f32>(1.0, 0.8)) - 0.85 - 0.17 * fi);
                k += vec3<f32>(0.11, 0.14, 0.21) * smoothstep(0.030, 0.006, l) * smoothstep(0.40, 0.75, vnoise(p.xz * 1.7 + fi * 7.0));
            }
            c = mix(c, k, on_ice);
        }
        // the swept bank round it
        c += vec3<f32>(0.10, 0.10, 0.14) * exp(-pow((e - 1.06) / 0.05, 2.0)) * 0.6;
    } else {
        let o = OBS[id];
        let s = select(o.w, 1.0, id < 3);
        let h = rot(p.xz - o.xy, o.z);
        let lq = vec3<f32>(h.x, p.y, h.y) / s;
        var sum = vec3<f32>(0.0);
        let corners = upto(4u); // not known when compiling: the loop is not written out four times
        for (var k = 0; k < corners; k++) {
            let k4 = array<vec3<f32>, 4>(vec3<f32>(1.0, -1.0, -1.0), vec3<f32>(-1.0, -1.0, 1.0), vec3<f32>(-1.0, 1.0, -1.0), vec3<f32>(1.0))[k];
            sum += k4 * thing(id, lq + k4 * 0.014).x;
        }
        let ln = normalize(sum);
        let wn = rot(ln.xz, -o.z);
        let n = vec3<f32>(wn.x, ln.y, wn.y);
        let seed = f32(id) * 0.37 + 0.2;
        var m = Paint(doughy(lq), vec3<f32>(0.0));
        var wrapl = 0.0;
        if (mt == 1.0) {
            let side = abs(ln.x) > 0.7;
            m = front(select(lq.xy, lq.zy, side), side, seed, best * 0.0022);
            m.alb *= mix(0.45, 1.0, smoothstep(0.0, 0.5, lq.y));
            // the roof keeps the light off the top of the wall
            if (side) { m.alb *= mix(0.4, 1.0, smoothstep(0.0, 0.35, HB.z - lq.y)); }
        } else if (mt == 3.0) { m.alb = ICING; wrapl = 0.45; }
        else if (mt == 4.0) {
            let br = fract(vec2<f32>((lq.x + lq.z) * 6.0 + 0.5 * floor(lq.y * 8.0), lq.y * 8.0));
            m.alb = mix(RED * 0.6 + 0.02, ICING * 0.6, past(0.78, max(br.x, br.y)));
        } else if (mt == 5.0) {
            let kk = clamp(lq.y, 0.0, 0.999) * 5.0;
            let a = atan2(lq.z, lq.x);
            let sc = abs(sin(a * (10.0 - floor(kk)) * 0.5 + floor(kk) * 1.7));
            m.alb = mix(vec3<f32>(0.008, 0.050, 0.030), vec3<f32>(0.040, 0.19, 0.085), (1.0 - fract(kk)) * (0.45 + 0.55 * sc));
            m.alb = mix(m.alb, ICING * 0.95, smoothstep(0.30, 0.08, fract(kk) + 0.30 * (1.0 - sc)) * smoothstep(-0.25, 0.2, ln.y));
            // little lights in it
            let bg = vec2<f32>(a * 2.2 + floor(kk) * 0.5, floor(kk));
            let bh = hash(vec2<f32>(floor(bg.x), bg.y + seed * 9.0));
            let bd = length(vec2<f32>((fract(bg.x) - 0.5) * 0.36 * (1.1 - lq.y), (fract(kk) - 0.25) * 0.2));
            m.emi = mix(vec3<f32>(1.0, 0.16, 0.08), vec3<f32>(1.0, 0.62, 0.2), past(0.5, bh)) * smoothstep(0.045, 0.018, bd) * past(0.25, bh) * (0.75 + 0.25 * wave(2.0 + floor(bh * 9.0) * 0.4, bh));
            wrapl = 0.25;
        }
        let nl = dot(n, MOON_L);
        let lam = max((nl + wrapl) / (1.0 + wrapl), 0.0);
        var l = MOON_C * lam * 0.62 + vec3<f32>(0.030, 0.050, 0.140) * (0.55 + 0.45 * n.y);
        // the lamps of the square, low before the houses, and light thrown up by the lit snow
        let v = vec3<f32>(0.0, 1.5, 11.6) - p;
        let v2 = dot(v, v);
        l += vec3<f32>(1.0, 0.46, 0.17) * (1.5 * max(dot(n, v) / sqrt(v2) * 0.75 + 0.25, 0.0) / (0.7 + 0.30 * v2) + 0.16 * max(0.3 - n.y, 0.0));
        c = m.alb * l + m.emi;
        c = mix(c, vec3<f32>(0.080, 0.074, 0.165), 1.0 - exp(-max(best - 11.0, 0.0) * 0.05));
    }
    if (id == -2 && land > 15.5) { c = mix(c, vec3<f32>(0.075, 0.080, 0.180), smoothstep(15.5, 24.0, land) * 0.9); }
    if (best > RAIL - 0.4) { c = train(q, c, 0.0); }
    return skaters(q, c, on_ice);
}

// ------------------------------------------------------------------ the kid at the pane
fn kid(q: vec2<f32>, c0: vec3<f32>) -> vec3<f32> {
    var c = c0;
    // it slides down off the ledge now and then, and climbs up again
    let u = wrap(T + 20.0, 61.0);
    var down = smoothstep(55.0, 55.9, u) * (1.0 - smoothstep(59.6, 60.6, u));
    down *= smoothstep(4.5, 5.5, since) + past(since, 0.0);
    if (since < 5.0) { down = 0.0; }
    let up = 9.0 * hop;
    let bob = 0.9 * wave(5.3, 0.0) + 0.5 * wave(3.7, 0.4);
    let at = vec2<f32>(46.0 + 1.2 * wave(9.1, 0.0), 56.0 + bob - up + 52.0 * down);
    let tilt = 0.10 + 0.07 * wave(7.7, 0.3) - 0.10 * hop;
    let p = rot(q - at, -tilt);
    if (dot(p, p) > 3600.0) { return c; }
    // body, arms on the ledge; one goes up and waves after a press
    var d = seg2(p, vec2<f32>(0.0, 20.0), vec2<f32>(0.0, 46.0)) - 14.0;
    d = smin(d, length(p * vec2<f32>(0.96, 1.0)) - 17.0, 5.0);
    let bodyd = d;
    let wv = smoothstep(0.25, 0.6, since) * (1.0 - smoothstep(2.6, 3.1, since));
    let hr = mix(vec2<f32>(-13.0, 36.0), vec2<f32>(-26.0 + 3.5 * sin(since * 11.0), 8.0), wv);
    d = smin(d, smin(min(seg2(p, vec2<f32>(-11.0, 27.0), hr) - 4.3, seg2(p, hr, hr + vec2<f32>(6.2, -3.6)) - 2.3), length((p - hr) * vec2<f32>(1.08, 0.92)) - 5.7, 2.5), 1.0);
    d = smin(d, seg2(p, vec2<f32>(9.0, 22.0), vec2<f32>(22.0, 25.0)) - 6.0, 3.5);
    // shape of the light: a flat cookie with a round edge
    let ex = length(p) - 17.0;
    let gn = normalize(select(p - vec2<f32>(0.0, 30.0), p, ex < 6.0) + 0.001);
    let bend = smoothstep(-5.0, 0.0, d);
    let gr = vnoise(p * 0.9 + 30.0) - vnoise(p * 0.9 + 30.0 + vec2<f32>(-0.7, 0.6));
    var n = normalize(vec3<f32>(gn * bend * 1.3 + vec2<f32>(gr, -gr) * 0.5, 1.0));
    let mott = vnoise(p * 0.22 + 7.0) * 0.6 + vnoise(p * 0.7) * 0.4;
    var alb = mix(vec3<f32>(0.27, 0.090, 0.025), vec3<f32>(0.44, 0.160, 0.047), mott);
    alb *= mix(vec3<f32>(1.0), vec3<f32>(0.62, 0.48, 0.42), smoothstep(-3.0, 0.0, d));
    let pr = hash(floor(p * 0.6) + 50.0);
    alb *= 1.0 - 0.40 * past(0.90, pr) * soft(length(fract(p * 0.6) - 0.5) - 0.25, 0.2);
    // piping: a line inside the edge, the face
    var h = 0.0;                               // how high the icing stands, 0..1 (its round top)
    let line = abs(bodyd + 3.6) / 1.35;
    if (p.y > 14.0 || abs(p.x) > 15.0) { h = max(h, 1.0 - line); }
    // where it looks: at you, at the flame, up at the moon; it blinks
    let lk = floor(wrap(T, 24.0) / 4.0);
    var gaze = select(select(vec2<f32>(0.0, 0.3), vec2<f32>(-1.9, 0.9), lk == 1.0 || lk == 4.0), vec2<f32>(0.3, -1.7), lk == 2.0);
    if (since < 4.0) { gaze = vec2<f32>(0.0, 0.0); }
    let bl = wrap(T, 4.7);
    let shut = max(smoothstep(0.09, 0.0, abs(bl - 0.1)), smoothstep(0.09, 0.0, abs(wrap(T, 11.3) - 5.2)));
    let ax = abs(p.x);
    let big = 1.0 + 0.18 * hop;
    let ed = length(vec2<f32>(ax - 6.3, (p.y - 0.4) / mix(1.0, 0.16, shut))) - 4.2 * big;
    h = max(h, clamp(-ed / 2.2, 0.0, 1.0));
    let open = clamp(hop * 1.6, 0.0, 1.0);
    let smile = max(abs(length(p - vec2<f32>(0.0, 3.8)) - 6.4) - 0.95, 7.2 - p.y);
    h = max(h, clamp(-smile / 0.95, 0.0, 1.0) * (1.0 - open));
    let ad = normalize(hr - vec2<f32>(-11.0, 27.0));
    let cu = p - hr + ad * 6.5;
    let cuff = max(abs(dot(cu, ad) + 0.8 * sin(dot(cu, vec2<f32>(-ad.y, ad.x)) * 1.7)) - 1.15, max(d + 0.8, -bodyd - 1.0));
    h = max(h, clamp(-cuff / 1.1, 0.0, 1.0));
    let ic = smoothstep(0.0, 0.35, h);
    alb = mix(alb, ICING, ic);
    n = normalize(mix(n, vec3<f32>(0.25, -0.25, 0.9), ic * (1.0 - h)));
    let cheek = length(vec2<f32>(ax - 11.0, p.y - 6.5));
    alb = mix(alb, vec3<f32>(0.72, 0.13, 0.09), 0.55 * smoothstep(3.8, 1.2, cheek));
    let pu = length(vec2<f32>(ax * sign(p.x) - 6.3 * sign(p.x), p.y - 0.4) - gaze) - 2.25;
    alb = mix(alb, vec3<f32>(0.020, 0.008, 0.006), aa(pu) * (1.0 - shut) * aa(ed));
    let mo = length((p - vec2<f32>(0.0, 8.8)) * vec2<f32>(1.0, 0.85)) - 2.8 * open;
    alb = mix(alb, vec3<f32>(0.045, 0.010, 0.008), aa(mo) * past(0.01, open));
    // scarf
    let sc = p.y - 17.8 - 0.012 * p.x * p.x * -1.0;
    let scd = max(abs(sc) - 3.6, ax - 12.5);
    let tail = box2(rot(p - vec2<f32>(7.0, 27.0), 0.12), vec2<f32>(3.4, 7.5), 1.0);
    let sd = min(scd, tail);
    let kn = 0.5 + 0.5 * sin((p.x + p.y * 0.5) * 1.6) * sin(p.y * 2.0);
    let wool = mix(GREEN, ICING * 0.8, past(0.62, fract((p.x * 0.8 + p.y * select(0.15, 1.0, tail < scd)) * 0.13))) * (0.75 + 0.35 * kn);
    alb = mix(alb, wool, aa(sd));
    n = normalize(mix(n, vec3<f32>(p.x / 15.0, sc / 4.5, 0.8), aa(sd)));
    var cov = max(aa(d), aa(sd));
    // the cap: knitted, a rolled brim of wool, a bobble that swings
    let sw = 2.0 * wave(3.7, 0.1) + 3.5 * hop * sin(since * 16.0);
    let cd = smin(max(length((p - vec2<f32>(0.0, -6.0)) * vec2<f32>(0.95, 1.0)) - 17.2, p.y + 8.0), seg2(p, vec2<f32>(0.0, -19.0), vec2<f32>(5.0 + sw * 0.5, -27.0)) - 4.2, 7.0);
    let rib = 0.5 + 0.5 * sin(p.x * 1.55 / max(sqrt(max(1.0 - p.x * p.x / 330.0, 0.05)), 0.3));
    let cn = normalize(vec3<f32>(p.x / 17.0, (p.y + 10.0) / 20.0, 0.75));
    if (cd < 1.0) { alb = mix(alb, RED * (0.62 + 0.55 * rib), aa(cd)); n = normalize(mix(n, cn, aa(cd))); cov = max(cov, aa(cd)); }
    let br = box2(p - vec2<f32>(0.0, -8.6 + 0.012 * p.x * p.x * -1.0), vec2<f32>(18.0, 3.7), 3.6);
    let fz = (vnoise(p * 1.1) - 0.5) * 1.6;
    let bb = length(p - vec2<f32>(6.0 + sw, -31.0)) - 5.4;
    let wd = min(br, bb) + fz * 0.5;
    if (wd < 1.0) {
        let bn = select(normalize(vec3<f32>(p.x / 30.0, (p.y + 9.5) / 4.4, 0.75)), normalize(vec3<f32>((p - vec2<f32>(6.0 + sw, -31.0)) / 5.0, 0.6)), bb < br);
        alb = mix(alb, ICING * (0.78 + 0.35 * fz), aa(wd));
        n = normalize(mix(n, bn, aa(wd)));
        cov = max(cov, aa(wd));
    }
    if (cov <= 0.0) { return c; }
    // warm from the candle in front and to the left, cold from the moon behind its shoulder
    let l1 = normalize(vec3<f32>(flame - q, 46.0));
    let dist = length(flame - q) / 105.0;
    var l = alb * (vec3<f32>(1.0, 0.56, 0.24) * 1.30 * bright * max(dot(n, l1) * 0.8 + 0.2, 0.0) / (0.35 + dist * dist) + vec3<f32>(0.045, 0.055, 0.12));
    l += (alb + 0.05) * MOON_C * 1.7 * pow(max(dot(n.xy, vec2<f32>(0.62, -0.62)), 0.0), 1.5);
    let hv = normalize(l1 + vec3<f32>(0.0, 0.0, 1.0));
    l += vec3<f32>(1.0, 0.75, 0.5) * ic * 0.25 * pow(max(dot(n, hv), 0.0), 30.0);
    l += vec3<f32>(1.0, 0.80, 0.55) * 0.9 * aa(length(vec2<f32>(p.x - 6.3 * sign(p.x), p.y - 0.4) - gaze - vec2<f32>(-0.8, -0.8)) - 0.55) * (1.0 - shut);
    keep = clamp(0.8 - ed, 0.0, 1.0) * cov;
    return mix(c, l, cov);
}

// ------------------------------------------------------------------ the frame, a relief
// w: how much of the pixel it covers. x: height in px over the dough's back, y: material (0 dough, 1 icing, 2 pearl, 3 gumdrop, 4 peppermint), z: its number
const RING: f32 = 113.0;
fn relief(q: vec2<f32>) -> vec4<f32> {
    let a = atan2(q.y, q.x) / TAU;
    let r0 = length(q);
    let r = r0 + 0.5 * sin(a * TAU * 5.0 + 1.0) + 0.35 * sin(a * TAU * 11.0);
    // the dough: 5 thick, its lip rounded in the oven
    let x = clamp((r - LIP) / 5.0, 0.0, 1.0);
    var h = vec4<f32>(5.0 * sqrt(1.0 - (1.0 - x) * (1.0 - x)), 0.0, 0.0, 1.0);
    // the border of shells: each pressed from a star nozzle, its tail under the next one's head
    if (r0 < 107.0) {
        let u = a * 42.0 + 21.0;
        let c0 = floor(u);
        let first = u - c0;
        // the head of this cell, or the tail of the one before where it still shows
        for (var k = 0; k < 2; k++) {
            let c = c0 - f32(k);
            let s = (first + f32(k)) / 1.32;
            if (s >= 1.0) { continue; }
            let j = hash(vec2<f32>(c + 42.0 * past(c, -0.5), 3.0)) - 0.5;
            let up = clamp(s / 0.36, 0.0, 1.0);
            let hw = (5.6 + 0.8 * j) * sqrt(1.0 - (1.0 - up) * (1.0 - up)) * (1.0 - 0.74 * smoothstep(0.30, 1.0, s));
            let v = (r0 - 100.3 - 0.9 * j - 0.8 * sin(s * 3.0)) / max(hw, 0.01);
            if (abs(v) < 1.0) {
                let top = 4.2 + hw * 1.15 * sqrt(1.0 - v * v) * (0.88 + 0.12 * cos(v * 7.5));
                if (top > h.x) { h = vec4<f32>(top, 1.0, c, clamp((1.0 - abs(v)) * hw * 0.9, 0.0, 1.0)); }
            }
        }
        return h;
    }
    // sixty places round it: a sweet at every fifth, pearls between
    let m = round(a * 60.0);
    let m1 = m - 60.0 * floor(m / 60.0);
    let am = m / 60.0 * TAU;
    let which = round(m1 / 5.0);
    let big = abs(m1 - 5.0 * which) < 0.5;
    let sq = q - vec2<f32>(cos(am), sin(am)) * RING;
    let R = select(2.7, 5.3, big);
    let d2 = dot(sq, sq) / (R * R);
    if (d2 < 1.0) {
        let mint = which - 3.0 * floor(which / 3.0) < 0.5;
        var t = 5.4 + R * sqrt(1.0 - d2) * 1.05;
        if (big) { t = 5.0 + select(6.4, 3.6, mint) * sqrt(1.0 - d2 * d2 * select(1.0, d2, mint)); }
        h = vec4<f32>(t, select(2.0, select(3.0, 4.0, mint), big), m1, clamp((1.0 - sqrt(d2)) * R * 0.9, 0.0, 1.0));
    }
    return h;
}

// the string of bulbs over the window, hung in the icing
fn swag(i: i32) -> vec3<f32> {                 // place, colour's number
    let one = i < 6;
    let a = select(vec2<f32>(-6.0, -96.0), vec2<f32>(-73.0, -61.0), one);
    let b = select(vec2<f32>(75.0, -59.0), vec2<f32>(-6.0, -96.0), one);
    let u = (f32(i % 6) + 0.5) / 6.0;
    let g = select(6.0, 8.0, one) * 4.0 * u * (1.0 - u);
    return vec3<f32>(mix(a, b, u) + vec2<f32>(0.9 * wave(6.0, u + 0.2) * 4.0 * u * (1.0 - u), g), f32(i % 4));
}
fn bulb_col(k: f32) -> vec3<f32> {
    if (k < 0.5) { return vec3<f32>(1.0, 0.50, 0.13); }
    if (k < 1.5) { return vec3<f32>(1.0, 0.09, 0.05); }
    if (k < 2.5) { return vec3<f32>(0.14, 0.85, 0.25); }
    return vec3<f32>(0.20, 0.42, 1.0);
}

fn frame(q: vec2<f32>, r: f32) -> vec3<f32> {
    let er = q / r;
    let a = atan2(q.y, q.x);
    let C = vec3<f32>(flame, 30.0);
    // one walk over the relief: here, a step right, a step down, then toward the flame for its shadow
    var m = vec4<f32>(0.0);
    var nx = 0.0;
    var ny = 0.0;
    var sh = 1.0;
    let flat1 = flame - q;
    let ld = normalize(flat1 + 0.001);
    for (var k = 0; k < upto(8u); k++) {
        let s = 0.9 + 1.7 * f32(k - 3);
        var o = ld * s;
        if (k == 0) { o = vec2<f32>(0.0); } else if (k == 1) { o = vec2<f32>(0.7, 0.0); } else if (k == 2) { o = vec2<f32>(0.0, 0.7); }
        let z = relief(q + o);
        if (k == 0) { m = z; } else if (k == 1) { nx = select(z.x, m.x, m.y == 0.0 && z.y > 0.0); } else if (k == 2) { ny = select(z.x, m.x, m.y == 0.0 && z.y > 0.0); }
        else { sh = min(sh, 1.0 - clamp((z.x - m.x - s * max((30.0 - m.x) / max(length(flat1), 1.0), 0.32)) * 0.6, 0.0, 1.0)); }
    }
    var n = normalize(vec3<f32>(clamp(m.x - nx, -1.3, 1.3), clamp(m.x - ny, -1.3, 1.3), 0.7));
    let n1 = n;
    var alb: vec3<f32>;
    var spec = 0.05;
    var shine = 20.0;
    var through = 0.0;                         // light that goes into the stuff and comes out beside
    var ao = 1.0;
    if (m.w < 1.0 || m.y == 0.0) {
        // baked dough: mottled, pored, cracked a little, browner to the edges
        let big = vnoise(q * 0.085 + 5.0) * 0.6 + vnoise(q * 0.21 + 9.0) * 0.4;
        // blisters and soft dents from the oven, in one loop
        var g = vec3<f32>(0.0);
        for (var k = 0; k < upto(3u); k++) {
            let w = q + select(vec2<f32>(0.0), select(vec2<f32>(0.9, 0.0), vec2<f32>(0.0, 0.9), k == 2), k > 0);
            g[k] = vnoise(w * 0.27 + 3.0) + 0.40 * vnoise(w * 0.62 + 20.0);
        }
        n = normalize(select(n, vec3<f32>(0.0, 0.0, 1.0), m.y > 0.0) + vec3<f32>(g.x - g.y, g.x - g.z, 0.0) * 1.15);
        alb = mix(vec3<f32>(0.34, 0.118, 0.031), vec3<f32>(0.60, 0.255, 0.080), big);
        alb *= 0.74 + 0.34 * g.x;
        for (var k = 0; k < upto(2u); k++) {
            let s = select(4.6, 7.9, k == 1);
            let g = floor(q / s) + f32(k) * 40.0;
            let hh = hash(g + 1.0);
            let pc = q - (g - f32(k) * 40.0 + 0.25 + 0.5 * vec2<f32>(hash(g + 13.0), hash(g + 29.0))) * s;
            let pr = 0.45 + (0.55 + 0.5 * f32(k)) * fract(hh * 7.0);
            let pd = length(pc * vec2<f32>(1.0, 1.0 + 0.5 * hh)) - pr;
            if (hh > 0.45) {
                alb *= 1.0 - 0.62 * soft(pd, 0.55);
                alb *= 1.0 + 0.35 * soft(abs(pd - 0.7) - 0.2, 0.5) * past(0.0, dot(pc, q - flame));
            }
        }
        alb *= mix(vec3<f32>(1.0), vec3<f32>(0.50, 0.36, 0.30), max(smoothstep(4.5, 0.0, r - LIP), 0.75 * smoothstep(113.0, 121.0, r)));
        // it lies in the shadow of what is stuck on it
        spec = 0.10;
    }
    let da = alb;
    let dn = n;
    if (m.y > 0.0) { n = n1; }
    if (m.y == 1.0) {
        alb = ICING * vec3<f32>(1.0, 0.97, 0.92);
        spec = 0.42;
        shine = 30.0;
        through = 0.45;
        ao = mix(0.55, 1.0, smoothstep(4.4, 8.0, m.x));
    } else if (m.y == 2.0) {
        alb = vec3<f32>(0.92, 0.84, 0.74);
        spec = 1.9;
        shine = 70.0;
        through = 0.15;
    } else if (m.y == 3.0) {
        let k = m.z / 5.0;
        let c3 = k - 3.0 * floor(k / 3.0);
        alb = select(select(vec3<f32>(0.85, 0.36, 0.03), vec3<f32>(0.06, 0.42, 0.12), c3 < 1.5), vec3<f32>(0.78, 0.03, 0.045), wrap(k, 2.0) < 0.5);
        // sugar on it, grain by grain
        let sg = vnoise(q * 1.7 + 70.0);
        n = normalize(n + vec3<f32>(sg - 0.5, vnoise(q * 1.7 + 90.0) - 0.5, 0.0) * 0.9);
        alb = mix(alb, ICING, 0.42 * smoothstep(0.52, 0.80, sg));
        spec = 0.35;
        shine = 12.0;
        through = 0.9;
    } else if (m.y == 4.0) {
        let am = m.z / 60.0 * TAU;
        let s = q - vec2<f32>(cos(am), sin(am)) * RING;
        let st = sin(atan2(s.y, s.x) * 6.0 + length(s) * 0.55);
        alb = mix(ICING, RED, smoothstep(-0.25, 0.25, st));
        spec = 0.9;
        shine = 60.0;
        through = 0.2;
    }
    let P = vec3<f32>(q, m.x);
    if (m.y > 0.0 && m.w < 1.0) { alb = mix(da * 0.7, alb, m.w); n = normalize(mix(dn, n, m.w)); spec *= m.w; through *= m.w; }
    let v = C - P;
    let vl = length(v);
    let l1 = v / vl;
    sh = mix(1.0, sh, smoothstep(4.0, 16.0, vl));
    let fall = bright / (0.22 + vl * vl / 8200.0);
    let nl = dot(n, l1);
    let W = vec3<f32>(1.0, 0.53, 0.20);
    var c = alb * W * fall * 0.62 * (max((nl + through * 0.5) / (1.0 + through * 0.5), 0.0) * mix(0.16, 1.0, sh));
    c += alb * alb * W * fall * through * 0.28 * (1.0 - 0.6 * nl);
    // the room's own lamp, high on the left, far weaker
    let l2 = vec3<f32>(-0.43, -0.62, 0.656);
    c += alb * vec3<f32>(0.76, 0.52, 0.34) * 0.70 * max(dot(n, l2) * 0.8 + 0.2, 0.0) * ao;
    // the dusk that comes in through the pane, on everything that faces it
    c += alb * vec3<f32>(0.24, 0.36, 0.66) * 0.46 * max(dot(n.xy, -er) + 0.10, 0.0) * exp(-(r - LIP) / 13.0);
    c += alb * vec3<f32>(0.030, 0.026, 0.040) * ao;
    let H1 = normalize(l1 + vec3<f32>(0.0, 0.0, 1.0));
    c += W * vec3<f32>(1.0, 1.25, 1.7) * spec * pow(max(dot(n, H1), 0.0), shine) * min(fall, 2.2) * 0.42 * sh;
    let H2 = normalize(l2 + vec3<f32>(0.0, 0.0, 1.0));
    c += vec3<f32>(0.9, 0.76, 0.62) * spec * pow(max(dot(n, H2), 0.0), shine) * 0.46;
    // the pearls answer a press one after the other, from the top both ways round; at rest one winks now and then
    if (m.y >= 2.0) {
        let k = m.z;
        let turn = abs(fract(a / TAU + 0.75) - 0.5) * 2.0; // 0 at the top .. 1 at the bottom
        let front1 = since * 0.95 - turn - 0.10;
        let run = select(0.0, exp(-front1 * 6.0), front1 > 0.0 && since < 4.0);
        let own = pow(max(wave(9.0 + floor(hash(vec2<f32>(k, 5.0)) * 8.0), hash(vec2<f32>(k, 8.0))), 0.0), 24.0);
        let am = k / 60.0 * TAU;
        let s = q - vec2<f32>(cos(am), sin(am)) * RING + vec2<f32>(0.7, 0.8);
        c += vec3<f32>(1.0, 0.85, 0.62) * (1.7 * run + 0.6 * own) * exp(-dot(s, s) * 0.45);
        c += alb * vec3<f32>(1.0, 0.75, 0.45) * run * 0.8;
    }
    return c;
}

// ------------------------------------------------------------------ the pane between
fn sugar_frost(q: vec2<f32>, r: f32) -> f32 {
    let a = atan2(q.y, q.x);
    let n = vnoise(q * 0.16 + 3.0) * 0.5 + vnoise(rot(q, 0.6) * 0.42 + 9.0) * 0.32 + vnoise(q * 1.1) * 0.18;
    let low = 0.5 + 0.5 * sin(a);              // deepest at the foot of the pane
    return smoothstep(0.42, 1.0, n + (r - GLASS) / (12.0 + 9.0 * low) + 0.42);
}

// the clocks both programs run by
fn clocks() {
    T = f.time;
    since = 99.0;
    for (var k = 0; k < 4; k++) {
        let b = f.aux[k];
        let t = f.time - b.z - 0.12;
        since = select(since, min(since, t), b.w > 0.5 && t > 0.0 && t < 8.0);
    }
    hop = select(0.0, max(1.0 - pow(abs(since - 0.27) / 0.27, 2.0), 0.0) + 0.35 * max(1.0 - pow(abs(since - 0.72) / 0.18, 2.0), 0.0), since < 2.0);
    eye_x = 0.11 * wave(23.0, 0.0) + 0.04 * wave(13.0, 0.3);
}

// The town is a program of its own, drawn half as large again as it is shown into the scene's own store
// (272 x 272 of its 480 x 272 numbers): finer edges, and two small programs that DirectX compiles in a third
// of the time of one. A colour is packed in 29 bits, as square roots; the top bits keep it an ordinary number.
const FINE: f32 = 1.48;
@compute @workgroup_size(16, 16)
fn step(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= 272u || id.y >= 272u) { return; }
    let q = (vec2<f32>(id.xy) + 0.5 - 136.0) / FINE;
    if (dot(q, q) > 8260.0) { return; }
    clocks();
    let v = vec3<u32>(sqrt(clamp(town(q), vec3<f32>(0.0), vec3<f32>(1.0))) * vec3<f32>(1023.0, 1023.0, 511.0) + 0.5);
    next[id.y * f.size.x + id.x] = bitcast<f32>(0x40000000u | (v.x << 19u) | (v.y << 9u) | v.z);
}
fn seen(q: vec2<f32>) -> vec3<f32> {
    let p = q * FINE + 136.0;
    let b = floor(p);
    var sum = vec4<f32>(0.0);
    for (var k = 0; k < upto(9u); k++) {
        let g = b + vec2<f32>(f32(k % 3) - 1.0, f32(k / 3) - 1.0);
        let w = max(vec2<f32>(0.98) - abs(g + 0.5 - p), vec2<f32>(0.0));
        let u = bitcast<u32>(now[u32(clamp(g.y, 0.0, 271.0)) * f.size.x + u32(clamp(g.x, 0.0, 271.0))]);
        let e = vec3<f32>(f32((u >> 19u) & 1023u) / 1023.0, f32((u >> 9u) & 1023u) / 1023.0, f32(u & 511u) / 511.0);
        sum += vec4<f32>(e * e, 1.0) * w.x * w.y;
    }
    return sum.rgb / max(sum.w, 0.001);
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let q = vec2<f32>(id.xy) + 0.5 - vec2<f32>(240.0, 136.0);
    let r = max(length(q), 0.01);
    if (r > 121.5) { put(id.xy, vec3<f32>(0.0)); return; }
    clocks();
    let gust = exp(-since * 1.5) * smoothstep(0.0, 0.10, since);
    let lean = 1.5 * wave(4.3, 0.0) + 0.9 * wave(2.7, 0.35) + gust * 7.0 * sin(since * 9.0);
    flame = vec2<f32>(-64.0 + lean * 0.6, 65.0 + 0.8 * wave(3.1, 0.6));
    bright = 1.0 + 0.05 * wave(3.1, 0.6) + 0.04 * wave(1.9, 0.1) - 0.38 * gust * (0.6 + 0.4 * sin(since * 13.0));

    var c = vec3<f32>(0.0);
    var edge1 = 1.0;
    if (r < LIP + 1.0) {
        c = seen(q);
        // snow between the town and the pane, three depths
        for (var k = 0; k < upto(3u); k++) {
            let fk = f32(k);
            let size = array<f32, 3>(12.0, 21.0, 40.0)[k];
            let rad = array<f32, 3>(0.62, 1.0, 1.9)[k];
            let cx = q.x - eye_x * 30.0 * fk - 3.0 * wave(17.0 + 4.0 * fk, 0.2) + fk * 31.0;
            let col = floor(cx / size);
            let hc = hash(vec2<f32>(col, fk * 11.0 + 5.0));
            // each column falls a whole number of cells an hour's part: nothing jumps after a day
            let cells1 = 64.0;
            let sp = array<f32, 3>(7.0, 12.0, 21.0)[k] * (0.8 + 0.4 * hc);
            let cy = q.y + 200.0 - fract(f.time * sp / (cells1 * size)) * cells1 * size + hc * 400.0;
            let row = floor(cy / size);
            let rw = row - cells1 * floor(row / cells1);
            let h = hash(vec2<f32>(col * 1.7 + fk * 50.0, rw));
            let h2 = hash(vec2<f32>(rw * 1.3 + 9.0, col + fk * 20.0));
            let o = vec2<f32>(0.3 + 0.4 * h + 0.15 * wave(5.0 + floor(h * 6.0), h), 0.25 + 0.5 * h2) * size;
            let d = length(vec2<f32>(cx - col * size, cy - row * size) - o);
            c = mix(c, mix(vec3<f32>(0.42, 0.48, 0.74), vec3<f32>(0.80, 0.56, 0.36), smoothstep(10.0, 70.0, q.y) * 0.6), smoothstep(rad * 1.2, rad * 0.4, d) * past(0.42, h2) * array<f32, 3>(0.45, 0.62, 0.50)[k]);
        }
        // calm under the digits: bright things bow their heads, hues stay
        let bx = abs(q - vec2<f32>(0.0, 1.0)) - vec2<f32>(82.0, 27.0) + 18.0;
        let calm = soft(length(max(bx, vec2<f32>(0.0))) + min(max(bx.x, bx.y), 0.0) - 18.0, 11.0);
        let lu = max(luma(c), 0.001);
        c *= mix(1.0, min(lu, 0.026 + 0.13 * max(lu - 0.026, 0.0)) / lu, calm * 0.92);
        c = kid(q, c);
        // its breath on the pane, and sugar frost at the foot of it
        let puff = 0.5 + 0.5 * wave(5.3, 0.25);
        let bq = (q - vec2<f32>(40.0, 65.0)) / (7.0 + 3.0 * puff + 9.0 * exp(-since * 0.7));
        c = mix(c, vec3<f32>(0.23, 0.22, 0.28), 0.30 * exp(-dot(bq, bq)) * (0.35 + 0.35 * puff + exp(-since * 0.7)));
        let fr = sugar_frost(q, r);
        let glow1 = bright / (0.35 + dot(q - flame, q - flame) / 5200.0);
        c = mix(c, vec3<f32>(0.26, 0.31, 0.52) * 0.34 + vec3<f32>(0.62, 0.34, 0.15) * glow1 * 0.38, fr * mix(0.74, 0.50, smoothstep(66.0, 50.0, abs(q.y)))) ;
        // the digits stand here: whatever is bright is held back softly, the glow stays toward the rim
        let by = abs(q - vec2<f32>(0.0, 4.0)) - vec2<f32>(91.0, 70.0) + 34.0;
        let shade = soft(length(max(by, vec2<f32>(0.0))) + min(max(by.x, by.y), 0.0) - 34.0, 6.0);
        let l0 = max(luma(c), 0.0001);
        let mid = 0.054 * pow(min(l0, 0.10) * 10.0, 1.18) + 0.045 * clamp(l0 - 0.10, 0.0, 0.32) + 0.62 * max(l0 - 0.42, 0.0);
        let hue = max(mix(vec3<f32>(l0), c, 1.12), vec3<f32>(0.0)) / l0;
        let mq = (q - vec2<f32>(25.0, -61.0)) / 14.0;
        c = mix(c, hue * mid, shade * (1.0 - 0.62 * keep) * (1.0 - 0.80 * exp(-dot(mq, mq) * dot(mq, mq))));
        // the flame a second time, in the glass
        let gf = q - flame - vec2<f32>(17.0, -9.0);
        c += vec3<f32>(0.60, 0.30, 0.09) * bright * 0.20 * exp(-dot(gf * vec2<f32>(0.42, 0.17), gf * vec2<f32>(0.42, 0.17)));
        // the cut edge: crumb, deep and dim at the pane, warm where it faces the flame
        let rj = r + 0.5 * sin(atan2(q.y, q.x) * 5.0 + 1.0) + 0.35 * sin(atan2(q.y, q.x) * 11.0);
        let dp = clamp((rj - GLASS) / (LIP - GLASS), 0.0, 1.0);
        let er = q / r;
        let to = flame - q;
        let face = max(dot(-er, to) / sqrt(dot(to, to) + 500.0), 0.0);
        let crumb = mix(vec3<f32>(0.34, 0.125, 0.036), vec3<f32>(0.60, 0.27, 0.095), vnoise(q * 0.8 + 11.0)) * (0.62 + 0.6 * vnoise(q * 1.9));
        let wc = crumb * (vec3<f32>(1.0, 0.53, 0.20) * (face * 0.72 + 0.03) * bright * (0.20 + 0.80 * dp * dp) + MOON_C * 0.22 * (1.0 - dp) + vec3<f32>(0.02));
        c *= 1.0 - 0.55 * smoothstep(GLASS - 5.0, GLASS, rj) * smoothstep(0.3, -0.6, er.y) - 0.0;
        c = mix(c, wc, aa(GLASS - rj));
        edge1 = aa(LIP - rj);
    }
    if (edge1 > 0.0) {
        let fc = frame(q, r);
        c = mix(c, fc, edge1);
    }

    // the bulbs
    if (q.y < -20.0) {
        var wire = 99.0;
        var prev = vec2<f32>(-73.0, -61.0);
        var lit = vec3<f32>(0.0);
        var body = vec4<f32>(0.0);
        var wash = vec3<f32>(0.0);
        for (var i = 0; i < upto(12u); i++) {
            let b = swag(i);
            wire = min(wire, seg2(q, prev, b.xy));
            prev = b.xy;
            if (i == 5) { wire = min(wire, seg2(q, prev, vec2<f32>(-6.0, -96.0))); prev = vec2<f32>(-6.0, -96.0); }
            let on = 0.80 + 0.20 * wave(4.0 + 0.7 * b.z, f32(i) * 0.23);
            let s = q - b.xy - vec2<f32>(0.0, 3.8);
            let col = bulb_col(b.z);
            let d = length(vec2<f32>(s.x * (1.0 + 0.10 * clamp(s.y, -3.0, 3.0)), s.y * 0.80)) - 2.5;
            lit += col * on * 0.26 * exp(-max(d, 0.0) * 0.30);
            wash += col * on / (1.0 + dot(s, s) * 0.022);
            let cap = box2(q - b.xy - vec2<f32>(0.0, 0.6), vec2<f32>(1.2, 1.0), 0.4);
            body = mix(body, vec4<f32>(0.07, 0.09, 0.05, 1.0), aa(cap));
            let core = exp(-dot(s, s) * 0.22);
            body = mix(body, vec4<f32>(col * (0.62 + 0.25 * on) + vec3<f32>(1.0, 0.8, 0.6) * core * 0.75 * on + vec3<f32>(0.5) * exp(-dot(s + vec2<f32>(0.9, 1.1), s + vec2<f32>(0.9, 1.1)) * 2.2), 1.0), aa(d));
        }
        wire = min(wire, seg2(q, prev, vec2<f32>(75.0, -59.0)));
        c = mix(c, vec3<f32>(0.018, 0.030, 0.018), aa(wire - 0.35) * 0.9);
        c *= 1.0 + 0.95 * wash * smoothstep(GLASS, LIP, r) * exp(-max(r - 96.0, 0.0) / 9.0);
        c = mix(c, body.rgb, body.a) + lit * (1.0 - 0.7 * body.a);
    }

    // the candle: beeswax, a pool of melt, drops run down it
    let cb = q - vec2<f32>(-64.0, 82.0);
    if (abs(cb.x) < 40.0 && cb.y > -44.0) {
        let top = 0.5 * sin(cb.x * 0.7 + 1.0) - 2.2 * sqrt(max(1.0 - cb.x * cb.x / 62.0, 0.0)) + 1.6;
        var hw = 7.6 + 0.35 * sin(cb.y * 0.5);
        let dr1 = seg2(cb, vec2<f32>(-5.6, 1.0), vec2<f32>(-6.2, 10.0 )) - 2.0;
        let dr2 = min(seg2(cb, vec2<f32>(4.4, 1.0), vec2<f32>(4.6, 6.0)) - 1.7, length(cb - vec2<f32>(4.6, 7.0)) - 2.1);
        let bd = min(max(abs(cb.x) - hw, top - cb.y), min(dr1, dr2));
        // it throws its shadow on the wall behind it, down and away
        c *= 1.0 - 0.55 * soft(max(abs(cb.x + 2.0) - 9.0, 2.0 - cb.y), 4.0);
        let x = cb.x / hw;
        let glow2 = exp(-max(cb.y, 0.0) / 8.0);
        let rnd = sqrt(max(1.0 - x * x, 0.0));
        var w = vec3<f32>(0.62, 0.27, 0.085) * (0.07 + 0.36 * rnd * (0.72 - 0.38 * x));
        w += vec3<f32>(1.0, 0.33, 0.045) * glow2 * (0.16 + 0.74 * rnd) * bright;
        w += vec3<f32>(0.70, 0.46, 0.26) * soft(abs(x + 0.42) - 0.04, 0.12) * 0.30 * (0.35 + 0.65 * glow2);
        let dd = min(dr1, dr2);
        w += vec3<f32>(0.62, 0.34, 0.13) * soft(dd + 1.0, 0.7) * (0.18 + 0.82 * glow2);
        w *= 1.0 - 0.50 * soft(abs(dd - 0.5) - 0.2, 0.7);
        let pool = length((cb - vec2<f32>(0.0, 1.0)) * vec2<f32>(0.185, 0.62)) - 1.0;
        w = mix(w, vec3<f32>(1.0, 0.50, 0.12) * bright, aa(pool * 3.0) * 0.85);
        w += vec3<f32>(0.9, 0.55, 0.22) * bright * soft(abs(pool) - 0.06, 0.16) * 0.6;
        c = mix(c, w, aa(bd));
        // the wick and the flame: a drop that leans with the draught
        let wick = seg2(q, vec2<f32>(-64.0, 82.5), vec2<f32>(-64.0 + lean * 0.12, 77.0)) - 0.65;
        let hgt = 23.0 + 1.2 * wave(2.3, 0.0) - 6.0 * gust;
        let y = (80.5 - q.y) / hgt;            // 0 at the foot .. 1 at the tip
        let bx2 = q.x + 64.0 - lean * (0.10 + 0.95 * y * y);
        let wide = 5.0 * sqrt(clamp(y * 3.4, 0.0, 1.0)) * pow(max(1.0 - y, 0.0), 0.72) * 1.18;
        let fd = abs(bx2) - wide;
        let ins = clamp(-fd / 3.0, 0.0, 1.0);
        let ff = soft(fd, 0.9) * past(0.0, y) * past(y, 1.0);
        var fc = mix(vec3<f32>(1.25, 0.42, 0.06), vec3<f32>(2.2, 1.55, 0.75), smoothstep(0.05, 0.75, ins));
        fc = mix(fc, vec3<f32>(0.35, 0.22, 0.32), smoothstep(0.24, 0.04, y) * 0.8);
        c = mix(c, vec3<f32>(0.03, 0.012, 0.01), aa(wick));
        c = mix(c, fc * (0.75 + 0.25 * bright), ff * 0.96);
        let hd = length((q - flame - vec2<f32>(0.0, 4.0)) * vec2<f32>(1.0, 0.8));
        c += vec3<f32>(1.0, 0.45, 0.13) * bright * (0.34 * exp(-hd / 6.5) + 0.075 * exp(-hd / 20.0) * smoothstep(GLASS - 14.0, LIP, r)) * (1.0 - 0.6 * ff);
    }

    // a press shakes the house: sugar comes down off the icing over the window
    if (since < 3.2) {
        for (var k = 0; k < upto(44u); k++) {
            let fk = f32(k);
            let r1 = hash(vec2<f32>(fk + 3.0, 1.0));
            let r2 = hash(vec2<f32>(fk + 47.0, 2.0));
            let r3 = hash(vec2<f32>(fk + 91.0, 3.0));
            let t = since - r2 * 0.75;
            let there = past(0.0, t);
            let x0 = (r1 - 0.5) * 150.0;
            let y0 = -sqrt(max(10100.0 - x0 * x0, 0.0));
            let p = vec2<f32>(x0 * (1.0 - 0.10 * t) + (r3 - 0.5) * 16.0 * t, y0 + (18.0 + 26.0 * r3) * t + 58.0 * t * t);
            let rad = 0.45 + 0.95 * r3 * r3;
            let s = q - p;
            let str1 = length(vec2<f32>(s.x, max(abs(s.y) - 0.45 * t, 0.0)));
            let tw = 0.65 + 0.35 * sin(t * (17.0 + 9.0 * r1) + r2 * 20.0);
            c = mix(c, vec3<f32>(1.0, 0.86, 0.70) * tw, smoothstep(rad + 0.5, rad - 0.5, str1) * mix(0.42, 0.9, smoothstep(50.0, 72.0, abs(q.y))) * there * (1.0 - smoothstep(1.6, 2.4, t)));
        }
        // and its dust hangs in the light
        let fall = since * 34.0;
        let dn = vnoise(vec2<f32>(q.x * 0.05, (q.y - fall) * 0.022)) * 0.7 + vnoise(vec2<f32>(q.x * 0.13, (q.y - fall * 1.2) * 0.06) + 30.0) * 0.3;
        let veil = smoothstep(0.42, 0.85, dn) * soft(q.y + 92.0 - since * 95.0, 24.0) * smoothstep(0.0, 0.25, since) * exp(-since * 1.1);
        c += vec3<f32>(0.40, 0.33, 0.30) * veil * 0.55 * smoothstep(110.0, 80.0, r) * mix(0.15, 1.0, smoothstep(-58.0, -72.0, q.y));
    }

    // the grade of the keys: a soft shoulder, and back to the screen's curve
    c *= mix(1.0, 0.72, smoothstep(112.0, 121.0, r));
    c = c * 1.10;
    c = c * (1.0 + c * 0.10) / (1.0 + c * 0.80);
    c = sqrt(max(c, vec3<f32>(0.0)));
    c = mix(c, c * c * (3.0 - 2.0 * c), 0.42);
    put(id.xy, c * aa(r - 120.5));
}

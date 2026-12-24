// Tokyo Rain: a street end at night through wet glass. Far to near: a lattice tower in the haze, house fronts,
// neon of many shapes, a railway on a steel girder with lit eating places in its arches, the wet road that
// mirrors all of it, people under umbrellas, and the pane itself with its drops. All light is linear; a wall,
// the road, an umbrella only show what the neon near them gives. A press strikes a neon arch over that key.
const YS: f32 = 290.0;   // the street line, in the lower grille gap in both turns (owner, 2026-10-29)
const TAU: f32 = 6.2831853;

// --- the neon signs, far to near. SP: centre, half size. SQ: kind, colour, light, seed
// kinds: 0 upright board, 1 lying board, 2 ring with a bowl, 3 stack of light boxes, 4 arrow, 5 cocktail glass, 6 moon
const N: i32 = 14;
const SP = array<vec4<f32>, 14>(
    vec4<f32>(136.0, 112.0, 25.0, 8.5), vec4<f32>(438.0, 111.0, 21.0, 8.0), vec4<f32>(325.0, 62.0, 21.0, 9.0),
    vec4<f32>(266.0, 48.0, 14.5, 14.5), vec4<f32>(13.0, 160.0, 10.5, 78.0), vec4<f32>(371.0, 142.0, 10.5, 84.0),
    vec4<f32>(310.0, 124.0, 18.0, 18.0), vec4<f32>(468.0, 134.0, 13.0, 25.0), vec4<f32>(410.0, 153.0, 12.0, 25.0),
    vec4<f32>(70.0, 138.0, 9.5, 62.0), vec4<f32>(168.0, 121.0, 10.0, 84.0),
    vec4<f32>(469.0, 214.0, 8.5, 40.0), vec4<f32>(309.0, 218.0, 8.5, 36.0), vec4<f32>(212.0, 150.0, 14.0, 122.0));
const SQ = array<vec4<f32>, 14>(
    vec4<f32>(1.0, 2.0, 0.62, 3.0), vec4<f32>(1.0, 0.0, 0.8, 8.0), vec4<f32>(1.0, 3.0, 0.7, 5.0),
    vec4<f32>(6.0, 4.0, 0.9, 1.0), vec4<f32>(0.0, 3.0, 0.95, 21.0), vec4<f32>(3.0, 6.0, 0.8, 33.0),
    vec4<f32>(2.0, 2.0, 1.0, 2.0), vec4<f32>(5.0, 1.0, 1.0, 4.0), vec4<f32>(4.0, 2.0, 1.0, 6.0),
    vec4<f32>(0.0, 0.0, 0.9, 47.0), vec4<f32>(0.0, 1.0, 0.85, 58.0),
    vec4<f32>(0.0, 0.0, 0.95, 77.0), vec4<f32>(0.0, 1.0, 0.76, 83.0), vec4<f32>(0.0, 0.0, 1.10, 12.0));
const NEAR: i32 = 11;    // from here on a sign hangs before the railway
const CO = array<vec3<f32>, 8>(
    vec3<f32>(1.0, 0.030, 0.215), vec3<f32>(0.025, 0.66, 1.0), vec3<f32>(1.0, 0.40, 0.055), vec3<f32>(1.0, 0.085, 0.045),
    vec3<f32>(0.36, 0.11, 1.0), vec3<f32>(0.06, 0.95, 0.42), vec3<f32>(0.55, 0.24, 0.80), vec3<f32>(1.0, 0.66, 0.34));

// --- the house fronts: left edges, roof lines, floors' height, bays
const BX = array<f32, 10>(-20.0, 42.0, 97.0, 184.0, 243.0, 293.0, 349.0, 394.0, 446.0, 520.0);
const BT = array<f32, 9>(34.0, 74.0, 12.0, 58.0, 600.0, 30.0, 66.0, 20.0, 84.0);
const BH = array<f32, 9>(17.0, 14.0, 19.0, 15.0, 9.0, 16.0, 14.0, 18.0, 15.0);
const BN = array<f32, 9>(5.0, 4.0, 6.0, 4.0, 4.0, 4.0, 3.0, 4.0, 5.0);

var<private> T: f32 = 0.0;                       // the clock, wrapped at 64 s: every rate below is a whole number of 1/64
var<private> sag: f32 = 1.0;                     // the street's voltage: it sinks when a new tube strikes
var<private> any: i32 = 0;                     // how many of the last presses still shine
var<private> PH: vec2<f32>;

// a loop's length that a compiler cannot know: D3D12 would write every turn out, for minutes
fn md(a: f32, b: f32) -> i32 { return i32(a - b * floor((a + 0.5) / b)); }
fn times(n: i32) -> i32 { return min(n, i32(f.size.x)); }
var<private> loud: f32 = 1.0;                    // 0 behind an icon: the train passes there almost unseen
fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn cov(d: f32, w: f32) -> f32 { return clamp(0.5 - d / w, 0.0, 1.0); }
fn luma(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }
fn sd_box(p: vec2<f32>, h: vec2<f32>, r: f32) -> f32 {
    let d = abs(p) - h + vec2<f32>(r);
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - r;
}
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0));
}
// the prelude's hash and smooth noise, four corners in one go (a quarter of the code: D3D12 compiles it in time)
fn h4(x: vec4<f32>, y: vec4<f32>) -> vec4<f32> {
    let a = fract(x * 0.1031);
    let b = fract(y * 0.1030);
    let d = a * (b + 33.33) + b * (a + 33.33);
    return fract((a + b + 2.0 * d) * (a + d));
}
fn vn(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let t = p - i;
    let u = t * t * (3.0 - 2.0 * t);
    let h = h4(i.x + vec4<f32>(0.0, 1.0, 0.0, 1.0), i.y + vec4<f32>(0.0, 0.0, 1.0, 1.0));
    let m = mix(h.xy, h.zw, u.y);
    return mix(m.x, m.y, u.x);
}
fn cut(s: f32) -> f32 { return f.time - s * floor(f.time / s); }

struct Press { c: vec2<f32>, on: f32, age: f32, col: vec3<f32> }
fn pressed(i: i32) -> Press {
    let a = f.aux[i];
    var o: Press;
    o.age = f.time - a.z;
    o.c = world(a.xy);
    let kc = floor(a.xy / vec2<f32>(100.0, 99.0));
    let m = kc.x + kc.y * 3.0;
    o.col = CO[i32(m - 4.0 * floor(m / 4.0))];
    // it catches at once, stumbles, holds, and lets go
    let t = o.age;
    var on = smoothstep(0.02, 0.10, t) * 0.7 * (1.0 - step(0.16, t) * step(t, 0.22) * 0.8);
    on += 0.5 * smoothstep(0.36, 0.42, t) + 0.9 * exp(-(t - 0.42) * (t - 0.42) * 90.0);
    on *= (1.0 - smoothstep(2.6, 3.9, t)) * (1.0 - 0.6 * step(3.0, t) * step(t, 3.08));
    o.on = select(0.0, on, a.w > 0.5 && t > 0.0 && t < 4.0);
    return o;
}

// strokes that only resemble writing, an invented script: a stem or a sweep, a bar, a box or two dashes, a tick
fn glyph(u: vec2<f32>, g: f32) -> f32 {
    let b = h4(vec4<f32>(g), vec4<f32>(1.0, 2.0, 3.0, 4.0));
    let m = step(0.5, b.w) * 2.0 - 1.0;                     // half of them face the other way
    let v = vec2<f32>(u.x * m, u.y);
    let stem = b.y < 0.55;
    var d = seg(v, select(vec2<f32>(0.25, -0.70), vec2<f32>(0.55, -0.90), stem), select(vec2<f32>(-0.75, 0.90), vec2<f32>(0.55, 0.62), stem));
    d = min(d, seg(v, select(vec2<f32>(0.0, 0.05), vec2<f32>(0.55, 0.62), stem), select(vec2<f32>(0.75, 0.85), vec2<f32>(0.18, 0.88), stem)));
    let y = select(-0.62, 0.88, b.z > 0.6 && !stem) + 0.06 * v.x;
    d = min(d, max(abs(v.y - y), abs(v.x + select(0.12, 0.34, stem)) - select(0.68, 0.38, stem)));
    let q = v + vec2<f32>(0.32, -0.10);
    d = min(d, select(max(abs(abs(q.y - 0.10 * v.x) - 0.24), abs(q.x) - 0.20 - 0.16 * step(0.0, q.y)), abs(sd_box(q, vec2<f32>(0.32, 0.30), 0.1)), b.x < 0.6 && !stem));
    return min(d, seg(v, vec2<f32>(-0.62, -0.98), vec2<f32>(-0.40, -0.80)) + step(b.z, 0.5) * 2.0);
}

fn sign_on(k: i32, base: f32) -> f32 {
    var on = base * sag;
    if (k == 7) {
        // one tired tube: twice a minute it loses its hold for a moment
        let a = fract(T * 2.0 / 64.0) * 32.0 - 9.0;
        if (a > 0.0 && a < 0.7) { on *= 0.35 + 0.65 * step(0.45, hash(vec2<f32>(floor(a * 12.0), 5.0))); }
    }
    return on;
}

// one sign seen sharp: what its housing and its tubes send out. lp from its centre, wall light on it
fn sign_detail(lp: vec2<f32>, k: i32, w: f32, wall: vec3<f32>) -> vec4<f32> {
    let h = SP[k].zw;
    let q = SQ[k];
    let kind = i32(q.x);
    let on = sign_on(k, q.z);
    var c1 = CO[i32(q.y)];
    var c2 = CO[md(q.y + 1.0, 3.0)];
    var d = sd_box(lp, h, 2.5);
    var t1 = 9.0;       // the first tube's distance, the second's
    var t2 = 9.0;
    var lit2 = 1.0;
    var plate = vec3<f32>(0.020, 0.018, 0.030);
    var box = vec3<f32>(0.0);
    var open = 0.0;     // no plate, only tubes on a thin frame
    var gu = vec2<f32>(9.0);                    // where the writing is asked, its size, its seed
    var gs = 1.0;
    var gn = 0.0;
    var cell3 = vec4<f32>(0.0);
    if (kind <= 1) {
        let up = kind == 0;
        let side = min(h.x, h.y);
        let u = select(vec2<f32>(lp.x, lp.y), vec2<f32>(lp.y, lp.x), up);     // along, across
        let len = max(h.x, h.y) - 3.0;
        let n = max(floor(2.0 * len / (side * 2.15)), 1.0);
        let st = 2.0 * len / n;
        let j = clamp(floor((u.x + len) / st), 0.0, n - 1.0);
        let cc = u.x + len - (j + 0.5) * st;
        let v = select(vec2<f32>(cc, u.y), vec2<f32>(u.y, cc), up) / (side * 0.56);
        gu = v;
        gs = side * 0.56;
        gn = q.w + j * 7.13;
        // the big one writes itself anew, stroke by stroke, every half minute
        if (k == 13) {
            let a = fract(T * 2.0 / 64.0) * 32.0 - 14.0;
            lit2 = 1.0 - 0.93 * smoothstep(-0.6, 0.0, a) * (1.0 - smoothstep(0.0, 0.25, a - 0.5 - j * 0.22));
        }
        t1 = abs(d + 2.6) - 0.75;
        if (k == 13) { t1 = min(t1, abs(d + 5.0) - 0.35); }
        c2 = mix(c1, vec3<f32>(1.0, 0.8, 0.85), select(0.12, 0.45, k == 13 || k == 4));
        if (k == 10 || k == 12) { c2 = vec3<f32>(0.75, 0.90, 1.0); }
        // the tube is broken where its ends go into the box
        t1 = max(t1, 1.4 - length(lp - vec2<f32>(h.x * 0.45, h.y - 2.6)));
    } else if (kind == 2) {
        d = length(lp) - h.x;
        t1 = min(abs(d + 2.4) - 0.8, abs(d + 4.9) - 0.45);
        let b = lp - vec2<f32>(0.0, 2.2);
        let bowl = max(length(b * vec2<f32>(1.0, 1.15)) - 8.2, -b.y);
        t2 = min(abs(bowl) - 0.7, seg(b, vec2<f32>(-3.5, 8.6), vec2<f32>(3.5, 8.6)) - 0.7);
        t2 = min(t2, min(seg(b, vec2<f32>(1.0, -1.0), vec2<f32>(8.5, -8.0)), seg(b, vec2<f32>(4.0, -1.0), vec2<f32>(10.2, -6.0))) - 0.5);
        let sx = b.x + 3.6 + 1.1 * sin(b.y * 0.95 + T * TAU * 32.0 / 64.0);
        t2 = min(t2, max(abs(abs(sx) - 1.9) - 0.45, abs(b.y + 6.0) - 3.2));
        c2 = CO[1];
    } else if (kind == 3) {
        // light boxes one above another, each its own house's colour
        let n = 7.0;
        let ph = 2.0 * h.y / n;
        let j = clamp(floor((lp.y + h.y) / ph), 0.0, n - 1.0);
        let v = vec2<f32>(lp.x, lp.y + h.y - (j + 0.5) * ph);
        cell3 = vec4<f32>(v, j, ph);
        gs = 6.6;
        gu = v / vec2<f32>(gs, gs * 1.18);
        gn = j * 13.7 + 61.0;
        t1 = 9.0;
        t2 = 9.0;
    } else if (kind == 4) {
        // an arrow that swings round and points down to a door, bulbs running in it
        let a = lp - vec2<f32>(2.0, 0.0);
        let bend = abs(length(a - vec2<f32>(0.0, -14.5)) - 6.5);
        var s = select(9.0, bend, a.y < -14.5);
        s = min(s, seg(a, vec2<f32>(-6.5, -14.5), vec2<f32>(-6.5, 10.0)));
        s = min(s, seg(a, vec2<f32>(6.5, -14.5), vec2<f32>(6.5, -8.0)));
        let head = max(abs(a.x + 6.5) * 0.80 + (a.y - 21.0) * 0.60, 9.0 - a.y);
        d = min(s - 3.6, head);
        t1 = abs(d + 0.4) - 0.7;
        let cell = floor((a.y + 30.0) / 5.0);
        let bp = vec2<f32>(select(a.x + 6.5, a.x - 6.5, a.x > 0.0), a.y + 30.0 - (cell + 0.5) * 5.0);
        t2 = select(length(bp) - 1.0, 9.0, a.y < -15.0 || a.y > select(16.0, -7.0, a.x > 0.0));
        lit2 = 0.25 + 0.9 * pow(0.5 + 0.5 * cos(TAU * (cell / 4.0 - T * 64.0 / 64.0)), 3.0);
        c1 = CO[3];
        c2 = CO[7];
        open = 0.35;
    } else if (kind == 5) {
        let a = vec2<f32>(abs(lp.x), lp.y);
        t1 = min(seg(a, vec2<f32>(10.5, -14.0), vec2<f32>(0.0, 2.0)), seg(a, vec2<f32>(0.0, -14.0), vec2<f32>(10.5, -14.0)));
        t1 = min(t1, min(seg(a, vec2<f32>(0.0, 2.0), vec2<f32>(0.0, 17.0)), seg(a, vec2<f32>(0.0, 17.5), vec2<f32>(7.0, 18.5)))) - 0.8;
        t2 = abs(length(lp - vec2<f32>(1.5, -8.5)) - 2.6) - 0.6;
        t2 = min(t2, seg(lp, vec2<f32>(2.5, -11.0), vec2<f32>(8.0, -22.0)) - 0.5);
        t2 = min(t2, max(abs(lp.y + 9.4 + 0.7 * sin(lp.x * 0.9 + T * TAU)) - 0.4, a.x - 7.0));
        c2 = CO[0];
        d = sd_box(lp, h, 5.0);
        open = 0.5;
    } else {
        let m = max(length(lp) - 11.0, -(length(lp - vec2<f32>(5.5, -2.5)) - 8.8));
        t1 = abs(m) - 0.75;
        t2 = min(seg(lp, vec2<f32>(5.0, -6.0), vec2<f32>(5.0, 0.0)), seg(lp, vec2<f32>(2.0, -3.0), vec2<f32>(8.0, -3.0))) - 0.5;
        c2 = CO[7];
        d = length(lp) - 14.5;
        open = 0.75;
    }
    if (kind <= 1 || kind == 3) {
        let ink = glyph(gu, gn) * gs - 0.72;
        if (kind <= 1) { t2 = ink; } else {
            let j = cell3.z;
            let r = hash(vec2<f32>(j, 3.3));
            let hue = CO[md(j * 3.0 + 1.0, 6.0)];
            let e = sd_box(cell3.xy, vec2<f32>(h.x - 1.3, cell3.w * 0.5 - 1.2), 1.5);
            // tubes behind milky glass: brightest along two lines, dull at the ends; white on colour or colour on white
            let tube = 0.55 + 0.45 * exp(-(abs(cell3.x) - 4.0) * (abs(cell3.x) - 4.0) * 0.10) - 0.018 * abs(cell3.y);
            let pale = step(0.86, r);
            let face = mix(hue, vec3<f32>(0.80, 0.70, 0.72), pale) * (0.55 + 0.1 * pale);
            box = mix(plate * 0.5, mix(face, mix(vec3<f32>(1.3, 1.2, 1.25), hue * 0.30, pale), cov(ink, w) * 0.92) * tube * on * 0.80, cov(e, w));
        }
    }
    // the box: enamelled sheet lit by its own tubes, a folded edge, two bolts
    let g1 = 1.0 / (1.0 + max(t1, 0.0) * max(t1, 0.0) * 0.16);
    let g2 = 1.0 / (1.0 + max(t2, 0.0) * max(t2, 0.0) * 0.22) * lit2;
    let edge = cov(abs(d + 0.6) - 0.5, w);
    var c = plate + wall * 0.05 + (c1 * g1 * 0.17 + c2 * g2 * 0.13) * on + edge * (wall * 0.5 + c1 * on * 0.12 + 0.012) + box;
    var a = cov(d, w) * (1.0 - open * (1.0 - edge));
    // glass tubes: a pale core, colour toward its walls, a faint grey when dark
    let k1 = cov(t1, w);
    let k2 = cov(t2, w);
    let hot1 = smoothstep(0.1, -0.7, t1);
    let hot2 = smoothstep(0.1, -0.6, t2);
    let e1 = c1 * (2.1 + 2.0 * hot1) + vec3<f32>(0.75, 0.68, 0.72) * hot1;
    let e2 = c2 * (1.7 + 1.5 * hot2) + vec3<f32>(0.5, 0.48, 0.5) * hot2;
    c = mix(c, e1 * on + 0.012, k1);
    c = mix(c, e2 * on * lit2 + 0.012, k2);
    // what glows beside an open tube
    c += (c1 * g1 * g1 * 0.10 + c2 * g2 * g2 * 0.08) * on * open;
    a = max(a, max(k1, k2));
    a = max(a, open * 0.6 * sat(max(g1 * g1, g2 * g2)) * cov(d - 1.0, 3.0));
    return vec4<f32>(c, a);
}

// the sky over the street and the tower far off in it
fn far_view(p: vec2<f32>, w: f32) -> vec3<f32> {
    let low = smoothstep(-20.0, 240.0, p.y);
    let cl = vn(p * vec2<f32>(0.024, 0.042) + vec2<f32>(3.0, 1.0));
    var c = mix(vec3<f32>(0.006, 0.005, 0.022), vec3<f32>(0.060, 0.014, 0.080), low) * (0.55 + 0.9 * cl);
    // a row of far houses, their windows drowned in haze
    let hx = floor(p.x / 9.0);
    let top = 150.0 + 40.0 * hash(vec2<f32>(hx, 71.0));
    if (p.y > top) {
        let g = fract(vec2<f32>(p.x / 3.0, p.y / 4.0));
        let id = floor(vec2<f32>(p.x / 3.0, p.y / 4.0));
        let r = hash(id + 13.0);
        c = c * 0.62 + mix(vec3<f32>(0.40, 0.23, 0.10), vec3<f32>(0.12, 0.26, 0.38), step(0.85, r)) * step(0.62, r) * 0.5 * step(0.3, g.x) * step(0.35, g.y);
    }
    // the tower: four legs drawn together in a curve, crossed struts, two decks, lit from below
    let q = p - vec2<f32>(269.0, 74.0);
    if (abs(q.x) < 26.0 && q.y > -6.0) {
        let s = clamp(q.y / 150.0, 0.0, 1.1);
        let hw = 0.7 + 3.0 * s + 15.0 * s * s * s;
        let ax = abs(q.x);
        let cell = 5.0 + 9.0 * s;
        let v = fract(q.y / cell) * 2.0 - 1.0;
        let x = q.x / max(hw, 1.0);
        var m = cov(abs(ax - hw) - 0.55 - s * 0.5, w);
        m = max(m, cov(ax - hw, w) * (0.05 + 0.75 * cov((abs(abs(x) - abs(v)) * hw - 0.30), w)));
        let low2 = q.y > 65.0;
        let dy = abs(q.y - select(42.0, 88.0, low2));
        m = max(m, cov(max(ax - select(3.6, 7.5, low2), dy - select(2.0, 3.2, low2)), w));
        let deck = cov(dy - 0.9, w);
        c = mix(c, vec3<f32>(1.0, 0.27, 0.06) * (0.30 + 0.75 * s) + vec3<f32>(0.9, 0.7, 0.45) * deck, m * 0.86);
        c += vec3<f32>(0.55, 0.13, 0.03) * 0.22 / (1.0 + max(ax - hw, 0.0) * max(ax - hw, 0.0) * 0.02) * smoothstep(-6.0, 60.0, q.y);
        // its lamp breathes
        let l2 = dot(q + vec2<f32>(0.0, 1.0), q + vec2<f32>(0.0, 1.0));
        c += vec3<f32>(1.0, 0.05, 0.03) * (0.5 + 0.5 * cos(TAU * T * 32.0 / 64.0)) * 1.2 / (1.0 + l2 * 0.35);
    }
    return c;
}

// one house front lit by the signs before it
fn front(p: vec2<f32>, b: vec2<f32>, irr: vec3<f32>, i: i32) -> vec3<f32> {
    let top = BT[i];
    let fi = f32(i);
    let x0 = BX[i];
    let bw = BX[i + 1] - x0;
    let fh = BH[i];
    let cw = (bw - 6.0) / BN[i];
    let u = (p.x - x0 - 3.0) / cw;
    let v = (p.y - top - 7.0) / fh;
    let id = vec2<f32>(floor(u), floor(v));
    let g = (vec2<f32>(u, v) - id - 0.5) * vec2<f32>(cw, fh);     // px from the bay's middle
    let hw = h4(id.x + vec4<f32>(fi * 17.0, fi * 5.0, 0.0, 0.0), id.y + vec4<f32>(3.0, 41.0, 0.0, 0.0));
    let r = hw.x;
    let r2 = hw.y;
    let w = max(b, vec2<f32>(1.0));
    // the wall: tiles or render, dirt running down, a parapet, floor bands that catch the light
    let tone = 0.28 + 0.16 * hash(vec2<f32>(fi, 9.0));
    let dirt = 0.61 + 0.5 * vn(vec2<f32>(p.x * 0.45, p.y * 0.035));
    let tile = 1.0 - 0.18 * max(step(0.82, fract(p.y / 3.0)), 0.6 * step(0.86, fract(p.x / 4.0 + 0.5 * floor(p.y / 3.0)))) * (1.0 - smoothstep(1.2, 3.0, b.y));
    var alb = tone * dirt * tile;
    let band = abs(g.y - fh * 0.5 + 1.2);
    alb *= 1.0 - 0.55 * cov(abs(g.y + fh * 0.5 - 1.2) - 0.8, w.y);
    alb += 0.30 * cov(band - 0.6, w.y);
    let ed = min(p.x - x0, x0 + bw - p.x);
    alb *= 0.45 + 0.55 * smoothstep(0.0, 3.5, ed);
    alb += 0.35 * cov(abs(p.y - top - 1.0) - 1.0, w.y);
    let deep = 0.35 + 0.65 * smoothstep(300.0, 60.0, p.y);
    var c = irr * alb * vec3<f32>(0.92, 0.90, 1.05) + vec3<f32>(0.0030, 0.0022, 0.0065) * deep;
    let bay = step(0.0, u) * step(u, BN[i]) * step(0.0, v);
    // the window: a frame set into the wall, glass, a room behind it
    let wh = vec2<f32>(cw * 0.5 - 1.9, fh * 0.5 - 3.4);
    let gp = g - vec2<f32>(0.0, -0.3);
    let win = bay * cov(abs(gp.x) - wh.x, w.x) * cov(abs(gp.y) - wh.y, w.y);
    let glass = bay * cov(abs(gp.x) - wh.x + 1.0, w.x) * cov(abs(gp.y) - wh.y + 1.0, w.y);
    let mull = cov(abs(gp.x) - 0.35, w.x);
    let gv = gp.y / wh.y;
    // dark panes mirror the neon opposite, brokenly
    var pane = irr * (0.10 + 0.30 * smoothstep(0.7, -1.0, gv + gp.x / wh.x * 0.5)) + vec3<f32>(0.004, 0.004, 0.010);
    if (r > 0.52) {
        var lamp = select(vec3<f32>(0.85, 0.47, 0.17), vec3<f32>(0.42, 0.66, 0.80), r2 > 0.72);
        if (r2 > 0.93) { lamp = vec3<f32>(0.70, 0.18, 0.45); }
        let room = 0.34 + 0.55 * exp(-4.0 * (gv + 0.8) * (gv + 0.8)) - 0.10 * gv;
        let folds = 0.78 + 0.22 * sin(gp.x * 2.6 + r * 9.0);
        let drawn = step(0.35, r2) * smoothstep(0.2, 0.5, abs(gp.x) / wh.x);
        var lit = lamp * room * mix(1.0, folds * 0.62, drawn);
        // somebody stands there, or a plant
        let man = min(length(gp - vec2<f32>((r2 - 0.5) * 4.0, 0.2)) - 1.25, sd_box(gp - vec2<f32>((r2 - 0.5) * 4.0, 4.6), vec2<f32>(2.0, 3.0), 1.2));
        if (fract(r * 37.0) > 0.70) { lit *= 1.0 - 0.85 * cov(man, w.x); }
        // now and then a light goes out, another comes on
        let turn = smoothstep(0.0, 0.02, sin(TAU * (T * 1.0 / 64.0 + r * 13.0)) + 0.75);
        pane += lit * (0.30 + 0.55 * fract(r * 7.7)) * turn;
    }
    pane *= 1.0 - 0.7 * mull;
    c = mix(c, irr * 0.10, win);
    c = mix(c, pane, glass);
    c += bay * irr * 0.55 * cov(abs(gp.y - wh.y - 0.6) - 0.5, w.y) * cov(abs(gp.x) - wh.x - 0.8, w.x);
    // an air conditioner on its bracket under some windows
    if (r2 < 0.24 && fh > 14.5 && bay > 0.5) {
        let o = g - vec2<f32>(cw * 0.12, fh * 0.5 - 4.0);
        let bx = sd_box(o, vec2<f32>(4.4, 3.1), 0.6);
        c *= 1.0 - 0.5 * cov(sd_box(o - vec2<f32>(0.8, 1.6), vec2<f32>(4.4, 3.1), 0.6), 2.0);
        let fanr = length(o + vec2<f32>(1.0, 0.0));
        var ac = irr * (0.52 - 0.05 * o.y) + 0.004;
        ac *= 1.0 - 0.65 * cov(fanr - 2.3, 1.0) + 0.35 * cov(abs(fanr - 1.3) - 0.2, 1.0);
        c = mix(c, ac, cov(bx, w.x));
    }
    return c;
}

// how far the place x is behind the nose of the train, in px; far below 0 while there is none
fn train(x: f32) -> f32 {
    let half = floor(T / 32.0);
    let dir = 1.0 - 2.0 * half;
    return -70.0 + 210.0 * (T - half * 32.0 - 6.0) - ((x - 240.0) * dir + 240.0);
}

// the railway: a riveted girder, eating places in the arches under it, and now and then a train
fn railway(p: vec2<f32>, b: vec2<f32>, below: vec3<f32>, irr: vec3<f32>) -> vec3<f32> {
    var c = below;
    let w = max(b, vec2<f32>(1.0));
    // the train: every 32 s, one way and then the other
    let back = train(p.x);                               // px behind its nose
    let len = 640.0;
    if (back > -120.0 && back < 700.0 && p.y > 190.0 && p.y < 233.0) {
        let body = max(sd_box(vec2<f32>(back - len * 0.5, p.y - 219.0), vec2<f32>(len * 0.5, 13.0), 5.0), p.y - 232.0);
        let car = fract(back / 128.0);
        let cx = car * 128.0;
        let bw = max(w.x, 5.0);                          // it is quick: the eye takes it smeared
        let wn = fract(cx / 21.2) * 21.2 - 10.6;
        let door = step(0.5, fract(floor(cx / 21.2) * 0.5));
        let win = cov(abs(wn) - 7.8 + door * 3.0, bw) * cov(abs(p.y - 215.0) - 4.6, w.y) * cov(abs(cx - 64.0) - 60.0, 3.0);
        let heads = smoothstep(0.45, 0.75, vn(vec2<f32>(back * 0.21, 3.0))) * smoothstep(213.0, 217.0, p.y);
        var t = (vec3<f32>(0.10, 0.11, 0.13) + irr * 0.45) * (0.65 + 0.5 * smoothstep(232.0, 208.0, p.y));
        t += vec3<f32>(0.20, 0.12, 0.05) * exp(-abs(p.y - 215.0) * 0.16);
        t = mix(t, vec3<f32>(0.05, 0.62, 0.36) * 0.75, cov(abs(p.y - 223.5) - 1.3, w.y));
        t = mix(t, vec3<f32>(2.90, 1.85, 0.86) * (1.0 - 0.80 * heads), win);
        t *= 1.0 - 0.6 * cov(1.4 - min(cx, 128.0 - cx), 2.0);
        c = mix(c, t * (0.12 + 0.88 * loud), cov(body, max(w.x, 1.5)) * (0.35 + 0.65 * loud));
        // its headlamps in the wet air before it
        let ah = max(-back, 0.0);
        c += vec3<f32>(1.0, 0.86, 0.62) * 1.8 * loud * exp(-ah / 30.0) * sat((back + 118.0) / 60.0) * step(back, 0.0) * exp(-(p.y - 222.0) * (p.y - 222.0) / (12.0 + ah * 1.5));
    }
    if (p.y > 230.0) {
        let gy = p.y - 238.5;
        let rib = abs(fract(p.x / 12.5) - 0.5) * 12.5;
        let warm = vec3<f32>(0.50, 0.21, 0.055);
        let paint = vec3<f32>(0.32, 0.46, 0.50);
        var g = irr * paint * (0.55 + 0.30 * vn(p * vec2<f32>(0.9, 0.12)) - 0.018 * gy) + vec3<f32>(0.003, 0.004, 0.008);
        g *= 1.0 - 0.55 * cov(abs(rib - 1.8) - 0.6, w.x);
        g += irr * paint * 0.7 * cov(rib - 0.7, w.x);
        let rv = vec2<f32>(fract(p.x / 3.125) * 3.125 - 1.56, abs(gy) - 5.2);
        g += irr * 0.30 * cov(length(rv) - 0.55, 1.0) * (1.0 - smoothstep(1.2, 2.5, b.y));
        g = mix(g, irr * 0.85 + 0.006, cov(abs(p.y - 231.6) - 0.8, w.y));
        g = mix(g, irr * 0.30 + warm * 0.30, cov(abs(p.y - 246.2) - 1.0, w.y));
        g *= 1.0 - 0.6 * cov(abs(p.y - 233.6) - 0.7, w.y);
        // the arches: one every 50, their middles in the strips beside the icons
        if (p.y > 247.0) {
            let n = floor((p.x + 15.0) / 50.0);
            let x = p.x + 15.0 - (n + 0.5) * 50.0;
            let hn = h4(vec4<f32>(n), vec4<f32>(8.0, 23.0, 5.0, 31.0));
            let r = hn.x;
            let r2 = select(0.55 * hn.y, 0.9, n == 2.0 || n == 7.0);
            // brick, wet, lit by the door lamps
            let row = floor(p.y / 3.0);
            let br = 1.0 - 0.45 * max(step(0.78, fract(p.y / 3.0)), step(0.86, fract(p.x / 6.0 + 0.5 * row))) * (1.0 - smoothstep(1.2, 2.5, b.y));
            let lampd = length(vec2<f32>(abs(x) - 15.0, p.y - 262.0));
            let near = 1.0 / (1.0 + lampd * lampd * 0.012);
            g = (vec3<f32>(0.42, 0.20, 0.15) * (irr * 0.8 + vec3<f32>(0.9, 0.16, 0.05) * near * 0.40 + warm * 0.10)) * br * (0.80 + 0.30 * hash(vec2<f32>(row, floor(p.x / 6.0 + 0.5 * row))));
            let ar = vec2<f32>(x, min(p.y - 268.0, 0.0));
            let hole = max(length(ar * vec2<f32>(1.0, 1.10)) - 19.0, 0.0 - 99.0);
            g = mix(g, vec3<f32>(0.30, 0.16, 0.12) * (irr + warm * 0.8), cov(abs(hole - 1.2) - 1.0, w.x));
            // inside: a room with a lamp, shelves, guests at the counter; or a wall of machines
            var room = mix(vec3<f32>(1.0, 0.36, 0.09), vec3<f32>(1.0, 0.52, 0.20), r) * (0.10 + 0.55 * exp(-((x - 4.0 * r) * (x - 4.0 * r) + (p.y - 258.0) * (p.y - 258.0)) / 110.0));
            let sharp = 1.0 - smoothstep(1.2, 3.0, b.y);
            // boards of the wall, paper strips with the day's dishes, a lamp on its cord, the edge of the counter
            room *= 1.0 - 0.30 * step(0.80, fract(p.x / 3.4)) * sharp;
            let si = floor(p.x / 4.2);
            let hs = h4(vec4<f32>(si, si, floor((x + 1.0) / 9.0) + 2.0, floor((x + 1.0) / 9.0)), vec4<f32>(5.0, 9.0, n * 1.7, n));
            let slip = cov((abs(fract(p.x / 4.2) - 0.5) - 0.30) * 4.2, 1.0) * cov(abs(p.y - 266.0 - 1.4 * hs.x) - 3.0, 1.0) * step(0.35, hs.y);
            room = mix(room, vec3<f32>(0.80, 0.52, 0.26) * (0.40 + 0.5 * exp(-abs(x) * 0.12)) * (1.0 - 0.5 * step(0.5, fract(p.y * 0.62)) * step(abs(fract(p.x / 4.2) - 0.5), 0.14)), slip * 0.75 * sharp);
            let bulb = vec2<f32>(x - 4.0 * r, p.y - 262.0);
            room += vec3<f32>(1.0, 0.62, 0.26) * (1.5 * exp(-dot(bulb, bulb) * 0.22) + 0.30 * exp(-dot(bulb, bulb) * 0.016));
            room *= 1.0 - 0.75 * cov(abs(p.y - 281.0) - 0.7, w.y);
            let gx = x + 1.0;
            let gi = floor(gx / 9.0);
            let go = vec2<f32>(gx - (gi + 0.5) * 9.0 + sin(TAU * T * (3.0 + gi) / 64.0) * 0.5, p.y - 271.5 - 1.5 * hs.w);
            let guest = min(length(go) - 2.5, sd_box(go - vec2<f32>(0.0, 11.0), vec2<f32>(3.8, 8.0), 3.4));
            let there = step(0.38, hs.z);
            room = mix(room, vec3<f32>(0.035, 0.014, 0.012) + 0.12 * vec3<f32>(1.0, 0.4, 0.1) * smoothstep(-1.2, 0.0, guest), cov(guest, w.x) * there);
            if (r2 > 0.62) {
                // vending machines: a cold white face, rows of tins
                let m = vec2<f32>(fract((x + 19.0) / 19.0) * 19.0 - 9.5, p.y - 274.0);
                let face = sd_box(m, vec2<f32>(8.6, 17.0), 1.0);
                let tin = vec2<f32>(fract(m.x / 2.7) - 0.5, fract((m.y + 14.0) / 6.5) - 0.45);
                let tid = hash(vec2<f32>(floor((x + 40.0) / 2.7), floor((m.y + 14.0) / 6.5)));
                var vm = vec3<f32>(0.30, 0.60, 1.0) * (0.20 - 0.008 * m.y);
                vm = mix(vm, CO[i32(tid * 5.9)] * 0.36, cov((abs(tin.x) - 0.32) * 2.7, 1.0) * cov((abs(tin.y) - 0.30) * 6.5, 1.0) * step(m.y, 6.0) * (1.0 - smoothstep(1.2, 3.0, b.y)));
                room = mix(vec3<f32>(0.03, 0.045, 0.06), vm, cov(face, w.x));
            }
            // the cloth over the door, slit, stirring a little
            let hem = 259.5 + 0.6 * sin(p.x * 0.35 + TAU * T * 16.0 / 64.0) + r * 2.0;
            let slit = abs(fract((x + 19.0) / 9.5) - 0.5) * 9.5;
            let cloth = select(vec3<f32>(0.30, 0.030, 0.035), vec3<f32>(0.035, 0.07, 0.26), r > 0.5);
            let lum = 0.40 + 0.30 * sin(x * 1.35 + 1.5 * sin(p.y * 0.2)) + 0.35 * smoothstep(249.0, 262.0, p.y);
            let mark = cov(abs(length(vec2<f32>(slit - 4.75, p.y - 254.5)) - 1.9) - 0.5, 1.0);
            if (r2 <= 0.62) { room = mix(room, mix(cloth * lum, vec3<f32>(0.75, 0.55, 0.42) * lum, mark), cov(p.y - hem, w.y) * cov(0.5 - slit + 0.2 * (p.y - 252.0) * 0.3, 1.0)); }
            g = mix(g, room, cov(hole, w.x));
            // paper lanterns on both sides, each swinging on its own
            let sd = select(-1.0, 1.0, x > 0.0);
            let sw = sin(TAU * (T * (13.0 + 2.0 * floor(r * 4.0)) / 64.0 + r + sd * 0.2)) * 0.9;
            let lo = vec2<f32>(x - sd * 14.5 - sw * sat((p.y - 249.0) / 12.0), p.y - 262.5);
            let ld = (length(lo / vec2<f32>(4.6, 6.0)) - 1.0) * 4.8;
            let paper = select(vec3<f32>(1.0, 0.10, 0.035), vec3<f32>(1.0, 0.62, 0.27), r2 < 0.25);
            let ribs = 0.80 + 0.20 * cos(lo.y * 3.6);
            let lb = 1.55 - 1.10 * length((lo - vec2<f32>(0.0, 1.2)) / vec2<f32>(4.8, 6.6));
            var la = paper * lb * mix(1.0, ribs, 1.0 - smoothstep(1.2, 2.5, b.y)) * 1.15 + vec3<f32>(0.22, 0.12, 0.04) * sat(lb - 0.7);
            la = mix(la, vec3<f32>(0.015), cov(abs(abs(lo.y) - 6.0) - 0.9, 1.0));
            la = mix(la, la * 0.35, cov(abs(lo.x + 0.4 * sin(lo.y * 2.0)) - 0.55, 1.0) * cov(abs(lo.y) - 3.4, 1.0) * (1.0 - smoothstep(1.2, 2.5, b.y)));
            g = mix(g, la, cov(max(ld, abs(lo.y) - 6.6), w.x) * 0.98);
            g += paper * 0.22 / (1.0 + max(ld, 0.0) * max(ld, 0.0) * 0.09);
        }
        c = mix(c, g, cov(230.8 - p.y, w.y));
    }
    return c;
}

// all that stands beyond the road; b: how far it is smeared across and up, in px
fn city(p: vec2<f32>, b: vec2<f32>) -> vec3<f32> {
    var irr = vec3<f32>(0.010, 0.008, 0.024);
    var halo = vec3<f32>(0.0);
    var smear = vec3<f32>(0.0);
    var sa = 0.0;
    var brk = 0.0;
    var side = 0.0;
    var top = -1;
    let blurred = smoothstep(1.8, 5.0, max(b.x, b.y));
    for (var k = 0; k < times(N); k++) {
        let s = SP[k];
        let lp = p - s.xy;
        let e = abs(lp) - s.zw;
        let q = SQ[k];
        let col = CO[i32(q.y)] * sign_on(k, q.z);
        let dd = length(max(e, vec2<f32>(0.0)));
        let z = sat(1.0 - dd / 100.0);
        irr += col * z * z / (1.0 + dd * dd * 0.0085) * 0.34;
        halo += col * z * z / (1.0 + dd * dd * 0.022);
        if (e.x < 0.6 && e.y < 0.6) { top = k; }
        let round1 = q.x == 2.0 || q.x == 6.0;
        let a = select(cov(e.x, b.x + 1.0) * cov(e.y, b.y + 1.0), cov(length(lp / (s.zw + b * 0.4)) * s.z - s.z, b.x + 2.0), round1) * select(1.0, 0.45, q.x > 3.5) * min(1.0, 2.0 * s.w / (b.y + 1.0) + 0.25);
        var sm = col * 0.92 + 0.10 * luma(col);
        // the light boxes: each floor its own colour in the water, too
        if (q.x == 3.0) { sm = CO[md(clamp(floor((lp.y + s.w) / (2.0 * s.w) * 7.0), 0.0, 6.0) * 3.0 + 1.0, 6.0)] * 0.62 * sag; }
        smear = mix(smear, sm, a);
        sa = max(sa, a);
        // the arms that hold it to the wall, and the sheet of its side
        let out = select(-1.0, 1.0, s.x > 240.0);
        let ox = lp.x * out - s.z;
        if (ox > 0.0 && ox < 10.0) {
            brk = max(brk, cov(abs(abs(lp.y) - s.w * 0.62) - 0.8, 1.0));
            brk = max(brk, cov(abs(abs(lp.y) - s.w * 0.62 + 5.0 - ox * 0.5) - 0.3, 1.0));
        }
        if (ox < 0.6 && ox > -2.0 * s.z - 3.6 && e.y < -1.0 && q.x < 1.5) { side = max(side, 1.0 - sat(e.y + 1.0)); }
    }
    if (any > 0) {
        for (var i = 0; i < min(any, times(4)); i++) {
            let o = pressed(i);
            let e = (abs(p - o.c) - PH + 5.0) / vec2<f32>(1.0, 1.0 + b.y * 0.05);
            let dd = length(max(e, vec2<f32>(0.0)));
            irr += o.col * o.on * 1.5 / (1.0 + dd * dd * 0.0025) * sat(2.0 - dd / 70.0);
            halo += o.col * o.on * 0.5 / (1.0 + dd * dd * 0.010) * sat(2.0 - dd / 70.0);
        }
    }
    var i = 0;
    for (var k = 1; k < times(9); k++) { i = select(i, k, p.x >= BX[k]); }
    // the lit train throws its windows' light on all it passes
    let tb = train(p.x);
    let lit = loud * smoothstep(-60.0, 40.0, tb) * (1.0 - smoothstep(600.0, 700.0, tb));
    irr += vec3<f32>(1.0, 0.62, 0.28) * lit * (0.75 + 0.25 * sin(tb * 0.098)) * 0.42 / (1.0 + (p.y - 216.0) * (p.y - 216.0) * 0.0022);
    var c = irr;
    if (p.y < BT[i]) { c = far_view(p, max(b.x, 1.0)); } else { c = front(p, b, irr, i); }
    c = mix(c, irr * 0.22 + 0.004, brk * (1.0 - blurred) * 0.9);
    c = mix(c, irr * 0.07 + 0.003, side * (1.0 - blurred) * 0.85);
    var sg = vec4<f32>(0.0);
    if (top >= 0 && blurred < 1.0) { sg = sign_detail(p - SP[top].xy, top, max(b.x, 1.0), irr); }
    sg.w *= 1.0 - blurred;
    if (top < NEAR) { c = mix(c, sg.rgb, sg.w); }
    if (blurred > 0.0) { c = mix(c, smear, sa * blurred * 0.95); }
    if (p.y > 195.0) { c = railway(p, b, c, irr); }
    if (top >= NEAR) { c = mix(c, sg.rgb, sg.w); }
    if (blurred > 0.0 && p.y > 195.0) { c = mix(c, smear, sa * blurred * 0.55); }
    // the wet air carries the colour of the tubes
    return c + halo * 0.045 + vec3<f32>(0.010, 0.004, 0.016) * smoothstep(120.0, 290.0, p.y);
}

// people under umbrellas: feet, height, pace, start
const WK = array<vec4<f32>, 6>(
    vec4<f32>(309.0, 0.92, 18.75, 60.0), vec4<f32>(313.0, 0.96, -9.375, 330.0), vec4<f32>(327.0, 1.12, -18.75, 520.0),
    vec4<f32>(331.0, 1.15, 9.375, 180.0), vec4<f32>(352.0, 1.45, 18.75, 420.0), vec4<f32>(462.0, 2.0, -18.75, 130.0));
fn walkers(p: vec2<f32>, below: vec3<f32>, w0: f32) -> vec3<f32> {
    var c = below;
    for (var k = 0; k < times(6); k++) {
        let s = WK[k];
        let x0 = s.w + s.z * T + 1200.0;
        let x = x0 - 600.0 * floor(x0 / 600.0) - 60.0;
        let d0 = p - vec2<f32>(x, s.x);
        if (abs(d0.x) > 20.0 * s.y || d0.y < -46.0 * s.y || d0.y > 40.0 * s.y) { continue; }
        // below its feet the same figure again, in the water
        let mir = d0.y > 0.0;
        var q = vec2<f32>(d0.x * sign(s.z), -abs(d0.y)) / s.y;
        if (mir) { q.x += (vn(vec2<f32>(p.x * 0.2, p.y * 0.7 - T * 2.0)) - 0.5) * 2.5; }
        let w = w0 / s.y + select(0.0, 1.6, mir);
        let ph = fract(T * abs(s.z) / 18.75 + f32(k) * 0.37) * TAU;
        let bob = abs(cos(ph)) * 0.7;
        q.y += bob;
        let st = sin(ph) * 4.2;
        var d = min(seg(q, vec2<f32>(-0.6, -14.0), vec2<f32>(st, -0.5 + bob)), seg(q, vec2<f32>(0.6, -14.0), vec2<f32>(-st, -0.5 + bob))) - 1.35;
        d = min(d, min(seg(q, vec2<f32>(st, -0.8 + bob), vec2<f32>(st + 1.8, -0.6 + bob)), seg(q, vec2<f32>(-st, -0.8 + bob), vec2<f32>(-st + 1.8, -0.6 + bob))) - 0.9);
        let cy = sat((q.y + 28.0) / 17.0);
        d = min(d, max(abs(q.x + 0.4) - mix(3.3, 5.2, cy) - 0.4 * sin(cy * 5.0), max(-28.0 - q.y, q.y + 11.0)));
        d = min(d, length((q - vec2<f32>(0.3, -30.8)) * vec2<f32>(1.1, 1.0)) - 2.9);
        d = min(d, seg(q, vec2<f32>(0.5, -25.0), vec2<f32>(4.6, -22.5)) - 1.3);
        let coat = CO[md(f32(k) * 3.0 + 1.0, 6.0)];
        let edge = smoothstep(-1.5, 0.1, d);
        let fig = vec3<f32>(0.006, 0.005, 0.011) + coat * 0.014 + (below * 1.1 + vec3<f32>(0.05, 0.015, 0.02)) * edge * edge * (0.12 + 0.88 * smoothstep(-0.5, 3.5, q.x * sign(s.z) * select(-1.0, 1.0, s.x > 320.0))) * smoothstep(4.0, -20.0, q.y)
            + coat * 0.020 * sat(1.0 - abs(q.x + 1.5) * 0.5) * smoothstep(-8.0, -26.0, q.y);
        let k1 = select(1.0, 0.60 * (1.0 - smoothstep(10.0, 36.0, -q.y)), mir);
        c = mix(c, fig, cov(d, w) * k1);
        c = mix(c, vec3<f32>(0.10), cov(seg(q, vec2<f32>(4.4, -22.0), vec2<f32>(2.0, -43.0)) - 0.35, w) * k1);
        // the umbrella: clear film or a colour, eight ribs, light caught along the rim
        let o = q - vec2<f32>(2.2, -31.5);
        let dome = length(o * vec2<f32>(1.0, 1.42)) - 15.0;
        let sc = abs(fract(o.x / 7.5 + 0.5) - 0.5) * 2.0;
        let um = max(dome, o.y + 1.4 * sc * sc);
        let a = o.x / max(sqrt(max(225.0 - o.y * o.y * 2.0, 1.0)), 1.0);
        let rib = cov(abs(fract(asin(clamp(a, -0.99, 0.99)) * 1.45 + 0.5) - 0.5) * 9.0 - 0.45, w);
        let clear = md(f32(k), 3.0) == 0;
        let film = CO[md(f32(k) * 2.0 + 1.0, 6.0)];
        let lit = sat(0.35 - o.y * 0.055 + o.x * 0.012);
        var uc = select(film * (0.10 + 0.30 * lit) + below * 0.10, below * 0.72 + vec3<f32>(0.030, 0.036, 0.055) * (0.5 + 2.0 * lit), clear);
        uc += (vec3<f32>(0.24, 0.20, 0.26) + below * 0.4) * smoothstep(-1.6, 0.0, um) * (0.35 + 0.65 * lit);
        uc = mix(uc, uc * select(0.45, 1.5, clear) + select(0.0, 0.03, clear), rib * 0.6);
        c = mix(c, uc, cov(um, w) * k1);
    }
    return c;
}

// the neon arch a press strikes round its key: two tubes, lit from their feet up until they meet
fn arch(p: vec2<f32>, below: vec3<f32>, w: f32, wet: f32) -> vec3<f32> {
    var c = below;
    var last = vec3<f32>(0.0, 0.0, -1.0);        // the newest: where, how long ago
    for (var i = 0; i < min(any, times(4)); i++) {
        let o = pressed(i);
        let q = p - o.c;
        let age = o.age;
        if (i == 0) { last = vec3<f32>(o.c, age); }
        // its light in the wet road, running down under both feet
        let sx = max(abs(abs(q.x) - PH.x + 6.0) - 1.0, 0.0);
        let sy = q.y + PH.y - 6.0;
        c += o.col * o.on * (0.55 * exp(-sx / (2.5 + max(sy, 0.0) * 0.03)) + 0.10) * exp(-abs(sy) / 75.0) * sat(2.2 - abs(q.x) / 34.0) * wet;
        if (age > 4.0 || abs(q.x) > PH.x + 60.0 || q.y < -PH.y - 60.0) { continue; }
        let on = o.on;
        let col = o.col;
        let hb = PH - vec2<f32>(5.0);
        let foot = q.y - hb.y * 0.62;
        let e = sd_box(q - vec2<f32>(0.0, 20.0), hb + vec2<f32>(0.0, 20.0), 13.0);
        let up = max(foot, 0.0);
        let d1 = length(vec2<f32>(e, up)) - 1.25;
        let d2 = length(vec2<f32>(e + 4.6, up)) - 0.7;
        // how far along the tube, from a foot (0) to the crown (1)
        let s = sat((hb.y * 0.62 - q.y) / (hb.y * 1.62) * 0.72 + 0.28 * (1.0 - abs(q.x) / hb.x) * step(q.y, -hb.y * 0.55));
        let front1 = smoothstep(0.03, 0.42, age);
        let lit = smoothstep(s - 0.04, s + 0.02, front1 * 1.08);
        let tip = exp(-abs(s - front1) * 16.0) * (1.0 - smoothstep(0.40, 0.55, age));
        let gone = 1.0 - smoothstep(3.3, 3.9, age);
        let k = on * lit + tip * 1.4;
        // feet: ceramic caps
        let cap = sd_box(vec2<f32>(abs(e + 1.8) - 1.8, foot - 1.0), vec2<f32>(1.9, 2.4), 0.8);
        c = mix(c, col * 0.10 * on + 0.03, cov(max(cap, abs(q.x) - hb.x - 3.0), 1.0) * gone);
        let hot = smoothstep(0.0, -1.0, d1);
        c = mix(c, (col * (1.7 + 1.6 * hot) + vec3<f32>(0.9, 0.85, 0.85) * hot) * k + 0.02, cov(d1, w) * max(gone * 0.4, sat(k)));
        c = mix(c, (CO[7] * 0.5 + col * 0.9) * k * 1.5 + 0.02, cov(d2, w) * max(gone * 0.3, sat(k)));
        let gd = max(d1, 0.0);
        c += col * k * (0.30 / (1.0 + gd * gd * 0.06) + 0.10 / (1.0 + gd * gd * 0.004)) * sat(1.0 - gd / 60.0);
    }
    // sparks where the two ends meet
    let fa = last.z - 0.40;
    let q = p - last.xy;
    if (fa > 0.0 && fa < 1.1 && abs(q.x) < 110.0) {
        for (var j = 0; j < times(9); j++) {
            let h = hash(vec2<f32>(f32(j), 3.0));
            let v = vec2<f32>((h - 0.5) * 150.0, -20.0 - 70.0 * hash(vec2<f32>(f32(j), 9.0)));
            let at = vec2<f32>(0.0, 5.0 - PH.y) + v * fa + vec2<f32>(0.0, 150.0) * fa * fa;
            let ve = normalize(v + vec2<f32>(0.0, 300.0) * fa);
            let ds = seg(q, at - ve * 3.5, at + ve * 0.5);
            c += vec3<f32>(1.0, 0.62, 0.25) * 2.2 * exp(-ds * ds * 1.6) * (1.0 - fa / 1.1);
        }
    }
    return c;
}

// rain falling beyond the glass; it only shows by the light behind it
fn rain(p: vec2<f32>) -> f32 {
    let u = p.x + p.y * 0.11;
    let cx = floor(u / 4.0);
    let h = hash(vec2<f32>(cx, 3.0));
    let dx = (fract(u / 4.0) - 0.5 - (h - 0.25) * 0.8) * 4.0;
    let per = 150.0 + h * 260.0;
    let rate = floor(130.0 + 70.0 * hash(vec2<f32>(cx, 9.0))) / 64.0;
    let s = fract(p.y / per - fract(T * rate) + h * 17.0) * per;
    return step(h, 0.5) * exp(-dx * dx * 1.7) * smoothstep(0.0, 9.0, s) * (1.0 - smoothstep(16.0, 24.0, s));
}

// noise that closes on itself every `per` cells upward, so steam can rise for ever
fn vloop(p: vec2<f32>, per: f32) -> f32 {
    let i = floor(p);
    let t = p - i;
    let u = t * t * (3.0 - 2.0 * t);
    let y0 = i.y - per * floor(i.y / per);
    let y1 = (i.y + 1.0) - per * floor((i.y + 1.0) / per);
    let h = h4(i.x + vec4<f32>(0.0, 1.0, 0.0, 1.0), vec4<f32>(y0, y0, y1, y1));
    let m = mix(h.xy, h.zw, u.y);
    return mix(m.x, m.y, u.x);
}

// the street beyond the pane at the point p; b: the smear of the glass or of a drop's small picture
fn street(p: vec2<f32>, b0: f32) -> vec3<f32> {
    var q = p;
    var b = vec2<f32>(b0);
    let road = p.y > YS;
    let depth = p.y - YS;
    var pud = 0.0;
    var fres = 1.0;
    var paint = 0.0;
    var glint = 1.0;
    var ring = 0.0;
    var n3 = 0.0;
    if (road) {
        // the ground in perspective: puddles lie flat and grow toward the viewer
        let gy = 900.0 / (depth + 45.0);
        let gx = (p.x - 240.0) * gy / 140.0;
        let g = vec2<f32>(gx * 0.62 + 7.0, gy * 1.35);
        let pn = vn(g) * 0.55 + vn(g * 2.1 + 11.0) * 0.30 + vn(g * 4.7 + 5.0) * 0.15;
        pud = smoothstep(0.50, 0.57, pn);
        let lip = smoothstep(0.44, 0.50, pn) * (1.0 - pud);
        // the crossing's worn stripes
        let zs = fract((p.x - 240.0) / (depth + 45.0) * 1.7 + 0.25);
        let zb = smoothstep(24.0, 27.0, depth) * (1.0 - smoothstep(74.0, 80.0, depth));
        paint = smoothstep(0.17, 0.22, zs) * (1.0 - smoothstep(0.62, 0.67, zs)) * zb * smoothstep(0.16, 0.36, vn(vec2<f32>(gx * 5.0, gy * 5.0)) * 0.6 + pn * 0.4);
        // drops striking the pools: rings that bend the picture in them
        let rg = vec2<f32>(gx * 2.0, gy * 3.2);
        let rc = floor(rg);
        let h = hash(rc + 19.0);
        let life = T * floor(36.0 + 20.0 * h) / 64.0 + h * 7.0;
        let age = fract(life);
        let at = rc + 0.3 + 0.4 * vec2<f32>(hash(rc + floor(life) * 3.1), hash(rc + 8.0 + floor(life) * 1.7));
        let rv = rg - at;
        let rl = max(length(rv), 0.001);
        ring = sin((rl - age * 0.34) * 42.0) * exp(-abs(rl - age * 0.34) * 17.0) * (1.0 - age) * (1.0 - age);
        // rough asphalt breaks the light into long upright strokes, water keeps the picture
        let n1 = vn(vec2<f32>(p.x * 0.42, p.y * 0.85)) - 0.5;
        let n2 = vn(vec2<f32>(p.x * 0.10 + 9.0, p.y * 0.42)) - 0.5;
        n3 = vn(vec2<f32>(p.x * 0.055, p.y * 0.30 - T * 1.0)) - 0.5;
        let rough = 1.0 - pud;
        q.y = YS - depth * (2.45 - depth * 0.0047) + n2 * (6.0 + depth * 0.5) * rough + ring * 9.0 * pud + n3 * 5.0;
        q.x += n1 * (2.5 + depth * 0.05) * rough + n3 * (1.6 + depth * 0.04) + ring * 3.0 * pud * sign(rv.x);
        b = vec2<f32>(b0) + mix(vec2<f32>(3.5 + depth * 0.05, 20.0 + depth * 0.42), vec2<f32>(0.6, 1.2 + depth * 0.02), pud);
        fres = mix(0.95, 0.60, sat(depth / 190.0)) * mix(0.80, 1.0, pud) * (1.0 - 0.45 * lip);
        glint = mix(1.0 + 0.95 * n1 + 0.35 * n2, 1.0, pud);
    }
    var c = city(q, b);
    if (road) {
        let tb = train(p.x);
        let on = loud * smoothstep(-90.0, 30.0, tb) * (1.0 - smoothstep(620.0, 720.0, tb));
        let bars = 0.35 + 0.65 * smoothstep(-0.2, 0.7, cos(tb * TAU / 42.4 + n3 * 2.8));
        c += vec3<f32>(1.0, 0.58, 0.24) * on * bars * 0.42 * exp(-max(depth - 6.0, 0.0) / 46.0);
        let through = 0.92 + 0.45 * ring * pud;
        c = c * fres * glint * through;
        c += (vec3<f32>(0.085, 0.060, 0.110) + c * 0.75) * paint * (1.0 - pud * 0.8);
        c += vec3<f32>(0.0045, 0.0035, 0.0085);
        // the kerb
        c = mix(c, vec3<f32>(0.05, 0.03, 0.05) + c * 0.5, cov(abs(depth - 2.2) - 1.3, 1.0) * 0.7);
    }
    // steam out of the kitchens, coloured by what hangs over it
    let s1 = 1.0 - smoothstep(4.0, 26.0, abs(p.x - 112.0 - 8.0 * sin(p.y * 0.05)));
    let s2 = 1.0 - smoothstep(4.0, 30.0, abs(p.x - 402.0 + 10.0 * sin(p.y * 0.04 + 1.0)));
    let st = max(s1, s2) * smoothstep(120.0, 225.0, p.y) * (1.0 - smoothstep(262.0, 288.0, p.y));
    if (st > 0.01) {
        let m = vloop(vec2<f32>(p.x * 0.045, p.y * 0.035 + T * 32.0 / 64.0), 32.0) * 0.6 + vloop(vec2<f32>(p.x * 0.11 + 5.0, p.y * 0.08 + T * 64.0 / 64.0), 64.0) * 0.4;
        let sm = smoothstep(0.34, 0.80, m) * st;
        c = c * (1.0 - sm * 0.45) + mix(vec3<f32>(0.20, 0.09, 0.12), vec3<f32>(0.10, 0.13, 0.20), smoothstep(250.0, 170.0, p.y)) * sm * 0.95;
    }
    if (p.y > 255.0) { c = walkers(p, c, max(b0, 1.0)); }
    if (any > 0) { c = arch(p, c, max(b0, 1.0), select(0.0, fres * glint, road)); }
    if (b0 < 3.0) { c += (c * 1.7 + vec3<f32>(0.050, 0.045, 0.068)) * rain(p); }
    return c;
}

// --- the pane
struct Pane {
    d: f32,          // distance to the nearest drop's edge, joined drops as one
    c: vec2<f32>,    // the middle of that drop, its size
    r: f32,
    wipe: f32,       // where a drop ran: a clear, thin film
    film: f32,       // the beaded edges of that film
}
fn add(g: ptr<function, Pane>, p: vec2<f32>, c: vec2<f32>, r: f32, sy: f32, k: f32) {
    let d = length((p - c) * vec2<f32>(1.0, sy)) - r + 60.0 * step(r, 0.3);
    let h = clamp(0.5 + 0.5 * ((*g).d - d) / k, 0.0, 1.0);
    (*g).d = mix((*g).d, d, h) - k * h * (1.0 - h);
    (*g).c = mix((*g).c, c, h);
    (*g).r = mix((*g).r, r, h);
}
fn pane(p: vec2<f32>, calm: f32) -> Pane {
    var g: Pane;
    g.d = 50.0;
    g.c = p;
    g.r = 1.0;
    g.wipe = 0.0;
    g.film = 0.0;
    // a mist of small beads, thick here and thin there
    let dens = smoothstep(0.30, 0.75, vn(p * 0.021 + vec2<f32>(3.0, 7.0)));
    let ci = floor(p / 6.0);
    let h0 = hash(ci + 3.7);
    // runners: two lanes to a gap, so they fall in the strips beside the icons
    let gap = floor((p.x + 60.5) / 100.0);
    let gx = p.x - (gap * 100.0 - 10.5);
    let sd = select(-1.0, 1.0, gx > 0.0);
    let lane = gap * 2.0 + sd * 0.5;
    let k0 = hash(vec2<f32>(lane, 77.0));
    let k1 = hash(vec2<f32>(lane, 13.0));
    let turns = 3.0 + floor(k0 * 3.0);
    let s = fract(T * turns / 64.0 + k1);
    let head = -40.0 + 1150.0 * (s + 0.9 * sin(TAU * 7.0 * s) / (TAU * 7.0));
    let lx = gap * 100.0 - 10.5 + sd * (18.0 + 4.0 * k0);
    let wy = select(p.y, head, p.y > head);
    let wob = 2.6 * sin(wy * 0.043 + k1 * 20.0) + 1.2 * sin(wy * 0.117 + k0 * 9.0);
    let above = head - p.y;
    let ax = abs(p.x - lx - wob);
    let along = smoothstep(0.0, 6.0, above) * (1.0 - smoothstep(110.0, 330.0, above));
    let rr = 4.3 + 1.9 * sat(head / 420.0) + 0.7 * k0;
    let tw = rr * (0.92 - 0.25 * sat(above / 160.0));
    g.wipe = along * (1.0 - smoothstep(tw * 0.75, tw, ax));
    g.film = along * exp(-abs(ax - tw * 0.95) * 1.7);
    if (h0 < mix(0.14, 0.62, dens) && g.wipe < 0.5) {
        let h1 = fract(h0 * 31.7);
        let r = mix(0.6, 1.8, h1 * h1);
        add(&g, p, ci * 6.0 + r + 0.6 + vec2<f32>(hash(ci + 1.3), hash(ci + 5.9)) * (4.8 - 2.0 * r), r, 1.0, 0.4);
    }
    // the drops that sit: each two or three run together, never a plain circle
    let bi = floor(p / 25.0);
    let g0 = hash(bi + 41.3);
    let dens2 = vn((bi + 0.5) * 0.52 + vec2<f32>(3.0, 7.0));
    if (g0 < mix(0.25, 0.85, dens2)) {
        let r = mix(2.2, 4.7, hash(bi + 2.2) * hash(bi + 6.1) + 0.15);
        let o = bi * 25.0 + 7.5 + vec2<f32>(hash(bi + 8.8), hash(bi + 4.4)) * 10.0;
        let an = hash(bi + 12.0) * TAU;
        let slow = 1.0 - g.wipe;
        for (var k = 0; k < times(3); k++) {
            var at = o;
            var z = vec3<f32>(r * slow, 0.90, 0.6);
            if (k == 1) { at = o + vec2<f32>(cos(an), abs(sin(an)) * 0.9 - 0.2) * r * 0.85; z = vec3<f32>(r * 0.62 * slow, 1.0, r * 0.7); }
            if (k == 2) { at = o + vec2<f32>(sin(an * 1.7) * r * 1.7, -r * 1.5); z = vec3<f32>(r * 0.34 * slow * step(0.3, g0), 1.0, 0.5); }
            add(&g, p, at, z.x, z.y, z.z);
        }
    }
    // beads waiting in the lane; the runner takes them in, and they gather again long after it has gone
    if (abs(p.x - lx) < 13.0) {
        let bj = floor(p.y / 31.0);
        for (var j = 0; j < times(8); j++) {
            // 0..2 beads that wait, 3..5 the little ones left behind, 6 the runner's heavy foot, 7 its shoulder
            let n = bj + f32(md(f32(j), 3.0)) - 1.0;
            let hb = hash(vec2<f32>(lane + 0.3, n));
            var y = (n + 0.25 + 0.5 * hb) * 31.0;
            let gone = head - y;
            var z = vec3<f32>((1.8 + 1.7 * hb) * select(smoothstep(330.0, 600.0, gone), 1.0, gone < rr * 0.4), 0.93, 3.2);
            var dx = (hb - 0.5) * 3.0;
            if (j > 2) { y += 14.0; dx = 0.0; z = vec3<f32>((0.7 + 0.8 * hb) * (1.0 - smoothstep(120.0, 300.0, head - y)) * step(8.0, head - y), 0.8, 0.5); }
            if (j == 6) { y = head - rr * 0.3; z = vec3<f32>(rr, 0.90, 3.2); }
            if (j == 7) { y = head - rr * 1.5; z = vec3<f32>(rr * 0.55, 0.62, 3.0); }
            add(&g, p, vec2<f32>(lx + 2.6 * sin(y * 0.043 + k1 * 20.0) + 1.2 * sin(y * 0.117 + k0 * 9.0) + dx, y), z.x, z.y, z.z);
        }
    }
    return g;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let pp = vec2<f32>(id.xy) + vec2<f32>(0.5);
    let p = world(pp);
    T = cut(64.0);
    PH = select(vec2<f32>(39.5, 37.5), vec2<f32>(37.5, 39.5), abs(f.down.x) > 0.5);
    var wet = 0.0;       // the finger's ring of water, and the pane it wiped
    var clean = 0.0;
    var push = vec2<f32>(0.0);
    for (var i = 0; i < times(4); i++) {
        let o = pressed(i);
        let age = o.age;
        if (f.aux[i].w < 0.5 || age < 0.0 || age > 4.0) { break; }
        any = i + 1;
        sag = min(sag, 1.0 - 0.62 * smoothstep(0.0, 0.06, age) * (1.0 - smoothstep(0.30, 0.75, age)));
        let v = p - o.c;
        let l = max(length(v), 0.01);
        let rad = 14.0 + 62.0 * (1.0 - exp(-age * 4.0));
        let wv = exp(-(l - rad) * (l - rad) / 26.0) * (1.0 - smoothstep(0.25, 0.95, age));
        push += v / l * wv * 9.0 * sin((l - rad) * 0.5);
        wet = max(wet, wv);
        clean = max(clean, (1.0 - smoothstep(rad - 12.0, rad - 2.0, l)) * (1.0 - smoothstep(1.4, 3.8, age)));
    }
    // round the middle of a key the scene is quiet
    let kc = vec2<f32>(39.5, 37.5) + clamp(floor(pp / vec2<f32>(100.0, 99.0)), vec2<f32>(0.0), vec2<f32>(4.0, 2.0)) * vec2<f32>(100.0, 99.0);
    let calm = (1.0 - smoothstep(0.0, 15.0, length(max(abs(pp - kc) - vec2<f32>(15.0, 14.0), vec2<f32>(0.0))))) * filled(pp);

    loud = 1.0 - 0.90 * calm;

    var g = pane(p + push * 0.4, calm);
    g.d += clean * 2.6 + calm * 2.2;
    let m = cov(g.d, 1.0);
    // breath on the glass: soft in places, clear where a drop ran or a finger wiped
    let fog = smoothstep(0.35, 0.85, vn(p * 0.016 + 31.0)) * (1.0 - max(g.wipe, clean));
    let wavy = vec2<f32>(sin(p.y * 0.21 + 2.0 * sin(p.x * 0.07)), sin(p.x * 0.17 + 2.0 * sin(p.y * 0.09))) * 0.16 * (1.0 - clean);
    // a drop is a small lens: the whole street in it, bright, upside down. One look at the street for each
    // pixel: the drop's dark rim is still made of the light beside it, so its edge is smooth without a second
    let n0 = (p - g.c) / max(g.r, 0.5);
    let nl = length(n0);
    let deep = sat(-g.d / max(g.r, 0.5));                 // 0 at the edge, 1 in the middle
    let n = n0 / max(nl, 0.001) * (1.0 - deep) * smoothstep(0.0, 0.2, nl);
    let reach = 16.0 + 8.0 * g.r;
    let big = smoothstep(0.9, 2.2, g.r);
    let lens = g.d < -0.9 && g.r > 1.1;
    var at = p + wavy + push + vec2<f32>(g.film * 1.5, 0.0);
    var bl = 1.0 + 0.9 * fog + 3.2 * calm * (1.0 - 0.6 * clean);
    if (lens) {
        at = g.c - n * reach * vec2<f32>(1.0, 1.15) - vec2<f32>(0.0, 8.0);
        bl = clamp(reach / g.r * 0.65, 2.0, 7.0);
    }
    var col = street(at, bl);
    let dark = 0.50 + 0.35 * smoothstep(-0.2, 0.9, n0.y);
    if (lens) {
        let in1 = -g.d - 0.9;                             // px inside the rim
        col = col * (1.25 + 0.65 * smoothstep(0.1, 0.9, n.y)) + vec3<f32>(0.008, 0.007, 0.014);
        col *= mix(dark, 1.0, smoothstep(0.0, 0.9 + 0.22 * g.r, in1));
        col += (col * 1.4 + 0.03) * smoothstep(0.35, 0.95, n.y) * smoothstep(0.3, 1.0, in1) * (1.0 - smoothstep(1.2, 2.4, in1));
        let shine = n0 - vec2<f32>(-0.34, -0.46);
        col += vec3<f32>(0.85, 0.82, 0.95) * exp(-dot(shine, shine) * 22.0) * 0.75 * big;
    } else {
        col = col * (1.0 + 0.30 * g.wipe + 0.70 * g.film + 0.5 * wet) + vec3<f32>(0.011, 0.007, 0.018) * fog + vec3<f32>(0.022, 0.020, 0.030) * g.film;
        // the drop's shade on the street's light just outside it; a bead too small for a picture is a dark and a bright side
        col *= 1.0 - 0.30 * exp(-max(g.d, 0.0) * 0.9) * smoothstep(0.8, 2.5, g.r);
        let bead = 0.72 + 1.2 * smoothstep(-0.5, 0.8, n0.y);
        col = mix(col, col * mix(bead, dark, big), m);
    }
    // quiet behind the icons
    let l0 = luma(col);
    col *= mix(1.0, 0.25 / (1.0 + l0 * 3.0), calm);
    // light to the eye: tubes go pale in their hearts, colours stay
    col = 1.0 - exp(-max(col, vec3<f32>(0.0)) * 0.93);
    col = pow(col, vec3<f32>(1.0 / 2.2));
    col = mix(col, col * col * (3.0 - 2.0 * col), 0.70);
    // a soft shadow round the keys' own content
    let ix = i32(id.x);
    let iy = i32(id.y);
    var acc = cover(ix, iy) * 2.0;
    for (var i = 0; i < times(12); i++) {
        let a = f32(i) * 2.39996;
        let r = 2.3 * sqrt(f32(i) + 1.0);
        acc += cover(ix + i32(round(cos(a) * r)), iy + i32(round(sin(a) * r))) * 0.9;
    }
    col *= 1.0 - 0.76 * sat(acc / 12.8 * 4.5);
    let bg = px(ix, iy).rgb;
    put(id.xy, mix(col, bg, keep_bg(bg)));
}

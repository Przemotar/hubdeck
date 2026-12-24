// Lying in the summer grass, looking up: the same night as on the keys, seen from the ground.
// Everything grows from the rim to the middle; the sky in the middle is calm. o: from the middle of the round, 120 its radius.
const TAU: f32 = 6.2831853;
const FLY: vec3<f32> = vec3<f32>(1.0, 0.80, 0.27);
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
fn wv(s: f32, ph: f32) -> f32 { return sin(TAU * (fract(now_t() / s) + ph)); }
fn run(v: f32) -> f32 { return 8.0 + 8.0 * sin(TAU * fract(now_t() * v / 50.0)); }

// --- a press on the keys: its breath comes over the grass from that side, a moment later
const LATE: f32 = 0.22;
const LAST: f32 = 4.0;
struct Breath { w: vec2<f32>, a: f32, end: f32 }          // w: the way it blows
var<private> B: array<Breath, 4>;
var<private> NB: i32 = 0;
fn breaths() {
    for (var i = 0; i < 4; i++) {
        let e = f.aux[i];
        let a = f.time - e.z - LATE;
        if (e.w < 0.5 || a <= 0.0 || a >= LAST) { continue; }
        B[NB] = Breath(-normalize((e.xy - vec2<f32>(240.0, 136.0)) / vec2<f32>(200.0, 110.0) + vec2<f32>(0.0, 0.45)), a, 1.0 - smoothstep(LAST - 1.1, LAST, a));
        NB += 1;
    }
}
fn since(p: vec2<f32>, b: Breath) -> f32 { return b.a - (dot(p, b.w) + 121.0) / 330.0; }
// at a place: what grows bows and swings back, the flies are blown away and return, they flare as it passes
struct Answer { bow: vec2<f32>, stray: vec2<f32>, flare: f32 }
fn answer(p: vec2<f32>) -> Answer {
    var r: Answer;
    for (var i = 0; i < NB; i++) {
        let s = since(p, B[i]);
        if (s <= 0.0) { continue; }
        r.bow += B[i].w * 21.0 * smoothstep(0.0, 0.24, s) * exp(-1.3 * s) * cos(4.2 * s) * B[i].end;
        r.stray += (B[i].w + vec2<f32>(-B[i].w.y, B[i].w.x) * 0.7 * sin(s * 2.7)) * smoothstep(0.0, 0.7, s) * (1.0 - smoothstep(1.3, 3.9, B[i].a));
        r.flare = max(r.flare, 1.2 * smoothstep(0.0, 0.16, s) * exp(-0.95 * s) * B[i].end);
    }
    r.bow /= 1.0 + dot(r.bow, r.bow) / 1600.0;
    return r;
}
var<private> HERE: Answer;                                 // at this pixel
fn seed_at(o0: vec2<f32>, tilt: f32, k: f32) -> f32 {
    let o = vec2<f32>(o0.x + o0.y * tilt, o0.y - o0.x * tilt) / k;
    if (dot(o, o) > 100.0) { return 0.0; }
    let l = length(o);
    let an = atan2(o.x, -o.y + 0.01);
    let hair = (0.35 + 0.65 * pow(0.5 + 0.5 * cos(an * 7.0), 2.0)) * (1.0 - smoothstep(1.15, 1.45, abs(an))) * (1.0 - smoothstep(5.0, 6.4, l));
    let stalk = 0.75 * aa((abs(o.x) - 0.15) * k) * step(0.0, o.y) * step(o.y, 7.0);
    return clamp(hair + stalk + aa((length((o - vec2<f32>(0.0, 7.4)) / vec2<f32>(0.8, 1.7)) - 1.0) * k), 0.0, 1.0);
}
// the dandelion's seeds go up over the one who lies here; dimmer over the middle, where the digits stand
fn flown(below: vec3<f32>, p: vec2<f32>, r: f32) -> vec3<f32> {
    var c = below;
    let O = vec2<f32>(66.0, 76.0);
    for (var i = 0; i < NB; i++) {
        let s = since(O, B[i]);
        if (s <= 0.0) { continue; }
        let way = normalize(B[i].w * 0.8 + vec2<f32>(-0.55, -0.75));
        for (var j = 0; j < 12; j++) {
            let q = hash(vec2<f32>(f32(j) + 3.0, 5.0));
            let q2 = hash(vec2<f32>(f32(j) + 9.0, 14.0));
            let t0 = s - 0.06 * f32(j % 6);
            if (t0 <= 0.0) { continue; }
            let an = (f32(j) - 5.5) * 0.16;
            let go1 = 14.0 + (70.0 + 110.0 * q) * (1.0 - exp(-0.95 * t0));
            let at = O + vec2<f32>(way.x * cos(an) - way.y * sin(an), way.x * sin(an) + way.y * cos(an)) * go1 + vec2<f32>(7.0 * sin(t0 * 2.0 + q * 9.0), 5.0 * cos(t0 * 1.7 + q2 * 9.0)) * smoothstep(0.0, 1.0, t0);
            let o = p - at;
            if (dot(o, o) > 330.0) { continue; }
            let v = smoothstep(0.0, 0.2, t0) * (1.0 - smoothstep(2.2 + 0.4 * q2, 3.2 + 0.7 * q2, B[i].a));
            c = mix(c, vec3<f32>(0.78, 0.87, 0.92), seed_at(o, 0.5 * sin(t0 * 1.8 + q2 * 6.0), 1.05 + 0.65 * q2) * v * mix(0.45, 0.92, smoothstep(38.0, 70.0, r)));
        }
    }
    return c;
}

fn flash(at: vec2<f32>, id: f32) -> f32 {
    let per = 5.2 + 1.9 * fract(id * 7.31);
    let u = fract(now_t() / per - at.x / 420.0 + at.y / 500.0 + id * 0.42) * per;
    let own = smoothstep(0.0, 0.45, u) * (1.0 - smoothstep(1.3, 3.9, u));
    // now and then all of them answer, one after another round the rim
    let big = fract(now_t() / 26.0) * 26.0;
    let w = (length(at - vec2<f32>(-90.0, 70.0)) - big * 46.0) / 40.0;
    return max(max(own, 1.1 * exp(-w * w)), HERE.flare);
}
fn near_fly(i: i32) -> vec2<f32> {
    let k = f32(i);
    let a = TAU * (k / 7.0 + 0.055 * wv(23.0 + 3.0 * k, k * 0.37) + 0.02 * wv(9.0 + k, k * 0.7));
    let r = 88.0 + 9.0 * wv(15.0 + 2.0 * k, k * 0.21) + 4.0 * wv(6.3 + 0.7 * k, k * 0.53);
    let o = vec2<f32>(cos(a), sin(a)) * r;
    return o;
}
struct Ring { n: f32, h0: f32, h1: f32, w: f32, lean: f32, seed: f32, blur: f32, k: f32, m: i32 }
// blades that grow from the rim to the middle, seen from below: the sky shines through them
fn ring(below: vec3<f32>, r: f32, an: f32, g: Ring, dark: vec3<f32>, tip: vec3<f32>, li: vec3<f32>, er: vec2<f32>) -> vec3<f32> {
    var c = below;
    if (r < 124.0 - g.h1) { return c; }
    let et = vec2<f32>(-er.y, er.x);
    let u = an * g.n;
    let b0 = floor(u);
    for (var i = -g.m; i <= g.m; i++) {
        let id0 = b0 + f32(i);
        let id = id0 - g.n * floor((id0 + 0.5) / g.n);
        let a = hash(vec2<f32>(id, g.seed));
        let e = hash(vec2<f32>(id, g.seed + 9.7));
        let h = mix(g.h0, g.h1, a * a * 0.6 + 0.4 * e);
        let t = (126.0 - r) / h;
        if (t > 1.0) { continue; }
        let b = hash(vec2<f32>(id, g.seed + 5.1));
        let tt = max(t, 0.0);
        let sway = 1.6 * wv(4.7 + 1.6 * b, id / g.n * 2.0) + 1.0 * wv(7.9 + e, id / g.n * 3.0);
        let bend = (e - 0.5) * 2.0 * g.lean + sway;
        let ox = (u - id0 - 0.5 - 0.8 * (b - 0.5)) * TAU / g.n * r - bend * tt * (0.3 + 0.7 * tt);
        let hw = g.w * (0.7 + 0.6 * b) * pow(1.0 - tt, 0.62) * (0.8 + 0.5 * tt * (1.5 - tt));
        let sl = bend * (0.3 + 1.4 * tt) / h;
        let cov = clamp(0.5 - (abs(ox) - hw) / sqrt(1.0 + sl * sl) / g.blur, 0.0, 1.0) * clamp((1.0 - t) * h / g.blur, 0.0, 1.0);
        if (cov <= 0.0) { continue; }
        let s = clamp(ox / max(hw, 0.5), -1.0, 1.0);
        var bc = mix(dark, tip, tt * (0.45 + 0.55 * e)) * (0.65 + 0.6 * b) * (0.92 + 0.25 * s);
        bc *= 1.0 - 0.30 * aa((abs(ox) - 0.1) * 1.4) * step(1.2, hw);
        bc += tip * 0.55 * smoothstep(0.4, 1.0, abs(s)) * tt;
        let lam = max(0.60 * li.z + 0.65 * (s * dot(et, li.xy) - 0.4 * dot(er, li.xy)), 0.0);
        bc += mix(vec3<f32>(0.36, 0.56, 0.14), vec3<f32>(0.66, 0.62, 0.22), b) * lam * g.k;
        c = mix(c, bc, cov);
    }
    return c;
}
struct Lit { c: vec3<f32>, a: f32 }
// a daisy from below: the sky through its petals, the green cup, the stem comes over it from the rim
fn daisy(o0: vec2<f32>, R: f32, sq: vec2<f32>, sd: f32, li: vec3<f32>, back: f32) -> Lit {
    var res: Lit;
    // pressed together along the way to the rim
    let al1 = dot(o0, sq);
    let ac = dot(o0, vec2<f32>(-sq.y, sq.x));
    let o = vec2<f32>(ac, al1 / 0.74);
    let r = length(o);
    let a = atan2(o.y, o.x) / TAU + 0.5;
    let n2 = o0 / max(length(o0), 1.0);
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
        var pc = mix(vec3<f32>(0.13, 0.19, 0.31), vec3<f32>(0.40, 0.50, 0.66), s) * (0.66 + 0.34 * f32(l));
        pc *= 0.90 - 0.12 * e - 0.13 * cos(e * 9.0) * s;
        pc += vec3<f32>(0.36, 0.34, 0.24) * back * s;
        let lam = max(0.62 * li.z + 0.50 * dot(n2 * 0.7, li.xy), 0.0);
        pc += vec3<f32>(1.0, 0.84, 0.46) * lam * (0.7 + 0.3 * f32(l)) * (0.88 - 0.12 * cos(e * 9.0));
        c = mix(c, pc, cov);
        al = max(al, cov);
    }
    let rd = R * 0.27;
    let br = 0.5 + 0.5 * cos(a * TAU * 11.0 + floor(r / rd * 2.6) * 3.14);
    var dc = mix(vec3<f32>(0.035, 0.085, 0.070), vec3<f32>(0.110, 0.205, 0.150), br * r / rd) + vec3<f32>(0.50, 0.62, 0.16) * li.z * (0.35 + 0.4 * br);
    c = mix(c * (1.0 - 0.4 * soft(r - rd - 1.0, 2.5)), dc, aa(r - rd - 0.7 * br));
    res.c = c;
    res.a = max(al, aa(r - rd));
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
    res.a = max(1.0 - (1.0 - al) * (1.0 - 0.34 * ball), aa(hd)) * ball;
    res.c = mix(mix(mistc, c, al / max(1.0 - (1.0 - al) * 0.66, 0.01)), hc, aa(hd));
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

// a harebell with a firefly in it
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

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let o = vec2<f32>(id.xy) + 0.5 - vec2<f32>(240.0, 136.0);
    let r = length(o);
    if (r > 121.5) { put(id.xy, vec3<f32>(0.0)); return; }
    let er = o / max(r, 0.01);
    let an = atan2(o.y, o.x) / TAU + 0.5;

    // what grows is looked up where it stood before the breath; at the rim it is rooted
    breaths();
    let me = answer(o);
    let go = o - me.bow * clamp((127.0 - r) / 36.0, 0.0, 1.0) * smoothstep(34.0, 66.0, r);
    let gr = length(go);
    let ger = go / max(gr, 0.01);
    let gan = atan2(go.y, go.x) / TAU + 0.5;

    var li = vec3<f32>(0.0);
    var halo = 0.0;
    var core = 0.0;
    var back = 0.0;
    for (var i = 0; i < 7; i++) {
        var a = near_fly(i);
        HERE = answer(a);
        a += HERE.stray * 17.0;
        let q = o - a;
        let d2 = dot(q, q);
        if (d2 > 6400.0) { continue; }
        let b = flash(a, f32(i) * 0.37 + 0.21) * 0.92 + 0.08;
        let d = sqrt(d2);
        li += vec3<f32>(-q / (d + 5.0), 1.0) * b * 1.35 / (1.0 + d2 / 420.0) * (1.0 - smoothstep(45.0, 80.0, d));
        halo += b * (0.85 * exp(-d / 5.5) + 0.26 * exp(-d / 17.0) * (1.0 - smoothstep(45.0, 80.0, d)));
        let dir = select(-1.0, 1.0, i % 2 == 0);
        let w = vec2<f32>(q.x * dir * 0.8 + q.y * 0.6, -q.x * dir * 0.6 + q.y * 0.8);
        core += b * soft(length(w / vec2<f32>(3.2, 2.1)) - 1.0, 0.42);
        back = max(back, soft(length((w - vec2<f32>(4.0, -0.8)) / vec2<f32>(3.1, 1.6)) - 1.0, 0.35) * smoothstep(0.15, 0.6, b) * 0.8);
    }
    HERE = me;
    // the light of the pressed key comes in low from its side
    for (var i = 0; i < NB; i++) {
        let q = o + B[i].w * 112.0;
        let d = length(q);
        let b = smoothstep(0.0, 0.12, B[i].a) * exp(-1.5 * B[i].a) * B[i].end;
        li += vec3<f32>(-q / (d + 9.0), 1.0) * b * 1.7 / (1.0 + d * d / 2600.0);
        halo += 0.42 * b * exp(-d / 26.0);
    }
    li.z += 0.14 * me.flare;
    li = li / (1.0 + 0.55 * li.z);

    // --- the sky: deep in the middle, the last light low at the left
    let dusk = smoothstep(-0.5, 1.0, dot(er, vec2<f32>(-0.72, 0.69)));
    var c = mix(vec3<f32>(0.022, 0.050, 0.135), vec3<f32>(0.080, 0.215, 0.330), smoothstep(46.0, 118.0, r));
    c = mix(c, vec3<f32>(0.25, 0.42, 0.44), smoothstep(74.0, 114.0, r) * dusk * 0.75);
    c = mix(c, vec3<f32>(0.80, 0.54, 0.30), smoothstep(82.0, 126.0, r) * dusk * 0.72);
    // the Milky Way, faint, and thin cloud over it
    let mw = dot(o, vec2<f32>(0.50, 0.866));
    let ml0 = dot(o, vec2<f32>(0.866, -0.50));
    let dust = fbm(vec2<f32>(ml0 * 0.030 + 7.0, mw * 0.055));
    let band = exp(-pow(abs(mw + 8.0 + 9.0 * sin(ml0 * 0.02)) / 27.0, 2.0));
    c += vec3<f32>(0.058, 0.072, 0.108) * band * smoothstep(0.25, 0.75, dust);
    c *= 1.0 - 0.15 * band * smoothstep(0.52, 0.75, vnoise(vec2<f32>(ml0 * 0.045, mw * 0.10 + 30.0)));
    let cq = vec2<f32>(o.x * 0.018 + run(0.035), o.y * 0.034 + 50.0);
    let cl = smoothstep(0.52, 0.82, 0.66 * vnoise(cq) + 0.34 * vnoise(cq * 2.7 + 9.0));
    c = mix(c, vec3<f32>(0.080, 0.125, 0.195), cl * 0.50);
    {
        let l = 0;
        let cs = 10.5;
        let g = floor(o / cs);
        let q = hash(g + 2.7 + 40.0 * f32(l));
        if (q > 0.62) {
            let so = (g + 0.2 + 0.6 * vec2<f32>(hash(g + 9.1), hash(g + 4.4))) * cs;
            let sd = length(o - so);
            let m = fract(q * 37.0);
            let tint = mix(vec3<f32>(0.70, 0.82, 1.0), vec3<f32>(1.0, 0.88, 0.70), step(0.75, fract(q * 71.0)));
            c += tint * exp(-sd * sd * 1.25) * (0.08 + 0.80 * m * m * m * m) * (1.0 - 0.45 * f32(l)) * (0.78 + 0.22 * wv(2.7 + 4.0 * m, q)) * (1.0 - 0.7 * cl);
        }
    }
    // a shooting star now and then
    let sk = now_t() / 41.0;
    let st = fract(sk) * 41.0 - 14.0;
    if (st > 0.0 && st < 1.3) {
        let j = floor(sk) % 83.0;
        let s0 = vec2<f32>(-70.0 + 50.0 * hash(vec2<f32>(j, 1.0)), -62.0 + 30.0 * hash(vec2<f32>(j, 2.0)));
        let s1 = s0 + vec2<f32>(0.90, 0.36) * st * 95.0;
        let s2 = s1 - vec2<f32>(0.90, 0.36) * 34.0 * smoothstep(0.0, 0.4, st);
        let k = clamp(dot(o - s2, s1 - s2) / max(dot(s1 - s2, s1 - s2), 0.01), 0.0, 1.0);
        c += vec3<f32>(0.8, 0.9, 1.0) * aa(length(o - mix(s2, s1, k)) - 0.5) * k * k * smoothstep(0.0, 0.2, st) * (1.0 - smoothstep(0.8, 1.3, st));
    }
    // the moon behind the grass
    let mo = o - vec2<f32>(48.0, -85.0);
    let ml = length(mo);
    let glow = exp(-max(ml - 14.0, 0.0) / 9.0) * 0.36 + exp(-max(ml - 14.0, 0.0) / 28.0) * 0.15;
    c += vec3<f32>(0.80, 0.86, 0.82) * glow;
    if (ml < 16.0) {
        let s = mo / 14.0;
        let maria = smoothstep(0.40, 0.66, fbm(s * 1.7 + vec2<f32>(11.2, 5.9)));
        c = mix(c, mix(vec3<f32>(1.0, 0.95, 0.80), vec3<f32>(0.70, 0.69, 0.64), maria * 0.85), aa(ml - 14.0));
    }
    let moonlit = exp(-max(ml - 14.0, 0.0) / 24.0);

    // --- far, thin grass
    c = ring(c, gr, gan, Ring(84.0, 16.0, 54.0, 1.1, 13.0, 3.0, 1.0, 0.45, 2), vec3<f32>(0.050, 0.125, 0.125), vec3<f32>(0.130, 0.255, 0.225) + moonlit * 0.10, li, ger);
    // small fireflies between the blades
    let fc = vec2<f32>(25.0, 25.0);
    let fg = floor(o / fc);
    let fi = hash(fg + 5.3);
    if (fi > 0.25) {
        let fo = (fg + 0.5) * fc + vec2<f32>(6.0 * wv(9.0 + 6.0 * fi, fi * 3.0), 6.0 * wv(7.0 + 5.0 * fi, fi * 9.0));
        let d = length(o - fo);
        c += FLY * (exp(-d * d * 0.75) + 0.30 * exp(-d * 0.6)) * (0.08 + flash(fo, fi)) * (1.0 + 0.6 * me.flare) * smoothstep(0.0, 3.0, 12.5 - max(abs(o.x - (fg.x + 0.5) * fc.x), abs(o.y - (fg.y + 0.5) * fc.y))) * mix(0.36, 1.0, smoothstep(55.0, 80.0, r));
    }
    c = ring(c, gr, gan, Ring(52.0, 24.0, 68.0, 2.2, 22.0, 15.0, 1.0, 0.75, 3), vec3<f32>(0.020, 0.065, 0.060), vec3<f32>(0.115, 0.250, 0.175) + moonlit * 0.08, li, ger);

    {
    let o = go;
    // --- flower heads: place, radius, kind (0 daisy, 1 umbel, 2 dandelion clock)
    var ha = array<vec4<f32>, 8>(vec4<f32>(98.0, -34.0, 13.0, 0.0), vec4<f32>(-6.0, -100.0, 20.0, 1.0), vec4<f32>(-96.0, 28.0, 21.0, 1.0), vec4<f32>(-66.0, -74.0, 22.0, 0.0),
        vec4<f32>(66.0, 76.0, 21.0, 2.0), vec4<f32>(98.0, 26.0, 14.0, 0.0), vec4<f32>(-22.0, 91.0, 22.0, 0.0), vec4<f32>(-68.0, 82.0, 13.0, 0.0));
    for (var i = 0; i < 8; i++) {
        if (r < 58.0) { break; }
        let A = ha[i];
        let fl = f32(i);
        let sw = vec2<f32>(1.5 * wv(5.3 + 0.4 * fl, fl * 0.13), 1.1 * wv(6.7 + 0.3 * fl, fl * 0.31));
        let h = A.xy + sw;
        let q = o - h;
        let away = normalize(A.xy);
        let side = vec2<f32>(-away.y, away.x);
        if (dot(q, away) < -A.z - 6.0 || abs(dot(q, side)) > A.z + 8.0) { continue; }
        // the stem comes from the rim, thicker toward the eye
        let foot = away * 128.0 + side * 13.0 * sign(sin(fl * 2.4 + 1.0));
        let kind = i32(A.w);
        let node = h + away * select(0.0, A.z * 0.95, kind == 1);
        let bend = (node + foot) * 0.5 - side * 3.0;
        let sd = min(taper(o, node, bend, 1.0, 1.5), taper(o, bend, foot, 1.5, 2.3));
        let ss = clamp(dot(o - (node + foot) * 0.5, side) * 0.3, -1.0, 1.0);
        let stc = vec3<f32>(0.055, 0.125, 0.105) * (1.1 + 0.4 * ss) + vec3<f32>(0.55, 0.68, 0.18) * li.z * 0.55 + moonlit * 0.08;
        if (kind == 0) {
            let hue = select(vec3<f32>(1.0), vec3<f32>(0.90, 0.74, 1.24), (i == 0 || i == 7) && length(q) > A.z * 0.27);
            if (dot(q, q) < A.z * A.z * 1.7) {
                let e = daisy(q, A.z, away, fl * 0.173, li, moonlit);
                c = mix(c, e.c * hue, e.a);
            }
            c = mix(c, stc, aa(sd));
        } else if (kind == 1) {
            c = mix(c, stc, aa(sd));
            for (var j = 0; j < 12; j++) {
                let fj = f32(j);
                let ring1 = select(1.06, 0.50, j > 8);
                let a = select(fj / 9.0, (fj - 9.0) / 3.0 + 0.1, j > 8) * TAU + fl;
                let e = h + (side * cos(a) + away * sin(a) * 0.62) * A.z * ring1;
                c = mix(c, stc * 1.5 + vec3<f32>(0.02, 0.04, 0.03), aa(taper(o, node, e, 0.85, 0.45)));
                let w = o - e;
                if (dot(w, w) < 30.0) {
                    for (var m = 0; m < 7; m++) {
                        let am = f32(m) * 2.4 + fj;
                        let rm = 1.32 * sqrt(f32(m) + 0.3);
                        let fd = length(w - vec2<f32>(cos(am), sin(am)) * rm) - 1.25;
                        let tone = 0.5 + 0.5 * sin(am * 3.1);
                        let fcx = mix(vec3<f32>(0.22, 0.31, 0.41), vec3<f32>(0.50, 0.60, 0.68), tone) + vec3<f32>(1.0, 0.84, 0.42) * li.z * 0.7 + moonlit * 0.15;
                        c = mix(c, fcx, aa(fd) * 0.92);
                    }
                }
            }
        } else {
            c = mix(c, stc, aa(sd));
            let e = clock_head(q, A.z, li);
            var thin = 0.0;
            for (var j = 0; j < NB; j++) { thin = max(thin, smoothstep(0.0, 0.6, since(A.xy, B[j])) * (1.0 - smoothstep(2.0, 3.9, B[j].a))); }
            c = mix(c, e.c, e.a * (1.0 - 0.55 * thin * smoothstep(4.0, 13.0, length(q))));
        }
    }

    // --- a harebell hangs in from the left: a firefly lives in it
    let bh = vec2<f32>(-93.0 + 1.2 * wv(6.1, 0.2), -33.0);
    let bq = o - bh;
    if (bq.x < 24.0 && abs(bq.y) < 40.0) {
        let st1 = min(taper(o, vec2<f32>(-124.0, -20.0), vec2<f32>(-106.0, -41.0), 1.8, 1.2), max(abs(length((bq - vec2<f32>(-6.6, -4.5)) / vec2<f32>(6.6, 7.5)) - 1.0) * 6.6 - 0.9, bq.y + 3.0));
        c = mix(c, vec3<f32>(0.070, 0.150, 0.120) + vec3<f32>(0.5, 0.6, 0.18) * li.z * 0.5, aa(st1));
        if (abs(bq.x) < 19.0 && bq.y > -5.0 && bq.y < 29.0) {
        let e = bell(bq, 12.5, -0.10 + 0.04 * wv(6.1, 0.3), 0.16 + 0.80 * flash(vec2<f32>(-93.0, -15.0), 1.31), li * 0.4);
        c = mix(c, e.c, e.a);
        }
    }
    }
    // --- a moth that likes the moon
    let mt = fract(now_t() / 37.0 + 0.62) * 37.0;
    if (mt < 16.0) {
        let away = pow(1.0 - smoothstep(0.0, 5.0, mt), 2.0) + pow(smoothstep(11.0, 16.0, mt), 2.0);
        let mp = vec2<f32>(30.0 + 24.0 * sin(mt * 0.67), -74.0 + 9.0 * cos(mt * 0.95) + 3.0 * sin(mt * 2.9)) + vec2<f32>(-30.0, -70.0) * away;
        c = moth(c, o - mp, 0.22 + 0.78 * abs(sin(mt * 9.0)), 0.95, li.z);
    }

    // --- the fireflies
    c = mix(c, vec3<f32>(0.10, 0.06, 0.03) + FLY * 0.30 * halo, back);
    c += FLY * halo * (1.0 - 0.6 * back);
    c = mix(c, vec3<f32>(1.0, 0.96, 0.66), clamp(core, 0.0, 1.0));
    c = flown(c, o, r);
    // --- the nearest blades, out of focus
    c = ring(c, gr, gan, Ring(23.0, 12.0, 40.0, 4.2, 17.0, 47.0, 2.4, 0.45, 1), vec3<f32>(0.007, 0.024, 0.026), vec3<f32>(0.026, 0.072, 0.062), li, ger);
    c *= 1.0 - 0.45 * smoothstep(104.0, 121.0, r);
    put(id.xy, c * aa(r - 120.5));
}

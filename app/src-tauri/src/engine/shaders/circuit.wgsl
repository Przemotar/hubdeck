// Cyber rig: the hall inside the machine. One-point view over a glossy circuit board.
// World: the eye stands at height 1 over the board; a board point at depth Z is seen at
// y = YH + F/Z, and F/Z is also the pixels per unit there. Solids go into a small "g-buffer"
// (one colour, normal, point, glow per pixel) that is lit once.
var<private> CX: f32;
var<private> YH: f32;
var<private> F: f32;
var<private> SB: f32;    // pixels per unit at the back wall
var<private> PT: f32;    // 1 upright
var<private> T: f32;
var<private> SURGE: f32; // the processor's flare after a press
var<private> SPIN: f32;  // whole blade steps the fans have jumped ahead
var<private> NEEDLE: f32; // the gauge, 0..1
var<private> FANG: f32;   // the great fan's angle
var<private> WAVE: f32;   // the overload's ring passing this pixel
var<private> HEAD: vec2<f32>; // the surge on its way to the processor: how far it still is, how strong
var<private> CUBE: f32;   // the cube's way from the hand into the processor
var<private> HOP: f32;    // the robots jump
var<private> gA: vec3<f32>;
var<private> gN: vec3<f32>;
var<private> gP: vec3<f32>;
var<private> gE: vec3<f32>;
var<private> gG: f32;
var<private> gM: f32;

const CPUH = 0.27;
const ICE = vec3<f32>(0.42, 0.80, 0.92);
const COLD = vec3<f32>(0.06, 0.74, 0.92);
const HOT = vec3<f32>(0.96, 0.20, 0.58);
const AMBER = vec3<f32>(1.0, 0.62, 0.26);
const GOLD = vec3<f32>(0.74, 0.50, 0.22);

fn pk(a: f32, b: f32) -> f32 { return select(a, b, PT > 0.5); }
fn pk2(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { return select(a, b, PT > 0.5); }
// the colour of heat: ember, orange, pale yellow
fn ember(i: f32) -> vec3<f32> { return vec3<f32>(1.0, 0.24 + 0.42 * min(i, 1.3), 0.05 + 0.30 * i * i) * i; }
fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
fn sd_box(p: vec2<f32>, h: vec2<f32>, r: f32) -> f32 {
    let d = abs(p) - h + vec2<f32>(r);
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

// a solid's surface over what is there
fn lay(c: f32, a: vec3<f32>, n: vec3<f32>, pos: vec3<f32>, e: vec3<f32>, g: f32) {
    gA = mix(gA, a, c);
    gN = mix(gN, n, c);
    gP = mix(gP, pos, c);
    gE = mix(gE, e, c);
    gG = mix(gG, g, c);
    gM = gM + c * (1.0 - gM);
}

struct Box { c: f32, n: vec3<f32>, pos: vec3<f32>, edge: f32 }
// an upright box seen from the eye: coverage, normal, point, pixels from its front top edge
fn slab(p: vec2<f32>, xc: f32, hx: f32, zf: f32, zb: f32, y0: f32, y1: f32) -> Box {
    var o: Box;
    let v = p.y - YH;
    let u = p.x - CX;
    let sf = F / zf;
    let sk = F / zb;
    // front
    let fx = hx * sf - abs(u - xc * sf);
    let yt = (1.0 - y1) * sf;
    let fy = min(v - yt, (1.0 - y0) * sf - v);
    let cf = sat(fx + 0.5) * sat(fy + 0.5);
    // top
    let zt = F * (1.0 - y1) / max(v, 1.0);
    let xt = u * zt / F;
    let ct = sat((hx - abs(xt - xc)) * F / zt + 0.5) * sat(v - (1.0 - y1) * sk + 0.5) * sat(yt - v + 0.5);
    // the side toward the middle
    let xs = xc - sign(xc) * hx;
    let a = xs * sk;
    let b = xs * sf;
    let zs = clamp(F * xs / select(u, 0.001, abs(u) < 0.001), zf, zb);
    let ys = 1.0 - v * zs / F;
    let cs = sat(min(u - min(a, b), max(a, b) - u) + 0.5) * sat(min(ys - y0, y1 - ys) * F / zs + 0.5) * select(0.0, 1.0, abs(xc) > hx);
    o.c = max(cf, max(ct, cs));
    o.edge = abs(v - yt);
    if (cf >= max(ct, cs)) {
        o.n = vec3<f32>(0.0, 0.0, -1.0);
        o.pos = vec3<f32>(u / sf, 1.0 - v / sf, zf);
    } else if (ct > cs) {
        o.n = vec3<f32>(0.0, 1.0, 0.0);
        o.pos = vec3<f32>(xt, y1, zt);
    } else {
        o.n = vec3<f32>(-sign(xc), 0.0, 0.0);
        o.pos = vec3<f32>(xs, ys, zs);
    }
    return o;
}

// an upright can: x across -1..1, y 1 on its lid, coverage in z, height (world) in w
fn can(p: vec2<f32>, xc: f32, zc: f32, r: f32, y0: f32, y1: f32) -> vec4<f32> {
    let s = F / zc;
    let hw = r * s;
    let n = (p.x - CX - xc * s) / hw;
    let v = p.y - YH;
    let bow = sqrt(max(1.0 - n * n, 0.0)) * hw / zc;
    let side = sat((1.0 - abs(n)) * hw + 0.5);
    let yt = (1.0 - y1) * s;
    let lid_d = (length(vec2<f32>(n, (v - yt) / max(hw * abs(1.0 - y1) / zc, 0.4))) - 1.0) * hw * 0.5;
    let lid = aa(lid_d);
    let body = side * sat(v - yt + 0.5) * sat((1.0 - y0) * s + bow * (1.0 - y0) - v + 0.5);
    return vec4<f32>(n, lid, max(lid, body), 1.0 - (v - bow * (1.0 - 0.5 * (y0 + y1))) / s);
}

// a can as a solid: kind 0 turned metal, 1 a capacitor with its scored lid
fn lay_can(p: vec2<f32>, c: vec4<f32>, xc: f32, zc: f32, r: f32, y0: f32, y1: f32, alb: vec3<f32>, kind: f32) {
    let n = clamp(c.x, -1.0, 1.0);
    let b = sqrt(max(1.0 - n * n, 0.0));
    let s = F / zc;
    let ly = (p.y - YH - (1.0 - y1) * s) / max(r * s * abs(1.0 - y1) / zc, 0.4);
    let hh = sat((c.w - y0) / (y1 - y0));
    var a = alb * (0.55 + 0.45 * b);
    var e = ICE * 0.17 * smoothstep(0.70, 1.0, abs(n));
    var gls = 0.5;
    if (kind > 0.5) {
        a = mix(a, vec3<f32>(0.42, 0.47, 0.55), (1.0 - smoothstep(0.02, 0.05, abs(n - 0.52) - 0.15)) * step(hh, 0.90));
        a *= 1.0 - 0.55 * (1.0 - smoothstep(0.0, 0.035, abs(hh - 0.86)));
        let rl = length(vec2<f32>(n, ly));
        let cross = min(abs(n + ly * 0.4), abs(ly - n * 0.4));
        var la = vec3<f32>(0.40, 0.45, 0.53) * (0.75 + 0.35 * sin(atan2(ly, n) * 2.0 + 0.8));
        la = mix(la, la * 0.35, (1.0 - smoothstep(0.03, 0.12, cross)) * step(rl, 0.68));
        la = mix(la, alb * 1.3, smoothstep(0.80, 0.86, rl));
        a = mix(a, la, c.y);
    } else {
        a *= 0.6 + 0.8 * (1.0 - smoothstep(0.1, 0.5, abs(n + 0.35))) ;
        e += ICE * 0.18 * (1.0 - smoothstep(0.0, 0.12, abs(n + 0.35))) * (1.0 - c.y);
    }
    lay(1.0, a, normalize(mix(vec3<f32>(n, 0.0, -b), vec3<f32>(0.0, 1.0, 0.0), c.y)), vec3<f32>(xc + n * r, mix(c.w, y1, c.y), zc - b * r * (1.0 - c.y)), e * (1.0 - c.y), gls);
}

// a soft pillow of a shape in screen pixels; the parts of a robot are tried back to front and the
// last one under the pixel stays (colour, normal, glow), to be laid once
var<private> bA: vec3<f32>;
var<private> bN: vec2<f32>;
var<private> bE: vec3<f32>;
var<private> bC: f32;
fn blob(p: vec2<f32>, c: vec2<f32>, h: vec2<f32>, r: f32, a: vec3<f32>, e: vec3<f32>) {
    let d = p - c;
    let sd = sd_box(d, h, r);
    if (sd < 0.0) {
        bA = a;
        bN = d / h;
        bE = e;
        bC = 1.0;
    }
}
// a contact shadow on what is drawn so far
fn drop(p: vec2<f32>, c: vec2<f32>, h: vec2<f32>, k: f32) {
    let m = 1.0 - k * (1.0 - smoothstep(0.25, 1.0, length((p - c) / h)));
    gA *= m;
    gE *= m;
}
// a service robot: feet at a board point, s its height in the world, look -1..1, load 0/1
fn robot(p: vec2<f32>, at: vec3<f32>, s0: f32, look: f32, load: f32, ph: f32) {
    let sc = F / at.z;
    let s = s0 * sc;
    let o0 = vec2<f32>(CX + at.x * sc, YH + (1.0 - at.y) * sc);
    let o = o0 - vec2<f32>(0.0, HOP * s * 0.30);
    if (abs(p.x - o.x) > s * 2.2 || p.y < o.y - s * 1.7 || p.y > o.y + s * 0.8) { return; }
    drop(p, o0, vec2<f32>(s * 0.62, s * 0.17), 0.8);
    let pos = at + vec3<f32>((p.x - o.x) / sc, (o.y - p.y) / sc, -0.02);
    bC = 0.0;
    let bob = sin(T * 2.1 + ph) * s * 0.012;
    let white = vec3<f32>(0.95, 0.97, 1.0);
    let dark = vec3<f32>(0.035, 0.045, 0.07);
    let up = o + vec2<f32>(0.0, bob - HOP * s * 0.10);
    // aerial
    let tip = up + vec2<f32>(-0.12 * look * s, -1.12 * s);
    blob(p, tip + vec2<f32>(0.0, 0.09 * s), vec2<f32>(0.018 * s + 0.2, 0.09 * s), 0.1, dark * 3.0, vec3<f32>(0.0));
    blob(p, tip, vec2<f32>(0.05 * s), 0.05 * s, dark, AMBER * (0.6 + 0.5 * sin(T * 1.7 + ph * 3.0)));
    // tracks, body, head
    blob(p, o + vec2<f32>(0.0, -0.10 * s), vec2<f32>(0.27 * s, 0.11 * s), 0.10 * s, dark * 1.6, vec3<f32>(0.0));
    blob(p, up + vec2<f32>(0.0, -0.37 * s), vec2<f32>(0.22 * s, 0.21 * s), 0.15 * s, white, vec3<f32>(0.0));
    blob(p, up + vec2<f32>(0.06 * look * s, -0.36 * s), vec2<f32>(0.07 * s, 0.05 * s), 0.04 * s, dark, COLD * 0.7);
    blob(p, up + vec2<f32>(0.03 * look * s, -0.76 * s), vec2<f32>(0.29 * s, 0.19 * s), 0.15 * s, white, vec3<f32>(0.0));
    let vc = up + vec2<f32>(0.08 * look * s, -0.75 * s);
    blob(p, vc, vec2<f32>(0.21 * s, 0.115 * s), 0.10 * s, dark, vec3<f32>(0.0));
    let blink = 1.0 - 0.9 * smoothstep(0.985, 0.995, sin(T * 0.9 + ph * 5.0));
    let ey = vec2<f32>(abs(p.x - vc.x - 0.03 * look * s) - 0.085 * s, p.y - vc.y);
    blob(ey, vec2<f32>(0.0), vec2<f32>(0.038 * s, 0.055 * s * blink * (1.0 + 0.5 * HOP) + 0.1), 0.035 * s, dark, vec3<f32>(0.45, 1.0, 1.0));
    // arm and what it carries
    let hand = up + vec2<f32>(0.34 * look * s, -0.36 * s);
    blob(p, mix(up + vec2<f32>(0.12 * look * s, -0.42 * s), hand, 0.5), vec2<f32>(0.14 * s, 0.045 * s), 0.04 * s, white * 0.8, vec3<f32>(0.0));
    if (load > 1.5) {
        let cc = hand + vec2<f32>(0.16 * look * s, -0.03 * s);
        let work = 0.55 + 0.30 * sin(T * 1.9) * sin(T * 0.7) + 0.15 * sin(T * 5.3);
        gE += vec3<f32>(0.45, 0.85, 1.0) * 0.55 * work * exp(-length(p - cc) / (0.30 * s)) * (1.0 - smoothstep(0.6, 1.0, length(p - cc) / (1.1 * s)));
        blob(p, cc, vec2<f32>(0.055 * s), 0.05 * s, dark, vec3<f32>(0.8, 1.0, 1.0) * (0.6 + 0.6 * work));
    } else if (load > 0.5) {
        let cc = hand + vec2<f32>(0.13 * look * s * (1.0 - CUBE), -0.06 * s - 1.35 * s * CUBE);
        gE += AMBER * 0.35 * exp(-length(p - cc) / (0.28 * s)) * (1.0 - smoothstep(0.6, 1.0, length(p - cc) / (1.1 * s)));
        blob(p, cc, vec2<f32>(0.15 * s * (1.0 - 0.75 * CUBE) + 0.1), 0.03 * s, dark, AMBER * (0.95 - 0.35 * smoothstep(0.05 * s, 0.14 * s, max(abs(p.x - cc.x), abs(p.y - cc.y)))));
    }
    let q = clamp(bN, vec2<f32>(-1.0), vec2<f32>(1.0));
    let n = vec2<f32>(q.x * abs(q.x), -q.y * abs(q.y)) * 0.95;
    lay(bC, bA, normalize(vec3<f32>(n, -sqrt(max(1.0 - dot(n, n), 0.05)))), pos, bE, 0.45);
}

// the back wall in its own units (x across, y up), w one pixel there
fn wall(q: vec2<f32>, w: f32) -> vec3<f32> {
    let big = vec2<f32>(0.0, pk(0.70, 0.93));
    let bigr = pk(0.47, 0.53);
    let sidec = pk2(vec2<f32>(0.955, 0.74), vec2<f32>(0.83, 1.36));
    let sx = select(-1.0, 1.0, q.x > 0.0);
    let is_big = length(q - big) < bigr * 1.16;
    var c = big;
    var r = bigr;
    var lc = ICE;
    var nb = 7.0;
    var ang = FANG;
    if (!is_big) {
        c = vec2<f32>(sidec.x * sx, sidec.y);
        r = pk(0.31, 0.25);
        lc = select(vec3<f32>(0.10, 0.45, 0.80), vec3<f32>(0.85, 0.16, 0.55), sx > 0.0);
        nb = 9.0;
        ang = -sx * (T * select(0.47, 0.36, sx > 0.0) + SPIN * 6.28318 / 9.0);
    }
    // the housing: stepped steel rings round the great fan, like a rose window
    let qb = q - big;
    let db = length(qb) - bigr * 1.15;
    let step_w = 0.19;
    let ri = floor(db / step_w);
    let rf = fract(db / step_w) * step_w;
    let tb = atan2(qb.y, qb.x) / 6.28318 * 20.0 + 0.5 * ri;
    let seam = abs(fract(tb) - 0.5) / 20.0 * 6.28318 * max(length(qb), 0.1);
    let lit = exp(-max(db, 0.0) * 2.1);
    var col = vec3<f32>(0.026, 0.046, 0.090) * (0.85 + 0.30 * hash(vec2<f32>(floor(tb), ri)));
    col += ICE * lit * (0.10 + 0.16 * rf / step_w);
    col *= 0.60 + 0.40 * smoothstep(0.0, 0.010 + w, seam);
    col *= 0.45 + 0.55 * smoothstep(0.0, 0.030, rf);
    col += ICE * 0.42 * lit * (1.0 - smoothstep(w * 0.6, w * 1.8, abs(rf - step_w + 0.012)));
    let rivet = length(vec2<f32>(seam - 0.030, rf - 0.095));
    col += ICE * 0.30 * lit * (1.0 - smoothstep(w * 0.5, w * 1.5, rivet));
    // pipes along the foot of the wall
    let py = (fract(q.y / 0.075) - 0.5) * 2.0;
    let pipe = vec3<f32>(0.05, 0.08, 0.14) * (0.35 + 0.9 * sqrt(max(1.0 - py * py, 0.0))) + ICE * 0.22 * (1.0 - smoothstep(0.0, 0.30, abs(py - 0.45))) * exp(-abs(q.x) * 0.9);
    col = mix(col, pipe, sat((0.225 - q.y) / w + 0.5) * smoothstep(0.0, 0.2, 1.0 - abs(py)));
    // racks
    let rk = abs(q.x) - pk(1.44, 0.64);
    if (rk > -w && q.y < pk(9.0, 1.04) && q.y > 0.235) {
        let cellp = vec2<f32>(rk / 0.050, q.y / 0.066);
        let ci = floor(cellp);
        let cf = (fract(cellp) - 0.5) * vec2<f32>(0.050, 0.066);
        let h1 = hash(ci + vec2<f32>(sx * 31.0 + 40.0, 7.0));
        let on = step(0.60, h1) * step(0.38, hash(vec2<f32>(floor(ci.x / 4.0) + sx * 9.0 + 20.0, ci.y))) * (0.35 + 0.65 * smoothstep(0.25, 0.6, sin(T * (0.25 + h1 * 0.7) + h1 * 60.0) * 0.5 + 0.5));
        let lc2 = mix(select(COLD, HOT, sx > 0.0), AMBER, step(0.87, h1));
        var rc = vec3<f32>(0.020, 0.032, 0.062) * (0.8 + 0.5 * smoothstep(-0.02, 0.03, cf.y));
        rc += lc2 * on * 0.62 * (1.0 - smoothstep(0.0, w * 0.9, sd_box(cf, vec2<f32>(0.014, 0.0055), 0.004)));
        rc += lc2 * on * 0.05;
        rc += ICE * 0.16 * (1.0 - smoothstep(0.0, w * 1.3, abs(rk - 0.006)));
        col = mix(col, rc, sat(rk / w + 0.5));
    }
    let e = q - c;
    let len = length(e);
    let k = len / r;
    col += lc * 0.30 * exp(-max(len - r, 0.0) * 7.0);
    // the fan
    let th = atan2(e.y, e.x);
    let pxr = w / r;
    let core = select(0.85, 1.75, is_big);
    var inner = mix(lc, vec3<f32>(0.86, 0.96, 1.0) * max(lc.x, 0.5), select(0.0, 0.75 * exp(-k * k * 2.2), is_big)) * core * (1.0 - 0.55 * min(k * k, 1.0));
    let bw = nb * pxr / (6.28318 * max(k, 0.15));
    let fr = fract((th - ang + 0.95 * k) * nb / 6.28318);
    let blade = smoothstep(0.0, bw * 1.4, fr) * (1.0 - smoothstep(0.64, 0.64 + bw * 1.4, fr));
    let sheen = 0.5 + 0.5 * cos(th - 2.1);
    let lead = sat(fr / 0.64);
    let bcol = mix(vec3<f32>(0.020, 0.036, 0.075), lc * 0.42 + vec3<f32>(0.03), lead * lead * lead * (0.35 + 0.65 * sheen))
        + lc * 0.10 * sheen * smoothstep(0.3, 1.0, k);
    inner = mix(inner, bcol, blade * 0.94);
    inner *= 1.0 - 0.45 * smoothstep(0.86, 1.0, k);
    inner += lc * select(0.05, 0.13, is_big) * (1.0 - 0.6 * k);
    // hub
    let hd = k / 0.27;
    let hub = vec3<f32>(0.06, 0.09, 0.16) * (0.6 + 0.9 * sat(0.5 + e.y / (r * 0.5))) + lc * 0.7 * (1.0 - smoothstep(0.0, 0.10, abs(hd - 0.80)));
    inner = mix(inner, hub, sat((1.0 - hd) * 0.27 / pxr + 0.5));
    // its ring
    let rr = (k - 1.06) / 0.085;
    let ring = sat((1.0 - abs(rr)) * 0.085 / pxr + 0.5);
    let up = e.y / max(len, 0.001);
    let rcol = vec3<f32>(0.10, 0.15, 0.24) * (0.55 + 0.6 * sqrt(max(1.0 - rr * rr, 0.0)) + 0.5 * up * rr) + lc * exp(-abs(rr + 0.75) * 3.2);
    col = mix(col, inner, sat((1.0 - k) / pxr + 0.5));
    col = mix(col, rcol, ring);
    // the gauge
    let gr = pk(0.235, 0.165);
    let gq = (q - pk2(vec2<f32>(1.865, 0.80), vec2<f32>(0.765, 0.54))) / gr;
    let gls = length(gq);
    if (gls < 1.25) {
        let pg = w / gr;
        let ga = atan2(gq.x, gq.y) / 6.28318 + 0.5; // 0..1 clockwise from the bottom
        let gt = (ga - 0.14) / 0.72;
        var dc = vec3<f32>(0.020, 0.030, 0.055) + vec3<f32>(0.05, 0.07, 0.10) * smoothstep(-0.6, 1.0, gq.y) ;
        let arc = sat((0.055 - abs(gls - 0.78)) / pg + 0.5) * step(0.0, gt) * step(gt, 1.0);
        let acol = mix(COLD, mix(AMBER, vec3<f32>(1.0, 0.12, 0.20), smoothstep(0.72, 0.80, gt)), smoothstep(0.40, 0.56, gt));
        dc += acol * arc * (0.30 + 0.75 * step(gt, NEEDLE));
        dc += acol * 0.10 * exp(-abs(gls - 0.78) * 9.0);
        let na = (NEEDLE * 0.72 + 0.14) * 6.28318;
        let nd = vec2<f32>(-sin(na), -cos(na));
        let al = dot(gq, nd);
        let off = abs(gq.x * nd.y - gq.y * nd.x);
        dc = mix(dc, vec3<f32>(1.0, 0.86, 0.70), sat((0.045 - 0.03 * al - off) / pg + 0.5) * step(-0.15, al) * step(al, 0.70));
        dc = mix(dc, vec3<f32>(0.16, 0.20, 0.28), sat((0.13 - gls) / pg + 0.5));
        let br = (gls - 1.06) / 0.10;
        let bz = vec3<f32>(0.20, 0.25, 0.34) * (0.35 + 0.75 * sqrt(max(1.0 - br * br, 0.0)) + 0.6 * gq.y * br);
        dc = mix(dc, bz, sat((gls - 0.96) / pg + 0.5));
        col = mix(col, dc, sat((1.16 - gls) / pg + 0.5));
    }
    return col;
}

// one lamp on the surface in the g-buffer
fn lamp(l0: vec3<f32>, c: vec3<f32>, k: f32, view: vec3<f32>) -> vec3<f32> {
    let d = l0 - gP;
    let r2 = dot(d, d);
    let l = d / sqrt(r2 + 0.0001);
    let dif = max(dot(gN, l) * 0.85 + 0.15, 0.0);
    let h = normalize(l + view);
    let sp = pow(max(dot(gN, h), 0.0), 8.0 + 60.0 * gG) * gG * 1.6;
    return c * (gA * dif + vec3<f32>(sp)) / (1.0 + k * r2);
}

// soft shade of a box footprint on the board
fn shade(p: vec2<f32>, c: vec2<f32>, h: vec2<f32>, soft: f32) -> f32 {
    return 1.0 - smoothstep(-soft * 0.4, soft, sd_box(p - c, h, 0.02));
}

// a bus of parallel traces running along y with one 45 degree jog: distance to the nearest
// trace, the way along it, the trace's number
fn bus(p: vec2<f32>, x0: f32, z0: f32, m: f32, d: f32, n: f32) -> vec3<f32> {
    let j = clamp(z0 - p.y, 0.0, m);
    let u = p.x - x0 - j;
    let k = clamp(round(u / d), -n, n);
    let slope = select(1.0, 0.7071, j > 0.0 && j < m);
    return vec3<f32>(abs(u - k * d) * slope, p.y - j * 0.414, k);
}

// a bent glass tube a-b-c (right angles), corner radius r: signed distance and way along it
fn elbow(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>, r: f32) -> vec3<f32> {
    let la = length(a - b);
    let lc = length(c - b);
    let d1 = (a - b) / la;
    let d2 = (c - b) / lc;
    let q = vec2<f32>(dot(p - b, d1), dot(p - b, d2));
    let o = vec2<f32>(r) - q;
    let arc = vec2<f32>(length(o) - r, la - r + atan2(max(o.x, 0.0), max(o.y, 0.001)) * r);
    let s1 = vec2<f32>(select(-q.y, length(vec2<f32>(q.y, q.x - la)), q.x > la), la - q.x);
    let s2 = vec2<f32>(select(-q.x, length(vec2<f32>(q.x, q.y - lc)), q.y > lc), la - 0.43 * r + q.y);
    return vec3<f32>(select(select(s2, s1, q.x > q.y), arc, q.x < r && q.y < r), max(q.x - la, q.y - lc));
}

// a turned collar, across x or y
fn collar(col: vec3<f32>, p: vec2<f32>, c: vec2<f32>, h: vec2<f32>, n: f32) -> vec3<f32> {
    let m = vec3<f32>(0.11, 0.14, 0.21) * (0.5 + 1.1 * sqrt(max(1.0 - n * n, 0.0))) + ICE * 0.55 * (1.0 - smoothstep(0.0, 0.28, abs(n + 0.35)));
    return mix(col, m, aa(sd_box(p - c, h, 1.2)));
}
// glass with coolant in it, over a colour
fn tube(col: vec3<f32>, e: vec3<f32>, w: f32, c: vec3<f32>, flow: f32) -> vec3<f32> {
    let n = e.x / w;
    let an = abs(n);
    let cov = aa(abs(e.x) - w) * aa(e.z);
    let halo = col + c * 0.20 * exp(-max(abs(e.x) - w, 0.0) / (w * 1.1)) * (1.0 - smoothstep(-6.0, 6.0, e.z));
    let body = sqrt(max(1.0 - n * n, 0.0));
    let way = e.y - T * flow;
    let streak = vnoise(vec2<f32>(way * 0.050, n * 1.2 + 7.0));
    let glint = vnoise(vec2<f32>(e.y * 0.045 + 3.0, 1.0));
    var g = c * (0.10 + 0.62 * body * body * (0.40 + 0.85 * streak * streak)) + col * 0.15;
    g = mix(g, c * 0.22 + col * 0.35 + vec3<f32>(0.03, 0.05, 0.08), smoothstep(0.66, 0.92, an));
    // a bubble now and then
    let bi = floor(way / 23.0);
    let bh = hash(vec2<f32>(bi, 4.0));
    let bq = length(vec2<f32>(way - (bi + 0.5) * 23.0, e.x - (bh - 0.5) * w)) - 0.8 - bh;
    g += vec3<f32>(0.6, 0.8, 0.9) * 0.28 * (1.0 - smoothstep(-0.4, 0.6, bq)) * step(0.55, bh);
    g += vec3<f32>(0.80, 0.92, 1.0) * (0.25 + 0.65 * glint * glint) * (1.0 - smoothstep(0.02, 0.22, abs(n - 0.42)));
    g += (c + vec3<f32>(0.2)) * 0.22 * (1.0 - smoothstep(0.0, 0.25, abs(n + 0.66)));
    return mix(halo, g, cov);
}

fn scene(p: vec2<f32>) -> vec3<f32> {
    let v = p.y - YH;
    let u = p.x - CX;
    let zwall = F / SB;

    // where things stand (world units)
    let hx = pk(0.50, 0.34);
    let zf = F / pk(170.0, 215.0);
    let zk = zf + 2.0 * hx;
    let zc = zf + hx;
    let res = pk2(vec2<f32>(-1.266, 2.97), vec2<f32>(-0.463, 2.52));
    let resr = pk(0.160, 0.115);
    let resh = pk(1.06, 0.90);
    let ram = pk2(vec2<f32>(1.21, 2.85), vec2<f32>(0.47, 2.57));
    let ramw = pk(0.235, 0.150);
    let ramh = pk(0.42, 0.36);

    // --- the wall, and the same wall mirrored in the board
    let fl = aa(SB - v);
    let vf = max(v, SB);
    let wcol = wall(vec2<f32>(u / SB, abs(v / SB - 1.0)), 1.0 / SB);

    // --- the board
    let z = F / vf;
    let pos = vec3<f32>(u / vf, 0.0, z);
    let g = pos.xz;
    let fx = 1.0 / vf;
    let fz = F * fx * fx;
    let ax = vec2<f32>(abs(g.x), g.y);
    let side = select(-1.0, 1.0, g.x > 0.0);
    var ba = vec3<f32>(0.030, 0.085, 0.120) * (0.85 + 0.3 * vnoise(g * 3.0));
    var emi = vec3<f32>(0.0);
    // four buses each side
    var best = bus(ax, pk(0.12, 0.08), zf - 0.16, pk(0.30, 0.16), 0.034, 2.0);
    var bn = 1.0;
    var wpx = fx;
    let b2 = bus(ax, pk(0.40, 0.27), zf - 0.05, pk(0.62, 0.24), 0.034, 3.0);
    if (b2.x < best.x) { best = b2; bn = 2.0; }
    let b3 = bus(vec2<f32>(g.y, -ax.x), zc - 0.15, -hx - 0.22, 0.30, 0.040, 3.0);
    if (b3.x < best.x) { best = b3; bn = 3.0; wpx = fz; }
    let b4 = bus(vec2<f32>(-g.y, -ax.x), -zc - 0.28, -hx - 0.10, 0.22, 0.040, 2.0);
    if (b4.x < best.x) { best = b4; bn = 4.0; wpx = fz; }
    let tw = pk(0.0075, 0.0052);
    let metal = sat((tw - best.x) / wpx + 0.5) * min(1.0, tw * 2.5 / wpx);
    ba *= 1.0 - 0.45 * sat((tw * 2.0 - best.x) / wpx + 0.5);
    ba = mix(ba, GOLD * 0.42, metal);
    let h0 = hash(vec2<f32>(best.z * 3.1 + bn * 17.0, side * 5.0 + 9.0));
    let ph = fract(T * (0.085 + 0.06 * h0) - best.y * 0.42 + h0 * 7.0);
    let pulse = smoothstep(0.0, 0.015, ph) * (1.0 - smoothstep(0.015, 0.20, ph));
    let pc = mix(select(COLD, HOT, side > 0.0), AMBER, step(0.78, fract(h0 * 5.3)));
    emi += pc * pulse * (1.3 * metal + 0.45 * exp(-best.x * best.x * 2600.0));

    let home = length(vec2<f32>(max(ax.x - hx, 0.0), max(zf - z, 0.0)));
    let hb = (home - HEAD.x) * 5.0;
    let surge_on = WAVE + HEAD.y * exp(-hb * hb) * step(0.02, home);
    emi += mix(pc, vec3<f32>(0.75, 0.95, 1.0), 0.45) * surge_on * (1.5 * metal + 0.22 * exp(-best.x * best.x * 1800.0)) + ICE * WAVE * 0.10;

    // what the board mirrors: the wall, then the things in front of it
    var mir = wcol * 1.15;
    if (z < zf) {
        let ym = zf / z - 1.0;
        let on = sat((hx - abs(g.x * zf / z)) * 120.0) * (1.0 - smoothstep(0.10, CPUH + 0.06, ym) * 0.999) * step(ym, CPUH + 0.06);
        let xn = g.x * zf / (z * hx);
        let gk = smoothstep(0.11, 0.13, ym) * (1.0 - smoothstep(0.82, 0.86, abs(xn)));
        mir = mix(mir, vec3<f32>(0.03, 0.05, 0.09) + AMBER * 0.95 * exp(-abs(ym - 0.07) * 38.0) + gk * (mix(COLD, HOT, smoothstep(-0.5, 0.5, xn)) * 0.22 + ember(0.85 * exp(-xn * xn * 9.0))), on * (1.0 - 0.25 * sat(ym * 4.0)));
    }
    if (z < res.y) {
        let yr = res.y / z - 1.0;
        let xr = (g.x * res.y / z - res.x) / resr + (vnoise(vec2<f32>(g.x * 6.0, yr * 14.0)) - 0.5) * yr * 0.5;
        let on = sat((1.0 - abs(xr)) * 14.0 / (1.0 + 8.0 * yr)) * sat((resh - yr) * 12.0);
        mir = mix(mir, COLD * (0.34 + 0.30 * xr * xr) * step(0.09, yr) + vec3<f32>(0.04, 0.06, 0.10), on * (1.0 - 0.45 * yr));
    }
    if (z < ram.y) {
        let xr = abs(g.x * ram.y / z - ram.x);
        let yr = ram.y / z - 1.0;
        let on = sat((ramw - xr) * 120.0) * sat((ramh - yr) * 60.0);
        mir = mix(mir, vec3<f32>(0.06, 0.05, 0.10) + HOT * 0.9 * exp(-abs(yr - ramh + 0.02) * 40.0), on);
    }
    let fres = 0.30 + 0.35 * smoothstep(1.9, 4.4, z);
    emi += mir * fres * (1.0 + metal * 0.6);

    // shade under things
    var ao = 1.0 - 0.80 * shade(g, vec2<f32>(0.0, zc - 0.05), vec2<f32>(hx + 0.06), 0.10);
    ao *= 1.0 - 0.75 * shade(g, res, vec2<f32>(resr), 0.10);
    ao *= 1.0 - 0.75 * shade(g, ram + vec2<f32>(0.0, 0.36), vec2<f32>(ramw, 0.40), 0.12);
    gA = ba * ao;
    gN = vec3<f32>(0.0, 1.0, 0.0);
    gP = pos;
    gE = emi * (0.35 + 0.65 * ao);
    gG = 0.05 + 0.55 * metal;
    gM = fl;

    // --- heat sink behind, on the left
    let hs = pk2(vec2<f32>(-0.76, 3.45), vec2<f32>(-0.385, 1.86));
    let hw = pk(0.25, 0.115);
    let hsh = pk(0.15, 0.09);
    let hd = slab(p, hs.x, hw, hs.y, hs.y + pk(0.40, 0.20), 0.0, hsh);
    if (hd.c > 0.0) {
        let fin = abs(fract((hd.pos.x - hs.x) / hw * 4.5 + 0.5) - 0.5) * 2.0;
        let gap = smoothstep(0.30, 0.62, fin);
        let a = mix(vec3<f32>(0.34, 0.39, 0.48), vec3<f32>(0.015, 0.02, 0.035), gap * select(1.0, 0.0, abs(hd.n.x) > 0.5));
        lay(hd.c, a, hd.n, hd.pos, ICE * 0.35 * (1.0 - gap) * (1.0 - smoothstep(0.2, 1.4, hd.edge)), 0.45);
    }

    // --- memory banks: the loop finds the one in front, the light on it comes once
    var b: Box;
    var bi = -1.0;
    for (var i = 0; i < 4; i++) {
        let zi = ram.y + (3.0 - f32(i)) * 0.26;
        let hit = slab(p, ram.x, ramw, zi, zi + 0.07, 0.0, ramh);
        if (hit.c > 0.5) { b = hit; bi = f32(i); }
    }
    if (bi >= 0.0) {
        {
            let lx = (b.pos.x - ram.x) / ramw;
            let ly = b.pos.y / ramh;
            let wave = 0.5 + 0.5 * sin(lx * 2.0 - T * 0.9 + bi * 0.9);
            let bar = mix(vec3<f32>(0.95, 0.16, 0.55), vec3<f32>(0.50, 0.32, 1.0), 0.5 + 0.5 * sin(lx * 1.3 + T * 0.23 + bi));
            let lamps = 0.62 + 0.38 * cos(lx * 3.14159 * 7.0);
            let glowing = bar * (0.22 + 1.05 * wave * wave) * lamps;
            var a = vec3<f32>(0.21, 0.23, 0.31) * (0.7 + 0.5 * ly);
            let cut = lx * 0.55 + ly;
            a *= 1.0 - 0.45 * smoothstep(0.62, 0.64, cut);
            var e = ICE * 0.16 * (1.0 - smoothstep(0.0, 0.025, abs(cut - 0.63))) * step(ly, 0.80);
            let groove = abs(fract(lx * 3.5) - 0.5);
            a *= 1.0 - 0.6 * (1.0 - smoothstep(0.05, 0.12, groove)) * step(cut, 0.60) * step(0.14, ly);
            a = mix(a, GOLD * (0.35 + 0.5 * step(0.25, abs(fract(lx * 12.0) - 0.5))), step(ly, 0.07));
            e += glowing * smoothstep(0.83, 0.87, ly) + bar * (0.10 + 0.22 * wave) * exp(-max(0.85 - ly, 0.0) * 6.0) * step(ly, 0.85);
            if (b.n.y > 0.5) { e = glowing * 1.1; }
            if (abs(b.n.x) > 0.5) { e = bar * 0.5 * wave * smoothstep(0.80, 0.88, ly); }
            lay(1.0, a, b.n, b.pos, e, 0.3);
        }
    }

    // --- driver chips at the ends of the front buses
    let dz = pk(1.98, 60.0);
    let dc = slab(vec2<f32>(CX + abs(u), p.y), 0.42, 0.115, dz, dz + 0.17, 0.0, 0.035);
    if (dc.c > 0.0) {
        let lq = vec2<f32>((dc.pos.x - 0.42) / 0.115, (dc.pos.z - dz - 0.085) / 0.085);
        let top = step(0.5, dc.n.y);
        let legs = (1.0 - top) * step(0.42, fract(dc.pos.x * 44.0)) * step(dc.pos.y, 0.020);
        let mark = 1.0 - smoothstep(0.0, 0.10, abs(sd_box(lq, vec2<f32>(0.52, 0.44), 0.2)));
        lay(dc.c, mix(vec3<f32>(0.035, 0.045, 0.07), GOLD, legs), dc.n, dc.pos,
            select(COLD, HOT, u > 0.0) * top * mark * (0.40 + 0.25 * sin(T * 0.9 + side * 1.3)) + ICE * 0.30 * (1.0 - smoothstep(0.2, 1.2, dc.edge)), 0.4);
    }

    // --- the processor: its socket, then the cooling block
    let k1 = slab(p, 0.0, hx + 0.07, zf - 0.07, zk + 0.07, 0.0, 0.035);
    let pin = smoothstep(0.30, 0.42, abs(fract(k1.pos.x * 22.0) - 0.5));
    lay(k1.c, mix(vec3<f32>(0.05, 0.06, 0.09), GOLD, pin), k1.n, k1.pos, vec3<f32>(0.0), 0.5);
    let k2 = slab(p, 0.0, hx, zf, zk, 0.035, 0.115);
    if (k2.c > 0.0) {
        var a = vec3<f32>(0.085, 0.105, 0.155);
        var e = ICE * 0.55 * (1.0 - smoothstep(0.2, 1.2, k2.edge));
        let lx = k2.pos.x / hx;
        if (k2.n.y < 0.5) {
            let seg = smoothstep(0.0, 0.10, 0.5 - abs(fract(lx * 12.0) - 0.5));
            let run = 0.60 + 0.40 * sin(abs(lx) * 5.0 + T * 1.1);
            let dy = abs(k2.pos.y - 0.074);
            e += AMBER * (1.2 + SURGE) * seg * run * (1.0 - smoothstep(0.008, 0.013, dy)) * (1.0 - smoothstep(0.90, 0.92, abs(lx)));
            e += AMBER * 0.30 * run * exp(-dy * 26.0);
        } else {
            let bolt = length(abs(vec2<f32>(lx, (k2.pos.z - zc) / hx)) - 0.93);
            a = mix(vec3<f32>(0.03), a, smoothstep(0.03, 0.05, bolt));
            e += (mix(COLD, HOT, smoothstep(-0.6, 0.6, lx)) * 0.30) * exp(-max(sd_box(vec2<f32>(lx, (k2.pos.z - zc) / hx), vec2<f32>(0.80), 0.1), 0.0) * 12.0);
        }
        lay(k2.c, a, k2.n, k2.pos, e, 0.5);
    }
    let gx = hx * 0.84;
    let k3 = slab(p, 0.0, gx, zc - gx, zc + gx, 0.115, CPUH);
    if (k3.c > 0.0) {
        let lx = k3.pos.x / gx;
        let beat = 0.80 + 0.12 * sin(T * 0.8) + 0.08 * sin(T * 1.37) + SURGE;
        let heat = smoothstep(-0.50, 0.50, lx + 0.10 * sin(T * 0.37));
        let cool = mix(COLD * 0.60, HOT * 0.60, heat);
        var e: vec3<f32>;
        if (k3.n.y > 0.5) {
            // through the lid: currents round the heart, a grid of cells
            let q = vec2<f32>(lx, (k3.pos.z - zc) / gx);
            let swirl = vnoise(vec2<f32>(q.x * 2.4 - T * 0.22, q.y * 3.4 + sin(q.x * 3.0 + T * 0.2)));
            e = cool * (0.22 + 0.80 * swirl * swirl);
            let die = sd_box(q, vec2<f32>(0.42), 0.05);
            let cell = smoothstep(0.36, 0.50, max(abs(fract(q.x * 4.762) - 0.5), abs(fract(q.y * 4.762) - 0.5)));
            let ci = floor(q * 4.762);
            let busy = 0.55 + 0.45 * sin(T * (0.5 + 0.6 * hash(ci + 5.0)) + hash(ci) * 40.0);
            let cv = fract(q * 4.762) - 0.5;
            e = mix(ember((0.62 + 0.45 * busy) * (1.18 - 2.2 * dot(cv, cv)) * beat) * (1.0 - 0.80 * cell), e, smoothstep(-0.02, 0.03, die));
            e += ember(0.55 * beat) * 0.75 * exp(-max(die, 0.0) * 7.0) * smoothstep(-0.01, 0.05, die);
            let rimd = -sd_box(q, vec2<f32>(1.0), 0.02);
            e = mix(e * 0.5 + ICE * 0.20, e, smoothstep(0.03, 0.08, rimd));
        } else {
            // through the front: deeper, the heart burning in the middle, plumes rising from it
            let h = (k3.pos.y - 0.115) / (CPUH - 0.115);
            let sw = vnoise(vec2<f32>(lx * 5.0 + 0.7 * sin(h * 3.0 + T * 0.3), h * 1.5 - T * 0.30));
            e = cool * (0.16 + 0.75 * sw * (0.35 + 0.65 * h));
            let hq = vec2<f32>(lx, (h - 0.50) * 0.55);
            let hd2 = sd_box(hq, vec2<f32>(0.40, 0.20), 0.04);
            let cq2 = vec2<f32>(lx * 4.762 * 1.05, (h - 0.50) * 2.75);
            let gap2 = smoothstep(0.34, 0.50, max(abs(fract(cq2.x) - 0.5), abs(fract(cq2.y) - 0.5) * 0.96));
            let ci2 = floor(cq2);
            let busy2 = 0.5 + 0.5 * sin(T * (0.4 + 0.6 * hash(ci2 + 25.0)) + hash(ci2 + 3.0) * 40.0);
            let cv2 = fract(cq2) - 0.5;
            e = mix(ember((0.70 + 0.34 * busy2 + 0.12 * sw) * (1.16 - 2.0 * dot(cv2, cv2)) * beat * (0.74 + 0.22 * smoothstep(0.35, 0.65, h))) * (1.0 - 0.45 * gap2), e, smoothstep(-0.03, 0.04, hd2));
            e += ember(0.80 * beat * exp(-max(hd2, 0.0) * 9.0)) * (0.45 + 0.7 * sw) * smoothstep(-0.02, 0.06, hd2);
            let ax2 = abs(lx);
            e += ICE * 0.42 * smoothstep(0.965, 0.995, ax2);
            e += vec3<f32>(0.8, 0.9, 1.0) * 0.22 * (1.0 - smoothstep(0.0, 0.02, abs(ax2 - 0.93)));
            let streak = abs(lx + h * 0.25 + 0.52);
            e += ICE * 0.10 * (1.0 - smoothstep(0.05, 0.07, streak));
            e *= 0.70 + 0.30 * smoothstep(0.0, 0.25, h);
        }
        e += ICE * 0.75 * (1.0 - smoothstep(0.3, 1.2, k3.edge));
        lay(k3.c, vec3<f32>(0.02, 0.03, 0.045), k3.n, k3.pos, e, 0.05);
    }

    // --- cans: the tank's two ends and the near group on the left, small ones on the right
    let nc = pk2(vec2<f32>(-0.90, 2.00), vec2<f32>(-0.265, 1.42));
    let nr = pk(0.070, 0.037);
    let nh = pk(0.20, 0.105);
    let sm = pk2(vec2<f32>(0.87, 3.40), vec2<f32>(0.46, 2.06));
    let left = p.x < CX;
    var ch = vec4<f32>(0.0);
    var ca1 = vec4<f32>(0.0); // place, radius, kind
    var ca2 = vec2<f32>(0.0);
    for (var i = 0; i < 5; i++) {
        let fi = f32(i);
        var at = res;
        var r = resr * 1.14;
        var hh = vec2<f32>(0.0, 0.085);
        var kind = 0.0;
        if (i == 1) { hh = vec2<f32>(resh - 0.06, resh + 0.03); }
        if (i > 1) {
            at = nc + nr * select(select(vec2<f32>(1.1, -0.6), vec2<f32>(-1.3, 0.0), i == 3), vec2<f32>(-0.2, 2.4), i == 2);
            r = nr;
            hh = vec2<f32>(0.0, nh * (1.45 - 0.15 * fi));
            kind = 1.0;
        }
        if (!left) {
            at = sm + fi * pk2(vec2<f32>(0.115, -0.11), vec2<f32>(-0.075, -0.06));
            r = pk(0.047, 0.032);
            hh = vec2<f32>(0.0, pk(0.17, 0.11));
            kind = 1.0;
            if (i > 2) { break; }
        }
        let hit = can(p, at.x, at.y, r, hh.x, hh.y);
        if (hit.z > 0.5) { ch = hit; ca1 = vec4<f32>(at, r, kind); ca2 = hh; }
    }
    if (ch.z > 0.5) {
        var al = vec3<f32>(0.30, 0.35, 0.44);
        if (ca1.w > 0.5) { al = select(vec3<f32>(0.15, 0.06, 0.20), vec3<f32>(0.05, 0.10, 0.22), left); }
        lay_can(p, ch, ca1.x, ca1.y, ca1.z, ca2.x, ca2.y, al, ca1.w);
    }

    // --- the porter goes to the processor with a cube of light and back without it; the keeper
    // stands on the heat sink
    let cyc = fract(T / 47.0);
    let go = smoothstep(0.04, 0.42, cyc) - smoothstep(0.54, 0.92, cyc);
    let px0 = pk2(vec2<f32>(0.74, -0.12), vec2<f32>(0.235, -0.085));
    var ra = vec3<f32>(mix(px0.x, px0.y, go), 0.0, pk(2.24, 1.915));
    var rb = vec4<f32>(pk(0.165, 0.120), select(-1.0, 1.0, cyc > 0.48 && cyc < 0.98), select(0.0, 1.0, cyc < 0.470), 0.0);
    if (p.x < pk(180.0, 80.0)) {
        ra = vec3<f32>(hs.x - hw * pk(0.72, -0.45), hsh, hs.y + pk(0.15, 0.08));
        rb = vec4<f32>(pk(0.165, 0.092), select(-1.0, 1.0, sin(T * 0.31) > -0.2), 0.0, 2.0);
    } else if (p.y > pk(0.0, 413.0) && p.y < pk(176.0, 480.0)) {
        // the mender, with a lamp in its hand
        ra = vec3<f32>(pk(0.645, -0.060), 0.0, pk(3.62, 1.43));
        rb = vec4<f32>(pk(0.175, 0.084), 1.0, 2.0, 4.0);
    }
    robot(p, ra, rb.x, rb.y, rb.z, rb.w);

    // --- near: a copper coil
    let cc = pk2(vec2<f32>(438.0, 236.0), vec2<f32>(236.0, 448.0));
    let cr = pk(23.0, 22.0);
    drop(p, cc + vec2<f32>(0.0, 13.0), vec2<f32>(cr * 1.9, cr * 0.95), 0.75);
    let cq = (p - cc) * vec2<f32>(1.0, 1.45);
    let cl = length(cq);
    let ct = (cl - cr) / 10.5;
    let ca = atan2(cq.y, cq.x);
    let wire = abs(fract(ca * 22.0 / 6.28318 + ct * 0.16) - 0.5) * 2.0;
    let cb = sqrt(max(1.0 - ct * ct, 0.0));
    let rd = cq / max(cl, 0.01);
    let cn = normalize(vec3<f32>(rd.x * ct + rd.y * (wire - 0.5) * 0.5, cb * 0.75 - rd.y * ct * 0.6, -0.45 * cb - rd.y * ct * 0.5));
    let cs = F / (v + 10.0);
    lay(aa(abs(cl - cr) - 10.5), vec3<f32>(0.62, 0.27, 0.12) * (0.35 + 0.75 * sqrt(wire)), cn, vec3<f32>(u / (v + 10.0), 0.06, cs), AMBER * 0.22 * wire * (1.0 - smoothstep(0.05, 0.35, abs(ct + 0.35 * sign(rd.y)))), 0.16);

    // --- light
    let view = normalize(vec3<f32>(0.0, 1.0, 0.0) - gP);
    var li = gA * vec3<f32>(0.22, 0.28, 0.46) * (0.7 + 0.3 * gN.y);
    let spoke = 0.72 + 0.28 * sin((atan2(-0.7, gP.x * 1.3) - FANG + 0.95) * 7.0);
    li += lamp(vec3<f32>(0.0, 0.95, zwall - 0.35), ICE * 3.2 * spoke, 0.55, view);
    li += lamp(vec3<f32>(-1.1, 1.9, 0.9), vec3<f32>(0.42, 0.58, 0.95) * 0.85, 0.16, view);
    li += lamp(vec3<f32>(0.0, 0.40, zf - 0.22), vec3<f32>(1.0, 0.50, 0.18) * (2.6 + 3.0 * SURGE), 11.0, view);
    li += lamp(vec3<f32>(res.x + 0.1, 0.5, res.y - 0.25), COLD * 1.5, 2.6, view);
    li += lamp(vec3<f32>(ram.x - 0.1, 0.62, ram.y - 0.2), HOT * 1.3, 2.6, view);
    var col = mix(wcol, li + gE, gM);

    col += col * WAVE * 0.9 * (1.0 - fl);
    // --- air: haze lit by the fan
    let fc = vec2<f32>(CX, YH + SB * (1.0 - pk(0.70, 0.93)));
    let fd = length(p - fc);
    let fr0 = SB * pk(0.47, 0.53);
    let ray = 0.5 + 0.5 * sin((atan2(fc.y - p.y, p.x - fc.x) - FANG + 0.95) * 7.0);
    let away = smoothstep(zk + 0.1, zwall - 0.2, mix(zwall, gP.z, gM));
    col += mix(0.16, 1.0, away) * ICE * (0.20 * exp(-fd / 70.0) + 0.46 * ray * ray * ray * exp(-max(fd - fr0, 0.0) / 62.0) * smoothstep(fr0 * 0.9, fr0 * 1.25, fd));
    let hc = (p - vec2<f32>(CX, YH + (1.0 - CPUH) * F / zc - 4.0)) / vec2<f32>(60.0, 34.0);
    col += vec3<f32>(1.0, 0.45, 0.14) * (0.10 + 0.45 * SURGE) * exp(-dot(hc, hc));
    let far = smoothstep(2.6, zwall, mix(zwall, gP.z, gM));
    col = mix(col, vec3<f32>(0.07, 0.15, 0.25), far * 0.28);

    // --- the tank
    let rs = F / res.y;
    let tk = can(p, res.x, res.y, resr, 0.085, resh - 0.055);
    if (tk.z > 0.0) {
        let n = tk.x;
        let y = tk.w;
        let lvl = resh - 0.20 + 0.006 * sin(n * 4.0 + T * 1.1);
        let sry = max(resr * rs * (1.0 - lvl) / res.y, 0.8);
        let sv = v - (1.0 - lvl) * rs;
        let wet = sat(sv - sry * sqrt(max(1.0 - n * n, 0.0)) * 0.6 + 0.8);
        let edge = n * n;
        var c = col * 0.55 + vec3<f32>(0.02, 0.05, 0.08);
        let wv = n * 2.2 + 0.9 * sin(y * 7.0 + T * 0.23) + 0.5 * sin(y * 17.0 - T * 0.41);
        let sw = vnoise(vec2<f32>(wv, y * 2.6 - T * 0.12));
        let veil = 1.0 - abs(2.0 * vnoise(vec2<f32>(wv * 1.3 + 9.0, y * 5.0 - T * 0.19)) - 1.0);
        let foot = exp(-(y - 0.08) * 4.2);
        var lq = COLD * (0.14 + 0.20 * sw + 0.26 * edge * edge + 0.20 * veil * veil * veil) + vec3<f32>(0.0, 0.015, 0.05);
        lq += vec3<f32>(0.25, 0.90, 0.95) * 0.42 * foot * (1.0 - 0.5 * edge);
        lq += COLD * 0.22 * exp(-max(lvl - y, 0.0) * 16.0);
        c = mix(c, lq, wet * 0.92);
        let sy = sv / sry;
        let surf = sat((1.06 - length(vec2<f32>(n, sy))) * max(sry, 2.0));
        c = mix(c, COLD * 0.50 + ICE * 0.22 * (0.5 + 0.5 * sin(n * 5.0 + T * 0.7)), surf);
        c += ICE * 0.40 * (1.0 - smoothstep(0.3, 1.3, abs(sv - sry * sqrt(max(1.0 - n * n, 0.0)))));
        c += vec3<f32>(0.8, 0.92, 1.0) * 0.42 * (1.0 - smoothstep(0.02, 0.09, abs(n + 0.62)));
        c += ICE * 0.25 * smoothstep(0.80, 1.0, abs(n));
        // bubbles, two sizes at two speeds
        {
            let fi = step(0.0, sin(floor((n + 1.0) * 2.5) * 2.4 + 0.5));
            let cell = vec2<f32>(0.42 + 0.2 * fi, 0.16 + 0.07 * fi);
            let bp = vec2<f32>(n + 0.06 * sin(y * 25.0 + T * 1.3), y - T * (0.045 + 0.025 * fi)) / cell;
            let bi = floor(bp);
            let bh = hash(bi + 13.0 * fi);
            let off = (fract(bp) - 0.5 - vec2<f32>(0.3 * (bh - 0.5), 0.5 * (fract(bh * 7.0) - 0.5))) * cell * vec2<f32>(resr, 1.0) * rs;
            let br = 0.9 + 1.1 * fract(bh * 13.0) + 0.6 * fi;
            let bd = length(off) / br;
            let hl = length(off + vec2<f32>(0.35, -0.35) * br) / br;
            c += ICE * wet * step(0.55, bh) * (0.16 * (1.0 - smoothstep(0.8, 1.15, bd)) + 0.45 * (1.0 - smoothstep(0.1, 0.6, hl)));
        }
        col = mix(col, c, tk.z);
    }

    // --- tubes
    let fy = YH + (1.0 - CPUH) * F / zc;
    let ox = pk(36.0, 32.0);
    let rx = CX + (res.x + resr) * rs;
    let c1 = elbow(p, vec2<f32>(rx, pk(106.0, 208.0)), vec2<f32>(CX - ox, pk(106.0, 208.0)), vec2<f32>(CX - ox, fy), 14.0);
    col = tube(col, c1, 5.5, COLD, 16.0);
    let hm = pk2(vec2<f32>(380.0, 14.0), vec2<f32>(210.0, 188.0));
    let h1 = elbow(p, vec2<f32>(CX + ox, fy), vec2<f32>(CX + ox, hm.y), hm, 18.0);
    col = tube(col, h1, 5.5, HOT, 14.0);
    let h2 = elbow(p, hm, vec2<f32>(pk(464.0, 258.0), hm.y), pk2(vec2<f32>(464.0, 112.0), vec2<f32>(258.0, -9.0)), 18.0);
    let s0 = abs(hm.y - fy) + abs(hm.x - CX - ox) - 0.43 * 18.0;
    col = tube(col, vec3<f32>(h2.x * pk(1.0, -1.0), h2.y + s0, h2.z), 5.5, HOT, 14.0);

    let k0 = vec2<f32>(CX - ox, fy - 2.0);
    let k4 = vec2<f32>(CX + ox, fy - 2.0);
    let k5 = vec2<f32>(rx + 3.0, pk(106.0, 208.0));
    col = collar(col, p, k0, vec2<f32>(8.0, 3.5), (p.x - k0.x) / 8.0);
    col = collar(col, p, k4, vec2<f32>(8.0, 3.5), (p.x - k4.x) / 8.0);
    col = collar(col, p, k5, vec2<f32>(4.0, 8.0), (p.y - k5.y) / 8.0);
    return col;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let vs = view_size();
    PT = select(0.0, 1.0, vs.x < vs.y);
    T = f.time;
    CX = vs.x * 0.5;
    YH = pk(20.0, 86.0);
    F = pk(470.0, 540.0);
    SB = pk(105.0, 120.0);
    SURGE = 0.0;
    SPIN = 0.0;
    NEEDLE = 0.46 + 0.035 * sin(T * 0.53) + 0.015 * sin(T * 2.3);
    let p = to_view(vec2<f32>(id.xy) + 0.5);
    let cy0 = fract(T / 47.0);
    CUBE = smoothstep(0.430, 0.470, cy0) + 1.0 - smoothstep(0.0, 0.015, cy0);
    SURGE += 0.40 * smoothstep(0.462, 0.475, cy0) * (1.0 - smoothstep(0.480, 0.525, cy0));
    var add = vec3<f32>(0.0);
    var smoke = 0.0;
    HEAD = vec2<f32>(9.0, 0.0);
    for (var i = 0; i < 4; i++) {
        let a = f.aux[i];
        let t = f.time - a.z;
        if (a.w < 0.5 || t < 0.0 || t > 5.0) { continue; }
        let c = to_view(a.xy);
        // the surge runs home, the processor flares, fans and gauge follow
        let run = exp(-pow(max(abs(t - 0.80) / 0.48, 0.0001), 4.0));
        if (run > HEAD.y) { HEAD = vec2<f32>(1.5 * (1.0 - smoothstep(0.25, 1.15, t)), run); }
        SURGE += 0.75 * smoothstep(0.95, 1.2, t) * exp(-max(t - 1.2, 0.0) * 1.7) * (1.0 - smoothstep(4.0, 5.0, t));
        SPIN += 3.0 * smoothstep(0.8, 4.4, t);
        NEEDLE += 0.40 * smoothstep(0.15, 0.45, t) * exp(-max(t - 0.45, 0.0) * 1.1) * (1.0 + 0.12 * sin(t * 13.0)) * (1.0 - smoothstep(4.0, 5.0, t));
        let jump = sat((t - 0.10) / 0.42);
        let jump2 = sat((t - 0.54) / 0.24);
        HOP += 4.0 * jump * (1.0 - jump) + 1.2 * jump2 * (1.0 - jump2);
        // the ring over what is there
        let d = p - c;
        let fl0 = select(1.0, 1.7, p.y > YH + SB);
        let dr = length(d * vec2<f32>(1.0, fl0));
        let front = 12.0 + 150.0 * (1.0 - exp(-t * 1.5));
        let fade = smoothstep(0.0, 0.06, t) * exp(-t * 1.6);
        WAVE += fade * (1.0 * exp(-abs(dr - front) / 9.0) + 0.55 * (1.0 - smoothstep(front - 30.0, front, dr)) * exp(-dr / 90.0));
        if (dr > 190.0) { continue; }
        // the flash and the crackle of arcs
        let len = length(d);
        add += vec3<f32>(0.55, 0.85, 1.0) * 0.75 * exp(-len / 26.0) * exp(-t * 6.0);
        let tick = floor(t * 16.0);
        let th = atan2(d.y, d.x) + hash(vec2<f32>(tick, a.z)) * 6.28318;
        let k = round(th / 1.25664);
        let wob = (vnoise(vec2<f32>(len * 0.11, tick * 3.7 + k * 9.0)) - 0.5) * 22.0 + (vnoise(vec2<f32>(len * 0.40, tick * 1.7 + k * 5.0)) - 0.5) * 7.0;
        let off = abs((th - k * 1.25664) * len + wob * smoothstep(4.0, 30.0, len));
        let reach = 34.0 + 40.0 * hash(vec2<f32>(tick, k + 3.0));
        let arc = (1.0 - smoothstep(reach * 0.55, reach, len)) * smoothstep(0.0, 0.05, t) * (1.0 - smoothstep(0.25, 0.62, t));
        add += arc * (vec3<f32>(0.85, 0.96, 1.0) * exp(-off * off * 0.9) + vec3<f32>(0.30, 0.50, 1.0) * 0.40 * exp(-off / 4.5));
        // sparks: thrown up, they fall and bounce once on the ledge below the finger
        let ledge = 34.0;
        if (t < 1.9 && d.y < ledge + 2.0) {
            {
                let bounced = t > 1.02;
                let yy = select(d.y, ledge + (ledge - d.y) * 2.4, bounced);
                let q = vec2<f32>(d.x, yy - 62.0 * t * t + 52.0 * t);
                let sa = atan2(q.y, q.x) / 6.28318 * 22.0;
                let si = floor(sa);
                let sh = hash(vec2<f32>(si, a.z * 3.0 + 5.0));
                let sr = (22.0 + 52.0 * sh) * t;
                let sd = vec2<f32>(length(q) - sr, (sa - si - 0.5 + (sh - 0.5) * 0.4) / 22.0 * 6.28318 * max(sr, 1.0));
                let hot = exp(-dot(sd * vec2<f32>(0.55, 1.0), sd * vec2<f32>(0.55, 1.0)) * 0.9);
                let life = (1.0 - smoothstep(0.5, 1.2 + 0.7 * sh, t)) * smoothstep(0.0, 0.08, t) * select(1.0, 0.75, bounced);
                add += (mix(vec3<f32>(1.0, 0.45, 0.12), vec3<f32>(1.0, 0.92, 0.70), exp(-t * 1.6)) * 1.25 * hot + AMBER * 0.12 * exp(-length(sd) / 3.5)) * life;
            }
        }
        // and a wisp of smoke in the end
        let sy = d.y + 10.0 + 15.0 * t;
        let sx2 = d.x + 7.0 * sin(sy * 0.09 + t * 1.5) * smoothstep(0.0, 1.5, t);
        let sw = 4.5 + 3.5 * t;
        smoke += exp(-(sx2 * sx2 / (sw * sw) + sy * sy / (sw * sw * 5.0))) * smoothstep(0.35, 1.1, t) * (1.0 - smoothstep(1.6, 4.0, t)) * (0.5 + 0.5 * vnoise(vec2<f32>(d.x * 0.08, d.y * 0.06 + t * 1.2)));
    }
    FANG = T * 0.21 + SPIN * 6.28318 / 7.0;
    NEEDLE = min(NEEDLE, 0.97);
    var col = vec3<f32>(0.0);
    for (var i = 0; i < 4; i++) {
        let a = f32(i) * 2.0 * 3.14159 / 4.0 + 0.46;
        col += min(scene(p + 0.36 * vec2<f32>(cos(a), sin(a))), vec3<f32>(1.6));
    }
    col *= 1.14 / 4.0;
    let vg = (p - vs * 0.5) / (vs * 0.5);
    col *= 1.0 - 0.28 * smoothstep(0.55, 1.35, length(vg));
    let mp = (p + vec2<f32>(T * 1.7 + 9.0 * sin(p.y * 0.02 + T * 0.11), T * 1.1 + 6.0 * sin(p.x * 0.017 - T * 0.09))) / 46.0;
    let mi = floor(mp);
    let mh = hash(mi + 2.0);
    let mo = length((fract(mp) - 0.5 - 0.6 * (vec2<f32>(mh, fract(mh * 17.0)) - 0.5)) * 46.0);
    let lit0 = exp(-length(p - vec2<f32>(CX, YH + SB * (0.45 - 0.2 * PT))) / 110.0);
    add += ICE * step(0.35, mh) * lit0 * (0.5 + 0.5 * sin(T * (0.3 + 0.4 * mh) + mh * 50.0)) * (0.75 * exp(-mo * mo * 0.9) + 0.12 * exp(-mo / 3.0));
    col = mix(col, vec3<f32>(0.58, 0.70, 0.80), min(smoke, 1.0) * 0.62) + add;
    col = col / (1.0 + max(col - vec3<f32>(0.55), vec3<f32>(0.0)) * 0.7);
    let base = px(i32(id.x), i32(id.y)).rgb;
    put(id.xy, mix(col, base, keep_bg(base)));
}

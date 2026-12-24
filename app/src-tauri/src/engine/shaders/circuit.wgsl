// Cyber rig: the hall inside the machine, seen over its glossy board. Composed on the grid of keys: what
// tells a thing (a fan's rim, a tube's bend, the coolant's level, a robot) stands in the strips beside and
// above the icons, what is calm (hubs, glass, sheet metal) behind them.
// World: the eye at height 1, x right, y up, z into the picture; a point at depth z is F/z pixels a unit.
// Light is linear, one hall (`env`) is mirrored by everything that shines.
const TAU: f32 = 6.2831853;
const F: f32 = 470.0;
const SB: f32 = 130.0;     // pixels a unit at the back wall
const ICE: vec3<f32> = vec3<f32>(0.40, 0.80, 1.0);
const COLD: vec3<f32> = vec3<f32>(0.004, 0.44, 0.74);
const HOT: vec3<f32> = vec3<f32>(0.92, 0.035, 0.36);
const AMBER: vec3<f32> = vec3<f32>(1.0, 0.36, 0.055);
const GOLD: vec3<f32> = vec3<f32>(0.86, 0.50, 0.18);

var<private> PT: f32;      // 1 upright
var<private> CX: f32;
var<private> YH: f32;      // the horizon
var<private> T: f32;
var<private> CALM: f32;    // 1 where an icon stands
var<private> SURGE: f32;   // the processor's flare
var<private> SPIN: f32;    // whole blade steps the fans have run ahead
var<private> FAST: f32;    // how fast they run ahead, steps a second
var<private> WAVE: f32;    // the overload's ring at this pixel
var<private> MIRR: f32;    // 1 while the wall is seen in the board
var<private> HEAD: vec2<f32>; // the surge on its way to the processor: how far still, how strong
var<private> SLOSH: f32;   // the coolant thrown about
var<private> HOPS: vec3<f32>; // the three robots' jumps
var<private> gA: vec3<f32>;
var<private> gN: vec3<f32>;
var<private> gP: vec3<f32>;
var<private> gE: vec3<f32>;
var<private> gG: f32;
var<private> gM: f32;

fn pk(a: f32, b: f32) -> f32 { return select(a, b, PT > 0.5); }
fn pk2(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> { return select(a, b, PT > 0.5); }
// a loop's end the compiler cannot know: DirectX would unroll the loops into one another
fn upto(n: i32) -> i32 { return n + i32(f.size.x >> 20u); }
fn sat(x: f32) -> f32 { return clamp(x, 0.0, 1.0); }
fn sq(x: f32) -> f32 { return x * x; }
fn aa(d: f32) -> f32 { return clamp(0.5 - d, 0.0, 1.0); }
// the prelude's `vnoise`, its four corners hashed at once: a quarter of the instructions
fn vn(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let t = p - i;
    let u = t * t * (3.0 - 2.0 * t);
    let qx = fract((vec4<f32>(i.x) + vec4<f32>(0.0, 1.0, 0.0, 1.0)) * 0.1031);
    let qy = fract((vec4<f32>(i.y) + vec4<f32>(0.0, 0.0, 1.0, 1.0)) * 0.1030);
    let k = qx * (qy + 33.33) + qy * (qx + 33.33);
    let h = fract((qx + qy + 2.0 * k) * (qx + k));
    let m = mix(h.xz, h.yw, u.x);
    return mix(m.x, m.y, u.y);
}
fn turn(rate: f32) -> f32 { return TAU * fract(T * rate); }   // an angle, rate in turns a second
fn sd_box(p: vec2<f32>, h: vec2<f32>, r: f32) -> f32 {
    let d = abs(p) - h + vec2<f32>(r);
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0) - r;
}

// the hall as a polished thing sees it: an ice strip under the vault, cyan from the left, magenta from the
// right, embers from below, a dark horizon between
fn env(d: vec3<f32>) -> vec3<f32> {
    let q = vec4<f32>((d.y - 0.62) / 0.15, d.x / 0.5, (d.x + 0.74) / 0.17, (d.x - 0.74) / 0.17);
    let e = exp(-q * q);
    let s = smoothstep(vec3<f32>(-0.15, 0.0, 0.25), vec3<f32>(0.7, 0.4, 0.9), vec3<f32>(d.y, d.y, -d.y));
    return vec3<f32>(0.008, 0.012, 0.024) + vec3<f32>(0.027, 0.053, 0.106) * s.x + ICE * (e.x * (0.525 + 0.975 * e.y) + 0.10 * s.y)
        + COLD * 1.5 * e.z + HOT * 1.2 * e.w + AMBER * 0.30 * s.z;
}
fn bounce(n: vec3<f32>) -> vec3<f32> { return vec3<f32>(0.0, 0.0, 1.0) - 2.0 * n.z * n; }

// a solid's surface over what is there
fn lay(c: f32, a: vec3<f32>, n: vec3<f32>, pos: vec3<f32>, e: vec3<f32>, g: f32) {
    gA = mix(gA, a, c);
    gN = mix(gN, n, c);
    gP = mix(gP, pos, c);
    gE = mix(gE, e, c);
    gG = mix(gG, g, c);
    gM = gM + c * (1.0 - gM);
}
// a contact shadow on what is drawn so far
fn drop(p: vec2<f32>, c: vec2<f32>, h: vec2<f32>, k: f32) {
    let m = 1.0 - k * (1.0 - smoothstep(0.15, 1.0, length((p - c) / h)));
    gA *= m;
    gE *= m;
}

struct Box { c: f32, n: vec3<f32>, pos: vec3<f32>, edge: f32 }
// an upright box seen from the eye: coverage, normal, point, pixels from its front top edge
fn slab(p: vec2<f32>, xc: f32, hx: f32, zf: f32, zb: f32, y0: f32, y1: f32) -> Box {
    var o: Box;
    let v = p.y - YH;
    let u = p.x - CX;
    let sf = F / zf;
    let sk = F / zb;
    let fx = hx * sf - abs(u - xc * sf);
    let yt = (1.0 - y1) * sf;
    let fy = min(v - yt, (1.0 - y0) * sf - v);
    let cf = sat(fx + 0.5) * sat(fy + 0.5);
    let zt = F * (1.0 - y1) / max(v, 1.0);
    let xt = u * zt / F;
    let ct = sat((hx - abs(xt - xc)) * F / zt + 0.5) * sat(v - (1.0 - y1) * sk + 0.5) * sat(yt - v + 0.5);
    let xs = xc - sign(xc) * hx;
    let a = xs * sk;
    let b = xs * sf;
    let zs = clamp(F * xs / select(u, 0.001, abs(u) < 0.001), zf, zb);
    let ys = 1.0 - v * zs / F;
    let cs = sat(min(u - min(a, b), max(a, b) - u) + 0.5) * sat(min(ys - y0, y1 - ys) * F / zs + 0.5) * select(0.0, 1.0, abs(xc) > hx);
    o.c = max(cf, max(ct, cs));
    o.edge = min(abs(v - yt), select(99.0, abs(fx), v > yt));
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

// --- the back wall: a great fan set in stepped steel like a rose window, two small ones beside it.
// p is a pixel of the wall; what comes back is lit
fn wall(p: vec2<f32>) -> vec3<f32> {
    let gc = pk2(vec2<f32>(239.5, 36.0), vec2<f32>(135.5, 140.0));
    let sx = select(-1.0, 1.0, p.x > gc.x);
    let g = p - gc;
    let gr = max(length(g), 0.01);
    let ge = g / gr;
    let seam = YH + SB;

    // the stepped rings of plates
    let db = gr - 78.0;
    let w = 23.0;
    let ri = max(floor(db / w), 0.0);
    let rf = db - ri * w;
    let cnt = 16.0 + 4.0 * ri;
    let tb = atan2(g.y, g.x) / TAU * cnt + 0.5 * ri;
    let sm = (fract(tb) - 0.5) / cnt * TAU * gr;             // px across the plate from its middle
    let hw = 0.5 / cnt * TAU * gr;
    let es = hw - abs(sm);
    let ed = min(min(rf, w - rf), es);
    let et = vec2<f32>(-ge.y, ge.x);
    var tilt = vec2<f32>(0.0);
    let far = 1.0 - 0.85 * MIRR;
    let bv = (1.0 - smoothstep(0.6, 3.4, ed)) * far;
    if (es < min(rf, w - rf)) { tilt = et * sign(sm); } else { tilt = ge * select(-1.0, 1.0, rf > w * 0.5); }
    var n = normalize(vec3<f32>(tilt.x * bv * 0.9 + ge.x * 0.10, -tilt.y * bv * 0.9 - ge.y * 0.10, -1.0));
    let lit = exp(-max(db, 0.0) / 46.0);
    let id = hash(vec2<f32>(floor(tb) + 3.0, ri + 11.0));
    var alb = vec3<f32>(0.060, 0.085, 0.135) * (0.75 + 0.45 * id);
    alb *= 0.93 + 0.14 * vn(vec2<f32>(gr * 1.1, tb * 0.7));
    var e = vec3<f32>(0.0);
    // light in the joint under each step, bolts, and here and there the lamps of a gallery: the hall is large
    e += ICE * 0.30 * lit * far * exp(-sq((rf - 0.8) / 1.2));
    alb *= mix(1.0, 0.25 + 0.75 * smoothstep(0.2, 1.6, ed), far);
    let bolt = length(vec2<f32>(es - 5.0, rf - 5.5));
    alb *= 1.0 - 0.6 * far * sat(2.6 - bolt);
    e += ICE * 0.16 * lit * far * sat(1.5 - length(vec2<f32>(es - 5.0, rf - 5.0)));
    if (id > 0.60) {
        let k = clamp(round(sm / 4.6), -1.0, 1.0);
        let wd = sd_box(vec2<f32>(sm - k * 4.6, rf - w * 0.55), vec2<f32>(1.2, 2.6), 0.5);
        let on = 0.55 + 0.45 * sin(turn(0.05 + 0.06 * id) + id * 90.0 + k);
        e += mix(AMBER, ICE, step(0.88, id)) * (0.60 * aa(wd) + 0.05 * exp(-max(wd, 0.0) / 3.0)) * on;
    }
    // pipes along the foot of the wall
    let fy = seam - p.y;
    if (fy < 34.0) {
        let q = (fract(fy / 11.3) - 0.5) * 2.0;
        let band = aa(abs(fract((p.x - gc.x) / 37.0) - 0.5) * 37.0 - 2.6);
        n = normalize(vec3<f32>(0.0, q, -sqrt(max(1.0 - q * q, 0.02))));
        alb = mix(vec3<f32>(0.07, 0.09, 0.14), vec3<f32>(0.24, 0.13, 0.07), step(11.3, fy) * step(fy, 22.6)) * (1.0 + 0.8 * band) * (1.0 - smoothstep(0.75, 1.0, abs(q)));
        e = vec3<f32>(0.0);
    }
    // light: from the great ring, and the mirrored hall
    let ln = normalize(vec3<f32>(-ge.x, ge.y, -0.55));
    var col = alb * (vec3<f32>(0.06, 0.09, 0.17) + ICE * 2.3 * lit * max(dot(n, ln), 0.0));

    // which fan
    let sc = pk2(vec2<f32>(200.0, 37.5), vec2<f32>(98.5, 40.0));
    let small = vec2<f32>(gc.x + sx * sc.x, sc.y);
    let is_big = gr < 82.0;
    let c = select(small, gc, is_big);
    let R = select(30.5, 65.0, is_big);
    let lc = select(select(vec3<f32>(0.01, 0.20, 0.95), HOT, sx > 0.0), ICE, is_big);
    let nb = select(9.0, 7.0, is_big);
    let o = p - c;
    let r = max(length(o), 0.01);
    let er = o / r;
    let th = atan2(o.y, o.x);
    var spec = 0.13;
    // the small ones sit in a square frame with a screw in each corner
    let sq0 = sd_box(o, vec2<f32>(39.0), 6.0);
    if (!is_big) {
        col = mix(col, col * 0.30, 1.0 - smoothstep(0.0, 9.0, sq0));
        if (sq0 < 0.5) {
            let bz = 1.0 - smoothstep(1.0, 2.6, -sq0);
            let ax = select(vec2<f32>(0.0, sign(o.y)), vec2<f32>(sign(o.x), 0.0), abs(o.x) > abs(o.y));
            n = normalize(vec3<f32>(ax.x * bz, -ax.y * bz, -1.0));
            e = lc * 0.16 * exp(-(r - R - 4.0) / 7.0);
            alb = vec3<f32>(0.050, 0.060, 0.085);
            let s0 = abs(o) - vec2<f32>(32.0, 30.5);
            let sl = length(s0);
            alb = mix(alb, vec3<f32>(0.012), aa(sl - 4.4));
            let sn = s0 * sign(o) / 3.4;
            let sf = aa(sl - 3.4);
            n = mix(n, normalize(vec3<f32>(sn.x * 0.7, -sn.y * 0.7, -1.0)), sf);
            alb = mix(alb, vec3<f32>(0.40, 0.44, 0.52), sf);
            alb *= 1.0 - 0.85 * sf * aa(min(abs(s0.x + s0.y), abs(s0.x - s0.y)) - 0.55) * aa(sl - 2.3);
            col = alb * (vec3<f32>(0.16, 0.20, 0.32) + ICE * 0.8 * max(dot(n, normalize(vec3<f32>(-sx * 0.8, 0.5, -0.5))), 0.0));
            spec = 0.30 + 0.5 * sf;
        }
    }
    // the shroud: a turned ring, the light in it
    let rr = r - R;
    let ring_w = select(3.0, 4.4, is_big);
    let rim_w = select(6.0, 13.0, is_big);
    if (rr > ring_w && rr < rim_w) {
        let q = (rr - ring_w) / (rim_w - ring_w) * 2.0 - 1.0;
        let bend = q * q * q * 0.9 + q * 0.25;
        n = normalize(vec3<f32>(er.x * bend, -er.y * bend, -1.0));
        alb = vec3<f32>(0.10, 0.125, 0.18);
        e = lc * 0.75 * exp(-(rr - ring_w) / 2.2);
        if (is_big) {
            let kb = (fract(th / TAU * 24.0) - 0.5) / 24.0 * TAU * r;
            let bd = length(vec2<f32>(kb, rr - 9.0));
            alb *= 1.0 - 0.75 * aa(bd - 2.1);
            alb = mix(alb, vec3<f32>(0.5, 0.55, 0.62), aa(length(vec2<f32>(kb, rr - 8.7)) - 1.2));
        }
        col = alb * (vec3<f32>(0.18, 0.24, 0.38) + ICE * 0.9 * max(dot(n, vec3<f32>(-0.35, 0.80, -0.49)), 0.0));
        spec = 0.40;
    }
    if (fy < 34.0 && gr > 78.0) { spec = 0.07; }
    col += env(bounce(n)) * spec * mix(vec3<f32>(0.6, 0.8, 1.0), vec3<f32>(1.0), 0.4) * (0.35 + 0.65 * min(alb.y * 9.0, 1.0)) + e;

    if (rr < ring_w) {
        let k = r / R;
        // each fan's own pace; ahead by whole blade steps after a press
        let rate = select(select(0.048, -0.056, sx > 0.0), 0.090, is_big);
        let ang = turn(rate) + sign(rate) * SPIN * TAU / nb;
        let u = (th - ang + 0.95 * k) * nb / TAU;
        let wd = 0.70;
        let l = fract(u - 0.5 * wd + 0.5) - 0.5;                // -.5..5, the blade is |l| < wd/2
        // edges as wide as a pixel, or as the way the blade makes while the shutter is open; slower under an icon
        let smear = 0.022 * abs(rate) * nb + 0.055 * FAST + select(0.22, 1.0, is_big) * CALM;
        let bw = nb / (TAU * max(k, 0.2) * R) * 1.2 + smear;
        let sharp = sat((wd * 0.5 - abs(l)) / bw + 0.5);
        let melt = smoothstep(0.35, 1.1, bw);
        let hold = max(melt, select(0.50, 1.0, is_big) * CALM);
        let cov = mix(sharp, wd, hold);
        let lead = mix(sat(l * select(-1.0, 1.0, rate > 0.0) / wd + 0.5), 0.5, hold); // 0 the edge that follows .. 1 the one that cuts
        // the depth behind: light from the far side, brighter toward the middle, struts across it
        let strut = abs(fract(th / TAU * 4.0 + 0.125 + 0.10 * k) - 0.5) / 4.0 * TAU * r;
        let back = select(lc * 0.75, mix(vec3<f32>(0.02, 0.26, 0.62), vec3<f32>(0.22, 0.72, 1.0), exp(-sq(k * 1.35))), is_big);
        var deep = back * (1.15 - 0.80 * k) * (1.0 - 0.55 * CALM) * (0.86 + 0.14 * cos(k * 44.0)) + vec3<f32>(0.004, 0.008, 0.018);
        deep = mix(deep, deep * 0.22, aa(strut - select(1.6, 3.4, is_big)) * 0.85);
        // a blade: a twisted sheet of smoked glass, lit by the ring at its tip, sharp light on its cutting edge
        let tw = mix(0.95, -0.25, lead) * sign(rate);
        let tn = vec2<f32>(-er.y, er.x);
        let bn = normalize(vec3<f32>(tn.x * tw - er.x * 0.18, -tn.y * tw + er.y * 0.18, -1.0));
        var bc = env(bounce(bn)) * select(0.09, 0.20, is_big) + vec3<f32>(0.004, 0.007, 0.014);
        bc += (vec3<f32>(0.02, 0.04, 0.075) + lc * 0.10) * max(dot(bn, vec3<f32>(-0.40, 0.75, -0.52)), 0.0);
        bc += lc * (0.012 + 0.45 * pow(k, 9.0)) * (0.35 + 0.65 * lead) * (1.0 - 0.4 * CALM);
        bc *= 0.40 + 0.60 * smoothstep(0.0, 0.45, lead);
        bc += (lc * 0.6 + vec3<f32>(0.25)) * 0.95 * smoothstep(0.91, 1.0, lead) * smoothstep(0.35, 0.9, k) * (1.0 - hold);
        var inner = mix(deep, bc, cov * 0.95);
        inner *= 0.35 + 0.65 * smoothstep(0.0, 3.5, -rr);       // the slit between tips and shroud
        // the hub: a turned cap; its light stands still while it spins
        let hr = select(10.0, 25.0, is_big);
        let hd = r - hr;
        if (hd < 3.0) {
            inner *= 1.0 - 0.6 * (1.0 - smoothstep(0.0, 3.0, hd));
            let fanl = pow(abs(dot(er, vec2<f32>(-0.55, -0.83))), 9.0);
            let edge = smoothstep(-4.0, -1.0, hd);
            var hc = vec3<f32>(0.020, 0.028, 0.046) * (1.0 + 2.6 * fanl) * (0.92 + 0.16 * vn(vec2<f32>(r * 1.4, 3.0)));
            let hn = normalize(vec3<f32>(er.x * edge, -er.y * edge, -1.0));
            hc = mix(hc, env(bounce(hn)) * 0.6 + vec3<f32>(0.01), edge);
            hc += lc * 0.32 * exp(-sq((hd + select(3.5, 7.5, is_big)) / 0.8));
            inner = mix(inner, hc, aa(hd));
        }
        // the ring of light: a frosted tube, its lamps just told apart
        let tq = (rr - ring_w * 0.5) / (ring_w * 0.5);
        let run = 0.5 + 0.5 * cos(th * 2.0 - turn(0.20) * select(1.0, -1.0, sx > 0.0));
        let led = 0.88 + 0.12 * cos(th * select(18.0, 40.0, is_big));
        let glowr = (lc * 2.3 + vec3<f32>(0.42) * (1.0 - tq * tq)) * (0.42 + 0.75 * run * run + 0.9 * min(FAST * 0.12, 1.0)) * led * (1.0 - 0.55 * tq * tq);
        inner += lc * 0.28 * exp(rr / 4.0) * step(rr, 0.0);
        col = mix(inner, glowr, sat(rr + 0.5));
    } else {
        col += lc * 0.30 * exp(-(rr - ring_w) / select(5.0, 10.0, is_big)) * (1.0 + 0.10 * FAST);
    }
    return col;
}

// one lamp on the surface in the g-buffer
fn lamp(l0: vec3<f32>, c: vec3<f32>, k: f32, view: vec3<f32>) -> vec3<f32> {
    let d = l0 - gP;
    let r2 = dot(d, d);
    let l = d / sqrt(r2 + 0.0001);
    let dif = max(dot(gN, l) * 0.88 + 0.12, 0.0);
    let h = normalize(l + view);
    let sp = pow(max(dot(gN, h), 0.0), 10.0 + 90.0 * gG) * gG * 2.0;
    return c * (gA * dif + vec3<f32>(sp)) / (1.0 + k * r2);
}

// a bus of parallel traces running along y with one 45 degree jog: distance to the nearest trace, the way
// along it, its number
fn bus(p: vec2<f32>, x0: f32, z0: f32, m: f32, d: f32, n: f32) -> vec3<f32> {
    let j = clamp(z0 - p.y, 0.0, m);
    let u = p.x - x0 - j;
    let k = clamp(round(u / d), -n, n);
    let slope = select(1.0, 0.7071, j > 0.0 && j < m);
    return vec3<f32>(abs(u - k * d) * slope, p.y - j * 0.414, k);
}

// --- a tube a-b-c with a round corner: the way from its middle line (screen), the way along, past its ends
fn elbow(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, c: vec2<f32>, r: f32) -> vec4<f32> {
    let la = length(a - b);
    let lc = length(c - b);
    let d1 = (a - b) / la;
    let d2 = (c - b) / lc;
    let q = vec2<f32>(dot(p - b, d1), dot(p - b, d2));
    let v = q - vec2<f32>(r);
    let lv = max(length(v), 0.001);
    var o = v * (1.0 - r / lv);
    var s = la - r + atan2(max(-v.x, 0.0), max(-v.y, 0.001)) * r;
    if (q.x >= r || q.y >= r) {
        if (q.x > q.y) { o = vec2<f32>(0.0, q.y); s = la - q.x; } else { o = vec2<f32>(q.x, 0.0); s = la - 0.43 * r + q.y; }
    }
    return vec4<f32>(o.x * d1 + o.y * d2, s, max(q.x - la, q.y - lc));
}

// --- the robots: real solids, one march; x right, y up, z into the picture, feet at 0, about 1 tall
var<private> bYaw: vec2<f32>;   // cos, sin of the body's turn
var<private> hYaw: vec2<f32>;   // of the head's, on top of it
var<private> hTip: vec2<f32>;   // of its nod
var<private> haL: vec3<f32>;
var<private> haR: vec3<f32>;
var<private> stp: vec2<f32>;    // the lift of the left and right foot
var<private> rod: vec4<f32>;    // a tool's tip, and whether it is there
var<private> cub: vec4<f32>;    // the cube it carries: place, half its side
fn rot(p: vec2<f32>, a: vec2<f32>) -> vec2<f32> { return vec2<f32>(p.x * a.x - p.y * a.y, p.x * a.y + p.y * a.x); }
fn box3(p: vec3<f32>, h: vec3<f32>, r: f32) -> f32 {
    let d = abs(p) - h + vec3<f32>(r);
    return length(max(d, vec3<f32>(0.0))) + min(max(d.x, max(d.y, d.z)), 0.0) - r;
}
fn cap3(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    return length(pa - ba * clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0)) - r;
}
// distance, part: 1 shell, 2 dark rubber, 3 visor, 4 antenna's lamp, 5 cube, 6 ear lamp
fn body(p0: vec3<f32>) -> vec2<f32> {
    let xz = rot(p0.xz, bYaw);
    let p = vec3<f32>(xz.x, p0.y, xz.y);
    var m = vec2<f32>(box3(p - vec3<f32>(0.0, 0.345, 0.0), vec3<f32>(0.175 - 0.10 * (p.y - 0.345), 0.165, 0.135), 0.12), 1.0);
    // head
    var h = p - vec3<f32>(0.0, 0.60, 0.0);
    let hx = rot(h.xz, hYaw);
    let hy = rot(vec2<f32>(h.y, hx.y), hTip);
    h = vec3<f32>(hx.x, hy.x - 0.135, hy.y);
    let hd = box3(h, vec3<f32>(0.265, 0.185, 0.20), 0.165);
    let vis = max(hd, -max(-hd - 0.035, max(sd_box(h.xy + vec2<f32>(0.0, 0.012), vec2<f32>(0.215, 0.128), 0.105), h.z)));
    if (vis < m.x) { m = vec2<f32>(vis, 1.0); }
    let glass = hd + 0.018;
    if (glass < m.x && h.z < 0.0) { m = vec2<f32>(glass, 3.0); }
    let ear = max(length(vec2<f32>(h.y, h.z)) - 0.085, abs(abs(h.x) - 0.265) - 0.030);
    if (ear < m.x) { m = vec2<f32>(ear, select(6.0, 2.0, abs(length(h.yz) - 0.055) > 0.018)); }
    let stem = cap3(h, vec3<f32>(0.10, 0.17, 0.03), vec3<f32>(0.12, 0.30, 0.04), 0.014);
    if (stem < m.x) { m = vec2<f32>(stem, 2.0); }
    let bulb = length(h - vec3<f32>(0.12, 0.32, 0.04)) - 0.038;
    if (bulb < m.x) { m = vec2<f32>(bulb, 4.0); }
    // arms and boots, mirrored
    let sd = select(-1.0, 1.0, p.x > 0.0);
    let hand = select(haL, haR, p.x > 0.0);
    let arm = cap3(p, vec3<f32>(0.195 * sd, 0.42, 0.0), hand, 0.044);
    if (arm < m.x) { m = vec2<f32>(arm, 1.0); }
    let palm = length(p - hand) - 0.066;
    if (palm < m.x) { m = vec2<f32>(palm, 2.0); }
    let tool = cap3(p, haR, rod.xyz, 0.022);
    if (rod.w > 0.5 && tool < m.x) { m = vec2<f32>(tool, 2.0); }
    let up = select(stp.x, stp.y, p.x > 0.0);
    let boot = box3(p - vec3<f32>(0.095 * sd, 0.065 + up, -0.03), vec3<f32>(0.082, 0.065, 0.125), 0.055);
    if (boot < m.x) { m = vec2<f32>(boot, 2.0); }
    let leg = cap3(p, vec3<f32>(0.09 * sd, 0.09 + up, 0.0), vec3<f32>(0.08 * sd, 0.24, 0.0), 0.05);
    if (leg < m.x) { m = vec2<f32>(leg, 2.0); }
    let cb = box3(p - cub.xyz, vec3<f32>(cub.w), 0.02);
    if (cub.w > 0.01 && cb < m.x) { m = vec2<f32>(cb, 5.0); }
    return m;
}
var<private> rO: vec2<f32>;     // where the near one stands, its size, which it is, its jump, its lamp
var<private> rS: f32;
var<private> rW: f32;
var<private> rH: f32;
var<private> rL: f32;
var<private> rG: f32;
var<private> rU: f32;           // arms up
var<private> rB: f32;           // breath
var<private> rA: vec3<f32>;     // what the rays found
var<private> rN: vec3<f32>;
var<private> rE: vec3<f32>;
var<private> rC: vec2<f32>;
fn robot_pose(p: vec2<f32>) {
    // which of the three is near: 0 the porter, 1 the mender, 2 the watch on the gallery
    let cyc = fract(T / 26.0);
    let go = smoothstep(0.06, 0.24, cyc) - smoothstep(0.52, 0.70, cyc);
    let x0 = pk2(vec2<f32>(171.0, 209.0), vec2<f32>(68.0, 107.0));
    var o = vec2<f32>(mix(x0.x, x0.y, go), pk(250.0, 455.0));
    var s = 44.0;
    var who = 0.0;
    var hop = HOPS.x;
    let o1 = pk2(vec2<f32>(371.0, 251.0), vec2<f32>(166.0, 452.0));
    let o2 = pk2(vec2<f32>(110.0, 68.0), vec2<f32>(108.0, 70.0));
    if (abs(p.x - o1.x) < 27.0 && p.y > o1.y - 70.0) { o = o1; who = 1.0; hop = HOPS.y; }
    if (p.y < o2.y + 4.0) { o = o2; who = 2.0; hop = HOPS.z; s = 40.0; }
    rO = o;
    rS = s;
    rW = who;
    rH = hop;
    rL = 0.55 + 0.30 * sin(turn(0.31)) * sin(turn(0.13)) + 0.15 * sin(turn(0.83));
    let ph = who * 2.1 + 0.7;

    // the pose
    let walk = smoothstep(0.06, 0.08, cyc) * (1.0 - smoothstep(0.22, 0.24, cyc)) + smoothstep(0.52, 0.54, cyc) * (1.0 - smoothstep(0.68, 0.70, cyc));
    let glance = smoothstep(0.35, 0.75, sin(turn(0.031) + ph * 3.0)) - smoothstep(0.35, 0.75, sin(turn(0.043) + ph));
    var yaw = 0.0;
    var hy = 0.55 * glance;
    var nod = 0.05 * sin(turn(0.21) + ph);
    haL = vec3<f32>(-0.265, 0.22, -0.04);
    haR = vec3<f32>(0.265, 0.22, -0.04);
    stp = vec2<f32>(0.0);
    cub = vec4<f32>(0.0);
    rod = vec4<f32>(0.0);
    let breath = 0.008 * sin(turn(0.33) + ph);
    if (who < 0.5) {
        let facing = smoothstep(0.03, 0.07, cyc) * (1.0 - smoothstep(0.30, 0.36, cyc)) - smoothstep(0.48, 0.53, cyc) * (1.0 - smoothstep(0.70, 0.76, cyc));
        yaw = 1.05 * facing;
        hy *= 1.0 - abs(facing) * 0.8;
        let st = sin(turn(1.55));
        stp = vec2<f32>(max(st, 0.0), max(-st, 0.0)) * 0.075 * walk;
        let load = smoothstep(0.90, 0.95, cyc) + 1.0 - smoothstep(0.26, 0.31, cyc);
        let give = smoothstep(0.25, 0.31, cyc) * (1.0 - smoothstep(0.34, 0.40, cyc));
        let hands = max(load * step(0.5, load), max(give, smoothstep(0.86, 0.90, cyc)));
        haL = mix(haL, vec3<f32>(-0.13, 0.36 + 0.26 * give, -0.25), sat(hands));
        haR = mix(haR, vec3<f32>(0.13, 0.36 + 0.26 * give, -0.25), sat(hands));
        cub = vec4<f32>(0.0, 0.40 + 0.70 * smoothstep(0.25, 0.31, cyc) * step(cyc, 0.5), -0.27, 0.115 * sat(load) * step(0.04, load));
    } else if (who < 1.5) {
        yaw = -0.45;
        hy = -0.15 + 0.60 * glance;
        nod += 0.14 * (1.0 - abs(glance));
        haR = vec3<f32>(0.17, 0.30 + 0.02 * sin(turn(0.7)), -0.27);
        haL = vec3<f32>(-0.17, 0.33 + 0.012 * sin(turn(1.1)), -0.27);
        rod = vec4<f32>(-0.10, 0.40, -0.40, 1.0);
    } else {
        let wave = smoothstep(0.55, 0.80, sin(turn(0.047) + 1.0));
        yaw = 0.25 * (1.0 - wave);
        hy = mix(hy + 0.2, 0.0, wave);
        haL = mix(vec3<f32>(-0.20, 0.33, -0.17), vec3<f32>(-0.36 + 0.05 * sin(turn(1.3)), 0.72, -0.06), wave);
        haR = vec3<f32>(0.20, 0.33, -0.17);
    }
    // the jump: arms up, feet off the board
    let up = sat(hop * 1.4);
    haL = mix(haL, vec3<f32>(-0.36, 0.74, -0.03), up);
    haR = mix(haR, vec3<f32>(0.36, 0.74, -0.03), up);
    nod -= 0.25 * up;
    bYaw = vec2<f32>(cos(yaw), -sin(yaw));
    hYaw = vec2<f32>(cos(hy), -sin(hy));
    hTip = vec2<f32>(cos(nod), sin(nod));

    rG = glance;
    rU = up;
    rB = breath;
}
// one ray. One loop: first the way to the surface, then the four taps of the normal
fn robot_ray(p: vec2<f32>) {
    let who = rW;
    let hop = rH;
    let work = rL;
    let glance = rG;
    let up = rU;
    let ph = who * 2.1 + 0.7;
    var q = (p - rO) / rS;
    let mirr = q.y > 0.03;                              // below the feet: its mirror image in the board
    if (mirr) { q.y = 0.06 - q.y; }
    let rd = normalize(vec3<f32>(0.0, -0.30, 1.0));
    let ro = vec3<f32>(q.x, -q.y - hop * 0.34 + 0.18 + rB * step(0.2, -q.y), -0.6);
    var t = 0.0;
    var k = 0;
    var hp = ro;
    var part = 0.0;
    var nn = vec3<f32>(0.0);
    for (var i = 0; i < upto(44); i++) {
        var tap = vec3<f32>(0.0);
        if (k > 0) { tap = select(vec3<f32>(-1.0), vec3<f32>(1.0), vec3<bool>(k == 1 || k == 4, k == 2 || k == 4, k == 3 || k == 4)); }
        let m = body(select(ro + rd * t, hp + tap * 0.007, k > 0));
        if (k == 0) {
            if (m.x < 0.006) { k = 1; hp = ro + rd * t; part = m.y; } else { t += m.x * 0.95; }
            if (t > 1.6) { break; }
        } else {
            nn += tap * m.x;
            k += 1;
            if (k > 4) { break; }
        }
    }
    if (k == 0) { return; }
    let n = normalize(nn);
    var a = vec3<f32>(0.62, 0.66, 0.72);
    var e = vec3<f32>(0.0);
    var g = 0.42;
    // where the head shades the chest, where the arms meet the body
    let xz = rot(hp.xz, bYaw);
    a *= 0.45 + 0.55 * smoothstep(0.0, 0.10, abs(hp.y - 0.525));
    if (part == 1.0 && hp.y < 0.51) {
        let ch = vec2<f32>(xz.x, hp.y - 0.36);
        // a lamp in the chest, a band in the watch's own colour
        let own = select(select(vec3<f32>(0.75, 0.20, 0.03), vec3<f32>(0.02, 0.32, 0.55), who > 0.5), vec3<f32>(0.60, 0.03, 0.22), who > 1.5);
        if (abs(xz.x) < 0.17) { a = mix(a, own, sat(1.5 - abs(ch.y + 0.075) * 55.0)); }
        if (xz.y < 0.0) { e += mix(COLD, ICE, 0.5) * 0.9 * exp(-dot(ch - vec2<f32>(0.0, 0.03), ch - vec2<f32>(0.0, 0.03)) * 900.0); }
    }
    if (part == 2.0) { a = vec3<f32>(0.030, 0.036, 0.050); g = 0.30; }
    if (part == 3.0) {
        a = vec3<f32>(0.004, 0.007, 0.014);
        g = 0.75;
        // the face: two eyes of light, they blink, look where the head looks, go wide in a jump
        var h = vec3<f32>(xz.x, hp.y - 0.60, xz.y);
        let hx = rot(h.xz, hYaw);
        let hv = rot(vec2<f32>(h.y, hx.y), hTip);
        let ey = vec2<f32>(abs(hx.x + 0.03 * glance) - 0.092, hv.x - 0.125);
        let blink = 1.0 - 0.92 * smoothstep(0.990, 0.996, sin(turn(0.137) + ph * 5.0));
        let ed = length(ey / vec2<f32>(0.040, 0.062 * blink * (1.0 + 0.35 * up) + 0.004));
        e += vec3<f32>(0.25, 1.0, 1.15) * (1.6 * (1.0 - smoothstep(0.75, 1.15, ed)) + 0.10 * exp(-ed * 0.9));
    }
    if (part == 4.0) { a = vec3<f32>(0.2, 0.05, 0.01); e = AMBER * (0.9 + 0.9 * sin(turn(0.27) + ph * 3.0)) + AMBER * 0.2; }
    if (part == 5.0) { a = vec3<f32>(0.2, 0.08, 0.02); let cq = abs(vec3<f32>(xz.x, hp.y - cub.y, xz.y - cub.z)) / max(cub.w, 0.01); let ce = max(min(max(cq.x, cq.y), max(cq.y, cq.z)), min(cq.x, cq.z)); e = mix(AMBER * 1.25 + vec3<f32>(0.12), AMBER * 0.35, smoothstep(0.72, 0.86, ce)); }
    if (part == 6.0) { a = vec3<f32>(0.02); e = COLD * 0.9; }
    if (who < 0.5 && part < 4.0) { e += AMBER * a * 0.9 * sat(cub.w * 9.0) * max(dot(n, normalize(vec3<f32>(-0.3 * bYaw.y, cub.y, -0.5) - hp)), 0.0); }
    if (who == 1.0) { e += vec3<f32>(0.35, 0.75, 1.0) * (a + vec3<f32>(0.02)) * 1.3 * work * max(dot(n, normalize(vec3<f32>(-0.27, 0.38, -0.36) - hp)), 0.0); }
    rA += a;
    rN += n;
    rE += e;
    rC += vec2<f32>(1.0, g);
}
fn robots(p: vec2<f32>) {
    robot_pose(p);
    rA = vec3<f32>(0.0);
    rN = vec3<f32>(0.0);
    rE = vec3<f32>(0.0);
    rC = vec2<f32>(0.0);
    let q = (p - rO) / rS;
    if (abs(q.x) > 0.62 || q.y < -1.75 || q.y > select(0.42, 0.03, rW > 1.5)) { return; }
    for (var i = 0; i < upto(4); i++) {
        let a = f32(i) * TAU / 4.0 + 0.46;
        robot_ray(p + 0.36 * vec2<f32>(cos(a), sin(a)));
    }
}
// into the picture: its shade on the board, the light round what it holds, itself
fn robot_lay(p: vec2<f32>) {
    let q = (p - rO) / rS;
    if (abs(q.x) > 0.9 || q.y < -1.9 || q.y > 0.55) { return; }
    if (rW < 1.5) { drop(p, rO + vec2<f32>(0.0, 1.0), vec2<f32>(rS * 0.46, rS * 0.17), 0.88 - 0.4 * rH); }
    let toolp = rO + vec2<f32>(-0.27, -0.38 - rH * 0.34) * rS;
    let dt = length(p - toolp);
    let rim = (1.0 - smoothstep(0.55, 0.9, abs(q.x))) * (1.0 - smoothstep(0.2, 0.5, q.y));
    if (rW == 1.0) { gE += vec3<f32>(0.35, 0.75, 1.0) * rL * 0.50 * exp(-dt / 6.0) * rim; }
    if (cub.w > 0.02) { gE += AMBER * 0.25 * exp(-length(q + vec2<f32>(0.27 * bYaw.y, cub.y)) * 5.0) * rim; }
    if (rC.x > 0.5) {
        let zc = F / select(rO.y - YH, SB, rW > 1.5);
        let pos = vec3<f32>((p.x - CX) * zc / F, 1.0 - (rO.y - YH) * zc / F - q.y * rS * zc / F, zc);
        lay(rC.x * 0.25 * select(1.0, 0.34 * (1.0 - smoothstep(0.03, 0.42, q.y)), q.y > 0.03), rA / rC.x, normalize(rN), pos, rE / rC.x, rC.y / rC.x);
    }
    if (rW == 1.0) { gE += vec3<f32>(0.9, 1.1, 1.2) * rL * 1.6 * exp(-sq(dt / 1.5)); }
}

// the wall at a pixel of the picture: itself, or turned over in the board below the seam
fn backdrop(p: vec2<f32>) -> vec3<f32> {
    let v = p.y - YH;
    let ripple = (vn(vec2<f32>(p.x * 0.05, v * 0.3)) - 0.5) * 2.0 * step(SB, v);
    MIRR = step(SB, v);
    return wall(vec2<f32>(p.x + ripple, YH + SB - abs(v - SB)));
}
var<private> WALL: vec3<f32>;   // its mean over the pixel, made before the rest: DirectX compiles two small loops far quicker than one large
fn scene(p: vec2<f32>) -> vec3<f32> {
    let v = p.y - YH;
    let u = p.x - CX;
    let seam = YH + SB;
    let zwall = F / SB;
    let zf = F / 202.0;                                 // the processor's front
    // the wall, and the same wall mirrored in the board
    let ripple = (vn(vec2<f32>(p.x * 0.05, v * 0.3)) - 0.5) * 2.0 * step(SB, v);
    let wcol = WALL;

    // --- the board
    let vf = max(v, SB);
    let z = F / vf;
    let g = vec2<f32>(u / vf, z);
    let fx = 1.0 / vf;
    let ax = vec2<f32>(abs(g.x), z);
    let side = select(-1.0, 1.0, g.x > 0.0);
    var ba = vec3<f32>(0.0055, 0.016, 0.026) * (0.8 + 0.4 * vn(g * 7.0));
    var emi = vec3<f32>(0.0);
    var best = bus(ax, pk(0.085, 0.07), zf - 0.05, pk(0.20, 0.10), 0.034, 1.0);
    var bn = 1.0;
    var wpx = fx;
    let b2 = bus(ax, 0.225, zf - 0.03, pk(0.30, 0.20), 0.036, 2.0);
    if (b2.x < best.x) { best = b2; bn = 2.0; }
    let b3 = bus(vec2<f32>(z, -ax.x), 2.56, -0.42, 0.10, 0.045, 2.0);
    if (b3.x < best.x) { best = b3; bn = 3.0; wpx = F * fx * fx; }
    let tw = 0.0088;
    let metal = sat((tw - best.x) / wpx + 0.5);
    ba *= 1.0 - 0.6 * sat((tw * 2.2 - best.x) / wpx + 0.5);
    ba = mix(ba, GOLD * 0.30, metal);
    // pads in a row beside the traces, a via here and there
    let vg = (fract(g / vec2<f32>(0.11, 0.13)) - 0.5) * vec2<f32>(0.11, 0.13);
    let vh = hash(floor(g / vec2<f32>(0.11, 0.13)) + vec2<f32>(50.0, 9.0));
    let via = length(vg * vec2<f32>(1.0, 1.0)) - 0.013;
    let vc = step(0.62, vh) * step(tw * 4.0, best.x) * smoothstep(168.0, 186.0, v);
    ba = mix(ba, GOLD * 0.34, vc * sat(-via / wpx + 0.5));
    ba = mix(ba, vec3<f32>(0.002), vc * sat(-(via + 0.007) / wpx + 0.5));
    let h0 = hash(vec2<f32>(best.z * 3.1 + bn * 17.0, side * 5.0 + 9.0));
    let ph = fract(fract(T * (0.10 + 0.07 * floor(h0 * 3.0) * 0.5)) - best.y * 0.55 + h0 * 7.0);
    let pulse = smoothstep(0.0, 0.012, ph) * (1.0 - smoothstep(0.012, 0.24, ph));
    let pc = mix(select(COLD * 1.3 + vec3<f32>(0.03), HOT * 1.2, side > 0.0), AMBER, step(0.72, fract(h0 * 5.3)));
    let quiet = 1.0 - 0.97 * CALM;
    emi += pc * pulse * pulse * (2.3 * metal + 0.40 * exp(-best.x * best.x * 1500.0)) * quiet;
    let home = length(vec2<f32>(max(ax.x - 0.30, 0.0), max(zf - z, 0.0)));
    let surge_on = WAVE + HEAD.y * exp(-sq((home - HEAD.x) * 5.0)) * step(0.02, home);
    emi += mix(pc, ICE, 0.5) * surge_on * (2.6 * metal + 0.30 * exp(-best.x * best.x * 1200.0)) + ICE * WAVE * 0.07;

    // what the board mirrors
    var mir = wcol;
    let ym = 444.0 + 2.0 * pk(0.0, 102.0) - p.y;      // the processor's front, turned over
    let run0 = 0.68 + 0.32 * sin(abs(u) * 0.09 - turn(0.36));
    if (z < zf) { mir = mir * smoothstep(58.0, 74.0, abs(u) + ripple) + AMBER * 1.5 * run0 * exp(-abs(ym - (YH + 184.0)) / 5.0) * (1.0 - smoothstep(48.0, 64.0, abs(u) + ripple)); }
    let fres = (0.15 - 0.06 * CALM) + 0.32 * smoothstep(2.0, 3.6, z);
    emi += mir * fres * (1.0 + metal * 0.5);

    gA = ba;
    gN = vec3<f32>(0.0, 1.0, 0.0);
    gP = vec3<f32>(g.x, 0.0, z);
    gE = emi;
    gG = 0.015 + 0.40 * metal;
    gM = aa(SB - v);

    // where things stand
    let res = pk2(vec2<f32>(-0.826, 1.942), vec2<f32>(-0.405, 1.942));
    let resr = 0.137;
    let cs = CX + res.x * F / res.y;
    drop(p, vec2<f32>(CX, YH + 200.0), vec2<f32>(84.0, 34.0), 0.92);
    drop(p, vec2<f32>(cs + 4.0, YH + 243.0), vec2<f32>(50.0, 17.0), 0.90);

    // --- boxes, back to front; the last one hit is seen: 0 heat sink, 1-4 memory, 5 socket, 6 water block
    var b: Box;
    var bi = -1;
    var bx = vec4<f32>(0.0);
    for (var i = 0; i < upto(7); i++) {
        var q = vec4<f32>(pk(-0.602, 99.0), 0.262, 2.83, 3.13);   // x, half width, front, back
        var h = vec2<f32>(0.0, 0.245);
        if (i > 0 && i < 5) {
            let zi = F / (130.0 + 10.0 * f32(i));
            q = vec4<f32>(pk(1.185, 0.585), pk(0.250, 0.222), zi, zi + 0.075);
            h = vec2<f32>(0.0, 0.42);
        }
        if (i == 5) { q = vec4<f32>(0.0, 0.298, zf, 2.98); h = vec2<f32>(0.0, 0.118); }
        if (i == 6) { q = vec4<f32>(0.0, 0.216, 2.45, 2.92); h = vec2<f32>(0.118, 0.415); }
        let hit = slab(p, q.x, q.y, q.z, q.w, h.x, h.y);
        if (hit.c > 0.5) { b = hit; bi = i; bx = vec4<f32>(q.xy, h); }
    }
    if (bi >= 0) {
        let lx = (b.pos.x - bx.x) / bx.y;
        let ly = (b.pos.y - bx.z) / (bx.w - bx.z);
        let top = b.n.y > 0.5;
        let flank = abs(b.n.x) > 0.5;
        var a = vec3<f32>(0.10);
        var e = vec3<f32>(0.0);
        var n = b.n;
        var gl = 0.4;
        if (bi == 0) {
            // milled fins: bright noses, black between
            let f0 = (fract(lx * 8.0 + 0.5) - 0.5) * 2.0;
            let nose = 1.0 - smoothstep(0.42, 0.58, abs(f0));
            a = mix(vec3<f32>(0.004, 0.006, 0.010), vec3<f32>(0.17, 0.21, 0.29), select(nose, 1.0, flank));
            if (!top && !flank) { n = normalize(vec3<f32>(f0 * 1.1, 0.0, -1.0)); a *= 0.45 + 0.55 * smoothstep(0.0, 0.5, ly); }
            e = ICE * 0.22 * nose * (1.0 - smoothstep(0.3, 1.3, b.edge));
            gl = 0.45 * nose;
        } else if (bi < 5) {
            // a stick of memory: spreader of dark sheet, a bar of light behind frosted plastic
            let fi = f32(bi);
            let wv = mix(0.5 + 0.5 * sin(lx * 2.4 - turn(0.21) + fi * 0.95), 0.40, CALM);
            let bar = mix(HOT, vec3<f32>(0.26, 0.05, 0.95), 0.5 + 0.5 * sin(lx * 1.5 + turn(0.037) + fi * 0.7));
            let glow = (bar + vec3<f32>(0.10)) * (0.30 + 1.70 * wv * wv) * (0.76 + 0.24 * cos(lx * 25.0));
            let mp = vec2<f32>(lx * 41.0, (ly - 0.44) * 70.0);
            a = vec3<f32>(0.030, 0.026, 0.050);
            // the plate, its bevel, the cut corners
            let q1 = abs(mp) - vec2<f32>(38.0, 25.0);
            let pl = max(max(q1.x, q1.y), (q1.x + q1.y + 13.0) * 0.7071);
            let bv = sat(1.0 - abs(pl + 1.6) / 1.8);
            let bd = select(vec2<f32>(0.0, sign(mp.y)), vec2<f32>(sign(mp.x), 0.0), q1.x > q1.y) + 0.7 * sign(mp) * step(max(q1.x, q1.y), (q1.x + q1.y + 13.0) * 0.7071);
            a = mix(a, vec3<f32>(0.070, 0.062, 0.110), aa(pl));
            a *= 1.0 - 0.75 * exp(-sq((pl - 0.6) / 0.9));
            // louvres, slanted
            let lv = (fract((mp.y + mp.x * 0.55) / 8.0) - 0.5) * 8.0;
            let li0 = aa((abs(abs(mp.x) - 26.0) - 6.0)) * aa(abs(mp.y) - 17.0);
            let slot = li0 * aa(abs(lv) - 1.7);
            a = mix(a, vec3<f32>(0.004), slot);
            e += bar * 0.55 * wv * slot * exp(-sq((lv - 1.0) / 0.9));
            n = normalize(vec3<f32>(bd.x * bv * 0.9, bd.y * bv * 0.9 + 0.5 * li0 * exp(-sq((lv + 2.6) / 0.8)) + 0.06, -1.0));
            gl = 0.5;
            e += bar * (0.05 + 0.20 * wv) * exp(-max(0.86 - ly, 0.0) * 9.0);
            if (top) {
                // the light leaves through the edge; the top only catches some, with a dark seam at its back
                let bz = (b.pos.z - F / (130.0 + 10.0 * fi)) / 0.075;
                e = glow * (0.10 + 0.34 * exp(-bz * 3.0)) * (1.0 - smoothstep(0.80, 0.92, bz));
                a = vec3<f32>(0.05, 0.04, 0.07);
            } else if (ly > 0.87) {
                e = glow * (0.42 + 1.25 * exp(-sq((ly - 0.935) / 0.028))) + vec3<f32>(0.10) * wv * exp(-sq((ly - 0.935) / 0.016));
                a = vec3<f32>(0.05);
            } else if (ly > 0.845) { a *= 0.2; }
            if (flank) { e = bar * 0.25 * wv; a *= 0.7; }
        } else if (bi == 5) {
            a = vec3<f32>(0.035, 0.045, 0.070);
            if (top) {
                let q = vec2<f32>(lx, (b.pos.z - 2.655) / 0.325);
                a *= 1.0 - 0.6 * aa((abs(max(abs(q.x), abs(q.y)) - 0.90) - 0.012) * 50.0);
            } else {
                // the bar of ember light, under it gold feet
                let hy = (ly - 0.72) / 0.135;
                let seg = smoothstep(0.02, 0.14, 0.5 - abs(fract(lx * 11.0) - 0.5));
                let in_ = aa((abs(hy) - 1.0) * 2.8) * aa((abs(lx) - 0.95) * 60.0);
                e = AMBER * (1.6 + 2.2 * SURGE) * run0 * in_ * (0.30 + 0.70 * seg) + vec3<f32>(0.20) * in_ * seg * run0;
                e += AMBER * 0.16 * run0 * exp(-abs(hy) * 0.8);
                let ft = (fract(lx * 17.0) - 0.5) * 2.0;
                let foot = aa((abs(ft) - 0.52) * 3.4) * step(ly, 0.42);
                a = mix(a * mix(1.0, 0.15, step(ly, 0.45)), GOLD * 0.8, foot);
                n = normalize(vec3<f32>(ft * foot * 0.9, 0.7 * smoothstep(0.28, 0.42, ly) * foot, -1.0));
                gl = 0.35 + 0.35 * foot;
            }
            e += ICE * 0.35 * (1.0 - smoothstep(0.2, 1.1, b.edge));
        } else {
            // the water block: thick clear acrylic, cold water in on the left, warm out on the right, the heart between
            a = vec3<f32>(0.010, 0.014, 0.020);
            gl = 0.65;
            let warm = smoothstep(-0.45, 0.45, lx + 0.08 * sin(turn(0.06)));
            let wat = mix(COLD * 0.55, HOT * 0.55, warm);
            let beat = 0.80 + 0.12 * sin(turn(0.127)) + 1.3 * SURGE;
            let TN = T - 3600.0 * floor(T / 3600.0);
            if (top) {
                let q = vec2<f32>(lx, (b.pos.z - 2.685) / 0.235);
                let sw = vn(vec2<f32>(lx * 3.0 - TN * 0.25, q.y * 2.0 + 0.6 * sin(lx * 4.0)));
                e = wat * (0.20 + 0.75 * sw * sw) * quiet;
                e += AMBER * 0.45 * beat * exp(-dot(q, q) * 4.0) * (1.0 - 0.6 * CALM);
                let bd = length(abs(q) - vec2<f32>(0.90, 0.80)) ;
                a = mix(a, vec3<f32>(0.35, 0.38, 0.44), aa((bd - 0.055) * 30.0));
                e *= smoothstep(0.05, 0.09, bd);
            } else {
                let sw = vn(vec2<f32>(lx * 5.0 + 0.7 * sin(ly * 3.0 + turn(0.05)), ly * 2.0 - TN * 0.32));
                e = wat * (0.10 + 0.85 * sw * sw * (0.4 + 0.6 * ly));
                // fins of the cold plate, glowing from below
                let cq = vec2<f32>(lx * 3.55, (ly - 0.44) * 4.9);
                let ci = clamp(floor(cq + vec2<f32>(0.0, 0.5)), vec2<f32>(-3.0, -1.0), vec2<f32>(2.0, 1.0));
                let cd = sd_box((cq - ci - vec2<f32>(0.5, 0.0)) * 11.5, vec2<f32>(4.5), 1.2);
                let busy = mix(0.5 + 0.5 * sin(turn(0.11 + 0.10 * hash(ci + 5.0)) + hash(ci + 9.0) * 40.0), 0.5, CALM);
                let hush = 1.0 - 0.94 * max(CALM, 0.92 * (1.0 - smoothstep(0.42, 0.70, abs(lx))));
                let cc0 = (cq - ci - vec2<f32>(0.5, 0.0)) * 2.0;
                let core = (0.35 + 0.95 * busy * busy) * beat * hush;
                e = mix(e, vec3<f32>(0.004, 0.003, 0.004), 0.75 * aa(sd_box(vec2<f32>(cq.x, cq.y), vec2<f32>(3.2, 1.7), 0.2) * 11.5));
                e += (AMBER * 1.7 + vec3<f32>(0.30, 0.22, 0.10) * (1.0 - dot(cc0, cc0) * 0.8)) * core * aa(cd) + AMBER * 0.35 * core * exp(-max(cd, 0.0) / 1.6);
                e += AMBER * 0.10 * beat * hush * exp(-sq(lx * 1.3)) * (0.5 + sw);
                // the thickness of the walls: a bright inner line, a dark lip
                let wx = (1.0 - abs(lx)) * 41.0;
                let wy = min(ly, 1.0 - ly) * 57.0;
                let wm = min(wx, wy);
                e *= 0.25 + 0.75 * smoothstep(3.0, 4.0, wm);
                e += mix(COLD, HOT, step(0.0, lx)) * 0.55 * exp(-sq((wm - 3.6) / 0.6)) + ICE * 0.10 * (1.0 - smoothstep(0.0, 3.4, wm));
                e += vec3<f32>(0.7, 0.85, 1.0) * 0.10 * (1.0 - smoothstep(0.0, 0.03, abs(lx + ly * 0.35 + 0.42) - 0.07)) * (1.0 - CALM * 0.7);
            }
            e += ICE * 0.85 * (1.0 - smoothstep(0.2, 1.1, b.edge));
        }
        lay(1.0, a, n, b.pos, e, gl);
    }

    // --- cans: three capacitors, then the reservoir's foot and cap
    var ch = vec4<f32>(0.0);
    var ca = vec4<f32>(0.0);
    var chh = vec2<f32>(0.0);
    var ck = 0.0;
    for (var i = 0; i < upto(5); i++) {
        var at = vec3<f32>(res, resr * 1.09);
        var hh = vec2<f32>(0.0, 0.066);
        var kind = 0.0;
        if (i == 4) { hh = vec2<f32>(0.625, 0.690); }
        if (i == 0) { at = vec3<f32>(pk2(vec2<f32>(0.700, 3.00), vec2<f32>(0.512, 1.88)), pk(0.056, 0.036)); hh.y = pk(0.33, 0.21); kind = 1.0; }
        if (i == 1) { at = vec3<f32>(pk2(vec2<f32>(0.415, 2.72), vec2<f32>(0.318, 1.98)), pk(0.052, 0.038)); hh.y = pk(0.235, 0.17); kind = 1.0; }
        if (i == 2) { at = vec3<f32>(pk2(vec2<f32>(0.792, 2.68), vec2<f32>(-0.368, 1.40)), pk(0.050, 0.030)); hh.y = pk(0.20, 0.115); kind = 1.0; }
        let hit = can(p, at.x, at.y, at.z, hh.x, hh.y);
        if (kind > 0.5) { drop(p, vec2<f32>(CX + at.x * F / at.y, YH + F / at.y + 2.0), vec2<f32>(at.z * F / at.y * 1.7, 6.0), 0.8 * step(f32(bi), 0.5)); }
        if (hit.z > 0.02) { ch = hit; ca = vec4<f32>(at, f32(i)); chh = hh; ck = kind; }
    }
    if (ch.z > 0.02) {
        let n = clamp(ch.x, -1.0, 1.0);
        let bk = sqrt(max(1.0 - n * n, 0.0));
        let s = F / ca.y;
        let hh = sat((ch.w - chh.x) / (chh.y - chh.x));
        let ly = (v - (1.0 - chh.y) * s) / max(ca.z * s * (1.0 - chh.y) / ca.y, 0.4);
        var nn = vec3<f32>(n, 0.0, -bk);
        var a = vec3<f32>(0.18, 0.21, 0.28);
        var e = vec3<f32>(0.0);
        let rl = length(vec2<f32>(n, ly));
        if (ck > 0.5) {
            a = select(vec3<f32>(0.035, 0.012, 0.075), vec3<f32>(0.010, 0.030, 0.085), ca.x < 0.0);
            a = mix(a, vec3<f32>(0.42, 0.44, 0.50), aa((abs(n + 0.45) - 0.17) * 12.0) * step(hh, 0.86));
            let groove = exp(-sq((hh - 0.90) / 0.025));
            a *= 1.0 - 0.6 * groove;
            nn = normalize(vec3<f32>(n, 0.9 * (exp(-sq((hh - 0.93) / 0.03)) - exp(-sq((hh - 0.87) / 0.03))), -bk));
            if (ch.y > 0.5) {
                let cr = min(abs(n + ly * 0.3), abs(ly - n * 0.3)) + 9.0 * step(ca.z * s * (1.0 - chh.y) / ca.y, 3.4);
                a = vec3<f32>(0.42, 0.45, 0.52) * (1.0 - 0.75 * sat(1.4 - cr * 14.0) * step(rl, 0.66));
                a *= 1.0 - 0.5 * smoothstep(0.74, 0.80, rl) + 0.6 * smoothstep(0.88, 0.95, rl);
            }
        } else {
            // turned and knurled collars, a line of light at the glass
            let ang = asin(n) * 13.0;
            let kn = fract(ang) - 0.5;
            let band = smoothstep(0.22, 0.30, hh) * (1.0 - smoothstep(0.70, 0.78, hh));
            nn = normalize(vec3<f32>(n + kn * band * 1.1 * bk, 0.35 * (smoothstep(0.80, 1.0, hh) - (1.0 - smoothstep(0.0, 0.20, hh))), -bk));
            a *= 1.0 - 0.45 * band * smoothstep(0.30, 0.5, abs(kn));
            let foot = step(ca.w, 3.5);
            e = COLD * 1.4 * (foot * smoothstep(0.90, 0.97, hh) + (1.0 - foot) * (1.0 - smoothstep(0.03, 0.10, hh))) * (1.0 - ch.y) * (0.6 + 0.4 * bk);
            if (ch.y > 0.5) {
                a = vec3<f32>(0.13, 0.155, 0.21) * (0.8 + 0.5 * abs(sin(atan2(ly, n) + 0.6)));
                a *= 1.0 - 0.7 * exp(-sq((rl - 0.72) / 0.03));
                e = foot * COLD * 0.9;
            }
        }
        lay(ch.z, a, mix(nn, vec3<f32>(0.0, 1.0, 0.0), step(0.5, ch.y)), vec3<f32>(ca.x + n * ca.z, mix(ch.w, chh.y, ch.y), ca.y - bk * ca.z), e, 0.62);
    }

    // --- the coil: copper wire on a ring, the ring lies round the icon
    let cc = pk2(vec2<f32>(440.0, 236.0), vec2<f32>(235.0, 438.0));
    let cq = (p - cc) * vec2<f32>(1.0, 1.32);
    let cl = max(length(cq), 0.01);
    if (cl < 62.0) {
        drop(p, cc + vec2<f32>(0.0, 7.0), vec2<f32>(48.0, 34.0), 0.90);
        let cw = 9.5;
        let ct = (cl - 29.0) / cw;
        let ang = atan2(cq.y, cq.x);
        let wi = fract(ang * 30.0 / TAU + ct * 0.22) - 0.5;
        let cb = sqrt(max(1.0 - ct * ct, 0.0));
        let rd = cq / cl;
        let tn = vec2<f32>(-rd.y, rd.x) * wi * 1.7;
        // the ring's own roundness, tipped toward the eye, with the roundness of each turn of wire
        let cn = normalize(vec3<f32>(rd.x * ct + tn.x, cb * 0.72 - rd.y * ct * 0.7 - tn.y * 0.8, -0.60 * cb - 0.35 * max(rd.y * ct, 0.0) - 0.12));
        let sv = F / max(v, 1.0);
        lay(aa(abs(cl - 29.0) - cw), vec3<f32>(0.80, 0.30, 0.11) * (0.12 + 0.80 * (1.0 - sq(wi * 2.0))), cn, vec3<f32>(u * sv / F, 0.05, sv), AMBER * (0.02 + 0.34 * pow(0.5 + 0.5 * cos(ang * 2.0 - turn(0.23)), 4.0) * cb * (1.0 - sq(wi * 2.0)) * (1.0 - 0.8 * CALM)), 0.60);
    }

    // --- the gallery
    let lp = p - pk2(vec2<f32>(109.0, 71.0), vec2<f32>(107.0, 73.0));
    let ld = sd_box(lp, vec2<f32>(20.0, 2.6), 0.8);
    if (abs(lp.x) < 34.0 && lp.y > -40.0 && lp.y < 26.0) {
        gE += ICE * 0.10 * exp(-length((lp - vec2<f32>(0.0, 4.0)) / vec2<f32>(1.6, 1.0)) / 5.0);
        lay(aa(ld), vec3<f32>(0.15, 0.18, 0.25), normalize(vec3<f32>(0.0, -lp.y / 2.2, -0.8)), vec3<f32>((lp.x + 109.0 - CX) / SB, 0.6, zwall - 0.1), ICE * 0.5 * aa(abs(lp.y - 1.6) - 0.5), 0.5);
        let bar3 = abs(fract(lp.x / 12.0 + 0.5) - 0.5) * 12.0;
        let post = max(min(bar3 - 0.55, min(abs(lp.y + 15.5) - 0.9, abs(lp.y + 9.0) - 0.45)), max(abs(lp.x) - 18.6, max(-lp.y - 16.5, lp.y + 2.0)));
        let strut = max(abs(lp.y - 2.0 - (lp.x + 17.0) * 0.75) - 1.3, max(-lp.y, abs(lp.x + 6.0) - 11.0));
        lay(aa(min(post, strut)), vec3<f32>(0.11, 0.135, 0.19), vec3<f32>(-0.3, 0.3, -0.9), vec3<f32>((p.x - CX) / SB, 0.8, zwall - 0.1), vec3<f32>(0.0), 0.6);
    }

    robot_lay(p);

    // --- light
    let gc = pk2(vec2<f32>(239.5, 36.0), vec2<f32>(135.5, 140.0));
    let view = normalize(vec3<f32>(0.0, 1.0, 0.0) - gP);
    let gy = 1.0 - (gc.y - YH) / SB;
    var li = gA * vec3<f32>(0.10, 0.14, 0.25) * (0.75 + 0.25 * gN.y);
    for (var i = 0; i < upto(5); i++) {
        var at = vec4<f32>(0.0, gy, zwall - 0.5, 0.45);           // the great fan's ring; where, how fast it fades
        var lc = ICE * 2.4;
        if (i == 1) { at = vec4<f32>(-0.9, 2.3, 0.7, 0.18); lc = vec3<f32>(1.33, 1.56, 1.90); }
        if (i == 2) { at = vec4<f32>(0.0, 0.16, zf - 0.20, 9.0); lc = AMBER * (1.7 + 3.5 * SURGE); }
        if (i == 3) { at = vec4<f32>(res.x + 0.12, 0.35, res.y - 0.10, 4.0); lc = COLD * 1.7; }
        if (i == 4) { at = vec4<f32>(pk(1.0, 0.5), 0.62, 2.55, 3.5); lc = HOT * 1.5; }
        li += lamp(at.xyz, lc, at.w, view);
    }
    li += env(bounce(gN)) * gG * (0.20 + 1.6 * gA) * step(gN.y, 0.95);
    let gmx = max(gA.x, max(gA.y, gA.z));
    li *= mix(vec3<f32>(1.0), gA / max(gmx, 0.001), 0.80 * smoothstep(0.12, 0.35, gmx));
    var col = mix(wcol, li, gM) + gE * gM;
    if (gM < 0.5 && p.y < 90.0 + 10.0 * PT) { col += ICE * 0.10 * exp(-length((lp - vec2<f32>(0.0, 5.0)) / vec2<f32>(1.8, 1.0)) / 5.0); }
    col += col * WAVE * 1.1 * aa(SB - v);

    // --- air: haze before the far things, shafts of light through the turning blades
    let fd = length(p - gc);
    let far = smoothstep(2.4, zwall, mix(zwall, gP.z, gM));
    let fa = turn(0.090) + SPIN * TAU / 7.0;
    let ray = 0.5 + 0.5 * sin((atan2(p.y - gc.y, p.x - gc.x) - fa + 0.95) * 7.0);
    col = mix(col, vec3<f32>(0.006, 0.030, 0.075), far * 0.12);
    col += ICE * (0.25 + 0.75 * far) * (0.012 * exp(-fd / 90.0) + 0.105 * ray * ray * (1.0 - CALM) * smoothstep(70.0, 90.0, fd) * exp(-max(fd - 78.0, 0.0) / 60.0));
    let hc = (p - vec2<f32>(CX, YH + 170.0)) / vec2<f32>(80.0, 46.0);
    col += AMBER * (0.020 + 0.35 * SURGE) * exp(-dot(hc, hc));

    // --- the reservoir: a glass cylinder, the coolant in it, a turning helix of light
    let rs = F / res.y;
    var tk = can(p, res.x, res.y, resr, 0.060, 0.632);
    tk.z *= sat(v - 0.375 * rs - sqrt(max(1.0 - tk.x * tk.x, 0.0)) * resr * 1.09 * rs * 0.375 / res.y + 0.5);
    if (tk.z > 0.0) {
        let n = clamp(tk.x, -1.0, 1.0);
        let y = tk.w;
        let bk = sqrt(1.0 - n * n);
        let lvl = 0.565 + 0.0035 * sin(n * 3.0 + turn(0.23)) + SLOSH * 0.030 * n;
        let sry = resr * rs * (1.0 - lvl) / res.y;
        let sv = v - (1.0 - lvl) * rs;
        let wet = sat(sv - sry * bk + 0.5);
        let TN = T - 3600.0 * floor(T / 3600.0);
        // the air above: the far wall of the glass
        var c = col * 0.45 + vec3<f32>(0.004, 0.012, 0.020);
        // the coolant: lit from the foot, deeper in the middle
        let dep = (lvl - y) / 0.5;
        var lq = COLD * (0.075 + 0.26 * exp(-(y - 0.06) * 7.0) + 0.12 * exp(-dep * 9.0) + 0.10 * n * n);
        let sw = vn(vec2<f32>(n * 2.0 + 0.8 * sin(y * 9.0 + turn(0.04)), y * 6.0 - TN * 0.12));
        lq += COLD * 0.16 * sw * sw * quiet;
        // the helix: two strands on a cylinder a little smaller than the glass
        let hr = 0.80;
        let hn = n / hr;
        if (abs(hn) < 1.12) {
            let hc0 = clamp(hn, -1.0, 1.0);
            let pitch = 0.26;
            let av = asin(hc0);
            for (var k = 0; k < upto(2); k++) {
                let front = k == 1;
                let an = select(3.14159265 - av, av, front);
                let turns = fract((y / pitch - an / TAU) * 2.0 + turn(0.028) / TAU * 2.0) - 0.5;
                // a round strand: its slope makes it look thicker at the sides
                let slope = 1.0 / sqrt(1.0 + sq(pitch / (TAU * resr * hr * max(sqrt(1.0 - hc0 * hc0), 0.10))));
                let dd = turns * pitch * 0.5 * rs * slope;
                let ww = 3.0;
                let q = clamp(dd / ww, -1.0, 1.0);
                let cv = aa(abs(dd) - ww) * aa((abs(hn) - 1.0) * 26.0 - 2.0);
                let br = select(0.30, 1.0, front);
                let seen = 1.0 - 0.96 * CALM;
                let sc = (COLD * 1.9 + vec3<f32>(0.08, 0.36, 0.30)) * (0.40 + 0.60 * (1.0 - q * q)) * br + vec3<f32>(0.5, 0.8, 0.9) * 0.45 * exp(-sq((q + 0.35) / 0.22)) * br;
                lq = mix(lq + COLD * 0.13 * br * seen * exp(-abs(dd) / 5.0), sc, cv * seen * select(0.55, 0.92, front));
            }
        }
        // bubbles up the glass
        for (var k = 0; k < upto(2); k++) {
            let fk = f32(k);
            let cell = vec2<f32>(0.40 + 0.22 * fk, 0.115 + 0.05 * fk);
            let bp = vec2<f32>(n + 1.0 + 0.05 * sin(y * 30.0 + turn(0.31)), y + 4.0 - TN * (0.040 + 0.028 * fk) * 1.0) / cell;
            let id = floor(bp);
            let bh = hash(id + vec2<f32>(13.0 * fk, 700.0 + 7.0 * fk));
            let off = (fract(bp) - 0.5 - vec2<f32>(0.4 * (bh - 0.5), 0.5 * (fract(bh * 7.0) - 0.5))) * cell * vec2<f32>(resr, 1.0) * rs;
            let br = 1.0 + 1.3 * fract(bh * 13.0) + 0.5 * fk + 0.8 * abs(SLOSH);
            let bd = length(off) / br;
            lq += ICE * step(0.60 - 0.35 * min(abs(SLOSH), 1.0), bh) * quiet * (0.20 * exp(-sq((bd - 0.85) / 0.25)) + 0.55 * exp(-sq(length(off + vec2<f32>(0.35, 0.40) * br) / (br * 0.35))));
        }
        lq *= 1.45 - 0.45 * CALM;
        c = mix(c, lq, wet);
        // the surface: an ellipse, its near lip bright
        let sy = sv / sry;
        let sd = length(vec2<f32>(n, sy));
        c = mix(c, COLD * 0.36 + ICE * 0.10 * (0.5 + 0.5 * sin(n * 6.0 + sy * 2.0 + turn(0.17))), sat((1.0 - sd) * sry + 0.5) * 0.9);
        c += (ICE * 0.75 + COLD * 0.5) * exp(-sq((sv - sry * bk) / 0.9)) * (0.55 + 0.45 * abs(n)) + ICE * 0.22 * exp(-sq((sv + sry * bk) / 0.8));
        // the glass: thick at the sides, two long reflections
        let gn = vec3<f32>(n, 0.0, -bk);
        c *= 1.0 - 0.45 * smoothstep(0.86, 0.94, abs(n)) * (1.0 - smoothstep(0.95, 1.0, abs(n)));
        c += env(bounce(gn)) * (0.10 + 0.55 * pow(1.0 - bk, 2.0));
        c += vec3<f32>(0.75, 0.90, 1.0) * 0.42 * exp(-sq((n + 0.80) / 0.035)) + vec3<f32>(0.75, 0.90, 1.0) * 0.10 * exp(-sq((n - 0.70) / 0.05));
        c += COLD * 0.75 * smoothstep(0.93, 1.0, abs(n));
        // the shade under the cap
        c *= 0.45 + 0.55 * (1.0 - smoothstep(0.590, 0.632, y));
        col = mix(col, c, tk.z);
    }
    let td = abs(p.x - cs) - resr * rs;
    col += COLD * 0.13 * exp(-max(td, 0.0) / 10.0) * smoothstep(YH + 80.0, YH + 110.0, p.y) * step(0.0, td);

    // --- the tubes: cold from the reservoir down into the block, warm out of it and up into the wall
    let ty = pk(105.0, 207.0);
    let xl = CX - 30.5;
    let xr = CX + 30.5;
    let by = YH + 108.0;
    let xe = pk(370.0, 263.0);
    var tb = elbow(p, vec2<f32>(cs + resr * rs + 2.0, ty), vec2<f32>(xl, ty), vec2<f32>(xl, by), 13.0);
    var hot = 0.0;
    if (p.x > CX) {
        hot = 1.0;
        let mid = (xr + xe) * 0.5;
        if (p.x < mid) {
            tb = elbow(p, vec2<f32>(xr, by), vec2<f32>(xr, ty), vec2<f32>(mid + 9.0, ty), 13.0);
        } else {
            tb = elbow(p, vec2<f32>(mid - 9.0, ty), vec2<f32>(xe, ty), vec2<f32>(xe, pk(-20.0, 79.0)), 13.0);
            tb.z += mid - 9.0 - xr + by - ty - 5.6;
        }
    }
    {
        let tw0 = 5.6;
        let tc = mix(COLD, HOT, hot);
        let off = tb.xy / tw0;
        let q = length(off);
        let ins = aa(tb.w * 4.0);
        let dl = q * tw0;
        // its light on what is near, its shade below
        col += tc * 0.15 * exp(-max(dl - tw0, 0.0) / 6.5) * (1.0 - smoothstep(-2.0, 10.0, tb.w)) * step(tw0, dl);
        let cv = aa(dl - tw0) * ins;
        if (cv > 0.0) {
            let nz = sqrt(max(1.0 - q * q, 0.0));
            let gn = vec3<f32>(off.x, -off.y, -nz);
            let TN = T - 3600.0 * floor(T / 3600.0);
            let way = tb.z - TN * select(17.0, 14.0, hot > 0.5);
            let st = mix(vn(vec2<f32>(way * 0.075, 5.0 + off.x + off.y)), 0.45, CALM);
            // the coolant fills the bore; the wall of the tube is clear and thick
            let bore = q / 0.74;
            var c = col * 0.25 + tc * 0.05;
            let core = tc * (0.42 + 1.55 * st * st * mix(1.0, 0.5, CALM)) * (0.35 + 0.65 * sqrt(max(1.0 - bore * bore, 0.0))) + vec3<f32>(0.10) * st * st * st;
            c = mix(c, core, aa((bore - 1.0) * tw0 * 0.74));
            // a bubble rides along now and then
            let cell = way / 26.0;
            let bh = hash(vec2<f32>(floor(cell) + 90000.0, 4.0 + hot));
            let bq = length(vec2<f32>((fract(cell) - 0.5) * 26.0, off.x * tw0 + off.y * tw0 - (bh - 0.5) * 4.0));
            c += (tc + vec3<f32>(0.4)) * step(0.80, bh) * 0.50 * exp(-sq(bq / 1.5));
            c += env(bounce(gn)) * (0.22 + 0.70 * pow(1.0 - nz, 2.0));
            c += vec3<f32>(0.85, 0.95, 1.0) * 0.55 * exp(-sq((dot(gn, normalize(vec3<f32>(-0.45, 0.72, -0.55))) - 1.0) / 0.055));
            col = mix(col, c, cv);
        }
        // fittings: knurled nickel nuts at the block and at the tank
        let bl = p - vec2<f32>(select(xl, xr, p.x > CX), by - 3.0);
        let tl = (p - vec2<f32>(cs + resr * rs + 6.0, ty)).yx;
        let use_t = p.x < cs + 60.0 && p.y < by - 2.0;
        let fl = select(bl, tl, use_t);
        let wide = 8.2;
        let fd2 = max(abs(fl.x) - wide + 1.2 * step(3.2, abs(fl.y)), abs(fl.y) - 5.0);
        if (fd2 < 0.5) {
            let q2 = clamp(fl.x / wide, -1.0, 1.0);
            let kn = fract(asin(q2) * 5.0) - 0.5;
            let kb = step(abs(fl.y), 3.0);
            let a1 = normalize(vec3<f32>(q2 + kn * kb * 0.9 * sqrt(1.0 - q2 * q2), 0.35 * sign(-fl.y) * smoothstep(3.0, 5.0, abs(fl.y)), -sqrt(max(1.0 - q2 * q2, 0.02))));
            let nn = select(a1, vec3<f32>(a1.y, -a1.x, a1.z), use_t);
            var c = vec3<f32>(0.10, 0.12, 0.16) * (0.35 + 0.9 * max(dot(nn, vec3<f32>(-0.45, 0.70, -0.55)), 0.0));
            c += env(bounce(nn)) * 0.75 * (1.0 - 0.5 * kb * smoothstep(0.32, 0.5, abs(kn)));
            c *= 1.0 - 0.7 * exp(-sq((abs(fl.y) - 3.2) / 0.5));
            col = mix(col, c, aa(fd2));
        }
    }
    return col;
}

@compute @workgroup_size(16, 16)
fn under(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= f.size.x || id.y >= f.size.y) { return; }
    let vs = view_size();
    PT = select(0.0, 1.0, vs.x < vs.y);
    T = f.time;
    CX = pk(239.5, 135.5);
    YH = pk(20.0, 122.0);
    let p = to_view(vec2<f32>(id.xy) + 0.5);
    // the icon's place in this window
    let kc = pk2(vec2<f32>(39.5, 38.0), vec2<f32>(36.5, 40.0)) + pk2(vec2<f32>(100.0, 99.0), vec2<f32>(99.0, 100.0)) * floor(p / pk2(vec2<f32>(100.0, 99.0), vec2<f32>(99.0, 100.0)));
    CALM = (1.0 - smoothstep(-6.0, 6.0, sd_box(p - kc, vec2<f32>(25.0, 28.0), 13.0))) * filled(vec2<f32>(id.xy));
    SURGE = 0.0;
    SPIN = 0.0;
    FAST = 0.0;
    WAVE = 0.0;
    SLOSH = 0.0;
    HOPS = vec3<f32>(0.0);
    HEAD = vec2<f32>(9.0, 0.0);
    // the porter's cube goes into the processor: it glows a little brighter
    let cy = fract(T / 26.0);
    SURGE += 0.35 * smoothstep(0.29, 0.31, cy) * (1.0 - smoothstep(0.32, 0.42, cy));
    var add = vec3<f32>(0.0);
    var smoke = 0.0;
    let feet0 = pk2(vec2<f32>(180.0, 235.0), vec2<f32>(80.0, 440.0));
    let feet1 = pk2(vec2<f32>(369.0, 235.0), vec2<f32>(165.0, 440.0));
    let feet2 = pk2(vec2<f32>(110.0, 50.0), vec2<f32>(108.0, 50.0));
    for (var i = 0; i < upto(4); i++) {
        let a = f.aux[i];
        let t = f.time - a.z;
        if (a.w < 0.5 || t < 0.0 || t > 5.0) { continue; }
        let c = to_view(a.xy);
        let d = p - c;
        let end = 1.0 - smoothstep(3.8, 5.0, t);
        // the surge runs home, the processor flares, the fans follow and run down
        let run = exp(-pow(max(abs(t - 0.70) / 0.45, 0.0001), 4.0));
        if (run > HEAD.y) { HEAD = vec2<f32>(1.3 * (1.0 - smoothstep(0.15, 1.0, t)), run); }
        SURGE += 0.80 * smoothstep(0.80, 1.05, t) * exp(-max(t - 1.05, 0.0) * 1.7) * end;
        let w = sat((t - 0.25) / 4.6);
        let up = smoothstep(0.0, 0.10, w);
        let rest = 1.0 - w;
        SPIN += round(12.0) * (1.0 - rest * rest * rest * (1.0 + 3.0 * w * (1.0 - up)));
        FAST += 36.0 / 4.6 * rest * rest * up;
        SLOSH += 1.3 * smoothstep(0.05, 0.25, t) * exp(-t * 1.1) * cos(t * 7.0) * end;
        // each robot jumps when the ring reaches it, lands and hops once more
        let tr = vec3<f32>(t - 0.08) - vec3<f32>(length(feet0 - c), length(feet1 - c), length(feet2 - c)) / 520.0;
        let j1 = clamp(tr / 0.46, vec3<f32>(0.0), vec3<f32>(1.0));
        let j2 = clamp((tr - 0.50) / 0.24, vec3<f32>(0.0), vec3<f32>(1.0));
        HOPS += 4.0 * j1 * (1.0 - j1) + 1.1 * j2 * (1.0 - j2);
        let fl0 = select(1.0, 1.7, p.y > YH + SB);
        let dr = length(d * vec2<f32>(1.0, fl0));
        let front = 10.0 + 165.0 * (1.0 - exp(-t * 1.6));
        let fade = smoothstep(0.0, 0.05, t) * exp(-t * 1.5) * end;
        WAVE += fade * (1.0 * exp(-abs(dr - front) / 8.0) + 0.5 * (1.0 - smoothstep(front - 30.0, front, dr)) * exp(-dr / 80.0));
        if (dr > 200.0) { continue; }
        // the flash and the arcs that crawl from under the finger
        let len = length(d);
        add += vec3<f32>(0.35, 0.70, 1.0) * 1.1 * exp(-len / 24.0) * exp(-t * 6.5);
        let tick = floor(t * 14.0);
        let th = atan2(d.y, d.x) + hash(vec2<f32>(tick, 3.0)) * TAU;
        let k = round(th / 1.25664);
        let wob = (vn(vec2<f32>(len * 0.10, tick * 3.7 + k * 9.0 + 60.0)) - 0.5) * 24.0 + (vn(vec2<f32>(len * 0.38, tick * 1.7 + k * 5.0 + 60.0)) - 0.5) * 8.0;
        let off = abs((th - k * 1.25664) * len + wob * smoothstep(4.0, 30.0, len));
        let reach = 40.0 + 44.0 * hash(vec2<f32>(tick, k + 9.0));
        let arc = (1.0 - smoothstep(reach * 0.55, reach, len)) * smoothstep(0.0, 0.04, t) * (1.0 - smoothstep(0.30, 0.75, t));
        add += arc * (vec3<f32>(1.4, 1.9, 2.2) * exp(-off * off * 1.1) + vec3<f32>(0.08, 0.25, 1.0) * 0.55 * exp(-off / 4.0));
        // sparks: thrown up, falling, one bounce on the ledge below the finger
        let ledge = 36.0;
        if (t < 2.0 && d.y < ledge + 2.0) {
            let bounced = t > 1.02;
            let yy = select(d.y, ledge + (ledge - d.y) * 2.4, bounced);
            let q = vec2<f32>(d.x, yy - 66.0 * t * t + 56.0 * t);
            let sa = atan2(q.y, q.x) / TAU * 26.0;
            let si = floor(sa);
            let sh = hash(vec2<f32>(si + 40.0, 5.0 + floor(fract(a.z) * 9.0)));
            let sr = (18.0 + 62.0 * sh) * t;
            let sd = vec2<f32>(length(q) - sr, (sa - si - 0.5 + (sh - 0.5) * 0.4) / 26.0 * TAU * max(sr, 1.0));
            let hot = exp(-dot(sd * vec2<f32>(0.42, 1.0), sd * vec2<f32>(0.42, 1.0)) * 1.0);
            let life = (1.0 - smoothstep(0.5, 1.2 + 0.8 * sh, t)) * smoothstep(0.0, 0.06, t) * select(1.0, 0.7, bounced);
            add += (mix(AMBER, vec3<f32>(1.0, 0.80, 0.50), exp(-t * 1.6)) * 2.6 * hot + AMBER * 0.10 * exp(-length(sd) / 3.5)) * life;
        }
        let sy = d.y + 10.0 + 15.0 * t;
        let sx2 = d.x + 7.0 * sin(sy * 0.09 + t * 1.5) * smoothstep(0.0, 1.5, t);
        let sw = 4.5 + 3.5 * t;
        smoke += exp(-(sx2 * sx2 / (sw * sw) + sy * sy / (sw * sw * 5.0))) * smoothstep(0.35, 1.1, t) * (1.0 - smoothstep(1.6, 4.0, t)) * (0.5 + 0.5 * vn(vec2<f32>(d.x * 0.08 + 20.0, d.y * 0.06 + 20.0 + t * 1.2)));
    }
    SURGE = min(SURGE, 1.4);
    FAST = min(FAST, 12.0);
    SLOSH = clamp(SLOSH, -1.5, 1.5);
    HOPS = min(HOPS, vec3<f32>(1.0));
    robots(p);
    WALL = vec3<f32>(0.0);
    for (var i = 0; i < upto(4); i++) {
        let a = f32(i) * TAU / 4.0 + 0.46;
        WALL += 0.25 * min(backdrop(p + 0.36 * vec2<f32>(cos(a), sin(a))), vec3<f32>(3.0));
    }
    var col = vec3<f32>(0.0);
    for (var i = 0; i < upto(4); i++) {
        let a = f32(i) * TAU / 4.0 + 0.46;
        col += min(scene(p + 0.36 * vec2<f32>(cos(a), sin(a))), vec3<f32>(3.0));
    }
    col *= 0.25;
    let vq = (p - vs * 0.5) / (vs * 0.5);
    col *= 1.0 - 0.25 * smoothstep(0.6, 1.4, length(vq));
    // dust in the light of the great fan
    let mp = (p + vec2<f32>(9.0 * sin(p.y * 0.02 + turn(0.017)) + 46.0 * 20.0 * fract(T * 1.7 / 920.0), 46.0 * 20.0 * fract(T * 1.1 / 920.0))) / 46.0;
    let mi = floor(mp);
    let mh = hash(mi - 20.0 * floor(mi / 20.0) + 2.0);
    let mo = length((fract(mp) - 0.5 - 0.6 * (vec2<f32>(mh, fract(mh * 17.0)) - 0.5)) * 46.0);
    let lit0 = exp(-length(p - pk2(vec2<f32>(239.5, 36.0), vec2<f32>(135.5, 140.0))) / 120.0);
    add += ICE * step(0.35, mh) * lit0 * (0.5 + 0.5 * sin(turn(0.05 + 0.07 * mh) + mh * 50.0)) * (0.55 * exp(-mo * mo * 0.9) + 0.05 * exp(-mo / 3.0));
    col = mix(col, vec3<f32>(0.26, 0.38, 0.50), min(smoke, 1.0) * 0.5) + add;
    // an icon stands here: the light bows a little
    col *= 1.0 - 0.42 * CALM;
    // to the eye: a soft shoulder, then the screen's own curve
    col = 0.60 * pow(max(col, vec3<f32>(0.0)), vec3<f32>(1.14));
    col = col * (2.51 * col + 0.03) / (col * (2.43 * col + 0.59) + 0.14);
    col = pow(clamp(col, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
    let base = px(i32(id.x), i32(id.y)).rgb;
    put(id.xy, mix(col, base, keep_bg(base)));
}
